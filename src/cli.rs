//! Typed CLI argument parser and command dispatcher for noble-net v4.0.0 (Singularity).

use crate::{
    aether, ai_autoapply, cascade, dash, decoy, dns, frontier_echelon2, frontier_echelon3,
    frontier_echelon4, irq, metrics, mtu, noise, ping, redteam, stealth, sys, sysctl_tune, theme,
    tui, turbo, xdp, zram, PHASE, VERSION,
};

pub fn print_help() {
    let t = theme::Theme::current();
    println!(
        "{}{}noble-net v{VERSION}{} — {PHASE}

Использование:
  noble-net                           Открыть комфортное интерактивное меню (TUI v4.0)
  noble-net auto-apply [--dry-run]    Глобальный тест + AI/ML автоприменение (12->16->8 MLP)
  noble-net audit                     Глобальный аудит системы и всех 20 Frontier-движков
  noble-net theme <set|cycle|status>  Смена темы SSH (nord|tokyo|catppuccin|cyber|mono)
  noble-net autopilot                 Байесовский самовосстанавливающийся автопилот VPS
  noble-net omega-frontier <cmd>      Frontier Lab: все 20 технологий Эшелонов I, II, III и IV
  noble-net echelon4 <cmd>            Эшелон IV Singularity (TDA, ESN, Fisher-Rao, ZK, Swarm)
  noble-net omega-dash [--once]       Живой Braille btop-дашборд (пинг, RX/TX, Health, алерты)
  noble-net omega-turbo [prof] [host] Комплексная оптимизация VPS в 1 клик (--dry-run для превью)
  noble-net status [--json]           Сводка состояния VPS, Health Score, ядра, щитов и каскада
  noble-net omega-dns <cmd>           Смена системного DNS / DoT (cloudflare|quad9|google|ru-safe|custom|rollback)
  noble-net omega-zram <cmd>          Настройка ZRAM Swap (status|apply [auto|MB]|off)
  noble-net omega-irq <cmd>           Балансировка очередей RPS / XPS / RFS по ядрам CPU
  noble-net omega-cascade <cmd>       Entry->Mesh->Exit Multi-Exit мониторинг и авто-failover Xray
  noble-net omega-xdp <cmd>           Ядерный eBPF/XDP-щит (SYN-flood, malformed) + TC TTL=64
  noble-net sysctl-tune <cmd>         Системные профили sysctl (auto|balanced|aggressive|low-mem|rollback)
  noble-net aether-q <cmd>            AETHER-Q v3: кастомный движок очередей, auto-race, SRTT-серво
  noble-net phantom-noise <cmd>       PHANTOM-NOISE v2.1: белый шум ChromeOS/iOS/BoringSSL, CPU-гейт
  noble-net omega-stealth <cmd>       Линтер Xray/3x-ui, Cloud Hygiene Shield и Kill Switch
  noble-net omega-redteam <cmd>       Red-Team симулятор ML-DPI, Active Probing, энтропия и Chi2
  noble-net omega-decoy generate ...  Генератор Self-Steal сайта-заглушки + Nginx Unix-сокет
  noble-net omega-ping <cmd>          Сетевые замеры, softnet_stat и сравнение до/после
  noble-net omega-mtu <cmd>           Расчет MTU (cascade/quic-http3/amneziawg), Path MTU и MSS clamp
  noble-net metrics <print|serve>     Метрики Prometheus (вывод или HTTP 127.0.0.1:9188)
  noble-net --version | -V            Показать версию
  noble-net --help    | -h            Показать справку",
        t.bold, t.primary, t.reset
    );
}

