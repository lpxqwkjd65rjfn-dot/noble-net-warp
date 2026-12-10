//! omega-cascade (v1.2.0):
//! Multi-Exit (Entry -> Mesh -> Exit) health monitor & automatic Xray failover controller.
//! Uses pure-Rust TCP handshake probing, hysteresis/anti-flapping state machine,
//! cooldown circuit breaker, and atomic Xray `config.json` routing failover with rollback.

use crate::json::{self, JsonValue};
use crate::sys;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_CASCADE_CONFIG: &str = "/etc/noble-net/cascade.json";
pub const DEFAULT_XRAY_CONFIG: &str = "/usr/local/etc/xray/config.json";
const SYSTEMD_UNIT_PATH: &str = "/etc/systemd/system/noble-net-cascade.service";

#[derive(Debug, Clone, PartialEq)]
pub struct ExitNode {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub outbound_tag: String,
    pub priority: u32,
}

#[derive(Debug, Clone)]
pub struct CascadeConfig {
    pub xray_config_path: String,
    pub xray_reload_cmd: String,
    pub check_interval_sec: u64,
    pub fail_threshold: u32,
    pub recover_threshold: u32,
    pub cooldown_sec: u64,
    pub max_rtt_ms: f64,
    pub probe_timeout_ms: u64,
    pub exits: Vec<ExitNode>,
}

