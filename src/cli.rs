//! Typed CLI argument parser and command dispatcher for noble-net v2.1.0.

use crate::{
    aether, cascade, dash, decoy, dns, frontier_echelon2, irq, metrics, mtu, noise, ping, redteam,
    stealth, sys, sysctl_tune, tui, turbo, xdp, zram, PHASE, VERSION,
};

pub fn print_help() {
    println!(
        "\x1b[1;36mnoble-net v{VERSION}\x1b[0m — {PHASE}

Использование:
  noble-net                           Открыть интерактивное меню (TUI)
  noble-net omega-frontier <cmd>      Frontier Lab: все 10 технологий Эшелонов I и II (list|demo-all|...)
  noble-net omega-dash [--once]       Живой btop-дашборд (пинг-график, RX/TX, softnet, сокеты, алерты)
  noble-net omega-turbo [prof] [host] Комплексная оптимизация VPS в 1 клик (--dry-run для превью)
  noble-net status [--json]           Сводка состояния VPS, ядра, щитов, XDP, ZRAM и каскада
  noble-net omega-dns <cmd>           Смена системного DNS / DoT (cloudflare|quad9|google|ru-safe|rollback)
  noble-net omega-zram <cmd>          Настройка ZRAM Swap (status|apply [auto|MB]|off)
  noble-net omega-irq <cmd>           Балансировка очередей RPS / XPS / RFS по ядрам CPU (status|apply|rollback)
  noble-net omega-cascade <cmd>       Entry->Mesh->Exit Multi-Exit мониторинг и авто-failover Xray
  noble-net omega-xdp <cmd>           Ядерный eBPF/XDP-щит (SYN-flood, malformed) + TC TTL=64
  noble-net sysctl-tune <cmd>         Системные профили sysctl (auto|balanced|aggressive|low-mem|rollback)
  noble-net aether-q <cmd>            AETHER-Q v3: кастомный движок очередей, auto-race, SRTT-серво, откат
  noble-net phantom-noise <cmd>       PHANTOM-NOISE v2.1: белый шум ChromeOS/iOS/BoringSSL, CPU-гейт, демон
  noble-net omega-stealth <cmd>       Линтер Xray/3x-ui, Cloud Hygiene Shield и Kill Switch
  noble-net omega-redteam <cmd>       Red-Team симулятор ML-DPI, Active Probing и энтропия Шеннона
  noble-net omega-decoy generate ...  Генератор Self-Steal сайта-заглушки + Nginx Unix-сокет
  noble-net omega-ping <cmd>          Сетевые замеры, softnet_stat и сравнение до/после
  noble-net omega-mtu <cmd>           Расчет MTU каскада, бинарный поиск Path MTU и MSS clamp
  noble-net metrics <print|serve>     Метрики Prometheus (вывод или HTTP-сервер на 127.0.0.1:9188)
  noble-net --version | -V            Показать версию
  noble-net --help    | -h            Показать справку"
    );
}

pub fn dispatch(args: &[String]) -> i32 {
    if args.is_empty() {
        tui::run_interactive_menu();
        return 0;
    }

    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print_help();
            0
        }
        "-V" | "--version" | "version" => {
            println!("noble-net {} ({})", VERSION, PHASE);
            0
        }
        "status" => {
            let as_json = args.iter().any(|a| a == "--json");
            print_status(as_json);
            0
        }
        "omega-dns" | "dns" => dns::cli(&args[1..]),
        "omega-zram" | "zram" => zram::cli(&args[1..]),
        "omega-irq" | "irq" | "rps" => irq::cli(&args[1..]),
        "omega-frontier" | "frontier" => frontier_echelon2::cli(&args[1..]),
        "omega-dash" | "dash" | "top" => dash::cli(&args[1..]),
        "omega-cascade" | "cascade" => cascade::cli(&args[1..]),
        "omega-xdp" | "xdp" | "ebpf" => xdp::cli(&args[1..]),
        "omega-turbo" | "turbo" => turbo::cli(&args[1..]),
        "sysctl-tune" | "sysctl" => sysctl_tune::cli(&args[1..]),
        "metrics" | "prom-metrics" => metrics::cli(&args[1..]),
        "aether-q" => aether::cli(&args[1..]),
        "phantom-noise" => noise::cli(&args[1..]),
        "omega-ping" => ping::cli(&args[1..]),
        "omega-mtu" => mtu::cli(&args[1..]),
        "omega-stealth" => stealth::cli(&args[1..]),
        "omega-redteam" | "redteam" => redteam::cli(&args[1..]),
        "omega-decoy" | "decoy" => decoy::cli(&args[1..]),
        other => {
            eprintln!("Неизвестная команда: '{}'. Запустите 'noble-net --help'.", other);
            2
        }
    }
}

