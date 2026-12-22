//! metrics (Rust Core — Phase 4 + v4.0.0 Singularity):
//! Zero-dependency Prometheus / OpenMetrics renderer and loopback HTTP/1.1 exporter (`127.0.0.1:9188`).

use crate::{aether, cascade, dash, mtu, noise, ping, stealth, sys, sysctl_tune, xdp, VERSION};
use std::io::{Read, Write};
use std::net::TcpListener;

pub fn render_prometheus_metrics() -> String {
    let snap = sys::collect_snapshot();
    let iface = aether::detect_default_iface().unwrap_or_else(|| "eth0".into());
    let sn = ping::read_softnet_summary();
    let tcp_states = dash::read_tcp_states();
    let aether_active = if aether::is_daemon_active() { 1 } else { 0 };
    let noise_active = if noise::is_daemon_active() { 1 } else { 0 };
    let browser_tls = if noise::detect_tls_backend().is_browser_grade() { 1 } else { 0 };
    let hygiene = if stealth::is_hygiene_shield_active() { 1 } else { 0 };
    let mss = if mtu::is_mss_clamp_active() { 1 } else { 0 };
    let sysctl_ok = if sysctl_tune::is_profile_installed() { 1 } else { 0 };
    let xdp_active = if xdp::is_xdp_attached_on(&iface) { 1 } else { 0 };
    let cascade_active = if cascade::is_daemon_active() { 1 } else { 0 };

    let mut out = String::with_capacity(1792);
    out.push_str("# HELP noble_net_info Build metadata for noble-net Rust Core.\n");
    out.push_str("# TYPE noble_net_info gauge\n");
    out.push_str(&format!("noble_net_info{{version=\"{}\"}} 1\n", VERSION));

    out.push_str("# HELP vps_load_1m 1-minute Linux load average.\n");
    out.push_str("# TYPE vps_load_1m gauge\n");
    out.push_str(&format!("vps_load_1m {:.3}\n", snap.load_1m));

    out.push_str("# HELP vps_cpu_cores Number of available logical CPU cores.\n");
    out.push_str("# TYPE vps_cpu_cores gauge\n");
    out.push_str(&format!("vps_cpu_cores {}\n", snap.cpu_cores));

    out.push_str("# HELP vps_mem_avail_mb Available RAM in MiB.\n");
    out.push_str("# TYPE vps_mem_avail_mb gauge\n");
    out.push_str(&format!("vps_mem_avail_mb {}\n", snap.mem_avail_mb));

    out.push_str("# HELP vps_aether_q_active 1 if AETHER-Q systemd servo daemon is active.\n");
    out.push_str("# TYPE vps_aether_q_active gauge\n");
    out.push_str(&format!("vps_aether_q_active {}\n", aether_active));

    out.push_str("# HELP vps_phantom_noise_active 1 if PHANTOM-NOISE daemon is active.\n");
    out.push_str("# TYPE vps_phantom_noise_active gauge\n");
    out.push_str(&format!("vps_phantom_noise_active {}\n", noise_active));

    out.push_str("# HELP vps_phantom_noise_browser_tls 1 if BoringSSL curl-impersonate is active.\n");
    out.push_str("# TYPE vps_phantom_noise_browser_tls gauge\n");
    out.push_str(&format!("vps_phantom_noise_browser_tls {}\n", browser_tls));

    out.push_str("# HELP vps_cloud_hygiene_shield_active 1 if nftables Cloud Hygiene Shield is active.\n");
    out.push_str("# TYPE vps_cloud_hygiene_shield_active gauge\n");
    out.push_str(&format!("vps_cloud_hygiene_shield_active {}\n", hygiene));

    out.push_str("# HELP vps_nft_mss_clamp_active 1 if nftables MSS clamping is active.\n");
    out.push_str("# TYPE vps_nft_mss_clamp_active gauge\n");
    out.push_str(&format!("vps_nft_mss_clamp_active {}\n", mss));

    out.push_str("# HELP vps_sysctl_profile_installed 1 if /etc/sysctl.d/99-noble-net.conf exists.\n");
    out.push_str("# TYPE vps_sysctl_profile_installed gauge\n");
    out.push_str(&format!("vps_sysctl_profile_installed {}\n", sysctl_ok));

    out.push_str("# HELP vps_xdp_shield_active 1 if eBPF/XDP shield is attached to default interface.\n");
    out.push_str("# TYPE vps_xdp_shield_active gauge\n");
    out.push_str(&format!("vps_xdp_shield_active {}\n", xdp_active));

    out.push_str("# HELP vps_cascade_daemon_active 1 if OMEGA-CASCADE failover daemon is active.\n");
    out.push_str("# TYPE vps_cascade_daemon_active gauge\n");
    out.push_str(&format!("vps_cascade_daemon_active {}\n", cascade_active));

    out.push_str("# HELP vps_tcp_established_sockets Active ESTABLISHED TCP sockets.\n");
    out.push_str("# TYPE vps_tcp_established_sockets gauge\n");
    out.push_str(&format!("vps_tcp_established_sockets {}\n", tcp_states.established));

    if let Some(s) = sn {
        out.push_str("# HELP vps_softnet_processed_total Total packets processed in softnet_stat.\n");
        out.push_str("# TYPE vps_softnet_processed_total counter\n");
        out.push_str(&format!("vps_softnet_processed_total {}\n", s.total_processed));

        out.push_str("# HELP vps_softnet_dropped_total Total packets dropped in softnet_stat.\n");
        out.push_str("# TYPE vps_softnet_dropped_total counter\n");
        out.push_str(&format!("vps_softnet_dropped_total {}\n", s.total_dropped));

        out.push_str("# HELP vps_softnet_time_squeeze_total Total time_squeeze events in softnet_stat.\n");
        out.push_str("# TYPE vps_softnet_time_squeeze_total counter\n");
        out.push_str(&format!("vps_softnet_time_squeeze_total {}\n", s.total_time_squeeze));
    }

    let health = sys::compute_health_score(&snap);
    out.push_str("# HELP noble_net_health_score Composite VPS health score (0-100).\n");
    out.push_str("# TYPE noble_net_health_score gauge\n");
    out.push_str(&format!("noble_net_health_score {}\n", health.total));

    out.push_str("# HELP noble_net_frontier_engines_total Total Frontier Lab engines across Echelons I-IV.\n");
    out.push_str("# TYPE noble_net_frontier_engines_total gauge\n");
    out.push_str("noble_net_frontier_engines_total 20\n");

    out.push_str("# HELP noble_net_ai_autoapply_ready 1 when embedded 12->16->8 MLP AI Auto-Apply engine is available.\n");
    out.push_str("# TYPE noble_net_ai_autoapply_ready gauge\n");
    out.push_str("noble_net_ai_autoapply_ready 1\n");

    out
}

