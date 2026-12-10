// SPDX-License-Identifier: MIT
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