pub fn print_status(as_json: bool) {
    let snap = sys::collect_snapshot();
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

    if as_json {
        let mut map = std::collections::BTreeMap::new();
        map.insert("version".into(), crate::json::JsonValue::String(VERSION.into()));
        map.insert("phase".into(), crate::json::JsonValue::String("v2.1.0-complete-parity".into()));
        map.insert("frontier_engines".into(), crate::json::JsonValue::Number(10.0));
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
        println!("\x1b[1;36m=== NOBLE-NET v{} ({}) ===\x1b[0m", VERSION, PHASE);
        println!("  Хост / Ядро      : {} / Linux {}", snap.hostname, snap.kernel);
        println!("  CPU / Load 1m    : {} ядер / {:.2}", snap.cpu_cores, snap.load_1m);
        println!("  RAM / ZRAM       : {} МБ свободно из {} МБ | ZRAM: {}", snap.mem_avail_mb, snap.mem_total_mb, if zram_active { "\x1b[32mON\x1b[0m" } else { "\x1b[33mOFF\x1b[0m" });
        println!("  Интерфейс / Qdisc: {} / {} (default: {})", iface, live_qdisc, snap.default_qdisc);
        println!("  TCP CC / sysctl  : {} / конфиг: {}", snap.tcp_cc, if sysctl_installed { "\x1b[32mOK\x1b[0m" } else { "\x1b[33mнет\x1b[0m" });
        println!("  AETHER-Q демон   : {}", if aether_daemon { "\x1b[32mАКТИВЕН\x1b[0m" } else { "\x1b[33mвыключен\x1b[0m" });
        println!("  PHANTOM-NOISE    : {} (профиль: {})", if noise_daemon { "\x1b[32mАКТИВЕН\x1b[0m" } else { "\x1b[33mвыключен\x1b[0m" }, noise_cfg.profile.as_str());
        println!("  OMEGA-CASCADE    : {}", if cascade_daemon { "\x1b[32mАКТИВЕН\x1b[0m" } else { "\x1b[33mвыключен\x1b[0m" });
        println!("  OMEGA-XDP (eBPF) : {}", if xdp_active { "\x1b[32mАКТИВЕН\x1b[0m" } else { "\x1b[33mвыключен\x1b[0m" });
        println!("  Frontier Lab     : \x1b[35m10 движков (Эшелон I + II) готовы\x1b[0m");
        println!("  Cloud Hygiene    : {}", if hygiene_active { "\x1b[32mАКТИВЕН\x1b[0m" } else { "\x1b[33mвыключен\x1b[0m" });
        println!("  nft MSS Clamp    : {}", if mss_active { "\x1b[32mАКТИВЕН\x1b[0m" } else { "\x1b[33mвыключен\x1b[0m" });
        println!("  Права root       : {}", if snap.is_root { "да" } else { "нет (часть операций только для чтения)" });
        if let Some(sn) = softnet_summary {
            println!("  softnet_stat     : {} ядер | dropped={} | time_squeeze={}", sn.cores.len(), sn.total_dropped, sn.total_time_squeeze);
        }
    }
}
