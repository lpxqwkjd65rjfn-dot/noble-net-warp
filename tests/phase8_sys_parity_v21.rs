use noble_net::{dns, irq, zram};

#[test]
fn integration_dns_zram_irq_complete_parity() {
    // 1. omega-dns presets + custom IPv4/IPv6 + validation
    let res = dns::apply_dns(dns::DnsProfile::Cloudflare, true, true).expect("dns dry-run");
    assert!(res.contains("[DRY-RUN]"));
    assert!(dns::render_resolved_dropin(dns::DnsProfile::Quad9, true).contains("9.9.9.9#dns.quad9.net"));
    assert!(dns::render_resolv_conf(dns::DnsProfile::RuSafe).contains("77.88.8.8"));

    let custom = dns::apply_custom_dns(
        &["94.140.14.14".into(), "94.140.15.15".into()],
        Some("dns.adguard-dns.com"),
        true,
    )
    .expect("custom dns dry-run");
    assert!(custom.contains("94.140.14.14"));
    assert!(dns::apply_custom_dns(&["bad_ip".into()], None, true).is_err());

    // 2. omega-zram dry-run & sizing
    let zres = zram::apply_zram(None, true).expect("zram dry-run");
    assert!(zres.contains("/dev/zram0"));
    assert_eq!(zram::recommended_zram_mb(1024), 512);

    // 3. omega-irq dry-run & hex bitmasks
    let ires = irq::apply_rps_xps("lo", true).expect("irq dry-run");
    assert!(ires.contains("[DRY-RUN]"));
    assert_eq!(irq::compute_cpu_mask(4), "f");
    assert_eq!(irq::compute_cpu_mask(8), "ff");
}
