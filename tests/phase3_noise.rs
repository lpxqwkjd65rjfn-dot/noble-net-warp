use noble_net::noise::{self, NoiseProfile};
use std::time::Duration;

#[test]
fn integration_noise_profiles_and_endpoints() {
    let ru = NoiseProfile::parse("ios-ru").expect("ios-ru");
    assert_eq!(ru.as_str(), "ios-ru");
    assert!(!ru.endpoints().is_empty());
    assert!(ru.user_agent().contains("iPhone"));

    let low = NoiseProfile::parse("low-power").expect("low-power");
    assert_eq!(low.cpu_gate_pct(), 45.0);
    assert_eq!(low.sleep_bounds_sec(), (90, 420));
    assert_eq!(NoiseProfile::parse("nonexistent"), None);
}

#[test]
fn integration_noise_cpu_gate_pareto_and_systemd() {
    let (pct, ok) = noise::check_cpu_gate(0.4, 2, 65.0);
    assert!((pct - 20.0).abs() < 1e-6);
    assert!(ok);

    let (_, blocked) = noise::check_cpu_gate(1.5, 2, 65.0);
    assert!(!blocked);

    // Nighttime circadian multiplier stretches sleep > 2x
    let d_day = noise::sample_sleep_duration(30, 60, noise::circadian_multiplier(14), 10, 500, 50);
    let d_night = noise::sample_sleep_duration(30, 60, noise::circadian_multiplier(3), 10, 500, 50);
    assert!(d_night > d_day * 2);
    assert_eq!(d_day, Duration::from_millis(40_500));

    let unit = noise::render_systemd_unit("/usr/local/bin/noble-net");
    assert!(unit.contains("ExecStart=/usr/local/bin/noble-net phantom-noise daemon run"));
    assert!(unit.contains("Nice=19"));
    assert!(unit.contains("IOSchedulingClass=idle"));
    assert!(unit.contains("MemoryMax=32M"));
}
