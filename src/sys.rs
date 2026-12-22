//! Native Linux system & kernel telemetry readers (/proc, /sys) and safe command runner.
//! Never invokes `/bin/sh -c`; all external commands use explicit argument arrays.

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub hostname: String,
    pub kernel: String,
    pub load_1m: f64,
    pub cpu_cores: usize,
    pub mem_total_mb: u64,
    pub mem_avail_mb: u64,
    pub tcp_cc: String,
    pub default_qdisc: String,
    pub is_root: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListeningSocket {
    pub local_ip: String,
    pub local_port: u16,
    pub is_wildcard: bool,
}

pub fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

pub fn is_root() -> bool {
    // Check /proc/self/status Uid line cleanly without libc FFI
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if let Some(euid) = parts.get(1).or_else(|| parts.first()) {
                    return *euid == "0";
                }
            }
        }
    }
    false
}

pub fn cpu_cores() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

pub fn read_load_1m() -> f64 {
    read_trimmed("/proc/loadavg")
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .unwrap_or(0.0)
}

pub fn read_mem_mb() -> (u64, u64) {
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    if let Ok(content) = fs::read_to_string("/proc/meminfo") {
        for line in content.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
        }
    }
    (total_kb / 1024, avail_kb / 1024)
}

pub fn collect_snapshot() -> SystemSnapshot {
    let hostname = read_trimmed("/proc/sys/kernel/hostname").unwrap_or_else(|| "unknown".into());
    let kernel = read_trimmed("/proc/sys/kernel/osrelease").unwrap_or_else(|| "unknown".into());
    let tcp_cc = read_trimmed("/proc/sys/net/ipv4/tcp_congestion_control").unwrap_or_else(|| "unknown".into());
    let default_qdisc = read_trimmed("/proc/sys/net/core/default_qdisc").unwrap_or_else(|| "unknown".into());
    let (mem_total_mb, mem_avail_mb) = read_mem_mb();

    SystemSnapshot {
        hostname,
        kernel,
        load_1m: read_load_1m(),
        cpu_cores: cpu_cores(),
        mem_total_mb,
        mem_avail_mb,
        tcp_cc,
        default_qdisc,
        is_root: is_root(),
    }
}

/// Decodes a little-endian IPv4 hex string from `/proc/net/tcp` (e.g. "0100007F" -> "127.0.0.1").
pub fn decode_proc_ipv4(hex: &str) -> Option<String> {
    if hex.len() != 8 {
        return None;
    }
    let val = u32::from_str_radix(hex, 16).ok()?;
    let b0 = (val & 0xFF) as u8;
    let b1 = ((val >> 8) & 0xFF) as u8;
    let b2 = ((val >> 16) & 0xFF) as u8;
    let b3 = ((val >> 24) & 0xFF) as u8;
    Some(format!("{}.{}.{}.{}", b0, b1, b2, b3))
}

/// Parses `/proc/net/tcp` and `/proc/net/tcp6` content for LISTEN (state `0A`) sockets.
pub fn parse_proc_net_tcp_listen(content: &str, is_v6: bool) -> Vec<ListeningSocket> {
    let mut out = Vec::new();
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        // State 0A == TCP_LISTEN
        if cols[3] != "0A" {
            continue;
        }
        let mut parts = cols[1].split(':');
        let ip_hex = match parts.next() {
            Some(v) => v,
            None => continue,
        };
        let port_hex = match parts.next() {
            Some(v) => v,
            None => continue,
        };
        let port = match u16::from_str_radix(port_hex, 16) {
            Ok(p) => p,
            Err(_) => continue,
        };
        if is_v6 {
            let is_wildcard = ip_hex == "00000000000000000000000000000000"
                || ip_hex == "0000000000000000FFFF000000000000";
            let local_ip = if is_wildcard {
                "::".to_string()
            } else if ip_hex == "00000000000000000000000001000000" {
                "::1".to_string()
            } else {
                ip_hex.to_string()
            };
            out.push(ListeningSocket {
                local_ip,
                local_port: port,
                is_wildcard,
            });
        } else if let Some(ip) = decode_proc_ipv4(ip_hex) {
            let is_wildcard = ip == "0.0.0.0";
            out.push(ListeningSocket {
                local_ip: ip,
                local_port: port,
                is_wildcard,
            });
        }
    }
    out
}

pub fn list_listening_tcp_sockets() -> Vec<ListeningSocket> {
    let mut sockets = Vec::new();
    if let Ok(v4) = fs::read_to_string("/proc/net/tcp") {
        sockets.extend(parse_proc_net_tcp_listen(&v4, false));
    }
    if let Ok(v6) = fs::read_to_string("/proc/net/tcp6") {
        sockets.extend(parse_proc_net_tcp_listen(&v6, true));
    }
    sockets
}

