//! omega-mtu: cascade MTU/MSS calculator, live binary-search Path MTU discovery,
//! and atomic nftables MSS clamping (`table inet omega_mangle`).

use crate::sys;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtuCalculation {
    pub base_mtu: u16,
    pub mode: String,
    pub overhead_bytes: u16,
    pub recommended_mtu: u16,
    pub tcp_mss_v4: u16,
    pub tcp_mss_v6: u16,
}

/// Computes exact tunnel MTU and TCP MSS for common VPS / Anti-DPI cascade topologies.
pub fn calculate_mtu(base_mtu: u16, mode: &str) -> MtuCalculation {
    let clamped_base = base_mtu.clamp(1280, 9000);
    let (norm_mode, overhead) = match mode.to_ascii_lowercase().as_str() {
        "direct" => ("direct", 0u16),
        "vxlan" | "vpc" => ("vxlan", 50u16),            // 50B VXLAN outer overhead (VK/Yandex VPC)
        "wireguard" | "wg" => ("wireguard", 60u16),     // 20 IP + 8 UDP + 32 WG
        "xray-xhttp" | "xhttp" => ("xray-xhttp", 40u16),// TLS/H2/XHTTP framing safety margin
        "cascade-fec" | "fec" => ("cascade-fec", 140u16),// VXLAN + Mesh + FEC parity headroom
        "quic-http3" | "quic" | "hysteria2" => ("quic-http3", 80u16), // UDP/QUIC + AEAD + anti-PMTUD safety
        "amneziawg" | "awg" => ("amneziawg", 92u16), // AmneziaWG junk header + WG encapsulation
        _ => ("direct", 0u16),
    };

    let recommended_mtu = clamped_base.saturating_sub(overhead).max(1280);
    let tcp_mss_v4 = recommended_mtu.saturating_sub(40);
    let tcp_mss_v6 = recommended_mtu.saturating_sub(60);

    MtuCalculation {
        base_mtu: clamped_base,
        mode: norm_mode.to_string(),
        overhead_bytes: overhead,
        recommended_mtu,
        tcp_mss_v4,
        tcp_mss_v6,
    }
}

/// Live binary search for exact fragmentation-free IPv4 Path MTU using `ping -M do -s`.
pub fn probe_path_mtu(host: &str) -> Result<u16, String> {
    if !sys::command_exists("ping") {
        return Err("Утилита 'ping' не найдена в PATH.".to_string());
    }
    let mut lo: u16 = 1200;
    let mut hi: u16 = 1472; // 1472 payload + 28 IP/ICMP header = 1500 MTU
    let mut best: Option<u16> = None;

    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        let size_arg = mid.to_string();
        let (ok, _out, _err) = sys::run_cmd(
            "ping",
            &["-c", "1", "-W", "1", "-M", "do", "-s", &size_arg, host],
        )?;
        if ok {
            best = Some(mid);
            lo = mid.saturating_add(1);
        } else {
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        }
    }

    match best {
        Some(payload) => Ok(payload + 28),
        None => Err(format!(
            "Не удалось пробить даже payload 1200 байт до {} (ICMP заблокирован или нет сети).",
            host
        )),
    }
}

pub const NFT_MANGLE_SCRIPT: &str = r#"table inet omega_mangle
delete table inet omega_mangle
table inet omega_mangle {
    chain forward {
        type filter hook forward priority mangle; policy accept;
        tcp flags syn tcp option maxseg size set rt mtu
    }
    chain postrouting {
        type filter hook postrouting priority mangle; policy accept;
        tcp flags syn tcp option maxseg size set rt mtu
    }
}
"#;

pub fn is_mss_clamp_active() -> bool {
    if !sys::command_exists("nft") {
        return false;
    }
    match sys::run_cmd("nft", &["list", "table", "inet", "omega_mangle"]) {
        Ok((ok, _, _)) => ok,
        Err(_) => false,
    }
}

