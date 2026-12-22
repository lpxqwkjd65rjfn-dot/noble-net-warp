//! omega-dash (v3.0.0 — Aether-Nexus):
//! Zero-dependency `btop`-style real-time Linux terminal dashboard:
//! - Adaptive Nord/Catppuccin/Cyber/Mono themes via `theme.rs`
//! - High-resolution 2x4 Unicode Braille RTT curve + block sparkline
//! - Zero-flicker single-buffer atomic frame flush (`\x1b[H` + `\x1b[K`)
//! - VPS Health Score (0-100), /proc/net/dev RX/TX Mbps & PPS, softnet_stat drops, TCP states, alerts

use crate::{aether, cascade, mtu, noise, ping, stealth, sys, theme, xdp, VERSION};
use std::collections::VecDeque;
use std::fs;
use std::io::{self, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct NetDevCounters {
    pub rx_bytes: u64,
    pub rx_packets: u64,
    pub tx_bytes: u64,
    pub tx_packets: u64,
}

#[derive(Debug, Clone, Default)]
pub struct TcpStateCounts {
    pub established: usize,
    pub listen: usize,
    pub time_wait: usize,
    pub syn_recv: usize,
}

pub fn parse_proc_net_dev(content: &str, iface: &str) -> Option<NetDevCounters> {
    for line in content.lines().skip(2) {
        let mut split = line.split(':');
        let name = split.next()?.trim();
        if name != iface {
            continue;
        }
        let rest = split.next()?;
        let cols: Vec<&str> = rest.split_whitespace().collect();
        if cols.len() < 10 {
            return None;
        }
        return Some(NetDevCounters {
            rx_bytes: cols[0].parse().unwrap_or(0),
            rx_packets: cols[1].parse().unwrap_or(0),
            tx_bytes: cols[8].parse().unwrap_or(0),
            tx_packets: cols[9].parse().unwrap_or(0),
        });
    }
    None
}

pub fn read_net_dev(iface: &str) -> NetDevCounters {
    fs::read_to_string("/proc/net/dev")
        .ok()
        .and_then(|s| parse_proc_net_dev(&s, iface))
        .unwrap_or_default()
}

pub fn count_tcp_states_from_str(content: &str, acc: &mut TcpStateCounts) {
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        match cols[3] {
            "01" => acc.established += 1,
            "03" => acc.syn_recv += 1,
            "06" => acc.time_wait += 1,
            "0A" => acc.listen += 1,
            _ => {}
        }
    }
}

pub fn read_tcp_states() -> TcpStateCounts {
    let mut acc = TcpStateCounts::default();
    if let Ok(v4) = fs::read_to_string("/proc/net/tcp") {
        count_tcp_states_from_str(&v4, &mut acc);
    }
    if let Ok(v6) = fs::read_to_string("/proc/net/tcp6") {
        count_tcp_states_from_str(&v6, &mut acc);
    }
    acc
}

pub fn read_uptime_pretty() -> String {
    let secs = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .unwrap_or(0.0) as u64;
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{}d {:02}h {:02}m", days, hours, mins)
    } else {
        format!("{:02}h {:02}m", hours, mins)
    }
}

pub fn render_bar(ratio: f64, width: usize) -> String {
    let t = theme::Theme::current();
    theme::render_gauge(ratio, width, &t)
}

pub fn render_sparkline(samples: &VecDeque<f64>) -> String {
    const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if samples.is_empty() {
        return "—".to_string();
    }
    let mut max_v = 1.0f64;
    for &v in samples {
        if v.is_finite() && v > max_v {
            max_v = v;
        }
    }
    let mut out = String::with_capacity(samples.len() * 4);
    for &v in samples {
        if !v.is_finite() {
            out.push_str("\x1b[31m×\x1b[0m");
        } else {
            let norm = (v / max_v).max(0.0).min(1.0);
            let idx = ((norm * 7.0).round() as usize).min(7);
            out.push(BLOCKS[idx]);
        }
    }
    out
}