pub fn command_exists(bin: &str) -> bool {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(':') {
            let candidate = std::path::Path::new(dir).join(bin);
            if candidate.is_file() {
                return true;
            }
        }
    }
    false
}

/// Runs an external command safely without a shell, returning (success, stdout, stderr).
pub fn run_cmd(bin: &str, args: &[&str]) -> Result<(bool, String, String), String> {
    let output = Command::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("Не удалось запустить '{}': {}", bin, e))?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

/// Runs an external command and feeds `stdin_data` to its stdin (e.g. `nft -f -`).
pub fn run_cmd_with_stdin(bin: &str, args: &[&str], stdin_data: &str) -> Result<(bool, String, String), String> {
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Не удалось запустить '{}': {}", bin, e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(stdin_data.as_bytes())
            .map_err(|e| format!("Ошибка записи в stdin '{}': {}", bin, e))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Ошибка ожидания '{}': {}", bin, e))?;

    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}


#[derive(Debug, Clone)]
pub struct VpsHealthScore {
    pub total: u8,
    pub grade: &'static str,
    pub cpu_pts: u8,
    pub ram_pts: u8,
    pub net_pts: u8,
    pub virt_env: String,
}

/// Detects common Linux server virtualization environments (KVM, Docker, LXC, OpenVZ, BareMetal).
pub fn detect_virtualization() -> String {
    if std::path::Path::new("/.dockerenv").exists() {
        return "Docker".into();
    }
    if std::path::Path::new("/proc/vz").exists() && !std::path::Path::new("/proc/bc").exists() {
        return "OpenVZ".into();
    }
    if let Ok(dmi) = fs::read_to_string("/sys/class/dmi/id/product_name") {
        let low = dmi.to_ascii_lowercase();
        if low.contains("kvm") || low.contains("qemu") {
            return "KVM/QEMU".into();
        }
        if low.contains("vmware") {
            return "VMware".into();
        }
        if low.contains("virtualbox") {
            return "VirtualBox".into();
        }
        if low.contains("microsoft") || low.contains("hyper-v") {
            return "Hyper-V".into();
        }
    }
    if let Ok(cg) = fs::read_to_string("/proc/1/cgroup") {
        if cg.contains("lxc") {
            return "LXC".into();
        }
        if cg.contains("docker") || cg.contains("kubepods") {
            return "Container".into();
        }
    }
    "Linux/BareMetal".into()
}

/// Computes an overall VPS Health Score (0..=100) from CPU headroom, RAM headroom, and TCP/Qdisc stack.
pub fn compute_health_score(snap: &SystemSnapshot) -> VpsHealthScore {
    let cpu_ratio = snap.load_1m / (snap.cpu_cores.max(1) as f64);
    let cpu_pts: u8 = if cpu_ratio <= 0.50 {
        35
    } else if cpu_ratio <= 0.85 {
        26
    } else if cpu_ratio <= 1.20 {
        16
    } else {
        8
    };

    let ram_free_ratio = if snap.mem_total_mb > 0 {
        (snap.mem_avail_mb as f64) / (snap.mem_total_mb as f64)
    } else {
        0.5
    };
    let ram_pts: u8 = if ram_free_ratio >= 0.35 {
        30
    } else if ram_free_ratio >= 0.18 {
        22
    } else if ram_free_ratio >= 0.08 {
        12
    } else {
        5
    };

    let mut net_pts: u8 = 15;
    if snap.tcp_cc.contains("bbr") {
        net_pts += 12;
    }
    if snap.default_qdisc == "fq" || snap.default_qdisc == "cake" || snap.default_qdisc == "fq_codel" {
        net_pts += 8;
    }
    let total = (cpu_pts + ram_pts + net_pts).min(100);
    let grade = match total {
        92..=100 => "A+",
        82..=91 => "A",
        70..=81 => "B",
        55..=69 => "C",
        _ => "D",
    };

    VpsHealthScore {
        total,
        grade,
        cpu_pts,
        ram_pts,
        net_pts,
        virt_env: detect_virtualization(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_proc_ipv4_and_listen_sockets() {
        assert_eq!(decode_proc_ipv4("0100007F").as_deref(), Some("127.0.0.1"));
        assert_eq!(decode_proc_ipv4("00000000").as_deref(), Some("0.0.0.0"));

        let sample = "\
  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000:0805 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 12345
   1: 0100007F:D431 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 12346
   2: 00000000:01BB 00000000:0000 01 00000000:00000000 00:00000000 00000000     0        0 12347
";
        let sockets = parse_proc_net_tcp_listen(sample, false);
        assert_eq!(sockets.len(), 2);
        assert_eq!(sockets[0].local_port, 2053);
        assert!(sockets[0].is_wildcard);
        assert_eq!(sockets[1].local_port, 54321);
        assert!(!sockets[1].is_wildcard);
    }
}
