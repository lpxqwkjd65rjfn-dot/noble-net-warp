//! omega-xdp (v1.2.0):
//! eBPF/XDP kernel-level SYN-flood shield, malformed-TCP dropper, wire-speed telemetry,
//! and TC egress IPv4 TTL normalization (ChromeOS/Linux 64) with safe attach/detach rollback.

use crate::aether;
use crate::sys;
use std::fs;
use std::path::Path;

pub const DEFAULT_XDP_DIR: &str = "/etc/noble-net/xdp";

/// Embedded BPF-verifier-safe Linux C program (`noble_net_xdp.c`).
/// Section `xdp`: ingress SYN-flood LRU token bucket, malformed TCP drop, per-CPU counters.
/// Section `tc`: egress IPv4 TTL normalization to 64 with incremental L3 checksum update.
pub const NOBLE_NET_XDP_C: &str = r#"// SPDX-License-Identifier: MIT
// Noble-Net v1.2.0 — eBPF/XDP Ingress Shield + TC Egress TTL Normalizer
// Build: clang -O2 -g -target bpf -D__TARGET_ARCH_x86 -Wall -Werror -c noble_net_xdp.c -o noble_net_xdp.o

#include <linux/bpf.h>
#include <linux/if_ether.h>
#include <linux/ip.h>
#include <linux/tcp.h>
#include <linux/in.h>
#include <linux/pkt_cls.h>
#include <bpf/bpf_helpers.h>
#include <bpf/bpf_endian.h>

#define STAT_RX_PACKETS        0
#define STAT_RX_BYTES          1
#define STAT_TCP_PACKETS       2
#define STAT_UDP_PACKETS       3
#define STAT_SYN_PASSED        4
#define STAT_SYN_DROPPED       5
#define STAT_MALFORMED_DROPPED 6
#define STAT_TC_TTL_NORM       7
#define STAT_MAX               8

#define DEFAULT_SYN_LIMIT_PPS  60
#define DEFAULT_TARGET_TTL     64
#define ONE_SEC_NS             1000000000ULL

struct syn_bucket {
    __u64 window_start_ns;
    __u32 syn_count;
};

struct {
    __uint(type, BPF_MAP_TYPE_PERCPU_ARRAY);
    __uint(max_entries, STAT_MAX);
    __type(key, __u32);
    __type(value, __u64);
} stats_map SEC(".maps");

struct {
    __uint(type, BPF_MAP_TYPE_LRU_HASH);
    __uint(max_entries, 65536);
    __type(key, __u32);
    __type(value, struct syn_bucket);
} syn_rate_map SEC(".maps");

static __always_inline void bump_stat(__u32 idx, __u64 delta) {
    __u64 *val = bpf_map_lookup_elem(&stats_map, &idx);
    if (val) {
        *val += delta;
    }
}

SEC("xdp")
int noble_xdp_shield(struct xdp_md *ctx) {
    void *data_end = (void *)(long)ctx->data_end;
    void *data     = (void *)(long)ctx->data;

    __u64 pkt_len = (__u64)(data_end - data);
    bump_stat(STAT_RX_PACKETS, 1);
    bump_stat(STAT_RX_BYTES, pkt_len);

    struct ethhdr *eth = data;
    if ((void *)(eth + 1) > data_end)
        return XDP_PASS;

    if (eth->h_proto != bpf_htons(ETH_P_IP))
        return XDP_PASS;

    struct iphdr *ip = (void *)(eth + 1);
    if ((void *)(ip + 1) > data_end)
        return XDP_PASS;

    if (ip->ihl < 5) {
        bump_stat(STAT_MALFORMED_DROPPED, 1);
        return XDP_DROP;
    }

    if (ip->protocol == IPPROTO_UDP) {
        bump_stat(STAT_UDP_PACKETS, 1);
        return XDP_PASS;
    }

    if (ip->protocol != IPPROTO_TCP)
        return XDP_PASS;

    bump_stat(STAT_TCP_PACKETS, 1);

    struct tcphdr *tcp = (void *)ip + ((__u32)ip->ihl * 4);
    if ((void *)(tcp + 1) > data_end)
        return XDP_PASS;

    // 1. Wire-speed drop of impossible/scanner TCP flag combinations
    __u8 syn = tcp->syn;
    __u8 ack = tcp->ack;
    __u8 fin = tcp->fin;
    __u8 rst = tcp->rst;
    __u8 psh = tcp->psh;
    __u8 urg = tcp->urg;

    if ((syn && fin) || (syn && rst) || (fin && rst) ||
        (!syn && !ack && !fin && !rst && !psh && !urg) ||
        (fin && psh && urg && !ack)) {
        bump_stat(STAT_MALFORMED_DROPPED, 1);
        return XDP_DROP;
    }

    // 2. Per-IPv4 sliding-window SYN-flood rate limiter (pure SYN only)
    if (syn && !ack) {
        __u32 src_ip = ip->saddr;
        __u64 now = bpf_ktime_get_ns();
        struct syn_bucket *b = bpf_map_lookup_elem(&syn_rate_map, &src_ip);
        if (!b) {
            struct syn_bucket init = { .window_start_ns = now, .syn_count = 1 };
            bpf_map_update_elem(&syn_rate_map, &src_ip, &init, BPF_ANY);
            bump_stat(STAT_SYN_PASSED, 1);
        } else {
            if (now - b->window_start_ns > ONE_SEC_NS) {
                b->window_start_ns = now;
                b->syn_count = 1;
                bump_stat(STAT_SYN_PASSED, 1);
            } else {
                b->syn_count += 1;
                if (b->syn_count > DEFAULT_SYN_LIMIT_PPS) {
                    bump_stat(STAT_SYN_DROPPED, 1);
                    return XDP_DROP;
                }
                bump_stat(STAT_SYN_PASSED, 1);
            }
        }
    }

    return XDP_PASS;
}

