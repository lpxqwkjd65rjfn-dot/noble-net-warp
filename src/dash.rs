//! omega-dash (v1.2.0):
//! Zero-dependency `btop`-style real-time terminal dashboard for VPS telemetry:
//! Unicode ping sparklines, /proc/net/dev RX/TX Mbps & PPS, /proc/net/softnet_stat drops,
//! active TCP/Xray socket states, PHANTOM-NOISE CPU gate, and live degradation alerts.

use crate::{aether, cascade, mtu, noise, ping, stealth, sys, xdp, VERSION};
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
    let clamped = ratio.max(0.0).min(1.0);
    let filled = (clamped * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    let color = if clamped >= 0.85 {
        "\x1b[31m"
    } else if clamped >= 0.65 {
        "\x1b[33m"
    } else {
        "\x1b[32m"
    };
    format!("{}{}\x1b[90m{}\x1b[0m", color, "█".repeat(filled), "░".repeat(empty))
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
    let snap = sys::collect_snapshot();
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
        "\x1b[31mPAUSED\x1b[0m"
    } else if load_pct >= gate_limit * 0.75 {
        "\x1b[33mTHROTTLED\x1b[0m"
    } else {
        "\x1b[32mOPEN\x1b[0m"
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
    let alerts = build_alerts(&snap, sn_drop, last_rtt, browser_tls);

    let mut out = String::with_capacity(2048);
    out.push_str(&format!(
        "\x1b[1;36m╔══════════════════════════════════════════════════════════════════════════╗\x1b[0m\n\
\x1b[1;36m║  NOBLE-NET v{} LIVE DASHBOARD (btop-mode)   Host: {:<18}  ║\x1b[0m\n\
\x1b[1;36m╚══════════════════════════════════════════════════════════════════════════╝\x1b[0m\n",
        VERSION,
        &snap.hostname[..snap.hostname.len().min(18)]
    ));
    out.push_str(&format!(
        "  Ядро: Linux {:<22} | Uptime: {:<12} | Tick: #{}\n",
        &snap.kernel[..snap.kernel.len().min(22)],
        uptime,
        tick
    ));
    out.push_str(&format!(
        "  CPU Load : [{}] {:.2} / {} ядер   (NOISE CPU-Gate: {})\n",
        render_bar(cpu_ratio, 20),
        snap.load_1m,
        snap.cpu_cores,
        cpu_gate
    ));
    out.push_str(&format!(
        "  RAM Used : [{}] {} / {} МБ (свободно {} МБ)\n\n",
        render_bar(ram_ratio, 20),
        ram_used,
        snap.mem_total_mb,
        snap.mem_avail_mb
    ));

    out.push_str("\x1b[1;33m[ СЕТЬ, ТРАФИК И ЗАДЕРЖКА ]\x1b[0m\n");
    out.push_str(&format!(
        "  Интерфейс: {:<10} | TCP CC: {:<8} | Qdisc: {}\n",
        iface, snap.tcp_cc, qdisc
    ));
    out.push_str(&format!(
        "  Поток    : RX \x1b[32m{:>6.2} Мбит/с\x1b[0m ({:>6} pps) | TX \x1b[36m{:>6.2} Мбит/с\x1b[0m ({:>6} pps)\n",
        rx_mbps, rx_pps, tx_mbps, tx_pps
    ));
    out.push_str(&format!(
        "  RTT ({}): {:<10} | График: \x1b[36m{}\x1b[0m\n",
        host, rtt_str, spark
    ));
    out.push_str(&format!(
        "  softnet  : {} ядер | dropped={} | time_squeeze={}\n",
        sn_cores,
        if sn_drop > 0 { format!("\x1b[31m{}\x1b[0m", sn_drop) } else { "0".into() },
        sn_squeeze
    ));
    out.push_str(&format!(
        "  TCP сокет: ESTABLISHED={} | LISTEN={} | TIME_WAIT={} | SYN_RECV={}\n\n",
        tcp_states.established, tcp_states.listen, tcp_states.time_wait, tcp_states.syn_recv
    ));

    out.push_str("\x1b[1;35m[ ЩИТЫ, ДЕМОНЫ И STEALTH-СТЕК ]\x1b[0m\n");
    out.push_str(&format!(
        "  AETHER-Q : {:<14} | PHANTOM-NOISE: {:<14} (профиль: {})\n",
        badge(aether_on),
        badge(noise_on),
        noise_cfg.profile.as_str()
    ));
    out.push_str(&format!(
        "  Hygiene  : {:<14} | MSS Clamp    : {:<14} | BoringSSL: {}\n",
        badge(hygiene_on),
        badge(mss_on),
        badge(browser_tls)
    ));
    out.push_str(&format!(
        "  XDP Shield: {:<13} | CASCADE Auto : {}\n\n",
        badge(xdp_on),
        badge(cascade_on)
    ));

    out.push_str("\x1b[1;31m[ ЖИВЫЕ АЛЕРТЫ ДЕГРАДАЦИИ ]\x1b[0m\n");
    if alerts.is_empty() {
        out.push_str("  \x1b[32m✓ Аномалий и деградации не обнаружено.\x1b[0m\n");
    } else {
        for a in &alerts {
            out.push_str(&format!("  \x1b[33m!\x1b[0m {}\n", a));
        }
    }
    out
}

fn badge(on: bool) -> &'static str {
    if on {
        "\x1b[32mON\x1b[0m"
    } else {
        "\x1b[90mOFF\x1b[0m"
    }
}

pub fn run_dashboard(host: &str, interval_ms: u64, once: bool) -> i32 {
    let iface = aether::detect_default_iface().unwrap_or_else(|| "eth0".into());
    let mut rtt_history: VecDeque<f64> = VecDeque::with_capacity(32);

    if once {
        let rtt = probe_tcp_rtt_ms(host, 443, 600);
        if let Some(v) = rtt {
            rtt_history.push_back(v);
        }
        let frame = render_dashboard_frame(host, &iface, 0.0, 0.0, 0, 0, &rtt_history, rtt, 1);
        print!("{}", frame);
        return 0;
    }

    // Live alternate-screen loop (Ctrl+C exits cleanly)
    print!("\x1b[?1049h\x1b[?25l");
    let _ = io::stdout().flush();

    let mut prev_dev = read_net_dev(&iface);
    let mut prev_ts = Instant::now();
    let mut tick = 0u64;

    loop {
        tick += 1;
        let rtt = probe_tcp_rtt_ms(host, 443, 600);
        if rtt_history.len() >= 30 {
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
        print!("\x1b[2J\x1b[H{}\n  \x1b[90mНажмите Ctrl+C для выхода | обновление каждые {} мс\x1b[0m\n", frame, interval_ms);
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
