use noble_net::{cascade, dash, xdp, VERSION};
use std::collections::VecDeque;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

fn tmp_dir(prefix: &str) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = format!("/tmp/{}_{}", prefix, ts);
    let _ = fs::create_dir_all(&p);
    p
}

#[test]
fn cascade_atomic_xray_patch_and_rollback() {
    let dir = tmp_dir("noble_cascade_test");
    let xray_path = format!("{}/config.json", dir);
    let sample_xray = r#"{
  "inbounds": [{"port": 443, "protocol": "vless"}],
  "outbounds": [
    {"tag": "exit-de-primary", "protocol": "vless"},
    {"tag": "exit-nl-backup", "protocol": "vless"},
    {"tag": "block", "protocol": "blackhole"}
  ],
  "routing": {
    "rules": [
      {"type": "field", "protocol": ["bittorrent"], "outboundTag": "block"},
      {"type": "field", "network": "tcp,udp", "outboundTag": "exit-de-primary"}
    ]
  }
}"#;
    fs::write(&xray_path, sample_xray).expect("write xray sample");

    let tags = vec!["exit-de-primary".to_string(), "exit-nl-backup".to_string()];

    // Dry-run does not modify file
    let dry = cascade::patch_xray_routing_tag(&xray_path, &tags, "exit-nl-backup", true)
        .expect("dry-run ok");
    assert_eq!(dry, 1);
    assert!(fs::read_to_string(&xray_path).unwrap().contains("exit-de-primary"));

    // Live atomic patch updates routing rule and creates backup
    let patched = cascade::patch_xray_routing_tag(&xray_path, &tags, "exit-nl-backup", false)
        .expect("patch ok");
    assert_eq!(patched, 1);
    let after = fs::read_to_string(&xray_path).unwrap();
    assert!(after.contains("exit-nl-backup"));
    assert!(after.contains("\"outboundTag\":\"block\""));

    // Rollback restores original config
    cascade::rollback_xray_config(&xray_path).expect("rollback ok");
    let restored = fs::read_to_string(&xray_path).unwrap();
    assert!(restored.contains("exit-de-primary"));

    // Systemd unit contains ExecStart and MemoryMax
    let unit = cascade::render_systemd_unit("/etc/noble-net/cascade.json");
    assert!(unit.contains("omega-cascade daemon run"));
    assert!(unit.contains("MemoryMax=32M"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn xdp_exports_ebpf_c_and_makefile_cleanly() {
    let dir = tmp_dir("noble_xdp_test");
    let (c_path, mk_path) = xdp::export_sources(&dir).expect("export xdp");
    let c_src = fs::read_to_string(&c_path).expect("read C");
    let mk_src = fs::read_to_string(&mk_path).expect("read Makefile");

    assert!(c_src.contains("noble_xdp_shield"));
    assert!(c_src.contains("noble_tc_norm"));
    assert!(c_src.contains("DEFAULT_SYN_LIMIT_PPS"));
    assert!(mk_src.contains("-target bpf"));

    let ready = xdp::check_readiness();
    assert!(!ready.kernel.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dash_renders_complete_frame_and_alerts() {
    let mut hist = VecDeque::new();
    hist.push_back(18.5);
    hist.push_back(24.2);
    hist.push_back(31.0);

    let frame = dash::render_dashboard_frame(
        "1.1.1.1",
        "eth0",
        12.45,
        8.30,
        1420,
        980,
        &hist,
        Some(31.0),
        1,
    );
    assert!(frame.contains(&format!("NOBLE-NET v{}", VERSION)));
    assert!(frame.contains("LIVE DASHBOARD"));
    assert!(frame.contains("12.45 Мбит/с"));
    assert!(frame.contains("XDP Shield"));
    assert!(frame.contains("CASCADE Auto"));

    let mut counts = dash::TcpStateCounts::default();
    let sample_tcp = "\
  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000:01BB 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 100
   1: 0100007F:01BB 0100007F:C350 01 00000000:00000000 00:00000000 00:00000000     0        0 101
   2: 0100007F:01BB 0100007F:C351 06 00000000:00000000 00:00000000 00:00000000     0        0 102
";
    dash::count_tcp_states_from_str(sample_tcp, &mut counts);
    assert_eq!(counts.listen, 1);
    assert_eq!(counts.established, 1);
    assert_eq!(counts.time_wait, 1);
}
