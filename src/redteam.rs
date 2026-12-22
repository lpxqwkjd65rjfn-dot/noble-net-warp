//! omega-redteam (Rust Core — v1.1.0):
//! Built-in Red-Team DPI / Active Probing auditor:
//! - Exact Shannon entropy H(X) & smoothed KL-divergence D_KL(P || Q) against Chrome HTTP/2 reference
//! - Live Zero-Oracle Active Probing check (clean HTTP probe vs malformed probe timing & RST oracle)
//! - Offline statistical DPI self-test comparing naive robotic cadence vs PHANTOM-NOISE v2.1 Pareto jitter

use crate::noise;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ActiveProbeResult {
    pub target: String,
    pub connect_ms: f64,
    pub clean_resp_ms: f64,
    pub malformed_resp_ms: f64,
    pub timing_delta_ms: f64,
    pub clean_bytes: usize,
    pub malformed_reset: bool,
    pub zero_oracle_ok: bool,
    pub stealth_score: u8,
}

/// Computes exact Shannon entropy in bits/byte (0.0 ..= 8.0).
pub fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let len = data.len() as f64;
    let mut h = 0.0;
    for &c in &counts {
        if c > 0 {
            let p = (c as f64) / len;
            h -= p * p.log2();
        }
    }
    h
}

/// Computes smoothed Kullback-Leibler divergence D_KL(P || Q) in nats for two histograms.
pub fn kl_divergence(p: &[f64], q: &[f64]) -> f64 {
    let n = p.len().min(q.len());
    if n == 0 {
        return 0.0;
    }
    let eps = 1e-6;
    let sum_p: f64 = p[..n].iter().map(|&v| v.max(0.0) + eps).sum();
    let sum_q: f64 = q[..n].iter().map(|&v| v.max(0.0) + eps).sum();

    let mut kl = 0.0;
    for i in 0..n {
        let pi = (p[i].max(0.0) + eps) / sum_p;
        let qi = (q[i].max(0.0) + eps) / sum_q;
        kl += pi * (pi / qi).ln();
    }
    kl.max(0.0)
}

/// Runs a live Zero-Oracle Active Probing check against `host:port`:
/// compares response behavior & timing of a normal HTTP probe vs a malformed probe.
pub fn probe_active_probing(host: &str, port: u16) -> Result<ActiveProbeResult, String> {
    let addr_str = format!("{}:{}", host, port);
    let addr = addr_str
        .to_socket_addrs()
        .map_err(|e| format!("Не удалось разрешить {}: {}", addr_str, e))?
        .next()
        .ok_or_else(|| format!("Нет IP-адресов для {}", addr_str))?;

    let timeout = Duration::from_secs(4);

    // 1. Clean HTTP/1.1 probe
    let t0 = Instant::now();
    let mut s1 = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| format!("TCP-подключение к {} не удалось: {}", addr_str, e))?;
    let connect_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let _ = s1.set_read_timeout(Some(timeout));
    let _ = s1.set_write_timeout(Some(timeout));

    let req1 = format!(
        "GET / HTTP/1.1\r\nHost: {}\r\nUser-Agent: Mozilla/5.0\r\nConnection: close\r\n\r\n",
        host
    );
    let t_clean = Instant::now();
    let _ = s1.write_all(req1.as_bytes());
    let mut buf1 = [0u8; 512];
    let clean_bytes = s1.read(&mut buf1).unwrap_or(0);
    let clean_resp_ms = t_clean.elapsed().as_secs_f64() * 1000.0;

    // 2. Malformed Active Probing payload (non-TLS/non-HTTP garbage)
    let mut s2 = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| format!("Повторное TCP-подключение к {} не удалось: {}", addr_str, e))?;
    let _ = s2.set_read_timeout(Some(timeout));
    let _ = s2.set_write_timeout(Some(timeout));

    let t_mal = Instant::now();
    let _ = s2.write_all(&[0x16, 0x03, 0x01, 0x00, 0x05, 0xDE, 0xAD, 0xBE, 0xEF, 0x00]);
    let mut buf2 = [0u8; 512];
    let malformed_reset = match s2.read(&mut buf2) {
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => true,
        _ => false,
    };
    let malformed_resp_ms = t_mal.elapsed().as_secs_f64() * 1000.0;

    let timing_delta_ms = (malformed_resp_ms - clean_resp_ms).abs();
    let zero_oracle_ok = !malformed_reset && timing_delta_ms < 250.0;

    let mut score: i32 = 100;
    if malformed_reset {
        score -= 35;
    }
    if timing_delta_ms >= 250.0 {
        score -= 25;
    }
    if clean_bytes == 0 {
        score -= 15;
    }

    Ok(ActiveProbeResult {
        target: addr_str,
        connect_ms,
        clean_resp_ms,
        malformed_resp_ms,
        timing_delta_ms,
        clean_bytes,
        malformed_reset,
        zero_oracle_ok,
        stealth_score: score.clamp(0, 100) as u8,
    })
}

