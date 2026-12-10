//! omega-stealth: strict Xray / 3x-ui JSON anti-DPI linter, native `/proc/net/tcp`
//! exposed-panel detector, Cloud Hygiene Shield (`nftables inet omega_cloud_hygiene`),
//! and atomic Kill Switch template generator.

use crate::json::{self, JsonValue};
use crate::sys;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Severity {
    Critical,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintFinding {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    pub fix: String,
}

#[derive(Debug, Clone)]
pub struct LintReport {
    pub score: u8,
    pub findings: Vec<LintFinding>,
    pub has_reality: bool,
    pub has_xhttp: bool,
    pub has_finalmask: bool,
}

/// Runs all Xray 2026+ Anti-DPI & Cloud Hygiene checks on a parsed JSON config.
pub fn lint_xray_config(root: &JsonValue) -> LintReport {
    let mut findings = Vec::new();
    let mut score: i32 = 100;

    let mut all_strings = Vec::new();
    root.walk_strings("", &mut all_strings);

    let has_reality = all_strings
        .iter()
        .any(|(p, v)| p.to_ascii_lowercase().contains("security") && v.eq_ignore_ascii_case("reality"))
        || root.has_key_recursive("realitySettings");

    let has_xhttp = all_strings
        .iter()
        .any(|(p, v)| p.to_ascii_lowercase().contains("network") && v.eq_ignore_ascii_case("xhttp"))
        || root.has_key_recursive("xhttpSettings");

    let has_finalmask = root.has_key_recursive("finalmask");

    // 1. Xray-core bug: xPaddingPlacement == "query" leaves server responses unpadded
    let bad_xpadding = all_strings.iter().any(|(p, v)| {
        p.to_ascii_lowercase().ends_with("xpaddingplacement") && v.eq_ignore_ascii_case("query")
    });
    if bad_xpadding {
        score -= 20;
        findings.push(LintFinding {
            severity: Severity::Critical,
            code: "XHTTP_QUERY_PADDING_BUG".into(),
            message: "Обнаружен xPaddingPlacement: \"query\" — в Xray-core ответы сервера при этом уходят без паддинга.".into(),
            fix: "Замените xPaddingPlacement на \"header\" или \"cookie\".".into(),
        });
    }

    // 2. Deprecated freedom.fragment / freedom.noises without streamSettings.finalmask
    let has_legacy_frag = root.has_key_recursive("fragment") || root.has_key_recursive("noises");
    if has_legacy_frag && !has_finalmask {
        score -= 15;
        findings.push(LintFinding {
            severity: Severity::Warning,
            code: "LEGACY_FRAGMENT_WITHOUT_FINALMASK".into(),
            message: "Используются устаревшие freedom.fragment/noises без streamSettings.finalmask.".into(),
            fix: "Перенесите обфускацию в streamSettings.finalmask.{tcp,udp} (Xray 2026+).".into(),
        });
    }

    // 3. Cloud Hygiene: blocking 169.254.169.254 / geoip:private
    let blocks_metadata = all_strings.iter().any(|(_, v)| {
        v.contains("169.254.169.254") || v.eq_ignore_ascii_case("geoip:private")
    });
    if !blocks_metadata {
        score -= 20;
        findings.push(LintFinding {
            severity: Severity::Critical,
            code: "MISSING_METADATA_SSRF_BLOCK".into(),
            message: "В routing.rules не найдена блокировка 169.254.169.254/32 или geoip:private (риск бана в VK/Yandex Cloud).".into(),
            fix: "Добавьте правило outboundTag: \"block\" для ip: [\"169.254.169.254/32\", \"geoip:private\"].".into(),
        });
    }

    // 4. Cloud Hygiene: blocking bittorrent
    let blocks_bt = all_strings
        .iter()
        .any(|(_, v)| v.eq_ignore_ascii_case("bittorrent"));
    if !blocks_bt {
        score -= 15;
        findings.push(LintFinding {
            severity: Severity::Warning,
            code: "MISSING_BITTORRENT_BLOCK".into(),
            message: "В routing.rules не найдена блокировка протокола bittorrent (частая причина абуз и блокировки VPS).".into(),
            fix: "Добавьте правило protocol: [\"bittorrent\"] -> outboundTag: \"block\".".into(),
        });
    }

    // 5. Disk access log check (PII & I/O leak)
    if let Some(access_log) = root
        .get("log")
        .and_then(|l| l.get("access"))
        .and_then(|a| a.as_str())
    {
        if !access_log.is_empty() && !access_log.eq_ignore_ascii_case("none") {
            score -= 10;
            findings.push(LintFinding {
                severity: Severity::Warning,
                code: "DISK_ACCESS_LOG_ENABLED".into(),
                message: format!("Включена запись access-логов на диск ('{}') — лишний I/O и хранение PII.", access_log),
                fix: "Установите log.access = \"none\".".into(),
            });
        }
    }

    // 6. Modern stack recommendation
    if !has_reality {
        score -= 10;
        findings.push(LintFinding {
            severity: Severity::Info,
            code: "NO_REALITY_DETECTED".into(),
            message: "REALITY не обнаружен в конфиге.".into(),
            fix: "Для устойчивости к ТСПУ и Active Probing используйте VLESS + REALITY + Self-Steal SNI.".into(),
        });
    }

    LintReport {
        score: score.clamp(0, 100) as u8,
        findings,
        has_reality,
        has_xhttp,
        has_finalmask,
    }
}

/// Checks `/proc/net/tcp` natively for 3x-ui panel ports (2053, 54321) exposed on `0.0.0.0` or `::`.
pub fn check_exposed_3xui_ports() -> Vec<LintFinding> {
    let mut findings = Vec::new();
    for sock in sys::list_listening_tcp_sockets() {
        if (sock.local_port == 2053 || sock.local_port == 54321) && sock.is_wildcard {
            findings.push(LintFinding {
                severity: Severity::Critical,
                code: "EXPOSED_3XUI_PANEL".into(),
                message: format!(
                    "Панель 3x-ui (порт {}) слушает наружу на {}:{} — сканеры и DPI видят панель напрямую.",
                    sock.local_port, sock.local_ip, sock.local_port
                ),
                fix: "Привяжите 3x-ui к 127.0.0.1 и заходите только через SSH-туннель (ssh -L).".into(),
            });
        }
    }
    findings
}

pub fn discover_default_xray_config() -> Option<String> {
    let candidates = [
        "/usr/local/etc/xray/config.json",
        "/etc/xray/config.json",
        "/usr/local/x-ui/bin/config.json",
        "/etc/x-ui/config.json",
    ];
    for path in candidates {
        if Path::new(path).is_file() {
            return Some(path.to_string());
        }
    }
    None
}

pub fn is_hygiene_shield_active() -> bool {
    if !sys::command_exists("nft") {
        return false;
    }
    match sys::run_cmd("nft", &["list", "table", "inet", "omega_cloud_hygiene"]) {
        Ok((ok, _, _)) => ok,
        Err(_) => false,
    }
}

pub fn apply_cloud_hygiene_shield() -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для включения Cloud Hygiene Shield требуются права root (sudo).".into());
    }
    if !sys::command_exists("nft") {
        return Err("Утилита 'nft' (nftables) не установлена.".into());
    }
    if is_hygiene_shield_active() {
        let _ = sys::run_cmd("nft", &["delete", "table", "inet", "omega_cloud_hygiene"]);
    }
    let script = r#"table inet omega_cloud_hygiene {
    chain output {
        type filter hook output priority 0; policy accept;
        ip daddr 169.254.169.254 drop
        tcp dport { 25, 465, 587 } reject with tcp reset
    }
    chain forward {
        type filter hook forward priority 0; policy accept;
        ip daddr 169.254.169.254 drop
        tcp dport { 25, 465, 587 } reject with tcp reset
    }
}
"#;
    let (ok, _out, err) = sys::run_cmd_with_stdin("nft", &["-f", "-"], script)?;
    if !ok {
        return Err(format!("nftables вернул ошибку: {}", err.trim()));
    }
    Ok(())
}

