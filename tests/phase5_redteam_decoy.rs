use noble_net::{decoy, redteam};
use std::fs;

#[test]
fn integration_redteam_dpi_and_entropy() {
    let (kl_naive, kl_phantom, score) = redteam::run_dpi_self_test();
    assert!(kl_phantom < kl_naive);
    assert!(score >= 70);

    let h_text = redteam::shannon_entropy(b"GET / HTTP/1.1\r\nHost: example.com\r\n\r\n");
    assert!(h_text > 3.0 && h_text < 6.0);
}

#[test]
fn integration_decoy_factory_all_archetypes() {
    let base = std::env::temp_dir().join("noble-net-decoy-integ");
    let _ = fs::remove_dir_all(&base);
    for name in ["devops-docs", "saas-landing", "personal-blog", "api-status", "design-studio"] {
        let arch = decoy::DecoyArchetype::parse(name).expect("valid archetype");
        let dir = base.join(name);
        let files = decoy::generate_decoy_site("node.example.org", arch, &dir, "/dev/shm/xray-fallback.sock")
            .expect("decoy files generated");
        assert_eq!(files.len(), 10);
        let html = fs::read_to_string(dir.join("index.html")).expect("index.html");
        assert!(html.contains("node.example.org"));
        assert!(!html.contains("Welcome to nginx"));
    }
    let _ = fs::remove_dir_all(&base);
}
