use noble_net::{json, mtu, ping, stealth, sys};

#[test]
fn integration_xray_linter_detects_all_anti_dpi_issues() {
    let raw = r#"
    {
      // legacy xray config
      "log": { "access": "/var/log/xray/access.log" },
      "inbounds": [{
        "port": 443,
        "protocol": "vless",
        "streamSettings": {
          "network": "xhttp",
          "xhttpSettings": { "xPaddingPlacement": "query" }
        }
      }],
      "outbounds": [{
        "protocol": "freedom",
        "settings": { "fragment": { "packets": "tlshello" } }
      }],
      "routing": { "rules": [] }
    }
    "#;
    let parsed = json::parse(raw).expect("JSONC should parse");
    let report = stealth::lint_xray_config(&parsed);
    assert!(report.score <= 30, "Expected low score, got {}", report.score);
    assert!(report.findings.len() >= 5);
}

#[test]
fn integration_xray_linter_passes_2026_hardened_config() {
    let raw = r#"
    {
      "log": { "access": "none" },
      "inbounds": [{
        "port": 443,
        "protocol": "vless",
        "streamSettings": {
          "network": "xhttp",
          "security": "reality",
          "xhttpSettings": { "xPaddingPlacement": "cookie" },
          "finalmask": { "tcp": [{ "type": "chimera" }] }
        }
      }],
      "routing": {
        "rules": [
          { "type": "field", "protocol": ["bittorrent"], "outboundTag": "block" },
          { "type": "field", "ip": ["169.254.169.254/32", "geoip:private"], "outboundTag": "block" }
        ]
      }
    }
    "#;
    let parsed = json::parse(raw).expect("valid JSON");
    let report = stealth::lint_xray_config(&parsed);
    assert_eq!(report.score, 100);
    assert!(report.findings.is_empty());
}

#[test]
fn integration_mtu_and_softnet_and_killswitch() {
    let calc = mtu::calculate_mtu(1500, "wireguard");
    assert_eq!(calc.recommended_mtu, 1440);
    assert_eq!(calc.tcp_mss_v4, 1400);

    let sn = ping::parse_softnet_stat("00000010 00000001 00000005\n");
    assert_eq!(sn.total_processed, 16);
    assert_eq!(sn.total_dropped, 1);
    assert_eq!(sn.total_time_squeeze, 5);

    let ks = stealth::render_killswitch_template("198.51.100.7");
    assert!(ks.contains("ip daddr 198.51.100.7 tcp dport 443 accept"));

    let snap = sys::collect_snapshot();
    assert!(snap.cpu_cores >= 1);
}