pub fn format_http_response(status: &str, content_type: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        content_type,
        body.len(),
        body
    )
}

pub fn serve_http(bind_addr: &str) -> Result<(), String> {
    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| format!("Не удалось открыть порт {}: {}", bind_addr, e))?;
    println!(
        "\x1b[32m[OK]\x1b[0m Prometheus HTTP-экспортёр запущен на http://{}/metrics (Ctrl+C для выхода)",
        bind_addr
    );
    for stream in listener.incoming().flatten() {
        let mut s = stream;
        let mut buf = [0u8; 1024];
        let n = s.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let first_line = req.lines().next().unwrap_or("");
        let resp = if first_line.starts_with("GET /healthz") {
            format_http_response("200 OK", "text/plain; charset=utf-8", "ok\n")
        } else if first_line.starts_with("GET /metrics") || first_line.starts_with("GET / ") {
            let body = render_prometheus_metrics();
            format_http_response("200 OK", "text/plain; version=0.0.4; charset=utf-8", &body)
        } else {
            format_http_response("404 Not Found", "text/plain; charset=utf-8", "not found\n")
        };
        let _ = s.write_all(resp.as_bytes());
    }
    Ok(())
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("print") | None => {
            print!("{}", render_prometheus_metrics());
            0
        }
        Some("serve") => {
            let addr = args.get(1).map(|s| s.as_str()).unwrap_or("127.0.0.1:9188");
            match serve_http(addr) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        _ => {
            println!("Использование: noble-net metrics <print | serve [127.0.0.1:9188]>");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_prometheus_metrics_and_http() {
        let m = render_prometheus_metrics();
        assert!(m.contains("noble_net_info{version="));
        assert!(m.contains("vps_aether_q_active "));
        assert!(m.contains("vps_phantom_noise_browser_tls "));
        assert!(m.contains("vps_xdp_shield_active "));
        assert!(m.contains("vps_cascade_daemon_active "));
        assert!(m.contains("vps_tcp_established_sockets "));
        assert!(m.contains("noble_net_frontier_engines_total 20"));
        assert!(m.contains("noble_net_ai_autoapply_ready 1"));
        let resp = format_http_response("200 OK", "text/plain", "ok\n");
        assert!(resp.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(resp.ends_with("\r\n\r\nok\n"));
    }
}