pub fn probe_tcp_rtt_ms(host: &str, port: u16, timeout_ms: u64) -> Option<f64> {
    let target = format!("{}:{}", host, port).to_socket_addrs().ok()?.next()?;
    let start = Instant::now();
    if TcpStream::connect_timeout(&target, Duration::from_millis(timeout_ms)).is_ok() {
        Some(start.elapsed().as_secs_f64() * 1000.0)
    } else {
        None
    }
}

pub fn build_alerts(
    snap: &sys::SystemSnapshot,
    softnet_dropped: u64,
    last_rtt: Option<f64>,
    browser_tls: bool,
) -> Vec<String> {
    let mut alerts = Vec::new();
    let load_ratio = snap.load_1m / (snap.cpu_cores.max(1) as f64);
    if load_ratio > 0.85 {
        alerts.push(format!(
            "Высокая нагрузка CPU: load_1m={:.2} при {} ядрах (PHANTOM-NOISE CPU-гейт сработает)",
            snap.load_1m, snap.cpu_cores
        ));
    }
    if snap.mem_total_mb > 0 && snap.mem_avail_mb < 128 {
        alerts.push(format!("Мало свободной RAM: {} МБ", snap.mem_avail_mb));
    }
    if softnet_dropped > 0 {
        alerts.push(format!(
            "Потери в softnet_stat: dropped={} (увеличьте netdev_max_backlog / проверьте IRQ)",
            softnet_dropped
        ));
    }
    if let Some(rtt) = last_rtt {
        if rtt > 250.0 {
            alerts.push(format!("Деградация задержки до контрольного узла: {:.1} мс", rtt));
        }
    }
    if !browser_tls {
        alerts.push("PHANTOM-NOISE: BoringSSL curl-impersonate не найден (запустите install-impersonate)".into());
    }
    alerts
}