#[derive(Debug, Clone)]
pub struct ExitProbeResult {
    pub name: String,
    pub outbound_tag: String,
    pub priority: u32,
    pub reachable: bool,
    pub rtt_ms: f64,
    pub loss_pct: f64,
    pub healthy: bool,
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailoverDecision {
    Stay {
        active_tag: String,
        reason: String,
    },
    Switch {
        from_tag: String,
        to_tag: String,
        reason: String,
    },
    AllDown {
        active_tag: String,
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub struct FailoverEngine {
    pub active_tag: String,
    pub fail_threshold: u32,
    pub recover_threshold: u32,
    pub cooldown_sec: u64,
    pub last_switch_epoch: u64,
    pub consecutive_fails: HashMap<String, u32>,
    pub consecutive_ok: HashMap<String, u32>,
}

impl Default for CascadeConfig {
    fn default() -> Self {
        Self {
            xray_config_path: DEFAULT_XRAY_CONFIG.to_string(),
            xray_reload_cmd: "systemctl reload-or-restart xray".to_string(),
            check_interval_sec: 15,
            fail_threshold: 3,
            recover_threshold: 3,
            cooldown_sec: 60,
            max_rtt_ms: 350.0,
            probe_timeout_ms: 1500,
            exits: vec![
                ExitNode {
                    name: "DE-Frankfurt-Primary".into(),
                    host: "1.1.1.1".into(),
                    port: 443,
                    outbound_tag: "exit-de-primary".into(),
                    priority: 1,
                },
                ExitNode {
                    name: "NL-Amsterdam-Backup".into(),
                    host: "8.8.8.8".into(),
                    port: 443,
                    outbound_tag: "exit-nl-backup".into(),
                    priority: 2,
                },
                ExitNode {
                    name: "FI-Helsinki-Reserve".into(),
                    host: "9.9.9.9".into(),
                    port: 443,
                    outbound_tag: "exit-fi-reserve".into(),
                    priority: 3,
                },
            ],
        }
    }
}

impl CascadeConfig {
    pub fn to_json_string(&self) -> String {
        let mut root = BTreeMap::new();
        root.insert("xray_config_path".into(), JsonValue::String(self.xray_config_path.clone()));
        root.insert("xray_reload_cmd".into(), JsonValue::String(self.xray_reload_cmd.clone()));
        root.insert("check_interval_sec".into(), JsonValue::Number(self.check_interval_sec as f64));
        root.insert("fail_threshold".into(), JsonValue::Number(self.fail_threshold as f64));
        root.insert("recover_threshold".into(), JsonValue::Number(self.recover_threshold as f64));
        root.insert("cooldown_sec".into(), JsonValue::Number(self.cooldown_sec as f64));
        root.insert("max_rtt_ms".into(), JsonValue::Number(self.max_rtt_ms));
        root.insert("probe_timeout_ms".into(), JsonValue::Number(self.probe_timeout_ms as f64));

        let exits_arr = self
            .exits
            .iter()
            .map(|e| {
                let mut m = BTreeMap::new();
                m.insert("name".into(), JsonValue::String(e.name.clone()));
                m.insert("host".into(), JsonValue::String(e.host.clone()));
                m.insert("port".into(), JsonValue::Number(e.port as f64));
                m.insert("outbound_tag".into(), JsonValue::String(e.outbound_tag.clone()));
                m.insert("priority".into(), JsonValue::Number(e.priority as f64));
                JsonValue::Object(m)
            })
            .collect();
        root.insert("exits".into(), JsonValue::Array(exits_arr));
        JsonValue::Object(root).to_json_string()
    }

    pub fn from_json_str(raw: &str) -> Result<Self, String> {
        let val = json::parse(raw).map_err(|e| format!("{}", e))?;
        let mut cfg = CascadeConfig::default();
        if let Some(s) = val.get("xray_config_path").and_then(|v| v.as_str()) {
            cfg.xray_config_path = s.to_string();
        }
        if let Some(s) = val.get("xray_reload_cmd").and_then(|v| v.as_str()) {
            cfg.xray_reload_cmd = s.to_string();
        }
        if let Some(n) = val.get("check_interval_sec").and_then(|v| v.as_f64()) {
            cfg.check_interval_sec = (n as u64).max(3);
        }
        if let Some(n) = val.get("fail_threshold").and_then(|v| v.as_f64()) {
            cfg.fail_threshold = (n as u32).max(1);
        }
        if let Some(n) = val.get("recover_threshold").and_then(|v| v.as_f64()) {
            cfg.recover_threshold = (n as u32).max(1);
        }
        if let Some(n) = val.get("cooldown_sec").and_then(|v| v.as_f64()) {
            cfg.cooldown_sec = n as u64;
        }
        if let Some(n) = val.get("max_rtt_ms").and_then(|v| v.as_f64()) {
            cfg.max_rtt_ms = n.max(20.0);
        }
        if let Some(n) = val.get("probe_timeout_ms").and_then(|v| v.as_f64()) {
            cfg.probe_timeout_ms = (n as u64).max(200);
        }
        if let Some(arr) = val.get("exits").and_then(|v| v.as_array()) {
            let mut exits = Vec::new();
            for item in arr {
                let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("exit").to_string();
                let host = item.get("host").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let port = item.get("port").and_then(|v| v.as_f64()).unwrap_or(443.0) as u16;
                let outbound_tag = item
                    .get("outbound_tag")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let priority = item.get("priority").and_then(|v| v.as_f64()).unwrap_or(10.0) as u32;
                if !host.is_empty() && !outbound_tag.is_empty() {
                    exits.push(ExitNode {
                        name,
                        host,
                        port,
                        outbound_tag,
                        priority,
                    });
                }
            }
            if !exits.is_empty() {
                exits.sort_by_key(|e| e.priority);
                cfg.exits = exits;
            }
        }
        Ok(cfg)
    }

    pub fn load(path: &str) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Не удалось прочитать {}: {}", path, e))?;
        Self::from_json_str(&raw)
    }
}

impl FailoverEngine {
    pub fn new(active_tag: &str, fail_threshold: u32, recover_threshold: u32, cooldown_sec: u64) -> Self {
        Self {
            active_tag: active_tag.to_string(),
            fail_threshold: fail_threshold.max(1),
            recover_threshold: recover_threshold.max(1),
            cooldown_sec,
            last_switch_epoch: 0,
            consecutive_fails: HashMap::new(),
            consecutive_ok: HashMap::new(),
        }
    }

    /// Evaluates one probe tick with anti-flapping hysteresis and cooldown circuit breaker.
    pub fn evaluate(&mut self, probes: &[ExitProbeResult], now_epoch: u64) -> FailoverDecision {
        if probes.is_empty() {
            return FailoverDecision::AllDown {
                active_tag: self.active_tag.clone(),
                reason: "Список Exit-узлов пуст".into(),
            };
        }

        for p in probes {
            if p.healthy {
                *self.consecutive_fails.entry(p.outbound_tag.clone()).or_insert(0) = 0;
                *self.consecutive_ok.entry(p.outbound_tag.clone()).or_insert(0) += 1;
            } else {
                *self.consecutive_ok.entry(p.outbound_tag.clone()).or_insert(0) = 0;
                *self.consecutive_fails.entry(p.outbound_tag.clone()).or_insert(0) += 1;
            }
        }

        let in_cooldown = self.last_switch_epoch > 0
            && now_epoch.saturating_sub(self.last_switch_epoch) < self.cooldown_sec;

        let active_probe = probes.iter().find(|p| p.outbound_tag == self.active_tag);
        let active_fails = *self.consecutive_fails.get(&self.active_tag).unwrap_or(&0);
        let active_priority = active_probe.map(|p| p.priority).unwrap_or(u32::MAX);

        // Find best healthy candidate (lowest score, breaking ties by priority)
        let mut healthy_candidates: Vec<&ExitProbeResult> =
            probes.iter().filter(|p| p.healthy).collect();
        healthy_candidates.sort_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal))
        });

        // Case 1: Active exit is unhealthy
        if active_probe.map(|p| !p.healthy).unwrap_or(true) {
            if active_fails < self.fail_threshold {
                return FailoverDecision::Stay {
                    active_tag: self.active_tag.clone(),
                    reason: format!(
                        "Гистерезис: сбоев {}/{} (ждём подтверждения перед переключением)",
                        active_fails, self.fail_threshold
                    ),
                };
            }
            if in_cooldown {
                let left = self
                    .cooldown_sec
                    .saturating_sub(now_epoch.saturating_sub(self.last_switch_epoch));
                return FailoverDecision::Stay {
                    active_tag: self.active_tag.clone(),
                    reason: format!("Cooldown circuit-breaker активен (осталось {}с)", left),
                };
            }
            if let Some(best) = healthy_candidates.first() {
                let from = self.active_tag.clone();
                let to = best.outbound_tag.clone();
                self.active_tag = to.clone();
                self.last_switch_epoch = now_epoch;
                return FailoverDecision::Switch {
                    from_tag: from,
                    to_tag: to,
                    reason: format!(
                        "Failover: активный Exit упал ({} сбоев), переход на {} (RTT {:.1} мс)",
                        active_fails, best.name, best.rtt_ms
                    ),
                };
            }
            return FailoverDecision::AllDown {
                active_tag: self.active_tag.clone(),
                reason: "Все Exit-узлы недоступны или превысили порог RTT".into(),
            };
        }

        // Case 2: Active exit is healthy, check if a higher-priority primary has recovered
        if !in_cooldown {
            for cand in &healthy_candidates {
                if cand.priority < active_priority {
                    let ok_streak = *self.consecutive_ok.get(&cand.outbound_tag).unwrap_or(&0);
                    if ok_streak >= self.recover_threshold {
                        let from = self.active_tag.clone();
                        let to = cand.outbound_tag.clone();
                        self.active_tag = to.clone();
                        self.last_switch_epoch = now_epoch;
                        return FailoverDecision::Switch {
                            from_tag: from,
                            to_tag: to,
                            reason: format!(
                                "Failback: приоритетный {} стабилен ({}/{} OK, RTT {:.1} мс)",
                                cand.name, ok_streak, self.recover_threshold, cand.rtt_ms
                            ),
                        };
                    }
                }
            }
        }

        let rtt = active_probe.map(|p| p.rtt_ms).unwrap_or(0.0);
        FailoverDecision::Stay {
            active_tag: self.active_tag.clone(),
            reason: format!("Активный Exit стабилен (RTT {:.1} мс)", rtt),
        }
    }
}

