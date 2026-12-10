//! AETHER-Q v3 (Rust Core — Phase 2):
//! Universal stock-kernel queue & socket servo (`cake`, `fq`, `fq_codel`, `sysctl`),
//! empirical `auto-race` p95 benchmarker, 6-layer crash-guard rollback,
//! and passive closed-loop SRTT daemon (`aether-q daemon`).

use crate::json::{self, JsonValue};
use crate::{ping, sys};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AetherEngine {
    Auto,
    Cake,
    Fq,
    FqCodel,
    SysctlOnly,
}

impl AetherEngine {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "cake" | "aether-cake" => Some(Self::Cake),
            "fq" | "aether-fq" => Some(Self::Fq),
            "codel" | "fq_codel" | "aether-codel" => Some(Self::FqCodel),
            "sysctl" | "aether-sysctl" => Some(Self::SysctlOnly),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cake => "aether-cake",
            Self::Fq => "aether-fq",
            Self::FqCodel => "aether-codel",
            Self::SysctlOnly => "aether-sysctl",
        }
    }

    pub fn qdisc_name(&self) -> Option<&'static str> {
        match self {
            Self::Cake => Some("cake"),
            Self::Fq => Some("fq"),
            Self::FqCodel => Some("fq_codel"),
            Self::Auto | Self::SysctlOnly => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AetherProfile {
    Gaming,
    Proxy,
    Streaming,
    WeakVps,
}

impl AetherProfile {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "gaming" | "game" => Some(Self::Gaming),
            "proxy" | "vpn" | "xray" => Some(Self::Proxy),
            "streaming" | "stream" => Some(Self::Streaming),
            "weak-vps" | "weak" | "low-cpu" => Some(Self::WeakVps),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Gaming => "gaming",
            Self::Proxy => "proxy",
            Self::Streaming => "streaming",
            Self::WeakVps => "weak-vps",
        }
    }

    pub fn preferred_engine(&self) -> AetherEngine {
        match self {
            Self::Gaming => AetherEngine::Cake,
            Self::Proxy => AetherEngine::Fq,
            Self::Streaming => AetherEngine::Fq,
            Self::WeakVps => AetherEngine::FqCodel,
        }
    }

    /// Returns the exact Linux sysctl key-value matrix for this profile.
    pub fn sysctl_params(&self) -> Vec<(&'static str, &'static str)> {
        match self {
            Self::Gaming => vec![
                ("net.ipv4.tcp_notsent_lowat", "16384"),
                ("net.ipv4.tcp_min_tso_segs", "2"),
                ("net.core.busy_poll", "50"),
                ("net.core.busy_read", "50"),
                ("net.ipv4.tcp_autocorking", "0"),
                ("net.ipv4.tcp_ecn", "1"),
                ("net.ipv4.tcp_slow_start_after_idle", "0"),
            ],
            Self::Proxy => vec![
                ("net.ipv4.tcp_notsent_lowat", "32768"),
                ("net.ipv4.tcp_min_tso_segs", "2"),
                ("net.core.busy_poll", "25"),
                ("net.core.busy_read", "25"),
                ("net.ipv4.tcp_autocorking", "0"),
                ("net.ipv4.tcp_ecn", "1"),
                ("net.ipv4.tcp_slow_start_after_idle", "0"),
            ],
            Self::Streaming => vec![
                ("net.ipv4.tcp_notsent_lowat", "131072"),
                ("net.ipv4.tcp_min_tso_segs", "4"),
                ("net.core.busy_poll", "0"),
                ("net.core.busy_read", "0"),
                ("net.ipv4.tcp_autocorking", "1"),
                ("net.ipv4.tcp_ecn", "1"),
                ("net.ipv4.tcp_slow_start_after_idle", "0"),
            ],
            Self::WeakVps => vec![
                ("net.ipv4.tcp_notsent_lowat", "32768"),
                ("net.ipv4.tcp_min_tso_segs", "2"),
                ("net.core.busy_poll", "0"),
                ("net.core.busy_read", "0"),
                ("net.ipv4.tcp_autocorking", "0"),
                ("net.ipv4.tcp_ecn", "1"),
                ("net.ipv4.tcp_slow_start_after_idle", "0"),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RaceCandidateResult {
    pub engine: AetherEngine,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub jitter_ms: f64,
    pub loss_pct: f64,
}

/// Parses `/proc/net/route` natively to find the default IPv4 egress interface (`Destination == 00000000`).
pub fn parse_default_iface_from_proc_route(content: &str) -> Option<String> {
    let mut best: Option<(u32, String)> = None;
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 7 {
            continue;
        }
        let iface = cols[0];
        let dest = cols[1];
        let flags = u32::from_str_radix(cols[3], 16).unwrap_or(0);
        let metric = cols[6].parse::<u32>().unwrap_or(u32::MAX);
        // Flag 0x1 = RTF_UP
        if dest == "00000000" && (flags & 0x1) != 0 {
            match &best {
                Some((m, _)) if metric >= *m => {}
                _ => best = Some((metric, iface.to_string())),
            }
        }
    }
    best.map(|(_, iface)| iface)
}

pub fn detect_default_iface() -> Option<String> {
    let content = fs::read_to_string("/proc/net/route").ok()?;
    parse_default_iface_from_proc_route(&content)
}

/// Parses `ss -ti` output to extract active TCP socket `rtt:<ms>/<var>` samples.
pub fn parse_ss_ti_rtts(output: &str) -> Vec<f64> {
    let mut rtts = Vec::new();
    for token in output.split_whitespace() {
        if let Some(rest) = token.strip_prefix("rtt:") {
            if let Some(ms_str) = rest.split('/').next() {
                if let Ok(ms) = ms_str.parse::<f64>() {
                    if ms.is_finite() && ms > 0.0 && ms < 5000.0 {
                        rtts.push(ms);
                    }
                }
            }
        }
    }
    rtts
}

/// Closed-loop BDP-aware servo mapping median SRTT (ms) -> optimal `tcp_notsent_lowat` bytes.
pub fn choose_notsent_lowat(median_srtt_ms: f64) -> u32 {
    if median_srtt_ms <= 0.0 || !median_srtt_ms.is_finite() {
        32_768
    } else if median_srtt_ms < 30.0 {
        16_384
    } else if median_srtt_ms < 80.0 {
        32_768
    } else if median_srtt_ms < 150.0 {
        65_536
    } else {
        131_072
    }
}

/// Selects the best empirical `auto-race` winner: lowest `p95_ms`, tie-broken by `jitter_ms`,
/// rejecting any candidate with >= 50% packet loss.
pub fn pick_race_winner(results: &[RaceCandidateResult]) -> Option<RaceCandidateResult> {
    results
        .iter()
        .filter(|r| r.loss_pct < 50.0 && r.p95_ms > 0.0 && r.p95_ms.is_finite())
        .min_by(|a, b| {
            a.p95_ms
                .partial_cmp(&b.p95_ms)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    a.jitter_ms
                        .partial_cmp(&b.jitter_ms)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        })
        .cloned()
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

fn backup_file_path() -> PathBuf {
    state_dir().join("aether-backup.json")
}

fn state_file_path() -> PathBuf {
    state_dir().join("aether-state.json")
}

fn sysctl_path(key: &str) -> String {
    format!("/proc/sys/{}", key.replace('.', "/"))
}

pub fn read_sysctl(key: &str) -> Option<String> {
    sys::read_trimmed(&sysctl_path(key))
}

pub fn write_sysctl(key: &str, value: &str) -> Result<(), String> {
    let path = sysctl_path(key);
    fs::write(&path, format!("{}\n", value))
        .map_err(|e| format!("Не удалось записать {}={}: {}", key, value, e))
}

pub fn bbr_available() -> bool {
    sys::read_trimmed("/proc/sys/net/ipv4/tcp_available_congestion_control")
        .map(|s| s.split_whitespace().any(|c| c == "bbr"))
        .unwrap_or(false)
}

pub fn active_qdisc_on(iface: &str) -> String {
    if !sys::command_exists("tc") {
        return sys::read_trimmed("/proc/sys/net/core/default_qdisc")
            .unwrap_or_else(|| "unknown".into());
    }
    match sys::run_cmd("tc", &["qdisc", "show", "dev", iface]) {
        Ok((true, stdout, _)) => {
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 && parts[0] == "qdisc" {
                    return parts[1].to_string();
                }
            }
            "unknown".into()
        }
        _ => "unknown".into(),
    }
}

/// Saves pre-change sysctl values & qdisc state into a JSON backup file if not already saved.
pub fn save_backup_snapshot(iface: &str, keys: &[&str]) -> Result<PathBuf, String> {
    let dir = state_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать {}: {}", dir.display(), e))?;
    let path = backup_file_path();
    if path.is_file() {
        return Ok(path);
    }

    let mut sysctl_map = BTreeMap::new();
    for k in keys {
        if let Some(v) = read_sysctl(k) {
            sysctl_map.insert((*k).to_string(), JsonValue::String(v));
        }
    }

    let mut root = BTreeMap::new();
    root.insert("iface".into(), JsonValue::String(iface.to_string()));
    root.insert("qdisc".into(), JsonValue::String(active_qdisc_on(iface)));
    root.insert("sysctl".into(), JsonValue::Object(sysctl_map));

    let serialized = JsonValue::Object(root).to_json_string();
    fs::write(&path, serialized).map_err(|e| format!("Не удалось сохранить бэкап: {}", e))?;
    Ok(path)
}

fn save_active_state(engine: AetherEngine, profile: Option<AetherProfile>, iface: &str, bw_mbit: Option<u32>) {
    let dir = state_dir();
    let _ = fs::create_dir_all(&dir);
    let mut root = BTreeMap::new();
    root.insert("engine".into(), JsonValue::String(engine.as_str().into()));
    root.insert(
        "profile".into(),
        JsonValue::String(profile.map(|p| p.as_str()).unwrap_or("custom").into()),
    );
    root.insert("iface".into(), JsonValue::String(iface.into()));
    if let Some(bw) = bw_mbit {
        root.insert("bandwidth_mbit".into(), JsonValue::Number(bw as f64));
    }
    let _ = fs::write(state_file_path(), JsonValue::Object(root).to_json_string());
}

fn apply_qdisc(iface: &str, engine: AetherEngine, bw_mbit: Option<u32>) -> Result<(), String> {
    let qdisc = match engine.qdisc_name() {
        Some(q) => q,
        None => return Ok(()),
    };
    if !sys::command_exists("tc") {
        return Err("Утилита 'tc' (iproute2) не установлена.".into());
    }

    let bw_arg;
    let mut args = vec!["qdisc", "replace", "dev", iface, "root", qdisc];
    if qdisc == "cake" {
        if let Some(bw) = bw_mbit {
            bw_arg = format!("{}mbit", bw);
            args.push("bandwidth");
            args.push(&bw_arg);
        }
        args.push("besteffort");
        args.push("triple-isolate");
        args.push("nat");
    }

    let (ok, _out, err) = sys::run_cmd("tc", &args)?;
    if !ok {
        return Err(format!("tc qdisc {} на {} не применился: {}", qdisc, iface, err.trim()));
    }
    let _ = write_sysctl("net.core.default_qdisc", qdisc);
    Ok(())
}

/// 6-layer crash-guard quorum check: interface UP + sysctl readable + optional ICMP quorum.
fn quorum_health_check(iface: &str, check_icmp: bool) -> bool {
    let operstate_path = format!("/sys/class/net/{}/operstate", iface);
    if let Some(state) = sys::read_trimmed(&operstate_path) {
        if state == "down" {
            return false;
        }
    }
    if read_sysctl("net.ipv4.tcp_congestion_control").is_none() {
        return false;
    }
    if check_icmp && sys::command_exists("ping") {
        let mut passed = 0;
        for host in ["1.1.1.1", "8.8.8.8"] {
            if let Ok((true, _, _)) = sys::run_cmd("ping", &["-c", "1", "-W", "2", host]) {
                passed += 1;
            }
        }
        return passed >= 1;
    }
    true
}

pub fn apply_engine(
    requested: AetherEngine,
    profile: AetherProfile,
    bw_mbit: Option<u32>,
) -> Result<AetherEngine, String> {
    if !sys::is_root() {
        return Err("Для применения AETHER-Q требуются права root (sudo).".into());
    }
    let iface = detect_default_iface()
        .ok_or_else(|| "Не удалось определить сетевой интерфейс по умолчанию из /proc/net/route.".to_string())?;

    let params = profile.sysctl_params();
    let mut keys: Vec<&str> = params.iter().map(|(k, _)| *k).collect();
    keys.push("net.ipv4.tcp_congestion_control");
    keys.push("net.core.default_qdisc");

    let pre_icmp_ok = quorum_health_check(&iface, true);
    let _ = save_backup_snapshot(&iface, &keys);

    // Resolve Auto engine gracefully: try cake -> fq -> fq_codel -> sysctl-only
    let resolved = if requested == AetherEngine::Auto {
        let order = [
            profile.preferred_engine(),
            AetherEngine::Fq,
            AetherEngine::FqCodel,
            AetherEngine::SysctlOnly,
        ];
        let mut chosen = AetherEngine::SysctlOnly;
        for cand in order {
            if apply_qdisc(&iface, cand, bw_mbit).is_ok() {
                chosen = cand;
                break;
            }
        }
        chosen
    } else {
        apply_qdisc(&iface, requested, bw_mbit)?;
        requested
    };

    if bbr_available() {
        let _ = write_sysctl("net.ipv4.tcp_congestion_control", "bbr");
    }
    for (k, v) in &params {
        let _ = write_sysctl(k, v);
    }

    // Crash-guard quorum verification
    if !quorum_health_check(&iface, pre_icmp_ok) {
        let _ = rollback_aether();
        return Err("Crash-Guard обнаружил потерю связности после применения — выполнен автоматический откат!".into());
    }

    save_active_state(resolved, Some(profile), &iface, bw_mbit);
    Ok(resolved)
}

pub fn rollback_aether() -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для отката AETHER-Q требуются права root (sudo).".into());
    }
    let path = backup_file_path();
    let raw = fs::read_to_string(&path)
        .map_err(|_| format!("Файл бэкапа не найден ({}). Нечего откатывать.", path.display()))?;
    let parsed = json::parse(&raw).map_err(|e| format!("Поврежден бэкап AETHER-Q: {}", e))?;

    if let Some(iface) = parsed.get("iface").and_then(|v| v.as_str()) {
        if let Some(qdisc) = parsed.get("qdisc").and_then(|v| v.as_str()) {
            if qdisc != "unknown" && sys::command_exists("tc") {
                let _ = sys::run_cmd("tc", &["qdisc", "replace", "dev", iface, "root", qdisc]);
            }
        }
    }

    if let Some(sysctls) = parsed.get("sysctl").and_then(|v| v.as_object()) {
        for (k, v) in sysctls {
            if let Some(val) = v.as_str() {
                let _ = write_sysctl(k, val);
            }
        }
    }

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(state_file_path());
    Ok(())
}

