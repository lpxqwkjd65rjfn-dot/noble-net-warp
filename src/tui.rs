//! Interactive Russian Linux TUI v4.0.0 ("Singularity / Aether-Nexus")
//! Redesigned with `linux-tui-design-system`:
//! - Adaptive Nord / Tokyo Night / Catppuccin Mocha / Cyber Neon / Mono (ASCII/NO_COLOR) themes
//! - Rounded Unicode cards, live CPU/RAM gauges, VPS Health Score badge, guided 1-key AI Auto-Apply
//! - Instant hotkeys: [G] AI Auto-Apply, [V] Global Audit, [X] Echelon IV, [E] Echelon III, [A] Autopilot, [T] Theme

use crate::{
    aether, ai_autoapply, cascade, cli, dash, decoy, dns, frontier_echelon2, frontier_echelon3,
    frontier_echelon4, irq, metrics, mtu, noise, ping, redteam, stealth, sys, sysctl_tune, theme,
    turbo, xdp, zram, PHASE, VERSION,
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
    let t = theme::Theme::current();
    let _ = read_line_trimmed(&format!(
        "\n{}Нажмите Enter, чтобы вернуться в меню...{}",
        t.muted, t.reset
    ));
}

pub fn render_menu_screen() -> String {
    let t = theme::Theme::current();
    let w = t.caps.width.clamp(78, 96);
    let snap = sys::collect_snapshot();
    let health = sys::compute_health_score(&snap);
    let iface = aether::detect_default_iface().unwrap_or_else(|| "unknown".into());
    let qdisc = aether::active_qdisc_on(&iface);

    let cpu_ratio = snap.load_1m / (snap.cpu_cores.max(1) as f64);
    let ram_used = snap.mem_total_mb.saturating_sub(snap.mem_avail_mb);
    let ram_ratio = if snap.mem_total_mb > 0 {
        ram_used as f64 / snap.mem_total_mb as f64
    } else {
        0.0
    };

    let aether_p = t.pill(aether::is_daemon_active(), "AETHER", "AETHER");
    let noise_p = t.pill(noise::is_daemon_active(), "NOISE", "NOISE");
    let xdp_p = t.pill(xdp::is_xdp_attached_on(&iface), "XDP", "XDP");
    let casc_p = t.pill(cascade::is_daemon_active(), "CASCADE", "CASCADE");
    let zram_p = t.pill(zram::is_zram_active(), "ZRAM", "ZRAM");

    let health_col = if health.total >= 80 {
        t.ok
    } else if health.total >= 60 {
        t.warn
    } else {
        t.err
    };

    let mut out = String::with_capacity(4608);
    out.push('\n');
    out.push_str(&theme::box_top(
        &format!("NOBLE-NET v{} — SINGULARITY / AETHER-NEXUS", VERSION),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_row(
        &format!(
            "{}Хост:{} {} ({})  {}Ядро:{} Linux {}  {}Health:{} {}{}/100 ({}){}",
            t.muted,
            t.reset,
            &snap.hostname[..snap.hostname.len().min(14)],
            health.virt_env,
            t.muted,
            t.reset,
            &snap.kernel[..snap.kernel.len().min(16)],
            t.muted,
            t.reset,
            health_col,
            health.total,
            health.grade,
            t.reset
        ),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_row_2col(
        &format!(
            "CPU [{}] {:.2}/{}c",
            theme::render_gauge(cpu_ratio, 12, &t),
            snap.load_1m,
            snap.cpu_cores
        ),
        &format!(
            "RAM [{}] {}/{}M",
            theme::render_gauge(ram_ratio, 12, &t),
            ram_used,
            snap.mem_total_mb
        ),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_row(
        &format!(
            "{}TCP:{} {}/{} ({})  {}  {}  {}  {}  {}",
            t.muted, t.reset, snap.tcp_cc, qdisc, iface, aether_p, noise_p, xdp_p, casc_p, zram_p
        ),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_divider("БЫСТРЫЙ СТАРТ — AI/ML АВТОПРИМЕНЕНИЕ И АУДИТ", w, &t));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[G]{} AI Auto-Apply (Тест + MLP)", t.ok, t.reset),
        &format!("{}[V]{} Глобальный аудит (20 движков)", t.primary, t.reset),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_divider("УСКОРЕНИЕ, ЯДРО И МОНИТОРИНГ", w, &t));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[1]{} OMEGA-TURBO (1-клик VPS)", t.warn, t.reset),
        &format!("{}[2]{} OMEGA-DASH (Braille btop)", t.primary, t.reset),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[4]{} Статус и Health-отчёт", t.secondary, t.reset),
        &format!("{}[5]{} sysctl-tune (профили ядра)", t.secondary, t.reset),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[6]{} AETHER-Q v3 (auto-race)", t.secondary, t.reset),
        &format!("{}[8]{} DNS+DoT / ZRAM / IRQ-RPS", t.ok, t.reset),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[14]{} Ping / MTU / QUIC / MSS", t.secondary, t.reset),
        &format!("{}[15]{} Prometheus HTTP :9188", t.secondary, t.reset),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_divider("STEALTH, ЗАЩИТА И КАСКАДЫ", w, &t));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[7]{} PHANTOM-NOISE (BoringSSL)", t.secondary, t.reset),
        &format!("{}[9]{} OMEGA-CASCADE (Failover)", t.ok, t.reset),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[10]{} OMEGA-XDP (eBPF-щит)", t.ok, t.reset),
        &format!("{}[11]{} OMEGA-STEALTH (Xray/Hygiene)", t.secondary, t.reset),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[12]{} OMEGA-REDTEAM (DPI/Chi2)", t.secondary, t.reset),
        &format!("{}[13]{} OMEGA-DECOY (Self-Steal)", t.secondary, t.reset),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_divider("FRONTIER LAB — ЭШЕЛОНЫ I, II И III + IV (20 ДВИЖКОВ)", w, &t));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[3]{} Все 20 движков (I+II+III+IV)", t.accent, t.reset),
        &format!("{}[X]{} Эшелон IV (Singularity)", t.accent, t.reset),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[E]{} Эшелон III (Beyond-Horizon)", t.accent, t.reset),
        &format!("{}[A]{} Neural Autopilot (Самолеч.)", t.ok, t.reset),
        w,
        &t,
    ));
    out.push('\n');
    out.push_str(&theme::box_row_2col(
        &format!("{}[T]{} Тема: {}", t.primary, t.reset, t.kind.display_name()),
        &format!("{}[0]{} Выход из панели", t.muted, t.reset),
        w,
        &t,
    ));
    out.push('\n');

    out.push_str(&theme::box_bottom(w, &t));
    out.push('\n');
    out.push_str(&format!(
        "  {}Сборка: {} | Совет: нажмите [G] для умного AI-автоприменения{}\n",
        t.muted, PHASE, t.reset
    ));
    out
}