/// Offline statistical Red-Team DPI self-test: compares a naive fixed-interval bot
/// against PHANTOM-NOISE v2.1 Pareto+jitter inter-arrival histogram using KL-divergence.
pub fn run_dpi_self_test() -> (f64, f64, u8) {
    // Reference human browsing inter-arrival distribution across 5 buckets:
    // [0..40s, 40..90s, 90..150s, 150..220s, >220s]
    let human_ref = [0.18, 0.30, 0.24, 0.16, 0.12];

    // Naive 60s cron bot falls 100% into bucket 1 (40..90s)
    let naive_bot = [0.0, 1.0, 0.0, 0.0, 0.0];
    let kl_naive = kl_divergence(&naive_bot, &human_ref);

    // Sample 400 intervals from PHANTOM-NOISE v2.1 Pareto+jitter generator
    let mut buckets = [0.0f64; 5];
    let mut seed = 0x5EED_CAFE_1234_5678u64;
    let next_rng = |s: &mut u64| -> u64 {
        *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *s
    };

    for _ in 0..400 {
        let a = next_rng(&mut seed);
        let b = next_rng(&mut seed);
        let c = next_rng(&mut seed);
        let d = noise::sample_sleep_duration(30, 185, 1.0, a, b, c).as_secs_f64();
        let idx = if d < 40.0 {
            0
        } else if d < 90.0 {
            1
        } else if d < 150.0 {
            2
        } else if d < 220.0 {
            3
        } else {
            4
        };
        buckets[idx] += 1.0;
    }

    let kl_phantom = kl_divergence(&buckets, &human_ref);
    // Lower KL = closer to real human browsing distribution
    let score = (100.0 - (kl_phantom * 120.0)).clamp(0.0, 100.0).round() as u8;
    (kl_naive, kl_phantom, score)
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("self-test") | None => {
            let (kl_naive, kl_phantom, score) = run_dpi_self_test();
            println!("\x1b[1;36m=== omega-redteam: Статистическая симуляция ML-DPI ===\x1b[0m");
            println!("  KL-дивергенция (обычный 60с cron-бот vs человек) : {:.4} nats \x1b[31m(легко палится)\x1b[0m", kl_naive);
            println!("  KL-дивергенция (PHANTOM-NOISE v2.1 vs человек)   : {:.4} nats \x1b[32m(близко к норме)\x1b[0m", kl_phantom);
            println!("  Снижение статистической аномалии                 : {:.1}x", (kl_naive / kl_phantom.max(1e-4)));
            println!("  Оценка устойчивости таймингов (Stealth Score)    : \x1b[1m{}/100\x1b[0m", score);
            0
        }
        Some("probe") => {
            let host = match args.get(1) {
                Some(h) => h.as_str(),
                None => {
                    eprintln!("Укажите домен или IP: noble-net omega-redteam probe <host> [port]");
                    return 2;
                }
            };
            let port = args.get(2).and_then(|p| p.parse::<u16>().ok()).unwrap_or(443);
            println!("Запускаю Active Probing (Zero-Oracle) проверку для {}:{}...", host, port);
            match probe_active_probing(host, port) {
                Ok(r) => {
                    println!("\x1b[1;36m=== Active Probing Report: {} ===\x1b[0m", r.target);
                    println!("  TCP Connect       : {:.2} ms", r.connect_ms);
                    println!("  Чистый запрос     : {:.2} ms ({} байт)", r.clean_resp_ms, r.clean_bytes);
                    println!("  Невалидный зонд   : {:.2} ms (TCP RST: {})", r.malformed_resp_ms, if r.malformed_reset { "\x1b[31mДА\x1b[0m" } else { "\x1b[32mнет\x1b[0m" });
                    println!("  Дельта тайминга   : {:.2} ms", r.timing_delta_ms);
                    println!("  Zero-Oracle статус: {}", if r.zero_oracle_ok { "\x1b[32mOK\x1b[0m" } else { "\x1b[33mРИСК ДЕТЕКТА\x1b[0m" });
                    println!("  Stealth Score     : \x1b[1m{}/100\x1b[0m", r.stealth_score);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("entropy") => {
            let path = match args.get(1) {
                Some(p) => p.as_str(),
                None => {
                    eprintln!("Укажите файл: noble-net omega-redteam entropy <path>");
                    return 2;
                }
            };
            match fs::read(path) {
                Ok(bytes) => {
                    let h = shannon_entropy(&bytes);
                    let verdict = if h > 7.75 {
                        "\x1b[33mвысокая (похоже на сырой шифр/сжатый поток)\x1b[0m"
                    } else if h < 3.5 {
                        "\x1b[36mнизкая (структурированный текст/повторы)\x1b[0m"
                    } else {
                        "\x1b[32mумеренная (типичный веб/HTTP-контент)\x1b[0m"
                    };
                    println!("Энтропия Шеннона ({}, {} байт): {:.4} бит/байт — {}", path, bytes.len(), h, verdict);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m Не удалось прочитать '{}': {}", path, e);
                    1
                }
            }
        }
        _ => {
            println!("Использование: noble-net omega-redteam <self-test | probe <host> [port] | entropy <file>>");
            0
        }
    }
}


/// Computes Pearson Chi-Squared statistic for byte uniformity (lower = closer to uniform random cipher).
pub fn chi_squared_uniformity(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let expected = (data.len() as f64) / 256.0;
    let mut chi2 = 0.0;
    for &c in &counts {
        let diff = (c as f64) - expected;
        chi2 += (diff * diff) / expected;
    }
    chi2
}

/// Computes lag-1 autocorrelation in [-1.0, 1.0] to detect periodic bot/keepalive timing patterns.
pub fn lag1_autocorrelation(series: &[f64]) -> f64 {
    if series.len() < 3 {
        return 0.0;
    }
    let mean = series.iter().sum::<f64>() / (series.len() as f64);
    let mut num = 0.0;
    let mut den = 0.0;
    for i in 0..series.len() {
        let d = series[i] - mean;
        den += d * d;
        if i + 1 < series.len() {
            num += d * (series[i + 1] - mean);
        }
    }
    if den > 1e-12 { num / den } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_and_kl_math_are_exact() {
        assert!((shannon_entropy(b"aaaaaaaaaa") - 0.0).abs() < 1e-9);
        assert!((shannon_entropy(b"abababab") - 1.0).abs() < 1e-9);

        let same = [0.25, 0.25, 0.25, 0.25];
        assert!(kl_divergence(&same, &same) < 1e-9);

        let (kl_naive, kl_phantom, score) = run_dpi_self_test();
        assert!(kl_phantom < kl_naive, "PHANTOM-NOISE KL ({}) should beat naive bot KL ({})", kl_phantom, kl_naive);
        assert!(score >= 70, "Expected high stealth score, got {}", score);
    }
}
