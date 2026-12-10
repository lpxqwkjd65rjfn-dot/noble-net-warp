//! Interactive Russian terminal menu (TUI) for noble-net v2.1.0.

use crate::{
    aether, cascade, cli, dash, decoy, dns, frontier_echelon2, irq, metrics, mtu, noise, ping,
    redteam, stealth, sys, sysctl_tune, turbo, xdp, zram, PHASE, VERSION,
};
use std::io::{self, Write};

fn read_line_trimmed(prompt: &str) -> Option<String> {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut buf = String::new();
    match io::stdin().read_line(&mut buf) {
        Ok(0) => None,
        Ok(_) => Some(buf.trim().to_string()),
        Err(_) => None,
    }
}

fn pause() {
    let _ = read_line_trimmed("\nНажмите Enter, чтобы вернуться в меню...");
}

pub fn run_interactive_menu() {
    loop {
        let snap = sys::collect_snapshot();
        let iface = aether::detect_default_iface().unwrap_or_else(|| "unknown".into());
        let qdisc = aether::active_qdisc_on(&iface);
        let aether_d = if aether::is_daemon_active() { "\x1b[32mON\x1b[0m" } else { "\x1b[33mOFF\x1b[0m" };
        let noise_d = if noise::is_daemon_active() { "\x1b[32mON\x1b[0m" } else { "\x1b[33mOFF\x1b[0m" };
        let xdp_s = if xdp::is_xdp_attached_on(&iface) { "\x1b[32mON\x1b[0m" } else { "\x1b[33mOFF\x1b[0m" };
        let casc_d = if cascade::is_daemon_active() { "\x1b[32mON\x1b[0m" } else { "\x1b[33mOFF\x1b[0m" };

        println!("\n\x1b[1;36m╔══════════════════════════════════════════════════════════════════╗\x1b[0m");
        println!("\x1b[1;36m║  NOBLE-NET v{} (Complete Parity + Frontier) — Управление     ║\x1b[0m", VERSION);
        println!("\x1b[1;36m╚══════════════════════════════════════════════════════════════════╝\x1b[0m");
        println!(
            "  Хост: {} | Ядро: {} | Load: {:.2} ({} CPU) | RAM: {}/{} МБ",
            snap.hostname, snap.kernel, snap.load_1m, snap.cpu_cores, snap.mem_avail_mb, snap.mem_total_mb
        );
        println!(
            "  TCP: {} / {} ({}) | AETHER: {} | NOISE: {} | XDP: {} | CASCADE: {}",
            snap.tcp_cc, qdisc, iface, aether_d, noise_d, xdp_s, casc_d
        );
        println!("  Сборка: {}\n", PHASE);

        println!("  \x1b[1;33m[1]\x1b[0m  ⚡ OMEGA-TURBO — Комплексная оптимизация VPS в 1 клик");
        println!("  \x1b[1;36m[2]\x1b[0m  📊 OMEGA-DASH — Живой btop-дашборд (пинг, RX/TX, softnet, алерты)");
        println!("  \x1b[1;35m[3]\x1b[0m  🌌 FRONTIER LAB — Все 10 технологий Эшелонов I и II");
        println!("  \x1b[1m[4]\x1b[0m  Статус сервера и сети (полная сводка)");
        println!("  \x1b[1m[5]\x1b[0m  sysctl-tune: профили ядра (auto/balanced/aggressive/low-mem/откат)");
        println!("  \x1b[1m[6]\x1b[0m  AETHER-Q v3: кастомная очередь, auto-race, SRTT-серво и откат");
        println!("  \x1b[1m[7]\x1b[0m  PHANTOM-NOISE v2.1: белый шум ChromeOS/iOS/BoringSSL и демон");
        println!("  \x1b[1;32m[8]\x1b[0m  omega-dns / omega-zram / omega-irq: смена DNS+DoT, ZRAM, RPS/XPS");
        println!("  \x1b[1;32m[9]\x1b[0m  omega-cascade: Entry->Mesh->Exit Multi-Exit авто-failover Xray");
        println!("  \x1b[1;32m[10]\x1b[0m omega-xdp: ядерный eBPF/XDP-щит (SYN-flood) + TC TTL=64");
        println!("  \x1b[1m[11]\x1b[0m omega-stealth: аудит Xray/3x-ui, Cloud Hygiene Shield и Kill Switch");
        println!("  \x1b[1m[12]\x1b[0m omega-redteam: Red-Team ML-DPI тест, Active Probing и энтропия");
        println!("  \x1b[1m[13]\x1b[0m omega-decoy: генератор Self-Steal сайта-заглушки + Nginx конфиг");
        println!("  \x1b[1m[14]\x1b[0m omega-ping / omega-mtu: замеры p95, softnet_stat, Path MTU, MSS");
        println!("  \x1b[1m[15]\x1b[0m Prometheus-метрики (вывод или HTTP 127.0.0.1:9188)");
        println!("  \x1b[1m[0]\x1b[0m  Выход\n");

        let choice = match read_line_trimmed("Выберите пункт [0-15]: ") {
            Some(c) => c,
            None => break,
        };

        match choice.as_str() {
            "1" => {
                let prof = read_line_trimmed("Профиль sysctl (auto/balanced/aggressive/low-mem) [Enter = auto]: ").unwrap_or_default();
                let p = if prof.is_empty() { "auto" } else { &prof };
                let host = read_line_trimmed("Хост для auto-race [Enter = 1.1.1.1]: ").unwrap_or_default();
                let h = if host.is_empty() { "1.1.1.1" } else { &host };
                let _ = turbo::run_omega_turbo(p, h, false);
                pause();
            }
            "2" => {
                let mode = read_line_trimmed("OMEGA-DASH: [1] Снимок сейчас (--once)  [2] Живой режим (Ctrl+C): ").unwrap_or_default();
                let host = read_line_trimmed("Контрольный хост [Enter = 1.1.1.1]: ").unwrap_or_default();
                let h = if host.is_empty() { "1.1.1.1" } else { &host };
                let _ = dash::run_dashboard(h, 1000, mode != "2");
                pause();
            }
            "3" => {
                frontier_echelon2::print_catalog();
                let sub = read_line_trimmed("\n[1] Прогнать все 10 движков (demo-all)  [2] Ввести имя движка: ").unwrap_or_default();
                if sub == "1" || sub.is_empty() {
                    frontier_echelon2::run_demo_all();
                } else if sub == "2" {
                    let name = read_line_trimmed("Имя движка: ").unwrap_or_default();
                    if !name.is_empty() {
                        let _ = frontier_echelon2::cli(&[name]);
                    }
                }
                pause();
            }
            "4" => { cli::print_status(false); pause(); }
            "5" => {
                let sub = read_line_trimmed("sysctl-tune: [1] Статус [2] Превью [3] Применить [4] Откат: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => sysctl_tune::print_status(),
                    "2" => {
                        let p = read_line_trimmed("Профиль (balanced/aggressive/low-mem) [Enter = balanced]: ").unwrap_or_default();
                        let _ = sysctl_tune::cli(&["preview".into(), if p.is_empty() { "balanced".into() } else { p }]);
                    }
                    "3" => {
                        let p = read_line_trimmed("Профиль (auto/balanced/aggressive/low-mem) [Enter = auto]: ").unwrap_or_default();
                        let _ = sysctl_tune::cli(&["apply".into(), if p.is_empty() { "auto".into() } else { p }]);
                    }
                    "4" => { let _ = sysctl_tune::cli(&["rollback".into()]); }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "6" => {
                let sub = read_line_trimmed("AETHER-Q: [1] Статус [2] auto-race [3] Профиль [4] tick [5] Демон ON [6] Демон OFF [7] Откат: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => aether::print_status(false),
                    "2" => {
                        let h = read_line_trimmed("Хост [Enter = 1.1.1.1]: ").unwrap_or_default();
                        let _ = aether::cli(&["auto-race".into(), if h.is_empty() { "1.1.1.1".into() } else { h }]);
                    }
                    "3" => {
                        let p = read_line_trimmed("Профиль (gaming/proxy/streaming/weak-vps) [Enter = proxy]: ").unwrap_or_default();
                        let _ = aether::cli(&["profile".into(), if p.is_empty() { "proxy".into() } else { p }]);
                    }
                    "4" => { let _ = aether::cli(&["tick".into()]); }
                    "5" => { let _ = aether::cli(&["daemon".into(), "on".into()]); }
                    "6" => { let _ = aether::cli(&["daemon".into(), "off".into()]); }
                    "7" => { let _ = aether::cli(&["rollback".into()]); }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "7" => {
                let sub = read_line_trimmed("PHANTOM-NOISE: [1] Статус [2] Аудит [3] Уст. BoringSSL [4] Профиль [5] strict [6] dry-run [7] Демон ON [8] Демон OFF: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => noise::print_status(false),
                    "2" => noise::print_audit(),
                    "3" => { let _ = noise::cli(&["install-impersonate".into()]); }
                    "4" => {
                        let p = read_line_trimmed("Профиль (chromeos/ios-ru/ios-global/webrtc-call/low-power) [Enter = chromeos]: ").unwrap_or_default();
                        let _ = noise::cli(&["profile".into(), if p.is_empty() { "chromeos".into() } else { p }]);
                    }
                    "5" => {
                        let m = read_line_trimmed("strict_browser_tls (on/off) [Enter = on]: ").unwrap_or_default();
                        let _ = noise::cli(&["strict".into(), if m.is_empty() { "on".into() } else { m }]);
                    }
                    "6" => { let _ = noise::cli(&["tick".into(), "--dry-run".into()]); }
                    "7" => { let _ = noise::cli(&["daemon".into(), "on".into()]); }
                    "8" => { let _ = noise::cli(&["daemon".into(), "off".into()]); }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "8" => {
                let sub = read_line_trimmed("Система: [1] DNS статус [2] DNS профиль [3] Кастомный DNS (свои IP) [4] DNS откат [5] ZRAM статус [6] ZRAM ON [7] ZRAM OFF [8] IRQ/RPS ON [9] IRQ/RPS откат: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => dns::print_status(),
                    "2" => {
                        let p = read_line_trimmed("Профиль DNS (cloudflare/quad9/google/ru-safe) [Enter = cloudflare]: ").unwrap_or_default();
                        let _ = dns::cli(&["apply".into(), if p.is_empty() { "cloudflare".into() } else { p }, "--dot".into()]);
                    }
                    "3" => {
                        let ips_line = read_line_trimmed("Введите 1-3 своих IP DNS через пробел (напр. 94.140.14.14 1.1.1.1): ").unwrap_or_default();
                        let dot_host = read_line_trimmed("DoT-домен [Enter = без DoT]: ").unwrap_or_default();
                        let mut cmd_args: Vec<String> = vec!["custom".into()];
                        for tok in ips_line.split_whitespace() {
                            cmd_args.push(tok.to_string());
                        }
                        if !dot_host.is_empty() {
                            cmd_args.push("--dot-host".into());
                            cmd_args.push(dot_host);
                        }
                        let _ = dns::cli(&cmd_args);
                    }
                    "4" => { let _ = dns::cli(&["rollback".into()]); }
                    "5" => zram::print_status(),
                    "6" => { let _ = zram::cli(&["apply".into(), "auto".into()]); }
                    "7" => { let _ = zram::cli(&["off".into()]); }
                    "8" => { let _ = irq::cli(&["apply".into()]); }
                    "9" => { let _ = irq::cli(&["rollback".into()]); }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "9" => {
                let sub = read_line_trimmed("omega-cascade: [1] Создать cascade.json [2] Проверить Exit [3] Chaos-симуляция [4] Демон ON [5] Демон OFF [6] Откат Xray: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => { let _ = cascade::cli(&["init".into()]); }
                    "2" => { let _ = cascade::cli(&["check".into()]); }
                    "3" => { let _ = cascade::cli(&["simulate".into()]); }
                    "4" => { let _ = cascade::cli(&["daemon".into(), "on".into()]); }
                    "5" => { let _ = cascade::cli(&["daemon".into(), "off".into()]); }
                    "6" => { let _ = cascade::cli(&["rollback".into()]); }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "10" => {
                let sub = read_line_trimmed("omega-xdp: [1] Статус/готовность [2] Выгрузить C-код [3] Собрать eBPF [4] Подключить XDP+TC [5] Отключить: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => xdp::print_status(),
                    "2" => { let _ = xdp::cli(&["export".into()]); }
                    "3" => { let _ = xdp::cli(&["build".into()]); }
                    "4" => { let _ = xdp::cli(&["attach".into()]); }
                    "5" => { let _ = xdp::cli(&["detach".into()]); }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "11" => {
                let sub = read_line_trimmed("omega-stealth: [1] Аудит Xray/3x-ui [2] Hygiene ON [3] Hygiene OFF [4] Чек-лист 2026+ и Kill Switch: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => {
                        let p = read_line_trimmed("Путь к config.json [Enter = автопоиск]: ").unwrap_or_default();
                        let _ = stealth::run_lint(if p.is_empty() { None } else { Some(p.as_str()) });
                    }
                    "2" => { let _ = stealth::cli(&["apply-hygiene".into()]); }
                    "3" => { let _ = stealth::cli(&["rollback-hygiene".into()]); }
                    "4" => {
                        stealth::print_xray2026_checklist();
                        println!("\n{}", stealth::render_killswitch_template("203.0.113.10"));
                    }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "12" => {
                let sub = read_line_trimmed("omega-redteam: [1] ML-DPI self-test [2] Active Probing узла [3] Энтропия файла: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => { let _ = redteam::cli(&["self-test".into()]); }
                    "2" => {
                        let h = read_line_trimmed("Домен или IP узла: ").unwrap_or_default();
                        let p = read_line_trimmed("Порт [Enter = 443]: ").unwrap_or_default();
                        if !h.is_empty() {
                            let _ = redteam::cli(&["probe".into(), h, if p.is_empty() { "443".into() } else { p }]);
                        }
                    }
                    "3" => {
                        let path = read_line_trimmed("Путь к файлу: ").unwrap_or_default();
                        if !path.is_empty() {
                            let _ = redteam::cli(&["entropy".into(), path]);
                        }
                    }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "13" => {
                let domain = read_line_trimmed("Ваш домен (напр. docs.my-node.com): ").unwrap_or_default();
                if !domain.is_empty() {
                    let arch = read_line_trimmed("Архетип (devops-docs/saas-landing/personal-blog/api-status/design-studio) [Enter = devops-docs]: ").unwrap_or_default();
                    let dir = read_line_trimmed(&format!("Папка [Enter = /var/www/{}]: ", domain)).unwrap_or_default();
                    let a = if arch.is_empty() { "devops-docs".into() } else { arch };
                    let d = if dir.is_empty() { format!("/var/www/{}", domain) } else { dir };
                    let _ = decoy::cli(&["generate".into(), domain, a, d]);
                }
                pause();
            }
            "14" => {
                let sub = read_line_trimmed("Сеть: [1] ping bench [2] softnet_stat [3] ping compare [4] MTU calc [5] Path MTU probe [6] MSS ON/OFF: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => { let _ = ping::print_bench(&[], 10); }
                    "2" => { let _ = ping::print_softnet(); }
                    "3" => { let _ = ping::run_compare("1.1.1.1"); }
                    "4" => { let _ = mtu::cli(&["calc".into(), "1500".into(), "cascade-fec".into()]); }
                    "5" => { let _ = mtu::cli(&["probe".into(), "1.1.1.1".into()]); }
                    "6" => {
                        let m = read_line_trimmed("[1] Вкл MSS Clamp  [2] Откат: ").unwrap_or_default();
                        if m == "1" { let _ = mtu::cli(&["apply".into()]); } else if m == "2" { let _ = mtu::cli(&["rollback".into()]); }
                    }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "15" => {
                let sub = read_line_trimmed("Метрики: [1] Показать сейчас  [2] Запустить HTTP 127.0.0.1:9188: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => { let _ = metrics::cli(&["print".into()]); }
                    "2" => { let _ = metrics::cli(&["serve".into(), "127.0.0.1:9188".into()]); }
                    _ => println!("Отменено."),
                }
                pause();
            }
            "0" | "q" | "quit" | "exit" => {
                println!("Выход из noble-net.");
                break;
            }
            _ => println!("Неверный пункт, выберите цифру от 0 до 15."),
        }
    }
}
