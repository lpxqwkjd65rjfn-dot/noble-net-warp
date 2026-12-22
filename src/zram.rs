//! omega-zram (v2.1.0):
//! Native ZRAM compressed-memory swap configurator for low-RAM VPS (`zstd`/`lz4`)
//! with automatic sizing, `/proc/swaps` inspection, and clean disable/rollback.

use crate::sys;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct SwapEntry {
    pub device: String,
    pub swap_type: String,
    pub size_mb: u64,
    pub used_mb: u64,
    pub priority: i32,
}

pub fn recommended_zram_mb(total_ram_mb: u64) -> u64 {
    let half = total_ram_mb / 2;
    half.max(256).min(4096)
}

pub fn parse_proc_swaps(content: &str) -> Vec<SwapEntry> {
    let mut out = Vec::new();
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        out.push(SwapEntry {
            device: cols[0].to_string(),
            swap_type: cols[1].to_string(),
            size_mb: cols[2].parse::<u64>().unwrap_or(0) / 1024,
            used_mb: cols[3].parse::<u64>().unwrap_or(0) / 1024,
            priority: cols[4].parse::<i32>().unwrap_or(0),
        });
    }
    out
}

pub fn list_active_swaps() -> Vec<SwapEntry> {
    fs::read_to_string("/proc/swaps")
        .ok()
        .map(|s| parse_proc_swaps(&s))
        .unwrap_or_default()
}

pub fn is_zram_active() -> bool {
    list_active_swaps().iter().any(|e| e.device.contains("zram"))
}

pub fn apply_zram(size_mb_opt: Option<u64>, dry_run: bool) -> Result<String, String> {
    let snap = sys::collect_snapshot();
    let size_mb = size_mb_opt.unwrap_or_else(|| recommended_zram_mb(snap.mem_total_mb));
    let size_bytes = size_mb * 1024 * 1024;

    if dry_run {
        return Ok(format!(
            "[DRY-RUN] Будет создан /dev/zram0 размером {} МБ (алгоритм zstd -> fallback lz4, swappiness=100, page-cluster=0)",
            size_mb
        ));
    }

    if !sys::is_root() {
        return Err("Для настройки ZRAM требуются права root (sudo).".into());
    }

    let _ = sys::run_cmd("modprobe", &["zram", "num_devices=1"]);
    if !Path::new("/sys/block/zram0").exists() {
        return Err("Устройство /sys/block/zram0 не появилось (проверьте поддержку модуля ядра zram).".into());
    }

    // Reset if previously configured
    let _ = sys::run_cmd("swapoff", &["/dev/zram0"]);
    let _ = fs::write("/sys/block/zram0/reset", "1");

    // Try zstd first, fall back to lz4
    if fs::write("/sys/block/zram0/comp_algorithm", "zstd").is_err() {
        let _ = fs::write("/sys/block/zram0/comp_algorithm", "lz4");
    }

    fs::write("/sys/block/zram0/disksize", format!("{}", size_bytes))
        .map_err(|e| format!("Не удалось задать размер zram0: {}", e))?;

    let (ok_mk, _, err_mk) = sys::run_cmd("mkswap", &["/dev/zram0"])?;
    if !ok_mk {
        return Err(format!("Ошибка mkswap /dev/zram0: {}", err_mk));
    }
    let (ok_on, _, err_on) = sys::run_cmd("swapon", &["-p", "100", "/dev/zram0"])?;
    if !ok_on {
        return Err(format!("Ошибка swapon /dev/zram0: {}", err_on));
    }

    let _ = fs::write("/proc/sys/vm/swappiness", "100");
    let _ = fs::write("/proc/sys/vm/page-cluster", "0");

    Ok(format!("ZRAM /dev/zram0 активирован: {} МБ (priority=100).", size_mb))
}

pub fn disable_zram() -> Result<String, String> {
    if !sys::is_root() {
        return Err("Для отключения ZRAM требуются права root (sudo).".into());
    }
    let _ = sys::run_cmd("swapoff", &["/dev/zram0"]);
    let _ = fs::write("/sys/block/zram0/reset", "1");
    Ok("ZRAM /dev/zram0 отключён и сброшен.".into())
}

pub fn print_status() {
    let snap = sys::collect_snapshot();
    let swaps = list_active_swaps();
    let rec = recommended_zram_mb(snap.mem_total_mb);
    println!("\x1b[1;36m=== OMEGA-ZRAM (Сжатая память для слабых VPS) ===\x1b[0m");
    println!("  RAM всего / свободно : {} МБ / {} МБ", snap.mem_total_mb, snap.mem_avail_mb);
    println!("  Рекомендуемый ZRAM   : {} МБ (50% RAM, zstd/lz4)", rec);
    if swaps.is_empty() {
        println!("  Активные swap/ZRAM   : нет");
    } else {
        println!("  Активные swap/ZRAM   :");
        for s in swaps {
            println!(
                "    - {} ({}) : {} МБ (занято {} МБ, prio={})",
                s.device, s.swap_type, s.size_mb, s.used_mb, s.priority
            );
        }
    }
}

fn print_help() {
    println!(
        "\x1b[1;36momega-zram\x1b[0m — Настройка ZRAM Swap для VPS

Команды:
  noble-net omega-zram status
  noble-net omega-zram apply [auto | size_mb] [--dry-run]
  noble-net omega-zram off"
    );
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("status") | None => {
            print_status();
            0
        }
        Some("apply") => {
            let dry = args.iter().any(|a| a == "--dry-run");
            let size = args
                .get(1)
                .filter(|a| *a != "auto" && !a.starts_with("--"))
                .and_then(|s| s.parse::<u64>().ok());
            match apply_zram(size, dry) {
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
        Some("off") | Some("rollback") => match disable_zram() {
            Ok(msg) => {
                println!("\x1b[32m[OK]\x1b[0m {}", msg);
                0
            }
            Err(e) => {
                eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                1
            }
        },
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
    fn calculates_zram_size_and_parses_proc_swaps() {
        assert_eq!(recommended_zram_mb(512), 256);
        assert_eq!(recommended_zram_mb(2048), 1024);
        assert_eq!(recommended_zram_mb(16384), 4096);

        let sample = "\
Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority
/dev/zram0                              partition\t1048576\t\t10240\t\t100
";
        let list = parse_proc_swaps(sample);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].size_mb, 1024);
        assert_eq!(list[0].priority, 100);
    }
}