pub fn rollback_cloud_hygiene_shield() -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для отключения Cloud Hygiene Shield требуются права root (sudo).".into());
    }
    if !is_hygiene_shield_active() {
        return Ok(());
    }
    let (ok, _out, err) = sys::run_cmd("nft", &["delete", "table", "inet", "omega_cloud_hygiene"])?;
    if !ok {
        return Err(format!("Не удалось удалить таблицу omega_cloud_hygiene: {}", err.trim()));
    }
    Ok(())
}

pub fn render_killswitch_template(vpn_gateway_ip: &str) -> String {
    format!(
        r#"#!/usr/sbin/nft -f
# Атомарный Kill Switch (noble-net Rust) — блокирует утечки вне VPN-туннеля
table inet noble_killswitch {{
    chain output {{
        type filter hook output priority 0; policy drop;
        oifname "lo" accept
        ct state established,related accept
        ip daddr {gw} tcp dport 443 accept
        ip daddr {gw} udp dport 443 accept
        oifname "tun0" accept
        oifname "wg0" accept
    }}
}}
"#,
        gw = vpn_gateway_ip
    )
}

pub fn print_xray2026_checklist() {
    println!("\x1b[1;36m=== Чек-лист стека Xray 2026+ (Stealth Net Standard) ===\x1b[0m");
    println!("  1. Транспорт  : VLESS + REALITY (ML-DSA-65 / TOTP shortId) + XHTTP + xmux");
    println!("  2. Паддинг    : xPaddingPlacement = \"header\" или \"cookie\" (НЕ \"query\")");
    println!("  3. Обфускация : streamSettings.finalmask.{{tcp,udp}} вместо старых freedom.fragment/noises");
    println!("  4. Self-Steal : живой многостраничный сайт на локальном Nginx через Unix-сокет + PROXY protocol");
    println!("  5. Гигиена    : блок bittorrent, 169.254.169.254/32, geoip:private, SMTP 25/465/587, 3x-ui только на 127.0.0.1");
    println!("  6. Логи       : log.access = \"none\" (Zero-PII)");
}