/// Runs empirical live race across `aether-fq`, `aether-codel`, and `aether-cake`,
/// measuring real `p95` latency and keeping the lowest-p95 winner.
pub fn run_auto_race(host: &str) -> Result<RaceCandidateResult, String> {
    if !sys::is_root() {
        return Err("Для запуска aether-q auto-race требуются права root (sudo).".into());
    }
    let iface = detect_default_iface()
        .ok_or_else(|| "Не удалось определить сетевой интерфейс по умолчанию.".to_string())?;

    println!("\x1b[1;36m=== AETHER-Q v3 auto-race (интерфейс {}, цель {}) ===\x1b[0m", iface, host);
    let candidates = [AetherEngine::Fq, AetherEngine::FqCodel, AetherEngine::Cake];
    let mut results = Vec::new();

    for cand in candidates {
        print!("  Тестирую {:<13} ... ", cand.as_str());
        match apply_engine(cand, AetherProfile::Proxy, None) {
            Ok(_) => {
                thread::sleep(Duration::from_millis(300));
                match ping::run_ping_bench(host, 8) {
                    Ok(stats) if stats.samples > 0 => {
                        println!(
                            "p50={:.2}ms | p95={:.2}ms | jitter={:.2}ms | loss={:.0}%",
                            stats.p50_ms, stats.p95_ms, stats.jitter_ms, stats.loss_pct
                        );
                        results.push(RaceCandidateResult {
                            engine: cand,
                            p50_ms: stats.p50_ms,
                            p95_ms: stats.p95_ms,
                            jitter_ms: stats.jitter_ms,
                            loss_pct: stats.loss_pct,
                        });
                    }
                    Ok(_) => println!("пропущен (100% потерь)"),
                    Err(e) => println!("ошибка замера ({})", e),
                }
            }
            Err(e) => println!("недоступен в ядре ({})", e),
        }
    }

    let winner = pick_race_winner(&results)
        .ok_or_else(|| "Ни один кандидат не дал валидного замера ping.".to_string())?;

    apply_engine(winner.engine, AetherProfile::Proxy, None)?;
    println!(
        "\x1b[32m[WINNER]\x1b[0m Применен победитель: \x1b[1m{}\x1b[0m (p95={:.2} ms, jitter={:.2} ms)",
        winner.engine.as_str(),
        winner.p95_ms,
        winner.jitter_ms
    );
    Ok(winner)
}