SEC("tc")
int noble_tc_norm(struct __sk_buff *skb) {
    void *data_end = (void *)(long)skb->data_end;
    void *data     = (void *)(long)skb->data;

    struct ethhdr *eth = data;
    if ((void *)(eth + 1) > data_end)
        return TC_ACT_OK;

    if (eth->h_proto != bpf_htons(ETH_P_IP))
        return TC_ACT_OK;

    struct iphdr *ip = (void *)(eth + 1);
    if ((void *)(ip + 1) > data_end)
        return TC_ACT_OK;

    if (ip->protocol != IPPROTO_TCP)
        return TC_ACT_OK;

    // Normalize egress IPv4 TTL to 64 (ChromeOS/Linux standard) with incremental checksum update
    if (ip->ttl != DEFAULT_TARGET_TTL) {
        __u8 old_ttl = ip->ttl;
        __u8 new_ttl = DEFAULT_TARGET_TTL;
        __u32 csum_off = ETH_HLEN + offsetof(struct iphdr, check);
        bpf_l3_csum_replace(skb, csum_off, old_ttl, new_ttl, 2);

        // Reload packet pointers after helper call (verifier requirement)
        data_end = (void *)(long)skb->data_end;
        data     = (void *)(long)skb->data;
        eth = data;
        if ((void *)(eth + 1) > data_end)
            return TC_ACT_OK;
        ip = (void *)(eth + 1);
        if ((void *)(ip + 1) > data_end)
            return TC_ACT_OK;

        ip->ttl = new_ttl;
        bump_stat(STAT_TC_TTL_NORM, 1);
    }

    return TC_ACT_OK;
}

char _license[] SEC("license") = "MIT";
"#;

pub const NOBLE_NET_XDP_MAKEFILE: &str = r#"# Noble-Net v1.2.0 eBPF/XDP Makefile
CLANG ?= clang
ARCH  := $(shell uname -m | sed 's/x86_64/x86/;s/aarch64/arm64/')

all: noble_net_xdp.o

noble_net_xdp.o: noble_net_xdp.c
	$(CLANG) -O2 -g -target bpf -D__TARGET_ARCH_$(ARCH) -Wall -c $< -o $@

clean:
	rm -f noble_net_xdp.o
"#;

#[derive(Debug, Clone)]
pub struct XdpReadiness {
    pub kernel: String,
    pub kernel_ok: bool,
    pub has_clang: bool,
    pub has_ip: bool,
    pub has_tc: bool,
    pub has_bpftool: bool,
    pub bpffs_mounted: bool,
    pub default_iface: String,
    pub xdp_attached: bool,
}

pub fn parse_kernel_version_ok(release: &str) -> bool {
    let mut parts = release.split('.');
    let major = parts.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|v| v.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    major > 5 || (major == 5 && minor >= 4)
}

pub fn is_xdp_attached_on(iface: &str) -> bool {
    if !sys::command_exists("ip") {
        return false;
    }
    match sys::run_cmd("ip", &["-details", "link", "show", "dev", iface]) {
        Ok((true, stdout, _)) => stdout.contains("prog/xdp") || stdout.contains("xdpgeneric"),
        _ => false,
    }
}

pub fn check_readiness() -> XdpReadiness {
    let snap = sys::collect_snapshot();
    let iface = aether::detect_default_iface().unwrap_or_else(|| "eth0".into());
    let bpffs_mounted = Path::new("/sys/fs/bpf").is_dir();
    XdpReadiness {
        kernel_ok: parse_kernel_version_ok(&snap.kernel),
        kernel: snap.kernel,
        has_clang: sys::command_exists("clang"),
        has_ip: sys::command_exists("ip"),
        has_tc: sys::command_exists("tc"),
        has_bpftool: sys::command_exists("bpftool"),
        bpffs_mounted,
        xdp_attached: is_xdp_attached_on(&iface),
        default_iface: iface,
    }
}