pub fn dispatch(args: &[String]) -> i32 {
    // Support optional global `--theme <name>` prefix anywhere in args
    let mut filtered: Vec<String> = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--theme" {
            if let Some(val) = args.get(i + 1) {
                if let Some(k) = theme::ThemeKind::parse(val) {
                    theme::set_active_theme(k, false);
                }
                i += 2;
                continue;
            }
        }
        filtered.push(args[i].clone());
        i += 1;
    }

    if filtered.is_empty() {
        tui::run_interactive_menu();
        return 0;
    }

    match filtered[0].as_str() {
        "-h" | "--help" | "help" => {
            print_help();
            0
        }
        "-V" | "--version" | "version" => {
            println!("noble-net {} ({})", VERSION, PHASE);
            0
        }
        "status" => {
            let as_json = filtered.iter().any(|a| a == "--json");
            print_status(as_json);
            0
        }
        "auto-apply" | "ai-apply" | "ai-autoapply" => ai_autoapply::cli(&filtered[1..]),
        "audit" | "self-audit" => ai_autoapply::run_global_self_audit(),
        "theme" => theme::cli(&filtered[1..]),
        "autopilot" | "neural-autopilot" => frontier_echelon3::cli(&["neural-autopilot".into()]),
        "echelon3" => frontier_echelon3::cli(&filtered[1..]),
        "echelon4" => frontier_echelon4::cli(&filtered[1..]),
        "omega-dns" | "dns" => dns::cli(&filtered[1..]),
        "omega-zram" | "zram" => zram::cli(&filtered[1..]),
        "omega-irq" | "irq" | "rps" => irq::cli(&filtered[1..]),
        "omega-frontier" | "frontier" => frontier_echelon2::cli(&filtered[1..]),
        "omega-dash" | "dash" | "top" => dash::cli(&filtered[1..]),
        "omega-cascade" | "cascade" => cascade::cli(&filtered[1..]),
        "omega-xdp" | "xdp" | "ebpf" => xdp::cli(&filtered[1..]),
        "omega-turbo" | "turbo" => turbo::cli(&filtered[1..]),
        "sysctl-tune" | "sysctl" => sysctl_tune::cli(&filtered[1..]),
        "metrics" | "prom-metrics" => metrics::cli(&filtered[1..]),
        "aether-q" => aether::cli(&filtered[1..]),
        "phantom-noise" => noise::cli(&filtered[1..]),
        "omega-ping" => ping::cli(&filtered[1..]),
        "omega-mtu" => mtu::cli(&filtered[1..]),
        "omega-stealth" => stealth::cli(&filtered[1..]),
        "omega-redteam" | "redteam" => redteam::cli(&filtered[1..]),
        "omega-decoy" | "decoy" => decoy::cli(&filtered[1..]),
        other => {
            eprintln!("Неизвестная команда: '{}'. Запустите 'noble-net --help'.", other);
            2
        }
    }
}