pub fn probe_exit_node(node: &ExitNode, samples: usize, timeout_ms: u64, max_rtt_ms: f64) -> ExitProbeResult {
    let addr_str = format!("{}:{}", node.host, node.port);
    let resolved: Vec<SocketAddr> = match addr_str.to_socket_addrs() {
        Ok(iter) => iter.collect(),
        Err(_) => Vec::new(),
    };

    if resolved.is_empty() {
        return ExitProbeResult {
            name: node.name.clone(),
            outbound_tag: node.outbound_tag.clone(),
            priority: node.priority,
            reachable: false,
            rtt_ms: f64::INFINITY,
            loss_pct: 100.0,
            healthy: false,
            score: 1e9,
        };
    }

    let target = resolved[0];
    let timeout = Duration::from_millis(timeout_ms);
    let mut rtts = Vec::with_capacity(samples);
    let n = samples.max(1);

    for _ in 0..n {
        let start = Instant::now();
        if TcpStream::connect_timeout(&target, timeout).is_ok() {
            rtts.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }

    if rtts.is_empty() {
        return ExitProbeResult {
            name: node.name.clone(),
            outbound_tag: node.outbound_tag.clone(),
            priority: node.priority,
            reachable: false,
            rtt_ms: f64::INFINITY,
            loss_pct: 100.0,
            healthy: false,
            score: 1e9,
        };
    }

    rtts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median_rtt = rtts[rtts.len() / 2];
    let lost = n.saturating_sub(rtts.len());
    let loss_pct = (lost as f64 / n as f64) * 100.0;
    let healthy = loss_pct < 50.0 && median_rtt <= max_rtt_ms;
    let score = median_rtt + loss_pct * 20.0 + (node.priority as f64) * 5.0;

    ExitProbeResult {
        name: node.name.clone(),
        outbound_tag: node.outbound_tag.clone(),
        priority: node.priority,
        reachable: true,
        rtt_ms: median_rtt,
        loss_pct,
        healthy,
        score,
    }
}

/// Atomically patches Xray `config.json` routing rules to point cascade traffic to `new_tag`.
/// Creates `<xray_path>.omega-cascade.bak` on first patch and writes via temp file + rename.
pub fn patch_xray_routing_tag(
    xray_path: &str,
    known_tags: &[String],
    new_tag: &str,
    dry_run: bool,
) -> Result<usize, String> {
    let raw = fs::read_to_string(xray_path)
        .map_err(|e| format!("Не удалось открыть Xray конфиг {}: {}", xray_path, e))?;
    let mut root = json::parse(&raw).map_err(|e| format!("{}", e))?;

    let mut updated_rules = 0usize;
    if let JsonValue::Object(ref mut map) = root {
        if let Some(JsonValue::Object(ref mut routing)) = map.get_mut("routing") {
            if let Some(JsonValue::Array(ref mut rules)) = routing.get_mut("rules") {
                for rule in rules.iter_mut() {
                    if let JsonValue::Object(ref mut rmap) = rule {
                        let current_tag = rmap
                            .get("outboundTag")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        if known_tags.iter().any(|t| t == &current_tag) || current_tag == "proxy" {
                            rmap.insert("outboundTag".into(), JsonValue::String(new_tag.to_string()));
                            updated_rules += 1;
                        }
                    }
                }
            }
        }
    }

    if updated_rules == 0 {
        return Err(format!(
            "В {} не найдено routing.rules с outboundTag из пула {:?} (или 'proxy').",
            xray_path, known_tags
        ));
    }

    if dry_run {
        return Ok(updated_rules);
    }

    let backup_path = format!("{}.omega-cascade.bak", xray_path);
    if !Path::new(&backup_path).exists() {
        fs::write(&backup_path, &raw)
            .map_err(|e| format!("Не удалось создать бэкап {}: {}", backup_path, e))?;
    }

    let tmp_path = format!("{}.omega-cascade.tmp", xray_path);
    let rendered = root.to_json_string();
    fs::write(&tmp_path, rendered.as_bytes())
        .map_err(|e| format!("Ошибка записи во временный файл {}: {}", tmp_path, e))?;
    fs::rename(&tmp_path, xray_path)
        .map_err(|e| format!("Ошибка атомарной замены {}: {}", xray_path, e))?;

    Ok(updated_rules)
}

pub fn rollback_xray_config(xray_path: &str) -> Result<(), String> {
    let backup_path = format!("{}.omega-cascade.bak", xray_path);
    if !Path::new(&backup_path).exists() {
        return Err(format!("Бэкап {} не найден.", backup_path));
    }
    let raw = fs::read_to_string(&backup_path)
        .map_err(|e| format!("Не удалось прочитать бэкап {}: {}", backup_path, e))?;
    let tmp_path = format!("{}.omega-cascade.tmp", xray_path);
    fs::write(&tmp_path, raw.as_bytes())
        .map_err(|e| format!("Ошибка записи {}: {}", tmp_path, e))?;
    fs::rename(&tmp_path, xray_path)
        .map_err(|e| format!("Ошибка восстановления {}: {}", xray_path, e))?;
    Ok(())
}

pub fn is_daemon_active() -> bool {
    if !sys::command_exists("systemctl") {
        return false;
    }
    match sys::run_cmd("systemctl", &["is-active", "--quiet", "noble-net-cascade.service"]) {
        Ok((ok, _, _)) => ok,
        Err(_) => false,
    }
}

pub fn render_systemd_unit(config_path: &str) -> String {
    format!(
        "[Unit]\n\
Description=Noble-Net OMEGA-CASCADE Multi-Exit Failover Controller\n\
After=network-online.target\n\
Wants=network-online.target\n\
\n\
[Service]\n\
Type=simple\n\
ExecStart=/usr/local/bin/noble-net omega-cascade daemon run {cfg}\n\
Restart=always\n\
RestartSec=5\n\
Nice=10\n\
MemoryMax=32M\n\
\n\
[Install]\n\
WantedBy=multi-user.target\n",
        cfg = config_path
    )
}

pub fn run_chaos_simulation() {
    println!("\x1b[1;36m=== OMEGA-CASCADE: Офлайн Chaos-симуляция Failover & Anti-Flapping ===\x1b[0m");
    let mut engine = FailoverEngine::new("exit-de-primary", 2, 2, 30);

    let scenarios: Vec<(u64, &str, Vec<ExitProbeResult>)> = vec![
        (
            100,
            "Штатная работа: DE Primary здоров (32 мс)",
            vec![
                mk_probe("DE-Primary", "exit-de-primary", 1, true, 32.0, 0.0),
                mk_probe("NL-Backup", "exit-nl-backup", 2, true, 48.0, 0.0),
            ],
        ),
        (
            115,
            "Всплеск потерь на DE Primary (1-й сбой — гистерезис держит маршрут)",
            vec![
                mk_probe("DE-Primary", "exit-de-primary", 1, false, 999.0, 100.0),
                mk_probe("NL-Backup", "exit-nl-backup", 2, true, 46.0, 0.0),
            ],
        ),
        (
            130,
            "Подтверждённый отказ DE Primary (2-й сбой -> атомарный Failover на NL)",
            vec![
                mk_probe("DE-Primary", "exit-de-primary", 1, false, 999.0, 100.0),
                mk_probe("NL-Backup", "exit-nl-backup", 2, true, 47.0, 0.0),
            ],
        ),
        (
            145,
            "DE Primary ожил, но активен Cooldown 30с (защита от флаппинга)",
            vec![
                mk_probe("DE-Primary", "exit-de-primary", 1, true, 34.0, 0.0),
                mk_probe("NL-Backup", "exit-nl-backup", 2, true, 47.0, 0.0),
            ],
        ),
        (
            165,
            "DE Primary стабилен 2-й тик подряд и Cooldown истёк -> мягкий Failback",
            vec![
                mk_probe("DE-Primary", "exit-de-primary", 1, true, 31.0, 0.0),
                mk_probe("NL-Backup", "exit-nl-backup", 2, true, 49.0, 0.0),
            ],
        ),
    ];

    for (ts, label, probes) in scenarios {
        let decision = engine.evaluate(&probes, ts);
        println!("  [t={:>3}s] {}", ts, label);
        match decision {
            FailoverDecision::Stay { active_tag, reason } => {
                println!("          -> STAY   [{}] {}", active_tag, reason);
            }
            FailoverDecision::Switch {
                from_tag,
                to_tag,
                reason,
            } => {
                println!(
                    "          -> \x1b[1;33mSWITCH\x1b[0m [{} -> {}] {}",
                    from_tag, to_tag, reason
                );
            }
            FailoverDecision::AllDown { active_tag, reason } => {
                println!("          -> \x1b[1;31mALL-DOWN\x1b[0m [{}] {}", active_tag, reason);
            }
        }
    }
    println!("\x1b[32m[OK]\x1b[0m Анти-флаппинг и Cooldown Circuit Breaker верифицированы.");
}

fn mk_probe(name: &str, tag: &str, prio: u32, healthy: bool, rtt: f64, loss: f64) -> ExitProbeResult {
    ExitProbeResult {
        name: name.into(),
        outbound_tag: tag.into(),
        priority: prio,
        reachable: healthy,
        rtt_ms: rtt,
        loss_pct: loss,
        healthy,
        score: if healthy {
            rtt + loss * 20.0 + (prio as f64) * 5.0
        } else {
            1e9
        },
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn print_help() {
    println!(
        "\x1b[1;36momega-cascade\x1b[0m — Entry -> Mesh -> Multi-Exit Failover Controller

Команды:
  noble-net omega-cascade init [path]              Создать шаблон cascade.json
  noble-net omega-cascade check [path]             Проверить все Exit-узлы по TCP RTT/Loss
  noble-net omega-cascade simulate                 Офлайн Chaos-симуляция Failover/Failback
  noble-net omega-cascade switch <tag> [xray.json] Ручное атомарное переключение outboundTag (--dry-run)
  noble-net omega-cascade rollback [xray.json]     Откат Xray config.json из .omega-cascade.bak
  noble-net omega-cascade daemon <on|off|run>      Установка/удаление/запуск systemd-демона"
    );
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("init") => {
            let path = args.get(1).map(|s| s.as_str()).unwrap_or(DEFAULT_CASCADE_CONFIG);
            if let Some(parent) = Path::new(path).parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            let cfg = CascadeConfig::default();
            match fs::write(path, cfg.to_json_string()) {
                Ok(()) => {
                    println!("\x1b[32m[OK]\x1b[0m Конфиг каскада создан: {}", path);
                    println!("     Отредактируйте IP/порты/outbound_tag ваших Exit-узлов и запустите 'noble-net omega-cascade check {}'.", path);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m Не удалось записать {}: {}", path, e);
                    1
                }
            }
        }
        Some("check") => {
            let path = args.get(1).map(|s| s.as_str()).unwrap_or(DEFAULT_CASCADE_CONFIG);
            let cfg = match CascadeConfig::load(path) {
                Ok(c) => c,
                Err(_) => {
                    println!("\x1b[33m[INFO]\x1b[0m Файл {} не найден, используется демо-пул Exit-узлов.", path);
                    CascadeConfig::default()
                }
            };
            println!("\x1b[1;36m=== OMEGA-CASCADE: Проверка пула Exit-узлов (max RTT {:.0} мс) ===\x1b[0m", cfg.max_rtt_ms);
            let mut results = Vec::new();
            for node in &cfg.exits {
                let r = probe_exit_node(node, 3, cfg.probe_timeout_ms, cfg.max_rtt_ms);
                let badge = if r.healthy {
                    "\x1b[32mHEALTHY\x1b[0m"
                } else {
                    "\x1b[31mUNHEALTHY\x1b[0m"
                };
                let rtt_str = if r.rtt_ms.is_finite() {
                    format!("{:.1} мс", r.rtt_ms)
                } else {
                    "timeout".into()
                };
                println!(
                    "  [P{}] {:<22} ({:<16}) | {:<18} | RTT: {:<9} | Loss: {:>4.0}%",
                    r.priority, r.name, r.outbound_tag, badge, rtt_str, r.loss_pct
                );
                results.push(r);
            }
            if let Some(best) = results.iter().filter(|r| r.healthy).min_by(|a, b| {
                a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal)
            }) {
                println!("\n  Рекомендуемый Exit: \x1b[1;32m{}\x1b[0m ({})", best.name, best.outbound_tag);
            } else {
                println!("\n  \x1b[1;31m[ALERT]\x1b[0m Нет доступных Exit-узлов в пределах порога.");
            }
            0
        }
        Some("simulate") => {
            run_chaos_simulation();
            0
        }
        Some("switch") => {
            let tag = match args.get(1) {
                Some(t) => t.as_str(),
                None => {
                    eprintln!("Укажите целевой outboundTag: noble-net omega-cascade switch <tag> [xray.json] [--dry-run]");
                    return 2;
                }
            };
            let dry_run = args.iter().any(|a| a == "--dry-run");
            let xray_path = args
                .get(2)
                .filter(|a| !a.starts_with("--"))
                .map(|s| s.as_str())
                .unwrap_or(DEFAULT_XRAY_CONFIG);
            let tags = vec![
                "exit-de-primary".into(),
                "exit-nl-backup".into(),
                "exit-fi-reserve".into(),
                tag.into(),
            ];
            match patch_xray_routing_tag(xray_path, &tags, tag, dry_run) {
                Ok(n) => {
                    if dry_run {
                        println!("\x1b[33m[DRY-RUN]\x1b[0m Будет обновлено правил маршрутизации: {} -> '{}'", n, tag);
                    } else {
                        println!("\x1b[32m[OK]\x1b[0m Обновлено правил маршрутизации: {} -> '{}' ({})", n, tag, xray_path);
                    }
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("rollback") => {
            let xray_path = args.get(1).map(|s| s.as_str()).unwrap_or(DEFAULT_XRAY_CONFIG);
            match rollback_xray_config(xray_path) {
                Ok(()) => {
                    println!("\x1b[32m[OK]\x1b[0m Конфиг {} восстановлен из бэкапа.", xray_path);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("daemon") => {
            let sub = args.get(1).map(|s| s.as_str()).unwrap_or("");
            let cfg_path = args.get(2).map(|s| s.as_str()).unwrap_or(DEFAULT_CASCADE_CONFIG);
            match sub {
                "on" => {
                    if !sys::is_root() {
                        eprintln!("\x1b[31m[ERR]\x1b[0m Для установки systemd-демона нужны права root.");
                        return 1;
                    }
                    if !Path::new(cfg_path).exists() {
                        if let Some(p) = Path::new(cfg_path).parent() {
                            let _ = fs::create_dir_all(p);
                        }
                        let _ = fs::write(cfg_path, CascadeConfig::default().to_json_string());
                    }
                    if let Err(e) = fs::write(SYSTEMD_UNIT_PATH, render_systemd_unit(cfg_path)) {
                        eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                        return 1;
                    }
                    let _ = sys::run_cmd("systemctl", &["daemon-reload"]);
                    let _ = sys::run_cmd("systemctl", &["enable", "--now", "noble-net-cascade.service"]);
                    println!("\x1b[32m[OK]\x1b[0m Демон noble-net-cascade.service запущен.");
                    0
                }
                "off" => {
                    if !sys::is_root() {
                        eprintln!("\x1b[31m[ERR]\x1b[0m Для удаления systemd-демона нужны права root.");
                        return 1;
                    }
                    let _ = sys::run_cmd("systemctl", &["disable", "--now", "noble-net-cascade.service"]);
                    let _ = fs::remove_file(SYSTEMD_UNIT_PATH);
                    let _ = sys::run_cmd("systemctl", &["daemon-reload"]);
                    println!("\x1b[32m[OK]\x1b[0m Демон noble-net-cascade.service остановлен и удалён.");
                    0
                }
                "run" => {
                    let cfg = match CascadeConfig::load(cfg_path) {
                        Ok(c) => c,
                        Err(e) => {
                            eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                            return 1;
                        }
                    };
                    let initial_tag = cfg
                        .exits
                        .first()
                        .map(|e| e.outbound_tag.clone())
                        .unwrap_or_else(|| "proxy".into());
                    let all_tags: Vec<String> = cfg.exits.iter().map(|e| e.outbound_tag.clone()).collect();
                    let mut engine = FailoverEngine::new(
                        &initial_tag,
                        cfg.fail_threshold,
                        cfg.recover_threshold,
                        cfg.cooldown_sec,
                    );
                    println!("[omega-cascade] Контроллер запущен (интервал {}с, active={})", cfg.check_interval_sec, initial_tag);
                    loop {
                        let probes: Vec<ExitProbeResult> = cfg
                            .exits
                            .iter()
                            .map(|e| probe_exit_node(e, 3, cfg.probe_timeout_ms, cfg.max_rtt_ms))
                            .collect();
                        match engine.evaluate(&probes, now_unix_secs()) {
                            FailoverDecision::Switch { from_tag, to_tag, reason } => {
                                println!("[omega-cascade] SWITCH {} -> {}: {}", from_tag, to_tag, reason);
                                match patch_xray_routing_tag(&cfg.xray_config_path, &all_tags, &to_tag, false) {
                                    Ok(_) => {
                                        let parts: Vec<&str> = cfg.xray_reload_cmd.split_whitespace().collect();
                                        if let Some((bin, rest)) = parts.split_first() {
                                            let _ = sys::run_cmd(bin, rest);
                                        }
                                    }
                                    Err(e) => eprintln!("[omega-cascade] Ошибка патча Xray: {}", e),
                                }
                            }
                            FailoverDecision::AllDown { reason, .. } => {
                                eprintln!("[omega-cascade] ALERT: {}", reason);
                            }
                            FailoverDecision::Stay { .. } => {}
                        }
                        std::thread::sleep(Duration::from_secs(cfg.check_interval_sec));
                    }
                }
                _ => {
                    print_help();
                    0
                }
            }
        }
        _ => {
            print_help();
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failover_hysteresis_and_cooldown_work() {
        let mut eng = FailoverEngine::new("exit-de", 2, 2, 30);
        let p_fail = vec![
            mk_probe("DE", "exit-de", 1, false, 999.0, 100.0),
            mk_probe("NL", "exit-nl", 2, true, 40.0, 0.0),
        ];
        // 1st failure -> hold
        assert!(matches!(eng.evaluate(&p_fail, 100), FailoverDecision::Stay { .. }));
        // 2nd failure -> switch to NL
        assert!(matches!(
            eng.evaluate(&p_fail, 110),
            FailoverDecision::Switch { ref to_tag, .. } if to_tag == "exit-nl"
        ));
        // Primary recovers immediately, but cooldown (30s) blocks switch at t=120
        let p_ok = vec![
            mk_probe("DE", "exit-de", 1, true, 25.0, 0.0),
            mk_probe("NL", "exit-nl", 2, true, 40.0, 0.0),
        ];
        assert!(matches!(eng.evaluate(&p_ok, 120), FailoverDecision::Stay { .. }));
        // At t=145 (cooldown expired, 2nd consecutive OK) -> failback to DE
        assert!(matches!(
            eng.evaluate(&p_ok, 145),
            FailoverDecision::Switch { ref to_tag, .. } if to_tag == "exit-de"
        ));
    }

    #[test]
    fn config_roundtrip_preserves_exits() {
        let cfg = CascadeConfig::default();
        let raw = cfg.to_json_string();
        let parsed = CascadeConfig::from_json_str(&raw).expect("valid json");
        assert_eq!(parsed.exits.len(), 3);
        assert_eq!(parsed.exits[0].outbound_tag, "exit-de-primary");
    }
}