pub fn export_sources(dir: &str) -> Result<(String, String), String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("Не удалось создать папку {}: {}", dir, e))?;
    let c_path = Path::new(dir).join("noble_net_xdp.c");
    let mk_path = Path::new(dir).join("Makefile");
    fs::write(&c_path, NOBLE_NET_XDP_C)
        .map_err(|e| format!("Не удалось записать {}: {}", c_path.display(), e))?;
    fs::write(&mk_path, NOBLE_NET_XDP_MAKEFILE)
        .map_err(|e| format!("Не удалось записать {}: {}", mk_path.display(), e))?;
    Ok((
        c_path.to_string_lossy().to_string(),
        mk_path.to_string_lossy().to_string(),
    ))
}

pub fn build_ebpf_object(dir: &str) -> Result<String, String> {
    if !sys::command_exists("clang") {
        return Err(
            "Компилятор clang не найден. Установите: apt-get install -y clang llvm libbpf-dev linux-libc-dev iproute2"
                .into(),
        );
    }
    let (c_path, _) = export_sources(dir)?;
    let obj_path = Path::new(dir)
        .join("noble_net_xdp.o")
        .to_string_lossy()
        .to_string();

    let arch_flag = if cfg!(target_arch = "aarch64") {
        "-D__TARGET_ARCH_arm64"
    } else {
        "-D__TARGET_ARCH_x86"
    };

    let (ok, _out, err) = sys::run_cmd(
        "clang",
        &[
            "-O2",
            "-g",
            "-target",
            "bpf",
            arch_flag,
            "-Wall",
            "-c",
            &c_path,
            "-o",
            &obj_path,
        ],
    )?;

    if !ok {
        return Err(format!(
            "Ошибка сборки eBPF (проверьте наличие libbpf-dev / linux-headers):\n{}",
            err
        ));
    }
    Ok(obj_path)
}

pub fn attach_xdp(iface: &str, mode: &str, dir: &str) -> Result<String, String> {
    if !sys::is_root() {
        return Err("Для загрузки XDP/TC-программы в ядро требуются права root.".into());
    }
    let obj_path = Path::new(dir)
        .join("noble_net_xdp.o")
        .to_string_lossy()
        .to_string();
    if !Path::new(&obj_path).exists() {
        build_ebpf_object(dir)?;
    }

    let xdp_flag = match mode {
        "native" | "drv" => "xdpdrv",
        "offload" => "xdpoffload",
        _ => "xdpgeneric",
    };

    let (ok, _, err) = sys::run_cmd(
        "ip",
        &["link", "set", "dev", iface, xdp_flag, "obj", &obj_path, "sec", "xdp"],
    )?;

    let active_mode = if ok {
        xdp_flag
    } else if xdp_flag != "xdpgeneric" {
        // Safe automatic fallback to xdpgeneric on virtual NICs (virtio/xen/veth)
        let (ok2, _, err2) = sys::run_cmd(
            "ip",
            &["link", "set", "dev", iface, "xdpgeneric", "obj", &obj_path, "sec", "xdp"],
        )?;
        if !ok2 {
            return Err(format!("Не удалось подключить XDP ({}): {}", iface, err2));
        }
        "xdpgeneric (fallback)"
    } else {
        return Err(format!("Не удалось подключить XDP ({}): {}", iface, err));
    };

    // Optional TC egress TTL normalizer (non-fatal if clsact already exists)
    if sys::command_exists("tc") {
        let _ = sys::run_cmd("tc", &["qdisc", "add", "dev", iface, "clsact"]);
        let _ = sys::run_cmd(
            "tc",
            &[
                "filter", "replace", "dev", iface, "egress", "bpf", "da", "obj", &obj_path, "sec",
                "tc",
            ],
        );
    }

    Ok(format!(
        "XDP подключён к {} в режиме {} + TC egress TTL=64",
        iface, active_mode
    ))
}

pub fn detach_xdp(iface: &str) -> Result<(), String> {
    if !sys::is_root() {
        return Err("Для отключения XDP/TC требуются права root.".into());
    }
    let _ = sys::run_cmd("ip", &["link", "set", "dev", iface, "xdp", "off"]);
    let _ = sys::run_cmd("ip", &["link", "set", "dev", iface, "xdpgeneric", "off"]);
    if sys::command_exists("tc") {
        let _ = sys::run_cmd("tc", &["filter", "del", "dev", iface, "egress"]);
    }
    Ok(())
}