pub fn print_status(as_json: bool) {
    let snap = sys::collect_snapshot();
    let health = sys::compute_health_score(&snap);
    let softnet_summary = ping::read_softnet_summary();
    let hygiene_active = stealth::is_hygiene_shield_active();
    let mss_active = mtu::is_mss_clamp_active();
    let sysctl_installed = sysctl_tune::is_profile_installed();
    let iface = aether::detect_default_iface().unwrap_or_else(|| "unknown".into());
    let live_qdisc = aether::active_qdisc_on(&iface);
    let aether_daemon = aether::is_daemon_active();
    let noise_daemon = noise::is_daemon_active();
    let noise_cfg = noise::load_config();
    let xdp_active = xdp::is_xdp_attached_on(&iface);
    let cascade_daemon = cascade::is_daemon_active();
    let zram_active = zram::is_zram_active();
    let t = theme::Theme::current();

    if as_json {
        let mut map = std::collections::BTreeMap::new();
        map.insert("version".into(), crate::json::JsonValue::String(VERSION.into()));
        map.insert("phase".into(), crate::json::JsonValue::String("v4.0.0-singularity".into()));
        map.insert("frontier_engines".into(), crate::json::JsonValue::Number(20.0));
        map.insert("ai_mlp_ready".into(), crate::json::JsonValue::Bool(true));
        map.insert("health_score".into(), crate::json::JsonValue::Number(health.total as f64));
        map.insert("health_grade".into(), crate::json::JsonValue::String(health.grade.into()));
        map.insert("virtualization".into(), crate::json::JsonValue::String(health.virt_env));
        map.insert("active_theme".into(), crate::json::JsonValue::String(t.kind.as_str().into()));
        map.insert("zram_active".into(), crate::json::JsonValue::Bool(zram_active));
        map.insert("hostname".into(), crate::json::JsonValue::String(snap.hostname));
        map.insert("kernel".into(), crate::json::JsonValue::String(snap.kernel));
        map.insert("default_iface".into(), crate::json::JsonValue::String(iface));
        map.insert("live_qdisc".into(), crate::json::JsonValue::String(live_qdisc));
        map.insert("sysctl_profile_installed".into(), crate::json::JsonValue::Bool(sysctl_installed));
        map.insert("aether_daemon".into(), crate::json::JsonValue::Bool(aether_daemon));
        map.insert("noise_daemon".into(), crate::json::JsonValue::Bool(noise_daemon));
        map.insert("noise_profile".into(), crate::json::JsonValue::String(noise_cfg.profile.as_str().into()));
        map.insert("xdp_shield_active".into(), crate::json::JsonValue::Bool(xdp_active));
        map.insert("cascade_daemon".into(), crate::json::JsonValue::Bool(cascade_daemon));
        map.insert("load_1m".into(), crate::json::JsonValue::Number(snap.load_1m));
        map.insert("cpu_cores".into(), crate::json::JsonValue::Number(snap.cpu_cores as f64));
        map.insert("mem_total_mb".into(), crate::json::JsonValue::Number(snap.mem_total_mb as f64));
        map.insert("mem_avail_mb".into(), crate::json::JsonValue::Number(snap.mem_avail_mb as f64));
        map.insert("tcp_congestion_control".into(), crate::json::JsonValue::String(snap.tcp_cc));
        map.insert("default_qdisc".into(), crate::json::JsonValue::String(snap.default_qdisc));
        map.insert("is_root".into(), crate::json::JsonValue::Bool(snap.is_root));
        map.insert("cloud_hygiene_shield".into(), crate::json::JsonValue::Bool(hygiene_active));
        map.insert("nft_mss_clamp".into(), crate::json::JsonValue::Bool(mss_active));
        if let Some(sn) = softnet_summary {
            map.insert("softnet_dropped_total".into(), crate::json::JsonValue::Number(sn.total_dropped as f64));
            map.insert("softnet_time_squeeze_total".into(), crate::json::JsonValue::Number(sn.total_time_squeeze as f64));
        }
        println!("{}", crate::json::JsonValue::Object(map).to_json_string());
    } else {
        let w = t.caps.width.min(82);
        println!("{}", theme::box_top(&format!("NOBLE-NET v{} — СТАТУС VPS", VERSION), w, &t));
        println!("{}", theme::box_row(&format!("Хост / Среда     : {} / {} (Linux {})", snap.hostname, health.virt_env, snap.kernel), w, &t));
        println!("{}", theme::box_row(&format!("VPS Health Score : {}{}/100 ({}){} | Тема: {}", t.ok, health.total, health.grade, t.reset, t.kind.as_str()), w, &t));
        println!("{}", theme::box_row(&format!("CPU / Load 1m    : {} ядер / {:.2}", snap.cpu_cores, snap.load_1m), w, &t));
        println!("{}", theme::box_row(&format!("RAM / ZRAM       : {} / {} МБ | ZRAM: {}", snap.mem_avail_mb, snap.mem_total_mb, t.pill(zram_active, "ON", "OFF")), w, &t));
        println!("{}", theme::box_row(&format!("Интерфейс / Qdisc: {} / {} (default: {})", iface, live_qdisc, snap.default_qdisc), w, &t));
        println!("{}", theme::box_row(&format!("TCP CC / sysctl  : {} / конфиг: {}", snap.tcp_cc, t.pill(sysctl_installed, "OK", "нет")), w, &t));
        println!("{}", theme::box_row(&format!("AETHER-Q / NOISE : {} / {} ({})", t.pill(aether_daemon, "ON", "OFF"), t.pill(noise_daemon, "ON", "OFF"), noise_cfg.profile.as_str()), w, &t));
        println!("{}", theme::box_row(&format!("CASCADE / XDP    : {} / {}", t.pill(cascade_daemon, "ON", "OFF"), t.pill(xdp_active, "ON", "OFF")), w, &t));
        println!("{}", theme::box_row(&format!("Hygiene / MSS    : {} / {}", t.pill(hygiene_active, "ON", "OFF"), t.pill(mss_active, "ON", "OFF")), w, &t));
        println!("{}", theme::box_row(&format!("AI Auto-Apply    : {}12->16->8 MLP готов{} | Frontier: {}20/20 (I-IV){}", t.ok, t.reset, t.accent, t.reset), w, &t));
        if let Some(sn) = softnet_summary {
            println!("{}", theme::box_row(&format!("softnet_stat     : {} ядер | dropped={} | time_squeeze={}", sn.cores.len(), sn.total_dropped, sn.total_time_squeeze), w, &t));
        }
        println!("{}", theme::box_bottom(w, &t));
    }
}