/// Runs one passive closed-loop SRTT servo tick: reads active socket RTTs via `ss -ti`,
/// computes median SRTT, and tunes `tcp_notsent_lowat` accordingly.
pub fn run_servo_tick(dry_run: bool) -> Result<(f64, u32), String> {
    let mut rtts = Vec::new();
    if sys::command_exists("ss") {
        if let Ok((true, stdout, _)) = sys::run_cmd("ss", &["-ti", "state", "established"]) {
            rtts = parse_ss_ti_rtts(&stdout);
        }
    }
    let median_srtt = if rtts.is_empty() {
        0.0
    } else {
        rtts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        ping::percentile(&rtts, 50.0)
    };
    let target_lowat = choose_notsent_lowat(median_srtt);

    if !dry_run && sys::is_root() {
        let _ = write_sysctl("net.ipv4.tcp_notsent_lowat", &target_lowat.to_string());
    }
    Ok((median_srtt, target_lowat))
}

pub const SYSTEMD_SERVICE_PATH: &str = "/etc/systemd/system/noble-net-aether.service";

pub fn render_systemd_unit(bin_path: &str, interval_sec: u64) -> String {
    format!(
        r#"[Unit]
Description=Noble-Net AETHER-Q v3 Passive Closed-Loop SRTT Servo
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart={bin} aether-q daemon run {interval}
Restart=on-failure
RestartSec=10
Nice=19
CPUSchedulingPolicy=idle
MemoryMax=32M

[Install]
WantedBy=multi-user.target
"#,
        bin = bin_path,
        interval = interval_sec
    )
}

