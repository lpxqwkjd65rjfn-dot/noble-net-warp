//! omega-ping: multi-host latency benchmarking (min/p50/p95/p99/jitter),
//! native `/proc/net/softnet_stat` per-core forensics, and before/after baseline comparison.

use crate::sys;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct SoftnetCore {
    pub cpu: usize,
    pub processed: u64,
    pub dropped: u64,
    pub time_squeeze: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoftnetSummary {
    pub cores: Vec<SoftnetCore>,
    pub total_processed: u64,
    pub total_dropped: u64,
    pub total_time_squeeze: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyStats {
    pub host: String,
    pub samples: usize,
    pub sent: usize,
    pub loss_pct: f64,
    pub min_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub jitter_ms: f64,
}

pub fn parse_softnet_stat(content: &str) -> SoftnetSummary {
    let mut cores = Vec::new();
    let mut total_processed = 0u64;
    let mut total_dropped = 0u64;
    let mut total_time_squeeze = 0u64;

    for (cpu, line) in content.lines().enumerate() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 3 {
            continue;
        }
        let processed = u64::from_str_radix(cols[0], 16).unwrap_or(0);
        let dropped = u64::from_str_radix(cols[1], 16).unwrap_or(0);
        let time_squeeze = u64::from_str_radix(cols[2], 16).unwrap_or(0);

        total_processed = total_processed.saturating_add(processed);
        total_dropped = total_dropped.saturating_add(dropped);
        total_time_squeeze = total_time_squeeze.saturating_add(time_squeeze);

        cores.push(SoftnetCore {
            cpu,
            processed,
            dropped,
            time_squeeze,
        });
    }

    SoftnetSummary {
        cores,
        total_processed,
        total_dropped,
        total_time_squeeze,
    }
}

pub fn read_softnet_summary() -> Option<SoftnetSummary> {
    let content = fs::read_to_string("/proc/net/softnet_stat").ok()?;
    Some(parse_softnet_stat(&content))
}

pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let rank = (p / 100.0) * ((sorted.len() - 1) as f64);
    let lo = rank.floor() as usize;
    let hi = rank.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        let frac = rank - (lo as f64);
        sorted[lo] + frac * (sorted[hi] - sorted[lo])
    }
}

pub fn compute_stats(host: &str, rtts: &[f64], sent: usize) -> LatencyStats {
    let samples = rtts.len();
    let loss_pct = if sent == 0 {
        100.0
    } else {
        ((sent.saturating_sub(samples)) as f64 / sent as f64) * 100.0
    };

    if rtts.is_empty() {
        return LatencyStats {
            host: host.to_string(),
            samples: 0,
            sent,
            loss_pct,
            min_ms: 0.0,
            p50_ms: 0.0,
            p95_ms: 0.0,
            p99_ms: 0.0,
            jitter_ms: 0.0,
        };
    }

    // Mean absolute consecutive difference (inter-packet jitter)
    let jitter_ms = if rtts.len() > 1 {
        let sum_diff: f64 = rtts.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        sum_diff / ((rtts.len() - 1) as f64)
    } else {
        0.0
    };

    let mut sorted = rtts.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    LatencyStats {
        host: host.to_string(),
        samples,
        sent,
        loss_pct,
        min_ms: sorted[0],
        p50_ms: percentile(&sorted, 50.0),
        p95_ms: percentile(&sorted, 95.0),
        p99_ms: percentile(&sorted, 99.0),
        jitter_ms,
    }
}

/// Extracts RTT values in milliseconds from `ping` stdout (`time=12.3 ms`).
pub fn parse_ping_rtts(output: &str) -> Vec<f64> {
    let mut rtts = Vec::new();
    for line in output.lines() {
        if let Some(pos) = line.find("time=") {
            let rest = &line[pos + 5..];
            let num_str = rest.split_whitespace().next().unwrap_or("");
            if let Ok(ms) = num_str.parse::<f64>() {
                rtts.push(ms);
            }
        }
    }
    rtts
}

pub fn run_ping_bench(host: &str, count: usize) -> Result<LatencyStats, String> {
    let count_str = count.to_string();
    let (_ok, stdout, stderr) = sys::run_cmd("ping", &["-c", &count_str, "-i", "0.2", "-W", "2", host])?;
    let rtts = parse_ping_rtts(&stdout);
    if rtts.is_empty() && !stderr.trim().is_empty() {
        return Err(format!("ping {} завершился с ошибкой: {}", host, stderr.trim()));
    }
    Ok(compute_stats(host, &rtts, count))
}

fn baseline_path() -> PathBuf {
    if sys::is_root() {
        PathBuf::from("/run/noble-net-ping-baseline.txt")
    } else if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        PathBuf::from(dir).join("noble-net-ping-baseline.txt")
    } else {
        std::env::temp_dir().join("noble-net-ping-baseline.txt")
    }
}

pub fn print_softnet() -> i32 {
    match read_softnet_summary() {
        Some(summary) => {
            println!("\x1b[1;36m=== /proc/net/softnet_stat (нативный разбор Rust) ===\x1b[0m");
            println!("{:<6} {:>14} {:>12} {:>14}", "CPU", "Processed", "Dropped", "TimeSqueeze");
            for c in &summary.cores {
                println!(
                    "cpu{:<3} {:>14} {:>12} {:>14}",
                    c.cpu, c.processed, c.dropped, c.time_squeeze
                );
            }
            println!(
                "\nИтого: processed={} | dropped={} | time_squeeze={}",
                summary.total_processed, summary.total_dropped, summary.total_time_squeeze
            );
            if summary.total_dropped > 0 {
                println!("\x1b[33m[WARN]\x1b[0m Обнаружены дропы пакетов в softirq — стоит увеличить net.core.netdev_max_backlog.");
            } else if summary.total_time_squeeze > 1000 {
                println!("\x1b[33m[INFO]\x1b[0m Высокий time_squeeze — стоит увеличить net.core.netdev_budget и netdev_budget_usecs.");
            } else {
                println!("\x1b[32m[OK]\x1b[0m Очередь softirq ядра работает чисто, дропов нет.");
            }
            0
        }
        None => {
            eprintln!("Не удалось прочитать /proc/net/softnet_stat (требуется Linux).");
            1
        }
    }
}