pub fn render_dashboard_frame(
    host: &str,
    iface: &str,
    rx_mbps: f64,
    tx_mbps: f64,
    rx_pps: u64,
    tx_pps: u64,
    rtt_history: &VecDeque<f64>,
    last_rtt: Option<f64>,
    tick: u64,
) -> String {
    let t = theme::Theme::current();
    let w = t.caps.width.clamp(78, 96);
    let snap = sys::collect_snapshot();
    let health = sys::compute_health_score(&snap);
    let uptime = read_uptime_pretty();
    let qdisc = aether::active_qdisc_on(iface);
    let sn = ping::read_softnet_summary();
    let tcp_states = read_tcp_states();
    let aether_on = aether::is_daemon_active();
    let noise_on = noise::is_daemon_active();
    let noise_cfg = noise::load_config();
    let browser_tls = noise::detect_tls_backend().is_browser_grade();
    let hygiene_on = stealth::is_hygiene_shield_active();
    let mss_on = mtu::is_mss_clamp_active();
    let xdp_on = xdp::is_xdp_attached_on(iface);
    let cascade_on = cascade::is_daemon_active();

    let cpu_ratio = snap.load_1m / (snap.cpu_cores.max(1) as f64);
    let ram_used = snap.mem_total_mb.saturating_sub(snap.mem_avail_mb);
    let ram_ratio = if snap.mem_total_mb > 0 {
        ram_used as f64 / snap.mem_total_mb as f64
    } else {
        0.0
    };

    let load_pct = cpu_ratio * 100.0;
    let gate_limit = noise_cfg.cpu_gate_pct as f64;
    let cpu_gate = if load_pct >= gate_limit {
        t.badge_err("PAUSED")
    } else if load_pct >= gate_limit * 0.75 {
        t.badge_warn("THROTTLED")
    } else {
        t.pill(true, "OPEN", "OPEN")
    };

    let (sn_cores, sn_drop, sn_squeeze) = match sn {
        Some(s) => (s.cores.len(), s.total_dropped, s.total_time_squeeze),
        None => (0, 0, 0),
    };

    let rtt_str = match last_rtt {
        Some(v) => format!("{:.1} мс", v),
        None => "n/a".into(),
    };
    let spark = render_sparkline(rtt_history);
    let rtt_slice: Vec<f64> = rtt_history.iter().copied().collect();
    let braille_rows = theme::render_braille_chart(&rtt_slice, 26, 2, &t);
    let alerts = build_alerts(&snap, sn_drop, last_rtt, browser_tls);

    let mut out = String::with_capacity(3072);
    out.push_str(&theme::box_top(
        &format!(
            "NOBLE-NET v{} LIVE DASHBOARD [{}]  Host: {}",
            VERSION,
            t.kind.as_str(),
            &snap.hostname[..snap.hostname.len().min(16)]
        ),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_row(
        &format!(
            "Ядро: Linux {:<18} | Uptime: {:<10} | Health: {}{}/100 ({}){} | Tick #{}",
            &snap.kernel[..snap.kernel.len().min(18)],
            uptime,
            t.ok,
            health.total,
            health.grade,
            t.reset,
            tick
        ),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_row_2col(
        &format!(
            "CPU [{}] {:.2}/{}c",
            theme::render_gauge(cpu_ratio, 14, &t),
            snap.load_1m,
            snap.cpu_cores
        ),
        &format!(
            "RAM [{}] {}/{} МБ",
            theme::render_gauge(ram_ratio, 14, &t),
            ram_used,
            snap.mem_total_mb
        ),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_divider("СЕТЬ, ТРАФИК И BRAILLE-ГРАФИК RTT", w, &t));
    out.push('\n');
    out.push_str(&theme::box_row(
        &format!(
            "Интерфейс: {:<8} | TCP CC: {:<8} | Qdisc: {:<10} | Gate: {}",
            iface, snap.tcp_cc, qdisc, cpu_gate
        ),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row(
        &format!(
            "Поток    : RX {}{:>6.2} Мбит/с{} ({:>5} pps) | TX {}{:>6.2} Мбит/с{} ({:>5} pps)",
            t.ok, rx_mbps, t.reset, rx_pps, t.primary, tx_mbps, t.reset, tx_pps
        ),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row(
        &format!("RTT ({}) : {:<10} | Spark: {}{}{}", host, rtt_str, t.primary, spark, t.reset),
        w,
        &t,
    ));
    out.push('\n');
    for (idx, row) in braille_rows.iter().enumerate() {
        let lbl = if idx == 0 { "Braille  :" } else { "         " };
        out.push_str(&theme::box_row(&format!("{} {}", lbl, row), w, &t));
        out.push('\n');
    }
    out.push_str(&theme::box_row(
        &format!(
            "softnet  : {} ядер | dropped={} | time_squeeze={} | EST={} LISTEN={} TW={} SYN={}",
            sn_cores,
            if sn_drop > 0 { format!("{}{}{}", t.err, sn_drop, t.reset) } else { "0".into() },
            sn_squeeze,
            tcp_states.established,
            tcp_states.listen,
            tcp_states.time_wait,
            tcp_states.syn_recv
        ),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_divider("ЩИТЫ, ДЕМОНЫ И STEALTH-СТЕК (20 FRONTIER ДВИЖКОВ)", w, &t));
    out.push('\n');
    out.push_str(&theme::box_row(
        &format!(
            "AETHER: {} | NOISE: {} ({}) | XDP Shield: {} | CASCADE Auto: {}",
            t.pill(aether_on, "ON", "OFF"),
            t.pill(noise_on, "ON", "OFF"),
            noise_cfg.profile.as_str(),
            t.pill(xdp_on, "ON", "OFF"),
            t.pill(cascade_on, "ON", "OFF")
        ),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row(
        &format!(
            "Hygiene: {} | MSS Clamp: {} | BoringSSL: {} | Frontier: {}20/20{}",
            t.pill(hygiene_on, "ON", "OFF"),
            t.pill(mss_on, "ON", "OFF"),
            t.pill(browser_tls, "ON", "OFF"),
            t.accent,
            t.reset
        ),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_divider("ЖИВЫЕ АЛЕРТЫ ДЕГРАДАЦИИ", w, &t));
    out.push('\n');
    if alerts.is_empty() {
        out.push_str(&theme::box_row(
            &format!("{}✓ Аномалий и деградации не обнаружено.{}", t.ok, t.reset),
            w,
            &t,
        ));
        out.push('\n');
    } else {
        for a in &alerts {
            out.push_str(&theme::box_row(
                &format!("{} {}", t.badge_warn("!"), a),
                w,
                &t,
            ));
            out.push('\n');
        }
    }
    out.push_str(&theme::box_bottom(w, &t));
    out.push('\n');
    out
}

pub fn run_dashboard(host: &str, interval_ms: u64, once: bool) -> i32 {
    let iface = aether::detect_default_iface().unwrap_or_else(|| "eth0".into());
    let mut rtt_history: VecDeque<f64> = VecDeque::with_capacity(56);

    if once {
        let rtt = probe_tcp_rtt_ms(host, 443, 600);
        if let Some(v) = rtt {
            rtt_history.push_back(v);
        }
        let frame = render_dashboard_frame(host, &iface, 0.0, 0.0, 0, 0, &rtt_history, rtt, 1);
        print!("{}", frame);
        return 0;
    }

    // Zero-flicker alternate-screen loop: cursor home + per-line clear instead of full screen wipe
    print!("\x1b[?1049h\x1b[?25l\x1b[2J");
    let _ = io::stdout().flush();

    let mut prev_dev = read_net_dev(&iface);
    let mut prev_ts = Instant::now();
    let mut tick = 0u64;

    loop {
        tick += 1;
        let rtt = probe_tcp_rtt_ms(host, 443, 600);
        if rtt_history.len() >= 52 {
            rtt_history.pop_front();
        }
        rtt_history.push_back(rtt.unwrap_or(f64::NAN));

        let cur_dev = read_net_dev(&iface);
        let dt = prev_ts.elapsed().as_secs_f64().max(0.1);
        let rx_mbps = (cur_dev.rx_bytes.saturating_sub(prev_dev.rx_bytes) as f64 * 8.0) / (dt * 1_000_000.0);
        let tx_mbps = (cur_dev.tx_bytes.saturating_sub(prev_dev.tx_bytes) as f64 * 8.0) / (dt * 1_000_000.0);
        let rx_pps = (cur_dev.rx_packets.saturating_sub(prev_dev.rx_packets) as f64 / dt) as u64;
        let tx_pps = (cur_dev.tx_packets.saturating_sub(prev_dev.tx_packets) as f64 / dt) as u64;
        prev_dev = cur_dev;
        prev_ts = Instant::now();

        let frame = render_dashboard_frame(
            host,
            &iface,
            rx_mbps,
            tx_mbps,
            rx_pps,
            tx_pps,
            &rtt_history,
            rtt,
            tick,
        );
        // Atomic single-write home + clear-to-EOL per line
        let mut atomic_buf = String::with_capacity(frame.len() + 256);
        atomic_buf.push_str("\x1b[H");
        for line in frame.lines() {
            atomic_buf.push_str(line);
            atomic_buf.push_str("\x1b[K\n");
        }
        atomic_buf.push_str(&format!(
            "  \x1b[90mНажмите Ctrl+C для выхода | обновление каждые {} мс\x1b[0m\x1b[K\x1b[J\n",
            interval_ms
        ));
        print!("{}", atomic_buf);
        let _ = io::stdout().flush();

        std::thread::sleep(Duration::from_millis(interval_ms.max(250)));
    }
}

pub fn cli(args: &[String]) -> i32 {
    let once = args.iter().any(|a| a == "--once");
    let positional: Vec<&str> = args
        .iter()
        .filter(|a| !a.starts_with("--"))
        .map(|s| s.as_str())
        .collect();
    let host = positional.first().copied().unwrap_or("1.1.1.1");
    let interval_ms = positional
        .get(1)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(1000);
    run_dashboard(host, interval_ms, once)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_net_dev_and_sparkline() {
        let sample = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
  eth0: 1000000    1200    0    0    0     0          0         0  2000000    1500    0    0    0     0       0          0
";
        let dev = parse_proc_net_dev(sample, "eth0").expect("eth0 parsed");
        assert_eq!(dev.rx_bytes, 1_000_000);
        assert_eq!(dev.tx_packets, 1500);

        let mut hist = VecDeque::new();
        hist.push_back(10.0);
        hist.push_back(50.0);
        hist.push_back(100.0);
        let s = render_sparkline(&hist);
        assert!(s.contains('█'));
    }
}