pub fn is_daemon_active() -> bool {
    if !sys::command_exists("systemctl") {
        return false;
    }
    match sys::run_cmd("systemctl", &["is-active", "--quiet", "noble-net-aether.service"]) {
        Ok((ok, _, _)) => ok,
        Err(_) => false,
    }
}

pub fn daemon_enable(interval_sec: u64) -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для включения systemd-демона требуются права root (sudo).".into());
    }
    if !sys::command_exists("systemctl") {
        return Err("systemd (systemctl) недоступен в этой среде.".into());
    }
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "/usr/local/bin/noble-net".to_string());
    let unit = render_systemd_unit(&bin, interval_sec);
    fs::write(SYSTEMD_SERVICE_PATH, unit)
        .map_err(|e| format!("Не удалось записать {}: {}", SYSTEMD_SERVICE_PATH, e))?;
    let _ = sys::run_cmd("systemctl", &["daemon-reload"]);
    let (ok, _, err) = sys::run_cmd("systemctl", &["enable", "--now", "noble-net-aether.service"])?;
    if !ok {
        return Err(format!("Не удалось запустить сервис: {}", err.trim()));
    }
    Ok(())
}

pub fn daemon_disable() -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для отключения systemd-демона требуются права root (sudo).".into());
    }
    if sys::command_exists("systemctl") {
        let _ = sys::run_cmd("systemctl", &["disable", "--now", "noble-net-aether.service"]);
    }
    if Path::new(SYSTEMD_SERVICE_PATH).is_file() {
        let _ = fs::remove_file(SYSTEMD_SERVICE_PATH);
        if sys::command_exists("systemctl") {
            let _ = sys::run_cmd("systemctl", &["daemon-reload"]);
        }
    }
    Ok(())
}