pub fn print_bench(hosts: &[String], count: usize) -> i32 {
    let targets: Vec<String> = if hosts.is_empty() {
        vec!["1.1.1.1".into(), "8.8.8.8".into()]
    } else {
        hosts.to_vec()
    };

    println!("\x1b[1;36m=== omega-ping bench ({} пакетов на узел) ===\x1b[0m", count);
    println!(
        "{:<18} {:>8} {:>8} {:>8} {:>8} {:>8} {:>7}",
        "Host", "Min", "p50", "p95", "p99", "Jitter", "Loss%"
    );

    let mut had_err = false;
    for host in &targets {
        match run_ping_bench(host, count) {
            Ok(s) => {
                if s.samples == 0 {
                    println!("{:<18} {:>8} {:>8} {:>8} {:>8} {:>8} {:>6.1}%", s.host, "-", "-", "-", "-", "-", s.loss_pct);
                } else {
                    println!(
                        "{:<18} {:>7.2}ms {:>7.2}ms {:>7.2}ms {:>7.2}ms {:>7.2}ms {:>5.1}%",
                        s.host, s.min_ms, s.p50_ms, s.p95_ms, s.p99_ms, s.jitter_ms, s.loss_pct
                    );
                }
            }
            Err(e) => {
                eprintln!("[ERR] {}", e);
                had_err = true;
            }
        }
    }
    if had_err { 1 } else { 0 }
}

pub fn run_compare(host: &str) -> i32 {
    let path = baseline_path();
    let stats = match run_ping_bench(host, 10) {
        Ok(s) if s.samples > 0 => s,
        Ok(_) => {
            eprintln!("Хост {} не ответил на ping — сравнение невозможно.", host);
            return 1;
        }
        Err(e) => {
            eprintln!("{}", e);
            return 1;
        }
    };

    println!(
        "Текущий замер {}: p50={:.2} ms | p95={:.2} ms | jitter={:.2} ms | loss={:.1}%",
        host, stats.p50_ms, stats.p95_ms, stats.jitter_ms, stats.loss_pct
    );

    if let Ok(prev) = fs::read_to_string(&path) {
        let mut parts = prev.trim().split_whitespace();
        let prev_host = parts.next().unwrap_or("");
        let prev_p95 = parts.next().and_then(|v| v.parse::<f64>().ok());
        if prev_host == host {
            if let Some(old_p95) = prev_p95 {
                let delta = stats.p95_ms - old_p95;
                let verdict = if delta < -0.5 {
                    "\x1b[32mСТАЛО БЫСТРЕЕ\x1b[0m"
                } else if delta > 0.5 {
                    "\x1b[33mСТАЛО МЕДЛЕННЕЕ\x1b[0m"
                } else {
                    "БЕЗ ЗАМЕТНЫХ ИЗМЕНЕНИЙ"
                };
                println!(
                    "Сравнение с baseline ({:.2} ms): дельта p95 = {:+.2} ms ({})",
                    old_p95, delta, verdict
                );
            }
        }
    } else {
        println!("Baseline ранее не сохранялся — записываю текущий p95 как точку отсчета.");
    }

    let _ = fs::write(&path, format!("{} {:.3}\n", host, stats.p95_ms));
    println!("Baseline обновлен: {}", path.display());
    0
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("softnet") => print_softnet(),
        Some("bench") => print_bench(&args[1..], 10),
        Some("compare") => {
            let host = args.get(1).map(|s| s.as_str()).unwrap_or("1.1.1.1");
            run_compare(host)
        }
        _ => {
            println!("Использование: noble-net omega-ping <bench [hosts...] | softnet | compare [host]>");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_softnet_stat_hex() {
        let sample = "\
00000100 00000002 0000000a 00000000 00000000
00000200 00000000 00000014 00000000 00000000
";
        let s = parse_softnet_stat(sample);
        assert_eq!(s.cores.len(), 2);
        assert_eq!(s.total_processed, 0x100 + 0x200);
        assert_eq!(s.total_dropped, 2);
        assert_eq!(s.total_time_squeeze, 0x0a + 0x14);
    }

    #[test]
    fn computes_percentiles_and_jitter() {
        let rtts = vec![10.0, 12.0, 11.0, 15.0, 20.0];
        let stats = compute_stats("1.1.1.1", &rtts, 5);
        assert!((stats.min_ms - 10.0).abs() < 1e-6);
        assert!((stats.p50_ms - 12.0).abs() < 1e-6);
        assert!((stats.p95_ms - 19.0).abs() < 1e-6);
        assert!((stats.jitter_ms - 3.0).abs() < 1e-6);
        assert!((stats.loss_pct - 0.0).abs() < 1e-6);
    }

    #[test]
    fn parses_ping_stdout() {
        let out = "64 bytes from 1.1.1.1: icmp_seq=1 ttl=57 time=11.4 ms\n64 bytes from 1.1.1.1: icmp_seq=2 ttl=57 time=12.8 ms\n";
        let rtts = parse_ping_rtts(out);
        assert_eq!(rtts, vec![11.4, 12.8]);
    }
}
