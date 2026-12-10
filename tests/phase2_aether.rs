use noble_net::aether::{
    self, AetherEngine, AetherProfile, RaceCandidateResult,
};

#[test]
fn integration_aether_profiles_and_engine_parsing() {
    assert_eq!(AetherEngine::parse("aether-cake"), Some(AetherEngine::Cake));
    assert_eq!(AetherEngine::parse("fq"), Some(AetherEngine::Fq));
    assert_eq!(AetherEngine::parse("fq_codel"), Some(AetherEngine::FqCodel));
    assert_eq!(AetherEngine::parse("aether-sysctl"), Some(AetherEngine::SysctlOnly));
    assert_eq!(AetherEngine::parse("invalid"), None);

    let gaming = AetherProfile::parse("gaming").expect("gaming profile");
    let params = gaming.sysctl_params();
    assert!(params.iter().any(|(k, v)| *k == "net.ipv4.tcp_notsent_lowat" && *v == "16384"));
    assert!(params.iter().any(|(k, v)| *k == "net.core.busy_poll" && *v == "50"));

    let weak = AetherProfile::parse("weak-vps").expect("weak-vps profile");
    assert_eq!(weak.preferred_engine(), AetherEngine::FqCodel);
    assert!(weak.sysctl_params().iter().any(|(k, v)| *k == "net.core.busy_poll" && *v == "0"));
}

#[test]
fn integration_aether_route_and_ss_ti_servo() {
    let route = "\
Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT
eth0\t00000000\t0100A8C0\t0003\t0\t0\t50\t00000000\t0\t0\t0
wg0\t0000000A\t00000000\t0001\t0\t0\t10\t00FFFFFF\t0\t0\t0
";
    assert_eq!(aether::parse_default_iface_from_proc_route(route).as_deref(), Some("eth0"));

    let ss_out = "ESTAB 0 0 1.1.1.1:443 2.2.2.2:12345\n\t bbr rtt:42.5/2.0\n\t bbr rtt:58.0/4.0\n";
    let rtts = aether::parse_ss_ti_rtts(ss_out);
    assert_eq!(rtts.len(), 2);
    assert_eq!(aether::choose_notsent_lowat(50.25), 32_768);
}

#[test]
fn integration_aether_auto_race_tiebreak_and_systemd_unit() {
    let candidates = vec![
        RaceCandidateResult { engine: AetherEngine::Fq, p50_ms: 20.0, p95_ms: 30.0, jitter_ms: 2.5, loss_pct: 0.0 },
        RaceCandidateResult { engine: AetherEngine::Cake, p50_ms: 21.0, p95_ms: 30.0, jitter_ms: 1.1, loss_pct: 0.0 },
        RaceCandidateResult { engine: AetherEngine::FqCodel, p50_ms: 15.0, p95_ms: 19.0, jitter_ms: 0.5, loss_pct: 60.0 },
    ];
    let winner = aether::pick_race_winner(&candidates).expect("valid winner");
    // Ties on p95 (30.0), Cake wins by lower jitter (1.1 < 2.5); FqCodel rejected for 60% loss
    assert_eq!(winner.engine, AetherEngine::Cake);

    let unit = aether::render_systemd_unit("/usr/local/bin/noble-net", 30);
    assert!(unit.contains("ExecStart=/usr/local/bin/noble-net aether-q daemon run 30"));
    assert!(unit.contains("Nice=19"));
    assert!(unit.contains("MemoryMax=32M"));
}
