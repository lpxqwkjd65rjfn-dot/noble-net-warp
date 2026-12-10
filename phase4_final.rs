use noble_net::{metrics, sysctl_tune, turbo, VERSION};

#[test]
fn integration_sysctl_profiles_and_conf_rendering() {
    assert_eq!(sysctl_tune::SysctlProfile::recommend_for_ram(512), sysctl_tune::SysctlProfile::LowMem);
    assert_eq!(sysctl_tune::SysctlProfile::recommend_for_ram(2048), sysctl_tune::SysctlProfile::Balanced);
    assert_eq!(sysctl_tune::SysctlProfile::recommend_for_ram(8192), sysctl_tune::SysctlProfile::Aggressive);

    let conf = sysctl_tune::render_sysctl_conf(sysctl_tune::SysctlProfile::Aggressive, true);
    assert!(conf.contains("net.ipv4.tcp_congestion_control = bbr"));
    assert!(conf.contains("net.core.rmem_max = 67108864"));
    assert!(conf.contains("net.ipv4.tcp_fastopen = 3"));
}

#[test]
fn integration_prometheus_metrics_and_turbo_dry_run() {
    let text = metrics::render_prometheus_metrics();
    let expected = format!("noble_net_info{{version=\"{}\"}} 1", VERSION);
    assert!(text.contains(&expected));
    assert!(text.contains("vps_sysctl_profile_installed "));
    assert!(text.contains("vps_cloud_hygiene_shield_active "));
    assert!(text.contains("vps_nft_mss_clamp_active "));

    let code = turbo::run_omega_turbo("balanced", "1.1.1.1", true);
    assert_eq!(code, 0);
}
