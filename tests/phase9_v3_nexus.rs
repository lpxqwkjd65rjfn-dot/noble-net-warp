use noble_net::{cli, dash, frontier_echelon3, metrics, mtu, redteam, sys, theme, tui};
use std::collections::VecDeque;
use std::f64::consts::PI;

#[test]
fn integration_theme_system_and_braille_rendering() {
    let caps_true = theme::TerminalCaps {
        color_depth: theme::ColorDepth::TrueColor,
        utf8: true,
        width: 84,
    };
    for kind in [
        theme::ThemeKind::Nord,
        theme::ThemeKind::Catppuccin,
        theme::ThemeKind::Cyber,
    ] {
        let t = theme::Theme::build(kind, caps_true);
        let top = theme::box_top("TEST", 84, &t);
        let row = theme::box_row_2col("Левая колонка", "Правая колонка", 84, &t);
        let bot = theme::box_bottom(84, &t);
        assert_eq!(theme::visible_width(&top), 84);
        assert_eq!(theme::visible_width(&row), 84);
        assert_eq!(theme::visible_width(&bot), 84);
    }

    // Mono / NO_COLOR / ASCII safety
    let caps_mono = theme::TerminalCaps {
        color_depth: theme::ColorDepth::None,
        utf8: false,
        width: 80,
    };
    let t_mono = theme::Theme::build(theme::ThemeKind::Mono, caps_mono);
    let rendered = theme::box_row("Safe SSH ASCII", 80, &t_mono);
    assert!(!rendered.contains('\x1b'));
    assert_eq!(theme::visible_width(&rendered), 80);

    // TUI screen renders cleanly
    let menu = tui::render_menu_screen();
    assert!(menu.contains("AETHER-NEXUS"));
    assert!(menu.contains("ЭШЕЛОНЫ I, II И III"));

    // Dashboard frame renders Braille + Health Score
    let mut hist = VecDeque::new();
    for v in [12.0, 18.0, 45.0, 22.0, 30.0, 15.0] {
        hist.push_back(v);
    }
    let frame = dash::render_dashboard_frame("1.1.1.1", "eth0", 12.5, 8.4, 900, 750, &hist, Some(15.0), 1);
    assert!(frame.contains("LIVE DASHBOARD"));
    assert!(frame.contains("Braille"));
    assert!(frame.contains("Health:"));
}

#[test]
fn integration_echelon3_all_5_beyond_horizon_engines() {
    // 11. Quantum Annealing
    let qa = frontier_echelon3::run_quantum_annealing(220, 2026);
    assert!(qa.quantum_energy <= qa.greedy_energy);
    assert_eq!(qa.optimal.mtu_value(), 1360);

    // 12. DFT Spectral Cloak
    let periodic: Vec<f64> = (0..64)
        .map(|i| 120.0 + 48.0 * (2.0 * PI * (i as f64) / 8.0).sin())
        .collect();
    let sc = frontier_echelon3::run_spectral_cloak(&periodic, 18.0, 2026);
    assert!(sc.cloaked_flatness > sc.initial_flatness);
    assert!(sc.cloaked_papr < sc.initial_papr);

    // 13. 1024-bit Hyperdimensional Computing Brain
    let dpi = frontier_echelon3::classify_telemetry_hdc(&frontier_echelon3::TelemetrySample {
        rtt_ms: 142.0,
        jitter_ms: 17.0,
        drop_rate: 0.04,
        entropy_bits: 7.97,
        cpu_ratio: 0.30,
        syn_recv_ratio: 0.05,
    });
    assert_eq!(dpi.verdict, frontier_echelon3::HdcVerdict::DpiActiveProbeAnomaly);
    assert!(dpi.confidence_sim > 0.65);

    // 14. RK4 Lorenz Chaos Chronos Weaver
    let cw = frontier_echelon3::weave_chronos_schedule(b"test-psk", 2026, 24);
    assert!(cw.lyapunov_exponent > 0.2);
    assert_eq!(cw.delays_ms.len(), 24);

    // 15. Bayesian Neural Autopilot
    let plan = frontier_echelon3::run_neural_autopilot_analysis();
    assert!(plan.health_score <= 100);
    assert_eq!(plan.ranked_arms.len(), 5);
    assert!(plan.rollback_safe);
}

#[test]
fn integration_v3_upgraded_subsystems_and_cli_dispatch() {
    // Health score + virtualization
    let snap = sys::collect_snapshot();
    let health = sys::compute_health_score(&snap);
    assert!(health.total <= 100);
    assert!(!health.virt_env.is_empty());

    // New QUIC/HTTP3 and AmneziaWG MTU calculations
    let quic = mtu::calculate_mtu(1500, "quic-http3");
    assert_eq!(quic.recommended_mtu, 1420);
    let awg = mtu::calculate_mtu(1500, "amneziawg");
    assert_eq!(awg.recommended_mtu, 1408);

    // New RedTeam Chi-Squared & Autocorrelation
    let flat_bytes: Vec<u8> = (0..=255u8).cycle().take(1024).collect();
    assert!(redteam::chi_squared_uniformity(&flat_bytes) < 1e-6);
    let ac = redteam::lag1_autocorrelation(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
    assert!(ac > 0.5);

    // Prometheus v3 metrics
    let prom = metrics::render_prometheus_metrics();
    assert!(prom.contains("noble_net_health_score "));
    assert!(prom.contains("noble_net_frontier_engines_total 20"));

    // CLI routing for new v3 commands
    assert_eq!(cli::dispatch(&["--theme".into(), "mono".into(), "status".into(), "--json".into()]), 0);
    assert_eq!(cli::dispatch(&["omega-frontier".into(), "quantum-anneal".into()]), 0);
    assert_eq!(cli::dispatch(&["autopilot".into()]), 0);
}
