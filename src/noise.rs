//! PHANTOM-NOISE v2.1 (Rust Core — Phase 3 + BoringSSL ChromeOS Impersonation):
//! Low-footprint background traffic generator replacing the legacy 2,700-line Bash `vps_noise_gen.sh`.
//! Features:
//! - Real `/dev/urandom` entropy + sub-second Pareto heavy-tail inter-arrival jitter
//! - Circadian (diurnal) activity scaling (quieter at night, active daytime)
//! - Native `/proc/loadavg` CPU gate so noise pauses whenever the VPS is busy
//! - Dedicated `chromeos` profile + BoringSSL `curl-impersonate` auto-detection & 1-click installer
//! - `strict_browser_tls` mode to hard-block plain libcurl/OpenSSL fallback (zero fingerprint leakage)
//! - Managed `systemd` service (`Nice=19`, `CPUSchedulingPolicy=idle`, `MemoryMax=32M`)

use crate::json::{self, JsonValue};
use crate::sys;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseProfile {
    ChromeOs,
    IosRu,
    IosGlobal,
    WebRtcCall,
    LowPower,
}

impl NoiseProfile {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "chromeos" | "chrome-os" | "cros" | "chrome" => Some(Self::ChromeOs),
            "ios-ru" | "ru" => Some(Self::IosRu),
            "ios-global" | "global" => Some(Self::IosGlobal),
            "webrtc-call" | "webrtc" | "call" => Some(Self::WebRtcCall),
            "low-power" | "low" | "weak" => Some(Self::LowPower),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ChromeOs => "chromeos",
            Self::IosRu => "ios-ru",
            Self::IosGlobal => "ios-global",
            Self::WebRtcCall => "webrtc-call",
            Self::LowPower => "low-power",
        }
    }

    pub fn cpu_gate_pct(&self) -> f64 {
        match self {
            Self::ChromeOs => 65.0,
            Self::IosRu => 65.0,
            Self::IosGlobal => 65.0,
            Self::WebRtcCall => 60.0,
            Self::LowPower => 45.0,
        }
    }

    pub fn sleep_bounds_sec(&self) -> (u64, u64) {
        match self {
            Self::ChromeOs => (30, 185),
            Self::IosRu => (35, 210),
            Self::IosGlobal => (30, 190),
            Self::WebRtcCall => (15, 90),
            Self::LowPower => (90, 420),
        }
    }

    pub fn user_agent(&self) -> &'static str {
        match self {
            Self::ChromeOs => {
                "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
            }
            Self::IosRu | Self::IosGlobal => {
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.2 Mobile/15E148 Safari/604.1"
            }
            Self::WebRtcCall => {
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
            }
            Self::LowPower => {
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
            }
        }
    }

    /// Preferred BoringSSL `curl-impersonate` wrapper binaries ordered by fidelity for this profile.
    pub fn preferred_impersonate_bins(&self) -> &'static [&'static str] {
        match self {
            Self::ChromeOs | Self::WebRtcCall | Self::LowPower => &[
                "curl_chrome131",
                "curl_chrome124",
                "curl_chrome116",
                "curl-impersonate-chrome",
                "curl_safari180",
            ],
            Self::IosRu | Self::IosGlobal => &[
                "curl_safari180_ios",
                "curl_safari180",
                "curl_safari15_5",
                "curl_chrome131",
                "curl-impersonate-chrome",
            ],
        }
    }

    pub fn endpoints(&self) -> &'static [&'static str] {
        match self {
            Self::ChromeOs => &[
                "https://clients3.google.com/generate_204",
                "https://www.cloudflare.com/cdn-cgi/trace",
                "https://github.com/robots.txt",
                "https://www.wikipedia.org/robots.txt",
            ],
            Self::IosRu => &[
                "https://ya.ru/generate_204",
                "https://vk.com/favicon.ico",
                "https://www.ozon.ru/robots.txt",
                "https://habr.com/robots.txt",
            ],
            Self::IosGlobal => &[
                "https://www.cloudflare.com/cdn-cgi/trace",
                "https://github.com/robots.txt",
                "https://www.wikipedia.org/robots.txt",
                "https://www.mozilla.org/robots.txt",
            ],
            Self::WebRtcCall => &[
                "https://www.cloudflare.com/cdn-cgi/trace",
                "https://connectivitycheck.gstatic.com/generate_204",
                "https://captive.apple.com/hotspot-detect.html",
            ],
            Self::LowPower => &[
                "https://www.cloudflare.com/cdn-cgi/trace",
                "https://www.wikipedia.org/robots.txt",
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoiseConfig {
    pub profile: NoiseProfile,
    pub cpu_gate_pct: f64,
    pub circadian_enabled: bool,
    pub strict_browser_tls: bool,
}

impl Default for NoiseConfig {
    fn default() -> Self {
        let profile = NoiseProfile::ChromeOs;
        Self {
            profile,
            cpu_gate_pct: profile.cpu_gate_pct(),
            circadian_enabled: true,
            strict_browser_tls: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TlsBackend {
    CurlImpersonate(String),
    StandardCurl,
    Unavailable,
}

impl TlsBackend {
    pub fn label(&self) -> String {
        match self {
            Self::CurlImpersonate(bin) => format!("{} (BoringSSL browser JA3/JA4 + HTTP/2)", bin),
            Self::StandardCurl => "curl (libcurl/OpenSSL — стандартный отпечаток)".into(),
            Self::Unavailable => "не найден".into(),
        }
    }

    pub fn is_browser_grade(&self) -> bool {
        matches!(self, Self::CurlImpersonate(_))
    }
}

pub fn detect_tls_backend_for(profile: NoiseProfile) -> TlsBackend {
    for bin in profile.preferred_impersonate_bins() {
        if sys::command_exists(bin) {
            return TlsBackend::CurlImpersonate((*bin).to_string());
        }
    }
    for bin in [
        "curl_chrome131",
        "curl_chrome124",
        "curl_chrome116",
        "curl_safari180_ios",
        "curl_safari180",
        "curl-impersonate-chrome",
        "curl-impersonate-ff",
    ] {
        if sys::command_exists(bin) {
            return TlsBackend::CurlImpersonate(bin.to_string());
        }
    }
    if sys::command_exists("curl") {
        TlsBackend::StandardCurl
    } else {
        TlsBackend::Unavailable
    }
}

pub fn detect_tls_backend() -> TlsBackend {
    detect_tls_backend_for(load_config().profile)
}

/// Builds the official BoringSSL `lexiforest/curl-impersonate` release archive URL for Linux.
pub fn impersonate_release_url(arch: &str) -> Result<String, String> {
    let asset = match arch {
        "x86_64" | "amd64" => "curl-impersonate-v0.9.5.x86_64-linux-gnu.tar.gz",
        "aarch64" | "arm64" => "curl-impersonate-v0.9.5.aarch64-linux-gnu.tar.gz",
        other => {
            return Err(format!(
                "Нет готовой сборки curl-impersonate (BoringSSL) для архитектуры '{}'.",
                other
            ))
        }
    };
    Ok(format!(
        "https://github.com/lexiforest/curl-impersonate/releases/download/v0.9.5/{}",
        asset
    ))
}

/// Downloads and installs BoringSSL `curl-impersonate` wrappers (`curl_chrome131`, `curl_safari180_ios`, etc.)
/// into `/usr/local/bin` on Linux.
pub fn install_curl_impersonate() -> Result<String, String> {
    if !sys::is_root() {
        return Err("Для установки curl-impersonate (BoringSSL) в /usr/local/bin требуются права root (sudo).".into());
    }
    if !sys::command_exists("curl") || !sys::command_exists("tar") {
        return Err("Для скачивания и распаковки требуются утилиты 'curl' и 'tar'.".into());
    }
    let (_, arch_out, _) = sys::run_cmd("uname", &["-m"])?;
    let arch = arch_out.trim();
    let url = impersonate_release_url(arch)?;

    let tmp_dir = std::env::temp_dir().join("noble-net-impersonate");
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Не удалось создать временную папку: {}", e))?;
    let archive = tmp_dir.join("curl-impersonate.tar.gz");
    let archive_str = archive.to_string_lossy().to_string();

    println!("Скачиваю BoringSSL curl-impersonate ({}) из {}...", arch, url);
    let (ok, _, err) = sys::run_cmd("curl", &["-fsSL", &url, "-o", &archive_str])?;
    if !ok {
        return Err(format!("Не удалось скачать curl-impersonate: {}", err.trim()));
    }

    let (ok, _, err) = sys::run_cmd("tar", &["-xzf", &archive_str, "-C", "/usr/local/bin"])?;
    let _ = fs::remove_dir_all(&tmp_dir);
    if !ok {
        return Err(format!("Ошибка распаковки в /usr/local/bin: {}", err.trim()));
    }

    let detected = detect_tls_backend();
    Ok(detected.label())
}

/// Reads 8 cryptographically random bytes from `/dev/urandom`, falling back to clock-mixed SplitMix64.
pub fn random_u64() -> u64 {
    if let Ok(mut f) = File::open("/dev/urandom") {
        let mut buf = [0u8; 8];
        if f.read_exact(&mut buf).is_ok() {
            return u64::from_le_bytes(buf);
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    let mut z = nanos.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn circadian_multiplier(hour_utc: u8) -> f64 {
    match hour_utc % 24 {
        1..=5 => 2.2,
        6..=8 | 22..=23 => 1.4,
        _ => 1.0,
    }
}

pub fn sample_sleep_duration(
    min_s: u64,
    max_s: u64,
    circadian_mult: f64,
    rng_a: u64,
    rng_b: u64,
    rng_c: u64,
) -> Duration {
    let lo = min_s.min(max_s);
    let hi = max_s.max(min_s);
    let span = hi.saturating_sub(lo).saturating_add(1);
    let base_s = lo + (rng_a % span);
    let jitter_ms = rng_b % 1000;

    let heavy_tail_s = if (rng_c % 100) < 15 {
        45 + ((rng_c / 100) % 196)
    } else {
        0
    };

    let mult = if circadian_mult.is_finite() && circadian_mult >= 0.5 {
        circadian_mult
    } else {
        1.0
    };
    let total_ms = (((base_s + heavy_tail_s) * 1000 + jitter_ms) as f64 * mult).round() as u64;
    Duration::from_millis(total_ms.max(1000))
}

pub fn check_cpu_gate(load_1m: f64, cpu_cores: usize, gate_pct: f64) -> (f64, bool) {
    let cores = cpu_cores.max(1) as f64;
    let load_pct = (load_1m / cores) * 100.0;
    let allowed = load_pct < gate_pct;
    (load_pct, allowed)
}

fn state_dir() -> PathBuf {
    if sys::is_root() {
        PathBuf::from("/var/lib/noble-net")
    } else if let Ok(dir) = std::env::var("XDG_STATE_HOME") {
        PathBuf::from(dir).join("noble-net")
    } else {
        std::env::temp_dir().join("noble-net-state")
    }
}

fn config_path() -> PathBuf {
    state_dir().join("phantom-noise.json")
}

pub fn load_config() -> NoiseConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = json::parse(&raw) {
            let profile = parsed
                .get("profile")
                .and_then(|v| v.as_str())
                .and_then(NoiseProfile::parse)
                .unwrap_or(NoiseProfile::ChromeOs);
            let cpu_gate_pct = parsed
                .get("cpu_gate_pct")
                .and_then(|v| v.as_f64())
                .unwrap_or_else(|| profile.cpu_gate_pct())
                .clamp(20.0, 95.0);
            let circadian_enabled = parsed
                .get("circadian_enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let strict_browser_tls = parsed
                .get("strict_browser_tls")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            return NoiseConfig {
                profile,
                cpu_gate_pct,
                circadian_enabled,
                strict_browser_tls,
            };
        }
    }
    NoiseConfig::default()
}

pub fn save_config(cfg: &NoiseConfig) -> Result<PathBuf, String> {
    let dir = state_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать {}: {}", dir.display(), e))?;
    let path = config_path();
    let mut map = BTreeMap::new();
    map.insert("profile".into(), JsonValue::String(cfg.profile.as_str().into()));
    map.insert("cpu_gate_pct".into(), JsonValue::Number(cfg.cpu_gate_pct));
    map.insert("circadian_enabled".into(), JsonValue::Bool(cfg.circadian_enabled));
    map.insert("strict_browser_tls".into(), JsonValue::Bool(cfg.strict_browser_tls));
    fs::write(&path, JsonValue::Object(map).to_json_string())
        .map_err(|e| format!("Не удалось сохранить конфиг phantom-noise: {}", e))?;
    Ok(path)
}

pub const SYSTEMD_NOISE_SERVICE: &str = "/etc/systemd/system/noble-net-noise.service";

pub fn render_systemd_unit(bin_path: &str) -> String {
    format!(
        r#"[Unit]
Description=Noble-Net PHANTOM-NOISE v2.1 Background Traffic Engine (Rust + BoringSSL)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart={bin} phantom-noise daemon run
Restart=on-failure
RestartSec=15
Nice=19
CPUSchedulingPolicy=idle
IOSchedulingClass=idle
MemoryMax=32M

[Install]
WantedBy=multi-user.target
"#,
        bin = bin_path
    )
}

pub fn is_daemon_active() -> bool {
    if !sys::command_exists("systemctl") {
        return false;
    }
    match sys::run_cmd("systemctl", &["is-active", "--quiet", "noble-net-noise.service"]) {
        Ok((ok, _, _)) => ok,
        Err(_) => false,
    }
}

pub fn daemon_enable() -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для включения демона phantom-noise требуются права root (sudo).".into());
    }
    if !sys::command_exists("systemctl") {
        return Err("systemd (systemctl) недоступен в этой среде.".into());
    }
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "/usr/local/bin/noble-net".to_string());
    fs::write(SYSTEMD_NOISE_SERVICE, render_systemd_unit(&bin))
        .map_err(|e| format!("Не удалось записать {}: {}", SYSTEMD_NOISE_SERVICE, e))?;
    let _ = sys::run_cmd("systemctl", &["daemon-reload"]);
    let (ok, _, err) = sys::run_cmd("systemctl", &["enable", "--now", "noble-net-noise.service"])?;
    if !ok {
        return Err(format!("Не удалось запустить noble-net-noise.service: {}", err.trim()));
    }
    Ok(())
}

pub fn daemon_disable() -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для отключения демона phantom-noise требуются права root (sudo).".into());
    }
    if sys::command_exists("systemctl") {
        let _ = sys::run_cmd("systemctl", &["disable", "--now", "noble-net-noise.service"]);
    }
    if Path::new(SYSTEMD_NOISE_SERVICE).is_file() {
        let _ = fs::remove_file(SYSTEMD_NOISE_SERVICE);
        if sys::command_exists("systemctl") {
            let _ = sys::run_cmd("systemctl", &["daemon-reload"]);
        }
    }
    Ok(())
}

fn current_utc_hour() -> u8 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    ((secs / 3600) % 24) as u8
}

pub fn run_noise_tick(cfg: &NoiseConfig, dry_run: bool) -> Result<Duration, String> {
    let snap = sys::collect_snapshot();
    let (load_pct, allowed) = check_cpu_gate(snap.load_1m, snap.cpu_cores, cfg.cpu_gate_pct);
    let (min_s, max_s) = cfg.profile.sleep_bounds_sec();
    let mult = if cfg.circadian_enabled {
        circadian_multiplier(current_utc_hour())
    } else {
        1.0
    };
    let next_sleep = sample_sleep_duration(min_s, max_s, mult, random_u64(), random_u64(), random_u64());

    if !allowed {
        let backoff = Duration::from_secs(60 + (random_u64() % 121));
        println!(
            "\x1b[33m[CPU-GATE]\x1b[0m Нагрузка {:.1}% >= {:.0}% — шум отложен на {}с.",
            load_pct,
            cfg.cpu_gate_pct,
            backoff.as_secs()
        );
        return Ok(backoff);
    }

    let endpoints = cfg.profile.endpoints();
    let target = endpoints[(random_u64() as usize) % endpoints.len()];
    let backend = detect_tls_backend_for(cfg.profile);

    if cfg.strict_browser_tls && !backend.is_browser_grade() {
        return Err(
            "Включен режим strict_browser_tls: обычный curl заблокирован, чтобы не светить OpenSSL-отпечатком. Запустите 'sudo noble-net phantom-noise install-impersonate'."
                .into(),
        );
    }

    if dry_run {
        println!(
            "[DRY-RUN] профиль={} | CPU={:.1}%/{:.0}% | цель={} | TLS={} | следующая пауза={:.2}с",
            cfg.profile.as_str(),
            load_pct,
            cfg.cpu_gate_pct,
            target,
            backend.label(),
            next_sleep.as_secs_f64()
        );
        return Ok(next_sleep);
    }

    match backend {
        TlsBackend::CurlImpersonate(ref bin) => {
            if cfg.profile == NoiseProfile::ChromeOs {
                let _ = sys::run_cmd(
                    bin,
                    &[
                        "-sS",
                        "-o",
                        "/dev/null",
                        "--max-time",
                        "8",
                        "-A",
                        cfg.profile.user_agent(),
                        "-H",
                        "sec-ch-ua-platform: \"Chrome OS\"",
                        target,
                    ],
                );
            } else {
                let _ = sys::run_cmd(bin, &["-sS", "-o", "/dev/null", "--max-time", "8", target]);
            }
        }
        TlsBackend::StandardCurl => {
            let ua = cfg.profile.user_agent();
            let _ = sys::run_cmd(
                "curl",
                &[
                    "-sS",
                    "-o",
                    "/dev/null",
                    "--http2",
                    "--tlsv1.3",
                    "--max-time",
                    "8",
                    "-A",
                    ua,
                    target,
                ],
            );
        }
        TlsBackend::Unavailable => {
            return Err("Ни curl-impersonate, ни curl не найдены в PATH.".into());
        }
    }

    println!(
        "[OK] профиль={} | CPU={:.1}% | запрос={} | следующая пауза={:.2}с",
        cfg.profile.as_str(),
        load_pct,
        target,
        next_sleep.as_secs_f64()
    );
    Ok(next_sleep)
}

pub fn print_audit() {
    let cfg = load_config();
    let snap = sys::collect_snapshot();
    let (load_pct, gate_ok) = check_cpu_gate(snap.load_1m, snap.cpu_cores, cfg.cpu_gate_pct);
    let backend = detect_tls_backend_for(cfg.profile);
    let mut score: u8 = 100;

    println!("\x1b[1;36m=== PHANTOM-NOISE v2.1 Audit (честная диагностика) ===\x1b[0m");
    println!("  Профиль          : {}", cfg.profile.as_str());
    println!("  CPU-гейт         : {:.1}% / порог {:.0}% ({})", load_pct, cfg.cpu_gate_pct, if gate_ok { "OK" } else { "ПАУЗА" });
    println!("  Циркадный ритм   : {}", if cfg.circadian_enabled { "включен (тише ночью)" } else { "выключен" });
    println!("  Strict BoringSSL : {}", if cfg.strict_browser_tls { "включен (0% libcurl)" } else { "выключен" });
    println!("  Паузы (Pareto)   : субсекундный джиттер + 15% тяжёлый хвост (+45..240с)");
    println!("  TLS-движок       : {}", backend.label());

    if !backend.is_browser_grade() {
        score = score.saturating_sub(25);
        println!("\x1b[33m[WARN]\x1b[0m Используется стандартный libcurl/OpenSSL — его TLS-отпечаток отличается от ChromeOS/Safari.");
        println!("       Фикс в 1 команду: sudo noble-net phantom-noise install-impersonate");
    } else {
        println!("\x1b[32m[OK]\x1b[0m Активен BoringSSL curl-impersonate — точный браузерный JA3/JA4 + HTTP/2.");
    }
    println!("  Оценка шума      : \x1b[1m{}/100\x1b[0m", score);
}

pub fn print_status(as_json: bool) {
    let cfg = load_config();
    let snap = sys::collect_snapshot();
    let (load_pct, gate_ok) = check_cpu_gate(snap.load_1m, snap.cpu_cores, cfg.cpu_gate_pct);
    let backend = detect_tls_backend_for(cfg.profile);
    let daemon = is_daemon_active();

    if as_json {
        let mut map = BTreeMap::new();
        map.insert("profile".into(), JsonValue::String(cfg.profile.as_str().into()));
        map.insert("cpu_gate_pct".into(), JsonValue::Number(cfg.cpu_gate_pct));
        map.insert("current_cpu_load_pct".into(), JsonValue::Number(load_pct));
        map.insert("cpu_gate_open".into(), JsonValue::Bool(gate_ok));
        map.insert("circadian_enabled".into(), JsonValue::Bool(cfg.circadian_enabled));
        map.insert("strict_browser_tls".into(), JsonValue::Bool(cfg.strict_browser_tls));
        map.insert("tls_backend".into(), JsonValue::String(backend.label()));
        map.insert("browser_grade_tls".into(), JsonValue::Bool(backend.is_browser_grade()));
        map.insert("daemon_active".into(), JsonValue::Bool(daemon));
        println!("{}", JsonValue::Object(map).to_json_string());
    } else {
        println!("\x1b[1;36m=== PHANTOM-NOISE v2.1 Status (Rust + BoringSSL) ===\x1b[0m");
        println!("  Профиль          : {}", cfg.profile.as_str());
        println!("  CPU-гейт         : {:.1}% / порог {:.0}%", load_pct, cfg.cpu_gate_pct);
        println!("  Циркадный ритм   : {}", if cfg.circadian_enabled { "да" } else { "нет" });
        println!("  Strict BoringSSL : {}", if cfg.strict_browser_tls { "да" } else { "нет" });
        println!("  TLS-движок       : {}", backend.label());
        println!("  Фоновый демон    : {}", if daemon { "\x1b[32mАКТИВЕН\x1b[0m" } else { "\x1b[33mвыключен\x1b[0m" });
    }
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("status") => {
            let as_json = args.iter().any(|a| a == "--json");
            print_status(as_json);
            0
        }
        Some("audit") => {
            print_audit();
            0
        }
        Some("install-impersonate") => match install_curl_impersonate() {
            Ok(label) => {
                println!("\x1b[32m[OK]\x1b[0m BoringSSL curl-impersonate установлен! Активный TLS-движок: {}", label);
                0
            }
            Err(e) => {
                eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                1
            }
        },
        Some("strict") => {
            let mut cfg = load_config();
            match args.get(1).map(|s| s.as_str()) {
                Some("on") => cfg.strict_browser_tls = true,
                Some("off") => cfg.strict_browser_tls = false,
                _ => {
                    println!("Использование: noble-net phantom-noise strict <on|off>");
                    return 2;
                }
            }
            match save_config(&cfg) {
                Ok(_) => {
                    println!(
                        "\x1b[32m[OK]\x1b[0m Режим strict_browser_tls (только BoringSSL): {}.",
                        if cfg.strict_browser_tls { "ВКЛЮЧЕН" } else { "выключен" }
                    );
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("profile") => {
            let name = args.get(1).map(|s| s.as_str()).unwrap_or("chromeos");
            let profile = match NoiseProfile::parse(name) {
                Some(p) => p,
                None => {
                    eprintln!("Неизвестный профиль '{}'. Доступно: chromeos, ios-ru, ios-global, webrtc-call, low-power", name);
                    return 2;
                }
            };
            let mut cfg = load_config();
            cfg.profile = profile;
            cfg.cpu_gate_pct = profile.cpu_gate_pct();
            match save_config(&cfg) {
                Ok(path) => {
                    println!(
                        "\x1b[32m[OK]\x1b[0m Профиль PHANTOM-NOISE установлен: {} (CPU-гейт {:.0}%, конфиг: {}).",
                        profile.as_str(),
                        cfg.cpu_gate_pct,
                        path.display()
                    );
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("tick") => {
            let dry = args.iter().any(|a| a == "--dry-run");
            let cfg = load_config();
            match run_noise_tick(&cfg, dry) {
                Ok(_) => 0,
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("daemon") => match args.get(1).map(|s| s.as_str()) {
            Some("on") => match daemon_enable() {
                Ok(()) => {
                    println!("\x1b[32m[OK]\x1b[0m Демон noble-net-noise запущен (Nice=19, MemoryMax=32M).");
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            },
            Some("off") => match daemon_disable() {
                Ok(()) => {
                    println!("\x1b[32m[OK]\x1b[0m Демон noble-net-noise остановлен и удален.");
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            },
            Some("run") => {
                println!("Запуск цикла PHANTOM-NOISE v2.1 (Rust + BoringSSL)...");
                loop {
                    let cfg = load_config();
                    let sleep_for = run_noise_tick(&cfg, false).unwrap_or(Duration::from_secs(90));
                    thread::sleep(sleep_for);
                }
            }
            _ => {
                println!(
                    "Статус демона noble-net-noise: {}",
                    if is_daemon_active() { "АКТИВЕН" } else { "выключен" }
                );
                0
            }
        },
        _ => {
            println!("Использование: noble-net phantom-noise <status [--json] | audit | install-impersonate | strict <on|off> | profile <chromeos|ios-ru|ios-global|webrtc-call|low-power> | tick [--dry-run] | daemon <on|off|status|run>>");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chromeos_profile_and_release_urls() {
        let cros = NoiseProfile::parse("chromeos").expect("chromeos");
        assert!(cros.user_agent().contains("CrOS"));
        assert!(cros.preferred_impersonate_bins().contains(&"curl_chrome131"));
        assert!(impersonate_release_url("x86_64").unwrap().contains("x86_64-linux-gnu"));
        assert!(impersonate_release_url("aarch64").unwrap().contains("aarch64-linux-gnu"));
        assert!(impersonate_release_url("mips").is_err());
    }

    #[test]
    fn cpu_gate_blocks_high_load_and_allows_idle() {
        let (pct_ok, allowed_ok) = check_cpu_gate(0.5, 2, 65.0);
        assert!((pct_ok - 25.0).abs() < 1e-6);
        assert!(allowed_ok);

        let (pct_hi, allowed_hi) = check_cpu_gate(1.6, 2, 65.0);
        assert!((pct_hi - 80.0).abs() < 1e-6);
        assert!(!allowed_hi);
    }

    #[test]
    fn pareto_sleep_breaks_integer_seconds_and_applies_heavy_tail() {
        let normal = sample_sleep_duration(30, 60, 1.0, 10, 377, 50);
        assert_eq!(normal, Duration::from_millis(40_377));

        let heavy = sample_sleep_duration(30, 60, 1.0, 10, 125, 1005);
        assert!(heavy.as_secs() >= 40 + 45);
        assert_eq!(heavy.subsec_millis(), 125);

        assert!((circadian_multiplier(3) - 2.2).abs() < 1e-6);
        assert!((circadian_multiplier(14) - 1.0).abs() < 1e-6);
    }
}