pub fn run_interactive_menu() {
    loop {
        print!("{}", render_menu_screen());
        let t = theme::Theme::current();
        let choice = match read_line_trimmed(&format!(
            "{}Выберите пункт [G, V, X, E, A, T, 0-15]:{} ",
            t.primary, t.reset
        )) {
            Some(c) => c,
            None => break,
        };

        match choice.to_ascii_lowercase().as_str() {
            "g" | "auto-apply" | "ai" => {
                let mode = read_line_trimmed(
                    "AI Auto-Apply: [1] Безопасный превью (--dry-run)  [2] Реальное автоприменение (root): ",
                )
                .unwrap_or_default();
                let dry = mode != "2";
                let _ = ai_autoapply::run_ai_auto_apply(dry);
                pause();
            }
            "v" | "audit" => {
                let _ = ai_autoapply::run_global_self_audit();
                pause();
            }
            "t" | "theme" => {
                let next = theme::cycle_theme();
                println!("Тема переключена на: {}", next.display_name());
            }
            "a" | "autopilot" => {
                let _ = frontier_echelon3::cli(&["neural-autopilot".into()]);
                pause();
            }
            "x" | "echelon4" => {
                frontier_echelon4::print_echelon4_catalog();
                let sub = read_line_trimmed(
                    "\n[1] Прогнать все 5 движков Эшелона IV  [2] Запустить движок по имени: ",
                )
                .unwrap_or_default();
                if sub == "1" || sub.is_empty() {
                    frontier_echelon4::run_echelon4_demo();
                } else if sub == "2" {
                    let name = read_line_trimmed(
                        "Имя (tensor-tda/reservoir-esn/info-geom/zk-schnorr/swarm-evo-co): ",
                    )
                    .unwrap_or_default();
                    if !name.is_empty() {
                        let _ = frontier_echelon4::cli(&[name]);
                    }
                }
                pause();
            }
            "e" | "echelon3" => {
                frontier_echelon3::print_echelon3_catalog();
                let sub = read_line_trimmed(
                    "\n[1] Прогнать все 5 движков Эшелона III  [2] Запустить движок по имени: ",
                )
                .unwrap_or_default();
                if sub == "1" || sub.is_empty() {
                    frontier_echelon3::run_echelon3_demo();
                } else if sub == "2" {
                    let name = read_line_trimmed(
                        "Имя (quantum-anneal/spectral-cloak/hyper-consensus/chronos-weaver/neural-autopilot): ",
                    )
                    .unwrap_or_default();
                    if !name.is_empty() {
                        let _ = frontier_echelon3::cli(&[name]);
                    }
                }
                pause();
            }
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
                let sub = read_line_trimmed("\n[1] Прогнать все 20 движков (demo-all)  [2] Ввести имя движка: ").unwrap_or_default();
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
                let sub = read_line_trimmed("Сеть: [1] ping bench [2] softnet_stat [3] ping compare [4] MTU calc (cascade/quic/awg) [5] Path MTU probe [6] MSS ON/OFF: ").unwrap_or_default();
                match sub.as_str() {
                    "1" => { let _ = ping::print_bench(&[], 10); }
                    "2" => { let _ = ping::print_softnet(); }
                    "3" => { let _ = ping::run_compare("1.1.1.1"); }
                    "4" => {
                        let m = read_line_trimmed("Режим (cascade-fec/quic-http3/amneziawg/vxlan/direct) [Enter = cascade-fec]: ").unwrap_or_default();
                        let _ = mtu::cli(&["calc".into(), "1500".into(), if m.is_empty() { "cascade-fec".into() } else { m }]);
                    }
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
            _ => println!("Неверный пункт, выберите [G, V, X, E, A, T, 0-15]."),
        }
    }
}
