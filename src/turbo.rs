//! omega-turbo (Rust Core — Phase 4):
//! 1-Click Full Suite orchestrator combining sysctl-tune, nftables MSS clamping,
//! Cloud Hygiene Shield, AETHER-Q v3 auto-race (with proxy fallback), and Xray/3x-ui lint.

use crate::{aether, cli, mtu, stealth, sys, sysctl_tune};

pub fn run_omega_turbo(profile_arg: &str, race_host: &str, dry_run: bool) -> i32 {
    let snap = sys::collect_snapshot();
    let sysctl_prof = if profile_arg == "auto" {
        sysctl_tune::SysctlProfile::recommend_for_ram(snap.mem_total_mb)
    } else {
        sysctl_tune::SysctlProfile::parse(profile_arg)
            .unwrap_or_else(|| sysctl_tune::SysctlProfile::recommend_for_ram(snap.mem_total_mb))
    };

    println!("\x1b[1;36m╔══════════════════════════════════════════════════════════════╗\x1b[0m");
    println!("\x1b[1;36m║  ⚡ OMEGA-TURBO — Комплексная оптимизация VPS (Rust v{})   ║\x1b[0m", crate::VERSION);
    println!("\x1b[1;36m╚══════════════════════════════════════════════════════════════╝\x1b[0m");
    println!(
        "  План: sysctl({}) -> MSS Clamp -> Cloud Hygiene -> AETHER-Q auto-race({}) -> Xray lint\n",
        sysctl_prof.as_str(),
        race_host
    );

    if dry_run {
        println!("[DRY-RUN] 1/5 Применение sysctl-профиля '{}'", sysctl_prof.as_str());
        println!("[DRY-RUN] 2/5 Включение nftables MSS clamping (inet omega_mangle)");
        println!("[DRY-RUN] 3/5 Включение Cloud Hygiene Shield (169.254.169.254 + SMTP)");
        println!("[DRY-RUN] 4/5 Запуск AETHER-Q auto-race до {} (fallback -> proxy)", race_host);
        println!("[DRY-RUN] 5/5 Запуск omega-stealth lint");
        let _ = stealth::run_lint(None);
        return 0;
    }

    if !sys::is_root() {
        eprintln!("\x1b[31m[ERR]\x1b[0m Для запуска omega-turbo требуются права root (sudo noble-net omega-turbo).");
        return 1;
    }

    println!("[1/5] Применяю базовый sysctl-профиль '{}'...", sysctl_prof.as_str());
    match sysctl_tune::apply_profile(sysctl_prof) {
        Ok(n) => println!("  \x1b[32m[OK]\x1b[0m Применено {} параметров ядра.", n),
        Err(e) => println!("  \x1b[33m[WARN]\x1b[0m {}", e),
    }

    println!("[2/5] Включаю nftables MSS Clamping...");
    match mtu::apply_mss_clamp() {
        Ok(()) => println!("  \x1b[32m[OK]\x1b[0m inet omega_mangle активна."),
        Err(e) => println!("  \x1b[33m[WARN]\x1b[0m {}", e),
    }

    println!("[3/5] Включаю Cloud Hygiene Shield (защита от облачного антифрода)...");
    match stealth::apply_cloud_hygiene_shield() {
        Ok(()) => println!("  \x1b[32m[OK]\x1b[0m inet omega_cloud_hygiene активна."),
        Err(e) => println!("  \x1b[33m[WARN]\x1b[0m {}", e),
    }

    println!("[4/5] Запускаю AETHER-Q v3 auto-race до {}...", race_host);
    if let Err(e) = aether::run_auto_race(race_host) {
        println!("  \x1b[33m[WARN]\x1b[0m auto-race не завершился ({}), применяю безопасный профиль proxy...", e);
        let _ = aether::apply_engine(aether::AetherEngine::Auto, aether::AetherProfile::Proxy, None);
    }

    println!("[5/5] Проверяю конфиг Xray/3x-ui и открытые порты...");
    let _ = stealth::run_lint(None);

    println!();
    cli::print_status(false);
    0
}

pub fn cli(args: &[String]) -> i32 {
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let positional: Vec<&str> = args
        .iter()
        .filter(|a| !a.starts_with("--"))
        .map(|s| s.as_str())
        .collect();
    let profile = positional.first().copied().unwrap_or("auto");
    let host = positional.get(1).copied().unwrap_or("1.1.1.1");
    run_omega_turbo(profile, host, dry_run)
}