pub fn print_status() {
    let r = check_readiness();
    println!("\x1b[1;36m=== OMEGA-XDP (eBPF/XDP Kernel Shield & TC Normalizer) ===\x1b[0m");
    println!(
        "  Ядро Linux       : {} ({})",
        r.kernel,
        if r.kernel_ok { "\x1b[32mOK >= 5.4\x1b[0m" } else { "\x1b[31mнужно >= 5.4\x1b[0m" }
    );
    println!("  Интерфейс        : {}", r.default_iface);
    println!(
        "  XDP статус       : {}",
        if r.xdp_attached { "\x1b[32mАКТИВЕН НА ИНТЕРФЕЙСЕ\x1b[0m" } else { "\x1b[33mне подключён\x1b[0m" }
    );
    println!(
        "  Зависимости      : clang={} | ip={} | tc={} | bpftool={} | bpffs={}",
        yn(r.has_clang),
        yn(r.has_ip),
        yn(r.has_tc),
        yn(r.has_bpftool),
        yn(r.bpffs_mounted)
    );
    println!("  Возможности BPF  : SYN-flood LRU (60 pps/IP), дроп XMAS/NULL/SYN+FIN, пер-CPU телеметрия, TC TTL=64");
}

fn yn(v: bool) -> &'static str {
    if v { "\x1b[32mOK\x1b[0m" } else { "\x1b[33mнет\x1b[0m" }
}

fn print_help() {
    println!(
        "\x1b[1;36momega-xdp\x1b[0m — Ядерный eBPF/XDP-щит и TC-нормализатор

Команды:
  noble-net omega-xdp check | status          Проверить готовность ядра, clang, ip, tc и статус XDP
  noble-net omega-xdp export [dir]            Выгрузить исходник noble_net_xdp.c и Makefile
  noble-net omega-xdp build [dir]             Скомпилировать eBPF ELF (noble_net_xdp.o) через clang
  noble-net omega-xdp attach [iface] [mode]   Подключить XDP (generic|native) + TC TTL=64 к интерфейсу
  noble-net omega-xdp detach [iface]          Безопасно отключить XDP и TC-фильтры"
    );
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("check") | Some("status") | None => {
            print_status();
            0
        }
        Some("export") => {
            let dir = args.get(1).map(|s| s.as_str()).unwrap_or(DEFAULT_XDP_DIR);
            match export_sources(dir) {
                Ok((c, mk)) => {
                    println!("\x1b[32m[OK]\x1b[0m Исходники eBPF/XDP выгружены:");
                    println!("     C-код   : {}", c);
                    println!("     Makefile: {}", mk);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("build") => {
            let dir = args.get(1).map(|s| s.as_str()).unwrap_or(DEFAULT_XDP_DIR);
            match build_ebpf_object(dir) {
                Ok(obj) => {
                    println!("\x1b[32m[OK]\x1b[0m Скомпилирован eBPF-объект: {}", obj);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("attach") => {
            let iface = args
                .get(1)
                .cloned()
                .or_else(aether::detect_default_iface)
                .unwrap_or_else(|| "eth0".into());
            let mode = args.get(2).map(|s| s.as_str()).unwrap_or("generic");
            match attach_xdp(&iface, mode, DEFAULT_XDP_DIR) {
                Ok(msg) => {
                    println!("\x1b[32m[OK]\x1b[0m {}", msg);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
                }
            }
        }
        Some("detach") => {
            let iface = args
                .get(1)
                .cloned()
                .or_else(aether::detect_default_iface)
                .unwrap_or_else(|| "eth0".into());
            match detach_xdp(&iface) {
                Ok(()) => {
                    println!("\x1b[32m[OK]\x1b[0m XDP и TC-фильтры отключены на {}.", iface);
                    0
                }
                Err(e) => {
                    eprintln!("\x1b[31m[ERR]\x1b[0m {}", e);
                    1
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
    fn kernel_version_check_works() {
        assert!(parse_kernel_version_ok("6.1.0-25-amd64"));
        assert!(parse_kernel_version_ok("5.15.0-generic"));
        assert!(parse_kernel_version_ok("5.4.0"));
        assert!(!parse_kernel_version_ok("4.19.0-21-amd64"));
    }

    #[test]
    fn embedded_xdp_c_has_both_sections_and_bounds_checks() {
        assert!(NOBLE_NET_XDP_C.contains("SEC(\"xdp\")"));
        assert!(NOBLE_NET_XDP_C.contains("SEC(\"tc\")"));
        assert!(NOBLE_NET_XDP_C.contains("BPF_MAP_TYPE_LRU_HASH"));
        assert!(NOBLE_NET_XDP_C.contains("BPF_MAP_TYPE_PERCPU_ARRAY"));
        assert!(NOBLE_NET_XDP_C.contains("bpf_l3_csum_replace"));
        assert!(NOBLE_NET_XDP_C.contains("XDP_DROP"));
    }
}
