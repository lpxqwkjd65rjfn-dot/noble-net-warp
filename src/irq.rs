//! omega-irq (v2.1.0):
//! Native RPS / XPS / RFS queue distribution across CPU cores via `/sys/class/net/<iface>/queues`
//! with hex bitmask generation (supports > 32 cores), `--dry-run`, and clean rollback.

use crate::{aether, sys};
use std::fs;
use std::path::Path;

/// Computes Linux sysfs hex CPU bitmask for `cores` logical CPUs (comma-separated 32-bit chunks).
pub fn compute_cpu_mask(cores: usize) -> String {
    let n = cores.max(1);
    let full_chunks = n / 32;
    let rem = n % 32;
    let mut parts: Vec<String> = Vec::new();
    if rem > 0 {
        let top_val: u32 = if rem == 32 { u32::MAX } else { (1u32 << rem) - 1 };
        parts.push(format!("{:x}", top_val));
    }
    for _ in 0..full_chunks {
        parts.push("ffffffff".to_string());
    }
    parts.join(",")
}

#[derive(Debug, Clone)]
pub struct QueueTopology {
    pub iface: String,
    pub rx_queues: Vec<String>,
    pub tx_queues: Vec<String>,
}

pub fn discover_queues(iface: &str) -> QueueTopology {
    let base = format!("/sys/class/net/{}/queues", iface);
    let mut rx = Vec::new();
    let mut tx = Vec::new();
    if let Ok(entries) = fs::read_dir(&base) {
        for ent in entries.flatten() {
            let name = ent.file_name().to_string_lossy().to_string();
            if name.starts_with("rx-") {
                rx.push(name);
            } else if name.starts_with("tx-") {
                tx.push(name);
            }
        }
    }
    rx.sort();
    tx.sort();
    QueueTopology {
        iface: iface.to_string(),
        rx_queues: rx,
        tx_queues: tx,
    }
}

pub fn apply_rps_xps(iface: &str, dry_run: bool) -> Result<String, String> {
    let cores = sys::cpu_cores();
    let mask = compute_cpu_mask(cores);
    let topo = discover_queues(iface);
    let rx_cnt = topo.rx_queues.len().max(1);
    let total_rfs = 32768usize;
    let per_queue_rfs = total_rfs / rx_cnt;

    if dry_run {
        return Ok(format!(
            "[DRY-RUN] Интерфейс {} | CPU={} (маска 0x{}) | RX-очередей={} (rps_flow_cnt={}) | TX-очередей={}",
            iface,
            cores,
            mask,
            topo.rx_queues.len(),
            per_queue_rfs,
            topo.tx_queues.len()
        ));
    }

    if !sys::is_root() {
        return Err("Для настройки RPS/XPS/RFS очередей требуются права root (sudo).".into());
    }

    let _ = fs::write("/proc/sys/net/core/rps_sock_flow_entries", format!("{}", total_rfs));

    let mut applied_rx = 0usize;
    for q in &topo.rx_queues {
        let rps_path = format!("/sys/class/net/{}/queues/{}/rps_cpus", iface, q);
        let flow_path = format!("/sys/class/net/{}/queues/{}/rps_flow_cnt", iface, q);
        if Path::new(&rps_path).exists() && fs::write(&rps_path, &mask).is_ok() {
            applied_rx += 1;
        }
        if Path::new(&flow_path).exists() {
            let _ = fs::write(&flow_path, format!("{}", per_queue_rfs));
        }
    }

    let mut applied_tx = 0usize;
    for q in &topo.tx_queues {
        let xps_path = format!("/sys/class/net/{}/queues/{}/xps_cpus", iface, q);
        if Path::new(&xps_path).exists() && fs::write(&xps_path, &mask).is_ok() {
            applied_tx += 1;
        }
    }

    Ok(format!(
        "RPS/XPS/RFS применены на {} (маска 0x{}, RX={}, TX={}, rps_sock_flow_entries={})",
        iface, mask, applied_rx, applied_tx, total_rfs
    ))
}

pub fn rollback_rps_xps(iface: &str) -> Result<String, String> {
    if !sys::is_root() {
        return Err("Для отката RPS/XPS требуются права root (sudo).".into());
    }
    let topo = discover_queues(iface);
    for q in &topo.rx_queues {
        let _ = fs::write(format!("/sys/class/net/{}/queues/{}/rps_cpus", iface, q), "0");
        let _ = fs::write(format!("/sys/class/net/{}/queues/{}/rps_flow_cnt", iface, q), "0");
    }
    for q in &topo.tx_queues {
        let _ = fs::write(format!("/sys/class/net/{}/queues/{}/xps_cpus", iface, q), "0");
    }
    let _ = fs::write("/proc/sys/net/core/rps_sock_flow_entries", "0");
    Ok(format!("RPS/XPS/RFS сброшены на {} (маски возвращены в 0).", iface))
}

pub fn print_status(iface: &str) {
    let cores = sys::cpu_cores();
    let mask = compute_cpu_mask(cores);
    let topo = discover_queues(iface);
    let rfs = sys::read_trimmed("/proc/sys/net/core/rps_sock_flow_entries").unwrap_or_else(|| "0".into());
    println!("\x1b[1;36m=== OMEGA-IRQ (Балансировка очередей RPS / XPS / RFS) ===\x1b[0m");
    println!("  Интерфейс            : {}", iface);
    println!("  CPU ядер / маска     : {} / 0x{}", cores, mask);
    println!("  Очереди RX / TX      : {} / {}", topo.rx_queues.len(), topo.tx_queues.len());
    println!("  rps_sock_flow_entries: {}", rfs);
}

fn print_help() {
    println!(
        "\x1b[1;36momega-irq\x1b[0m — Распределение сетевых очередей RPS / XPS / RFS по ядрам CPU

Команды:
  noble-net omega-irq status [iface]
  noble-net omega-irq apply [iface] [--dry-run]
  noble-net omega-irq rollback [iface]"
    );
}

pub fn cli(args: &[String]) -> i32 {
    let default_iface = aether::detect_default_iface().unwrap_or_else(|| "eth0".into());
    match args.first().map(|s| s.as_str()) {
        Some("status") | None => {
            let iface = args.get(1).map(|s| s.as_str()).unwrap_or(&default_iface);
            print_status(iface);
            0
        }
        Some("apply") => {
            let dry = args.iter().any(|a| a == "--dry-run");
            let iface = args
                .get(1)
                .filter(|a| !a.starts_with("--"))
                .map(|s| s.as_str())
                .unwrap_or(&default_iface);
            match apply_rps_xps(iface, dry) {
                Ok(msg) => {
                    println!("\x1b[32m[OK]\x1b[0m {}", msg);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("rollback") => {
            let iface = args.get(1).map(|s| s.as_str()).unwrap_or(&default_iface);
            match rollback_rps_xps(iface) {
                Ok(msg) => {
                    println!("\x1b[32m[OK]\x1b[0m {}", msg);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        _ => {
            print_help();
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_hex_cpu_bitmasks_correctly() {
        assert_eq!(compute_cpu_mask(1), "1");
        assert_eq!(compute_cpu_mask(2), "3");
        assert_eq!(compute_cpu_mask(4), "f");
        assert_eq!(compute_cpu_mask(8), "ff");
        assert_eq!(compute_cpu_mask(36), "f,ffffffff");
    }
}