pub fn run_lint(config_path: Option<&str>) -> i32 {
    println!("\x1b[1;36m=== omega-stealth lint (Rust JSON + /proc/net/tcp) ===\x1b[0m");

    let exposed = check_exposed_3xui_ports();
    if exposed.is_empty() {
        println!("\x1b[32m[OK]\x1b[0m Открытых наружу портов 3x-ui (2053/54321 на 0.0.0.0) не обнаружено.");
    } else {
        for f in &exposed {
            println!("\x1b[31m[CRIT]\x1b[0m {} — {}", f.code, f.message);
            println!("       Фикс: {}", f.fix);
        }
    }

    let resolved = config_path
        .map(|s| s.to_string())
        .or_else(discover_default_xray_config);

    let path = match resolved {
        Some(p) => p,
        None => {
            println!("\x1b[33m[INFO]\x1b[0m Конфиг Xray/3x-ui в стандартных путях не найден. Укажите путь явно: noble-net omega-stealth lint /path/to/config.json");
            return if exposed.is_empty() { 0 } else { 1 };
        }
    };

    let raw = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("\x1b[31m[ERR]\x1b[0m Не удалось прочитать '{}': {}", path, e);
            return 1;
        }
    };

    let parsed = match json::parse(&raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("\x1b[31m[ERR]\x1b[0m Ошибка синтаксиса JSON в '{}': {}", path, e);
            return 1;
        }
    };

    let report = lint_xray_config(&parsed);
    println!("Конфиг: {}", path);
    println!(
        "Обнаружено: REALITY={} | XHTTP={} | FinalMask={}",
        if report.has_reality { "да" } else { "нет" },
        if report.has_xhttp { "да" } else { "нет" },
        if report.has_finalmask { "да" } else { "нет" }
    );
    println!("Оценка гигиены (Stealth Hygiene Score): \x1b[1m{}/100\x1b[0m", report.score);

    if report.findings.is_empty() {
        println!("\x1b[32m[OK]\x1b[0m Критических проблем и утечек в конфиге не найдено.");
    } else {
        for f in &report.findings {
            let tag = match f.severity {
                Severity::Critical => "\x1b[31m[CRIT]\x1b[0m",
                Severity::Warning => "\x1b[33m[WARN]\x1b[0m",
                Severity::Info => "\x1b[36m[INFO]\x1b[0m",
            };
            println!("{} {} — {}", tag, f.code, f.message);
            println!("       Фикс: {}", f.fix);
        }
    }

    if !exposed.is_empty() || report.findings.iter().any(|f| f.severity == Severity::Critical) {
        1
    } else {
        0
    }
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("lint") => run_lint(args.get(1).map(|s| s.as_str())),
        Some("apply-hygiene") => match apply_cloud_hygiene_shield() {
            Ok(()) => {
                println!("\x1b[32m[OK]\x1b[0m Cloud Hygiene Shield (inet omega_cloud_hygiene) активирован.");
                0
            }
            Err(e) => {
                eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                1
            }
        },
        Some("rollback-hygiene") => match rollback_cloud_hygiene_shield() {
            Ok(()) => {
                println!("\x1b[32m[OK]\x1b[0m Cloud Hygiene Shield отключен.");
                0
            }
            Err(e) => {
                eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                1
            }
        },
        Some("killswitch") => {
            let gw = args.get(1).map(|s| s.as_str()).unwrap_or("203.0.113.10");
            println!("{}", render_killswitch_template(gw));
            0
        }
        Some("xray2026") => {
            print_xray2026_checklist();
            0
        }
        _ => {
            println!("Использование: noble-net omega-stealth <lint [config.json] | apply-hygiene | rollback-hygiene | killswitch [gw_ip] | xray2026>");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_vulnerable_xray_config() {
        let bad = r#"
        {
          "log": { "access": "/var/log/xray/access.log" },
          "inbounds": [{
            "protocol": "vless",
            "streamSettings": {
              "network": "xhttp",
              "xhttpSettings": { "xPaddingPlacement": "query" }
            }
          }],
          "outbounds": [{
            "protocol": "freedom",
            "settings": { "fragment": { "packets": "tlshello" } }
          }],
          "routing": { "rules": [] }
        }
        "#;
        let parsed = json::parse(bad).expect("valid json");
        let rep = lint_xray_config(&parsed);
        let codes: Vec<&str> = rep.findings.iter().map(|f| f.code.as_str()).collect();
        assert!(codes.contains(&"XHTTP_QUERY_PADDING_BUG"));
        assert!(codes.contains(&"LEGACY_FRAGMENT_WITHOUT_FINALMASK"));
        assert!(codes.contains(&"MISSING_METADATA_SSRF_BLOCK"));
        assert!(codes.contains(&"MISSING_BITTORRENT_BLOCK"));
        assert!(codes.contains(&"DISK_ACCESS_LOG_ENABLED"));
        assert!(rep.score < 50);
    }

    #[test]
    fn passes_hardened_2026_xray_config() {
        let good = r#"
        {
          "log": { "access": "none" },
          "inbounds": [{
            "protocol": "vless",
            "streamSettings": {
              "network": "xhttp",
              "security": "reality",
              "xhttpSettings": { "xPaddingPlacement": "header" },
              "finalmask": { "tcp": [{ "type": "fragment" }] }
            }
          }],
          "routing": {
            "rules": [
              { "type": "field", "protocol": ["bittorrent"], "outboundTag": "block" },
              { "type": "field", "ip": ["169.254.169.254/32", "geoip:private"], "outboundTag": "block" }
            ]
          }
        }
        "#;
        let parsed = json::parse(good).expect("valid json");
        let rep = lint_xray_config(&parsed);
        assert_eq!(rep.score, 100);
        assert!(rep.findings.is_empty());
        assert!(rep.has_reality && rep.has_xhttp && rep.has_finalmask);
    }
}
