use noble_net::{ai_autoapply, cli, frontier_echelon4, metrics, theme, tui};
use std::f64::consts::PI;

#[test]
fn integration_v4_tokyo_theme_and_tui_ux() {
    let caps = theme::TerminalCaps {
        color_depth: theme::ColorDepth::TrueColor,
        utf8: true,
        width: 86,
    };
    let tokyo = theme::Theme::build(theme::ThemeKind::Tokyo, caps);
    assert_eq!(tokyo.kind.as_str(), "tokyo");
    assert!(tokyo.primary.contains("122;162;247"));

    let top = theme::box_top("SINGULARITY", 86, &tokyo);
    let row = theme::box_row_2col("AI Auto-Apply", "Global Audit", 86, &tokyo);
    let bot = theme::box_bottom(86, &tokyo);
    assert_eq!(theme::visible_width(&top), 86);
    assert_eq!(theme::visible_width(&row), 86);
    assert_eq!(theme::visible_width(&bot), 86);

    // Cycle through all 5 themes
    let mut k = theme::ThemeKind::Nord;
    let mut visited = Vec::new();
    for _ in 0..5 {
        visited.push(k.as_str());
        k = k.next();
    }
    assert_eq!(visited, vec!["nord", "tokyo", "catppuccin", "cyber", "mono"]);
    assert_eq!(k, theme::ThemeKind::Nord);

    let menu = tui::render_menu_screen();
    assert!(menu.contains("SINGULARITY"));
    assert!(menu.contains("AI Auto-Apply"));
    assert!(menu.contains("20 ДВИЖКОВ"));
}

#[test]
fn integration_echelon4_all_5_singularity_engines() {
    // 16. Persistent Homology TDA on a circular loop
    let loop_pts: Vec<(f64, f64)> = (0..16)
        .map(|i| {
            let a = 2.0 * PI * (i as f64) / 16.0;
            (a.cos(), a.sin())
        })
        .collect();
    let tda = frontier_echelon4::run_tensor_tda(&loop_pts);
    assert_eq!(tda.points, 16);
    assert!(tda.max_betti1_cycles >= 1);
    assert!(tda.cyclic_anomaly_detected);

    // 17. Echo State Network Reservoir Computing
    let rtt_series: Vec<f64> = (0..48)
        .map(|i| 28.0 + 7.5 * (i as f64 * 0.35).sin() + 2.0 * (i as f64 * 0.13).cos())
        .collect();
    let esn = frontier_echelon4::run_reservoir_esn(&rtt_series, 2026);
    assert!(esn.spectral_radius > 0.7 && esn.spectral_radius < 1.0);
    assert!(esn.train_mse.is_finite());
    assert!(esn.next_rtt_prediction_ms.is_finite() && esn.next_rtt_prediction_ms > 0.0);

    // 18. Fisher-Rao Information Geometry Natural Gradient
    let ig = frontier_echelon4::run_info_geom_natural_grad(42.0, 8.0, 18.0, 3.0, 40);
    assert!(ig.final_fisher_rao_dist < ig.initial_fisher_rao_dist * 0.25);

    // 19. Zero-Knowledge Schnorr Sigma Protocol
    let zk = frontier_echelon4::prove_and_verify_zk_knock(b"noble-v4-secret-key", 2026);
    assert!(zk.verified);
    assert!(zk.wrong_epoch_rejected);

    // 20. Adversarial Coevolution Red-Blue Swarm
    let swarm = frontier_echelon4::run_coevolutionary_arms_race(24, 2026);
    assert_eq!(swarm.generations, 24);
    assert!(swarm.final_blue_survival > 0.5);
}

#[test]
fn integration_ai_autoapply_benchmark_mlp_and_global_audit() {
    let plan = ai_autoapply::build_ai_auto_apply_plan();
    assert!(plan.benchmark.health.total <= 100);
    assert_eq!(plan.benchmark.features.len(), 12);
    for &f in &plan.benchmark.features {
        assert!(f.is_finite() && (0.0..=1.0).contains(&f));
    }

    let probs = ai_autoapply::neural_infer_actions(&plan.benchmark.features);
    assert_eq!(probs.len(), 8);
    for &p in &probs {
        assert!(p.is_finite() && (0.0..=1.0).contains(&p));
    }
    assert_eq!(plan.decisions.len(), 8);

    // Dry-run CLI must succeed cleanly without requiring root
    assert_eq!(
        cli::dispatch(&["auto-apply".into(), "--dry-run".into()]),
        0
    );

    // Global self-audit across all 20 Frontier engines + core subsystems
    assert_eq!(ai_autoapply::run_global_self_audit(), 0);

    // CLI audit and echelon4 commands
    assert_eq!(cli::dispatch(&["audit".into()]), 0);
    assert_eq!(cli::dispatch(&["echelon4".into(), "demo-echelon4".into()]), 0);
    assert_eq!(
        cli::dispatch(&["--theme".into(), "tokyo".into(), "status".into(), "--json".into()]),
        0
    );

    // Prometheus v4 metrics
    let prom = metrics::render_prometheus_metrics();
    assert!(prom.contains("noble_net_frontier_engines_total 20"));
    assert!(prom.contains("noble_net_ai_autoapply_ready 1"));
}