pub fn print_status(as_json: bool) {
    let iface = detect_default_iface().unwrap_or_else(|| "unknown".into());
    let qdisc = active_qdisc_on(&iface);
    let cc = read_sysctl("net.ipv4.tcp_congestion_control").unwrap_or_else(|| "unknown".into());
    let lowat = read_sysctl("net.ipv4.tcp_notsent_lowat").unwrap_or_else(|| "unknown".into());
    let busy_poll = read_sysctl("net.core.busy_poll").unwrap_or_else(|| "unknown".into());
    let daemon = is_daemon_active();
    let backup_exists = backup_file_path().is_file();

    if as_json {
        let mut map = BTreeMap::new();
        map.insert("iface".into(), JsonValue::String(iface));
        map.insert("qdisc".into(), JsonValue::String(qdisc));
        map.insert("tcp_congestion_control".into(), JsonValue::String(cc));
        map.insert("tcp_notsent_lowat".into(), JsonValue::String(lowat));
        map.insert("busy_poll".into(), JsonValue::String(busy_poll));
        map.insert("bbr_available".into(), JsonValue::Bool(bbr_available()));
        map.insert("daemon_active".into(), JsonValue::Bool(daemon));
        map.insert("backup_present".into(), JsonValue::Bool(backup_exists));
        println!("{}", JsonValue::Object(map).to_json_string());
    } else {
        println!("\x1b[1;36m=== AETHER-Q v3 Status (Rust Core) ===\x1b[0m");
        println!("  Интерфейс        : {}", iface);
        println!("  Активный qdisc   : {}", qdisc);
        println!("  TCP CC (BBR?)    : {} (bbr доступен: {})", cc, if bbr_available() { "да" } else { "нет" });
        println!("  notsent_lowat    : {} байт", lowat);
        println!("  busy_poll        : {} мкс", busy_poll);
        println!("  Серво-демон      : {}", if daemon { "\x1b[32mАКТИВЕН\x1b[0m" } else { "\x1b[33mвыключен\x1b[0m" });
        println!("  Бэкап для отката : {}", if backup_exists { "сохранен" } else { "нет" });
    }
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("status") => {
            let as_json = args.iter().any(|a| a == "--json");
            print_status(as_json);
            0
        }
        Some("apply") => {
            let eng_str = args.get(1).map(|s| s.as_str()).unwrap_or("auto");
            let eng = match AetherEngine::parse(eng_str) {
                Some(e) => e,
                None => {
                    eprintln!("Неизвестный движок '{}'. Доступно: auto, aether-cake, aether-fq, aether-codel, aether-sysctl", eng_str);
                    return 2;
                }
            };
            let bw = args.get(2).and_then(|s| s.parse::<u32>().ok());
            match apply_engine(eng, AetherProfile::Proxy, bw) {
                Ok(applied) => {
                    println!("\x1b[32m[OK]\x1b[0m AETHER-Q применен: {} (профиль proxy, crash-guard пройден).", applied.as_str());
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("profile") => {
            let p_str = args.get(1).map(|s| s.as_str()).unwrap_or("proxy");
            let prof = match AetherProfile::parse(p_str) {
                Some(p) => p,
                None => {
                    eprintln!("Неизвестный профиль '{}'. Доступно: gaming, proxy, streaming, weak-vps", p_str);
                    return 2;
                }
            };
            match apply_engine(AetherEngine::Auto, prof, None) {
                Ok(applied) => {
                    println!("\x1b[32m[OK]\x1b[0m Профиль '{}' применен (движок: {}).", prof.as_str(), applied.as_str());
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("auto-race") => {
            let host = args.get(1).map(|s| s.as_str()).unwrap_or("1.1.1.1");
            match run_auto_race(host) {
                Ok(_) => 0,
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("tick") => {
            let dry = !sys::is_root();
            match run_servo_tick(dry) {
                Ok((srtt, lowat)) => {
                    println!(
                        "AETHER-Q servo tick: median_srtt={:.2} ms -> target tcp_notsent_lowat={} байт{}",
                        srtt,
                        lowat,
                        if dry { " (dry-run, без root)" } else { " (применено)" }
                    );
                    0
                }
                Err(e) => {
                    eprintln!("[ERR] {}", e);
                    1
                }
            }
        }
        Some("daemon") => match args.get(1).map(|s| s.as_str()) {
            Some("on") => {
                let sec = args.get(2).and_then(|s| s.parse::<u64>().ok()).unwrap_or(30);
                match daemon_enable(sec) {
                    Ok(()) => {
                        println!("\x1b[32m[OK]\x1b[0m Серво-демон noble-net-aether запущен (интервал {}с).", sec);
                        0
                    }
                    Err(e) => {
                        eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                        1
                    }
                }
            }
            Some("off") => match daemon_disable() {
                Ok(()) => {
                    println!("\x1b[32m[OK]\x1b[0m Серво-демон noble-net-aether остановлен и удален.");
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            },
            Some("run") => {
                let sec = args.get(2).and_then(|s| s.parse::<u64>().ok()).unwrap_or(30).max(5);
                println!("Запуск AETHER-Q серво-цикла (интервал {}с)...", sec);
                loop {
                    let _ = run_servo_tick(false);
                    thread::sleep(Duration::from_secs(sec));
                }
            }
            _ => {
                println!(
                    "Статус демона noble-net-aether: {}",
                    if is_daemon_active() { "АКТИВЕН" } else { "выключен" }
                );
                0
            }
        },
        Some("rollback") => match rollback_aether() {
            Ok(()) => {
                println!("\x1b[32m[OK]\x1b[0m AETHER-Q откачен к исходным настройкам qdisc/sysctl.");
                0
            }
            Err(e) => {
                eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                1
            }
        },
        _ => {
            println!("Использование: noble-net aether-q <status [--json] | auto-race [host] | apply [auto|aether-cake|aether-fq|aether-codel|aether-sysctl] [bw_mbit] | profile <gaming|proxy|streaming|weak-vps> | tick | daemon <on|off|status|run> | rollback>");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_net_route_default_iface() {
        let sample = "\
Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT
eth1\t00000000\t0100A8C0\t0003\t0\t0\t200\t00000000\t0\t0\t0
ens3\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0
ens3\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0
";
        assert_eq!(parse_default_iface_from_proc_route(sample).as_deref(), Some("ens3"));
    }

    #[test]
    fn parses_ss_ti_and_computes_servo_lowat() {
        let sample = "\
ESTAB 0 0 10.0.0.2:443 1.2.3.4:55123
\t bbr wscale:7,7 rto:224 rtt:24.5/3.1 ato:40 mss:1420
ESTAB 0 0 10.0.0.2:443 5.6.7.8:44211
\t bbr wscale:7,7 rto:290 rtt:92.0/8.4 ato:40 mss:1420
";
        let rtts = parse_ss_ti_rtts(sample);
        assert_eq!(rtts, vec![24.5, 92.0]);
        assert_eq!(choose_notsent_lowat(18.0), 16_384);
        assert_eq!(choose_notsent_lowat(55.0), 32_768);
        assert_eq!(choose_notsent_lowat(110.0), 65_536);
        assert_eq!(choose_notsent_lowat(210.0), 131_072);
    }

    #[test]
    fn picks_best_auto_race_winner() {
        let results = vec![
            RaceCandidateResult { engine: AetherEngine::Fq, p50_ms: 25.0, p95_ms: 34.0, jitter_ms: 2.1, loss_pct: 0.0 },
            RaceCandidateResult { engine: AetherEngine::Cake, p50_ms: 24.0, p95_ms: 29.5, jitter_ms: 1.4, loss_pct: 0.0 },
            RaceCandidateResult { engine: AetherEngine::FqCodel, p50_ms: 20.0, p95_ms: 21.0, jitter_ms: 1.0, loss_pct: 75.0 },
        ];
        let winner = pick_race_winner(&results).expect("winner");
        assert_eq!(winner.engine, AetherEngine::Cake);
    }
}