pub fn apply_mss_clamp() -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для применения nftables MSS clamping требуются права root (sudo).".into());
    }
    if !sys::command_exists("nft") {
        return Err("Утилита 'nft' (nftables) не установлена.".into());
    }
    // First try clean apply without pre-delete if table does not exist yet
    if is_mss_clamp_active() {
        let _ = sys::run_cmd("nft", &["delete", "table", "inet", "omega_mangle"]);
    }
    let script = r#"table inet omega_mangle {
    chain forward {
        type filter hook forward priority mangle; policy accept;
        tcp flags syn tcp option maxseg size set rt mtu
    }
    chain postrouting {
        type filter hook postrouting priority mangle; policy accept;
        tcp flags syn tcp option maxseg size set rt mtu
    }
}
"#;
    let (ok, _out, err) = sys::run_cmd_with_stdin("nft", &["-f", "-"], script)?;
    if !ok {
        return Err(format!("nftables вернул ошибку: {}", err.trim()));
    }
    Ok(())
}

pub fn rollback_mss_clamp() -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для отката nftables MSS clamping требуются права root (sudo).".into());
    }
    if !is_mss_clamp_active() {
        return Ok(());
    }
    let (ok, _out, err) = sys::run_cmd("nft", &["delete", "table", "inet", "omega_mangle"])?;
    if !ok {
        return Err(format!("Не удалось удалить таблицу omega_mangle: {}", err.trim()));
    }
    Ok(())
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("calc") => {
            let base = args
                .get(1)
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(1500);
            let mode = args.get(2).map(|s| s.as_str()).unwrap_or("xray-xhttp");
            let res = calculate_mtu(base, mode);
            println!("\x1b[1;36m=== omega-mtu calc ===\x1b[0m");
            println!("  Базовый MTU      : {} байт", res.base_mtu);
            println!("  Режим / оверхед  : {} (-{} байт)", res.mode, res.overhead_bytes);
            println!("  Рекомендуемый MTU: \x1b[1;32m{}\x1b[0m байт", res.recommended_mtu);
            println!("  TCP MSS (IPv4)   : {} байт", res.tcp_mss_v4);
            println!("  TCP MSS (IPv6)   : {} байт", res.tcp_mss_v6);
            0
        }
        Some("probe") => {
            let host = args.get(1).map(|s| s.as_str()).unwrap_or("1.1.1.1");
            println!("Запускаю бинарный поиск Path MTU до {} (1200..1472 байт)...", host);
            match probe_path_mtu(host) {
                Ok(mtu) => {
                    println!(
                        "\x1b[32m[OK]\x1b[0m Точный Path MTU до {}: \x1b[1m{}\x1b[0m байт (TCP MSS IPv4 = {})",
                        host,
                        mtu,
                        mtu.saturating_sub(40)
                    );
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("apply") => match apply_mss_clamp() {
            Ok(()) => {
                println!("\x1b[32m[OK]\x1b[0m Таблица nftables 'inet omega_mangle' (MSS clamping) активирована.");
                0
            }
            Err(e) => {
                eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                1
            }
        },
        Some("rollback") => match rollback_mss_clamp() {
            Ok(()) => {
                println!("\x1b[32m[OK]\x1b[0m Таблица nftables 'inet omega_mangle' удалена (откат выполнен).");
                0
            }
            Err(e) => {
                eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                1
            }
        },
        _ => {
            println!("Использование: noble-net omega-mtu <calc [mtu] [mode] | probe [host] | apply | rollback>");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_cascade_mtu_accurately() {
        let direct = calculate_mtu(1500, "direct");
        assert_eq!(direct.recommended_mtu, 1500);
        assert_eq!(direct.tcp_mss_v4, 1460);

        let vxlan = calculate_mtu(1500, "vxlan");
        assert_eq!(vxlan.recommended_mtu, 1450);
        assert_eq!(vxlan.tcp_mss_v4, 1410);

        let fec = calculate_mtu(1500, "cascade-fec");
        assert_eq!(fec.recommended_mtu, 1360);
        assert_eq!(fec.tcp_mss_v4, 1320);
        assert_eq!(fec.tcp_mss_v6, 1300);
    }
}
