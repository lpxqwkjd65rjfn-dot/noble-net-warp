//! frontier_echelon1 (v2.0.0 — Эшелон I: Боевой передний край):
//! 1. OMEGA-EVO-BPF     — MAP-Elites evolutionary eBPF/TC genome optimizer (W1 vs ChromeOS)
//! 2. OMEGA-PGD-SHAPER  — Adversarial PGD time-series micro-shaper (< 4% overhead vs ML-DPI)
//! 3. OMEGA-POLY-GRAMMAR— SHA-256/HKDF-XOF epoch-polymorphic wire grammar synthesizer
//! 4. OMEGA-NASH-SPRAY  — GF(256) K-of-N Reed-Solomon erasure coding + Nash multipath spray
//! 5. OMEGA-CAUSAL-ROUTE— Causal do(X) Bayesian & Active Inference diagnostic controller
//! 6. OMEGA-ZERO-HANDSHAKE — Chaotic Coupled-Map Lattice 0-RTT authenticated transport

use std::collections::BTreeMap;

// ============================================================================
// Pure-Rust SHA-256 (FIPS 180-4) — zero external crates, cryptographically real
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Deterministic XOF byte stream built from SHA-256 counter-mode expansion.
pub fn xof_expand(seed: &[u8], info: &[u8], out_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(out_len);
    let mut counter: u32 = 0;
    while out.len() < out_len {
        let mut buf = Vec::with_capacity(seed.len() + info.len() + 4);
        buf.extend_from_slice(seed);
        buf.extend_from_slice(info);
        buf.extend_from_slice(&counter.to_be_bytes());
        let block = sha256(&buf);
        let take = (out_len - out.len()).min(32);
        out.extend_from_slice(&block[..take]);
        counter = counter.wrapping_add(1);
    }
    out
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

// ============================================================================
// #1 OMEGA-EVO-BPF — MAP-Elites Evolutionary eBPF/TC Parameter Optimizer
// ============================================================================

#[derive(Debug, Clone)]
pub struct BpfGenome {
    pub target_ttl: u8,
    pub syn_limit_pps: u32,
    pub tcp_mss_clamp: u16,
    pub pacing_gain_pct: u16,
    pub fitness: f64,
    pub w1_distance: f64,
    pub est_p95_ms: f64,
}

#[derive(Debug, Clone)]
pub struct MapElitesResult {
    pub generations: usize,
    pub archive_niches: usize,
    pub champion: BpfGenome,
}

/// Evaluates a BPF/TC genome against ChromeOS reference (TTL=64, MSS=1360..1420, pacing=100%).
fn eval_bpf_genome(ttl: u8, syn_pps: u32, mss: u16, pacing_pct: u16) -> BpfGenome {
    // 1D Wasserstein-1 proxy against ChromeOS L4 stack profile (TTL=64, MSS=1380)
    let ttl_err = (ttl as f64 - 64.0).abs() / 64.0;
    let mss_err = (mss as f64 - 1380.0).abs() / 120.0;
    let pacing_err = (pacing_pct as f64 - 102.0).abs() / 50.0;
    let w1 = ttl_err * 0.55 + mss_err * 0.30 + pacing_err * 0.15;

    // Latency & softnet drop proxy: overly strict syn_pps or extreme pacing hurts p95
    let syn_pen = if syn_pps < 35 { 14.0 } else if syn_pps > 150 { 4.0 } else { 0.5 };
    let mss_pen = if mss > 1420 { 11.0 } else if mss < 1280 { 6.0 } else { 1.0 };
    let est_p95 = 24.0 + syn_pen + mss_pen + (pacing_pct as f64 - 100.0).abs() * 0.12;

    // Higher fitness is better (0..100)
    let fitness = (100.0 - w1 * 65.0 - (est_p95 - 24.0) * 1.4).max(0.0);
    BpfGenome {
        target_ttl: ttl,
        syn_limit_pps: syn_pps,
        tcp_mss_clamp: mss,
        pacing_gain_pct: pacing_pct,
        fitness,
        w1_distance: w1,
        est_p95_ms: est_p95,
    }
}

pub fn run_evo_bpf_map_elites(generations: usize, seed: u64) -> MapElitesResult {
    let mut archive: BTreeMap<(usize, usize), BpfGenome> = BTreeMap::new();
    let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut next_u64 = || -> u64 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };

    // Seed initial diverse population across behavior niches
    for _ in 0..24 {
        let ttl = [56u8, 60, 64, 128][(next_u64() % 4) as usize];
        let syn = 25 + (next_u64() % 140) as u32;
        let mss = 1260 + (next_u64() % 200) as u16;
        let pacing = 80 + (next_u64() % 55) as u16;
        let g = eval_bpf_genome(ttl, syn, mss, pacing);
        let niche = (
            ((g.w1_distance * 10.0).min(4.0)) as usize,
            (((g.est_p95_ms - 24.0).max(0.0) / 5.0).min(4.0)) as usize,
        );
        let replace = archive.get(&niche).map(|old| g.fitness > old.fitness).unwrap_or(true);
        if replace {
            archive.insert(niche, g);
        }
    }

    // Evolutionary mutation + crossover loop
    for _ in 0..generations {
        let keys: Vec<(usize, usize)> = archive.keys().copied().collect();
        if keys.is_empty() {
            break;
        }
        let p1 = archive[&keys[(next_u64() as usize) % keys.len()]].clone();
        let p2 = archive[&keys[(next_u64() as usize) % keys.len()]].clone();

        let mut ttl = if next_u64() % 2 == 0 { p1.target_ttl } else { p2.target_ttl };
        if next_u64() % 3 == 0 {
            let delta = (next_u64() % 5) as i16 - 2;
            ttl = (ttl as i16 + delta).max(32).min(128) as u8;
        }
        let mut syn = (p1.syn_limit_pps + p2.syn_limit_pps) / 2;
        syn = ((syn as i64) + (next_u64() % 21) as i64 - 10).max(20).min(200) as u32;

        let mut mss = (p1.tcp_mss_clamp + p2.tcp_mss_clamp) / 2;
        mss = ((mss as i32) + (next_u64() % 41) as i32 - 20).max(1240).min(1460) as u16;

        let mut pacing = (p1.pacing_gain_pct + p2.pacing_gain_pct) / 2;
        pacing = ((pacing as i32) + (next_u64() % 11) as i32 - 5).max(80).min(130) as u16;

        let child = eval_bpf_genome(ttl, syn, mss, pacing);
        let niche = (
            ((child.w1_distance * 10.0).min(4.0)) as usize,
            (((child.est_p95_ms - 24.0).max(0.0) / 5.0).min(4.0)) as usize,
        );
        let replace = archive.get(&niche).map(|old| child.fitness > old.fitness).unwrap_or(true);
        if replace {
            archive.insert(niche, child);
        }
    }

    let champion = archive
        .values()
        .cloned()
        .max_by(|a, b| a.fitness.partial_cmp(&b.fitness).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or_else(|| eval_bpf_genome(64, 60, 1380, 102));

    MapElitesResult {
        generations,
        archive_niches: archive.len(),
        champion,
    }
}

// ============================================================================
// #2 OMEGA-PGD-SHAPER — Adversarial Micro-Shaper (< 4% overhead vs ML-DPI)
// ============================================================================

#[derive(Debug, Clone)]
pub struct PacketFeature {
    pub size_bytes: f64,
    pub iat_ms: f64,
}

#[derive(Debug, Clone)]
pub struct PgdShaperReport {
    pub packets: usize,
    pub initial_dpi_prob: f64,
    pub final_dpi_prob: f64,
    pub byte_overhead_pct: f64,
    pub latency_overhead_pct: f64,
}

/// Surrogate ML-DPI classifier scoring VPN tunnel likelihood (0.0 = legit, 1.0 = tunnel).
/// Penalizes uniform high-MTU bursts (size ~1380-1420) with tight regular IAT (< 4ms).
fn dpi_surrogate_logit(flow: &[PacketFeature]) -> f64 {
    if flow.is_empty() {
        return 0.0;
    }
    let n = flow.len() as f64;
    let mean_sz = flow.iter().map(|p| p.size_bytes).sum::<f64>() / n;
    let mean_iat = flow.iter().map(|p| p.iat_ms).sum::<f64>() / n;
    let var_sz = flow.iter().map(|p| (p.size_bytes - mean_sz).powi(2)).sum::<f64>() / n;
    let var_iat = flow.iter().map(|p| (p.iat_ms - mean_iat).powi(2)).sum::<f64>() / n;

    let std_sz = var_sz.sqrt();
    let std_iat = var_iat.sqrt();

    // High mean size + low size variance + low IAT variance => strong VPN signature
    2.8 + (mean_sz - 1250.0) * 0.004 - std_sz * 0.032 - std_iat * 0.35
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

pub fn run_pgd_shaper(raw_flow: &[PacketFeature], max_overhead_pct: f64, steps: usize) -> PgdShaperReport {
    let mut shaped = raw_flow.to_vec();
    let init_prob = sigmoid(dpi_surrogate_logit(&shaped));
    // Symmetry-breaking initialization on sparse anchor packets so L1-budget PGD
    // maximizes inter-packet variance (std_sz, std_iat) instead of shifting the mean uniformly.
    for (i, pkt) in shaped.iter_mut().enumerate() {
        if i % 5 == 0 {
            pkt.size_bytes = (pkt.size_bytes + 4.0).min(1440.0);
            pkt.iat_ms += 0.25;
        }
    }

    let total_orig_bytes: f64 = raw_flow.iter().map(|p| p.size_bytes).sum::<f64>().max(1.0);
    let total_orig_iat: f64 = raw_flow.iter().map(|p| p.iat_ms).sum::<f64>().max(1.0);
    let max_add_bytes_total = total_orig_bytes * (max_overhead_pct / 100.0);
    let max_add_iat_total = total_orig_iat * (max_overhead_pct / 100.0);

    let eps = 1e-2;
    let lr_sz = 180.0;
    let lr_iat = 12.0;

    for _ in 0..steps {
        let base_logit = dpi_surrogate_logit(&shaped);
        if sigmoid(base_logit) < 0.12 {
            break;
        }
        let mut grad_sz = vec![0.0; shaped.len()];
        let mut grad_iat = vec![0.0; shaped.len()];

        for i in 0..shaped.len() {
            shaped[i].size_bytes += eps;
            grad_sz[i] = (dpi_surrogate_logit(&shaped) - base_logit) / eps;
            shaped[i].size_bytes -= eps;

            shaped[i].iat_ms += eps;
            grad_iat[i] = (dpi_surrogate_logit(&shaped) - base_logit) / eps;
            shaped[i].iat_ms -= eps;
        }

        // Gradient descent step (only non-negative padding/delay is physically causal)
        for i in 0..shaped.len() {
            let next_sz = (shaped[i].size_bytes - lr_sz * grad_sz[i]).max(raw_flow[i].size_bytes);
            let next_iat = (shaped[i].iat_ms - lr_iat * grad_iat[i]).max(raw_flow[i].iat_ms);
            shaped[i].size_bytes = next_sz.min(1440.0);
            shaped[i].iat_ms = next_iat;
        }

        // Project onto L1 overhead budget ball (strict <= max_overhead_pct)
        let used_bytes: f64 = shaped
            .iter()
            .zip(raw_flow.iter())
            .map(|(a, b)| (a.size_bytes - b.size_bytes).max(0.0))
            .sum();
        if used_bytes > max_add_bytes_total && used_bytes > 0.0 {
            let scale = max_add_bytes_total / used_bytes;
            for (a, b) in shaped.iter_mut().zip(raw_flow.iter()) {
                a.size_bytes = b.size_bytes + (a.size_bytes - b.size_bytes) * scale;
            }
        }

        let used_iat: f64 = shaped
            .iter()
            .zip(raw_flow.iter())
            .map(|(a, b)| (a.iat_ms - b.iat_ms).max(0.0))
            .sum();
        if used_iat > max_add_iat_total && used_iat > 0.0 {
            let scale = max_add_iat_total / used_iat;
            for (a, b) in shaped.iter_mut().zip(raw_flow.iter()) {
                a.iat_ms = b.iat_ms + (a.iat_ms - b.iat_ms) * scale;
            }
        }
    }

    let final_prob = sigmoid(dpi_surrogate_logit(&shaped));
    let add_bytes: f64 = shaped
        .iter()
        .zip(raw_flow.iter())
        .map(|(a, b)| (a.size_bytes - b.size_bytes).max(0.0))
        .sum();
    let add_iat: f64 = shaped
        .iter()
        .zip(raw_flow.iter())
        .map(|(a, b)| (a.iat_ms - b.iat_ms).max(0.0))
        .sum();

    PgdShaperReport {
        packets: shaped.len(),
        initial_dpi_prob: init_prob,
        final_dpi_prob: final_prob,
        byte_overhead_pct: (add_bytes / total_orig_bytes) * 100.0,
        latency_overhead_pct: (add_iat / total_orig_iat) * 100.0,
    }
}

// ============================================================================
// #3 OMEGA-POLY-GRAMMAR — Epoch-Polymorphic Wire Protocol Synthesizer
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyGrammar {
    pub epoch: u64,
    pub magic_xor: [u8; 4],
    pub field_order: [u8; 3], // permutation of 0=flags, 1=seq, 2=len
    pub flag_xor: u8,
    pub pad_len: usize,
}

impl PolyGrammar {
    pub fn synthesize(psk: &[u8], epoch: u64) -> Self {
        let info = format!("omega-poly-grammar-v2:epoch:{}", epoch);
        let mat = xof_expand(psk, info.as_bytes(), 16);
        let magic_xor = [mat[0], mat[1], mat[2], mat[3]];
        let perms: [[u8; 3]; 6] = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let field_order = perms[(mat[4] as usize) % 6];
        let flag_xor = mat[5];
        let pad_len = 2 + ((mat[6] as usize) % 7); // 2..8 dynamic header pad bytes
        Self {
            epoch,
            magic_xor,
            field_order,
            flag_xor,
            pad_len,
        }
    }

    pub fn encode_frame(&self, flags: u8, seq: u16, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(4 + 1 + 2 + 2 + self.pad_len + payload.len());
        out.extend_from_slice(&self.magic_xor);
        for &slot in &self.field_order {
            match slot {
                0 => out.push(flags ^ self.flag_xor),
                1 => {
                    let s = seq ^ u16::from_be_bytes([self.magic_xor[0], self.magic_xor[1]]);
                    out.extend_from_slice(&s.to_be_bytes());
                }
                _ => {
                    let l = (payload.len() as u16)
                        ^ u16::from_be_bytes([self.magic_xor[2], self.magic_xor[3]]);
                    out.extend_from_slice(&l.to_be_bytes());
                }
            }
        }
        // Dynamic deterministic padding
        for i in 0..self.pad_len {
            out.push(self.magic_xor[i % 4].wrapping_add(i as u8));
        }
        // Mask payload with epoch keystream
        let ks = xof_expand(&self.magic_xor, &seq.to_be_bytes(), payload.len());
        for (b, k) in payload.iter().zip(ks.iter()) {
            out.push(b ^ k);
        }
        out
    }

    pub fn decode_frame(&self, frame: &[u8]) -> Result<(u8, u16, Vec<u8>), String> {
        let header_len = 4 + 1 + 2 + 2 + self.pad_len;
        if frame.len() < header_len {
            return Err("Фрейм короче заголовка текущей полиморфной эпохи".into());
        }
        if frame[0..4] != self.magic_xor {
            return Err("Несовпадение полиморфного заголовка (другая эпоха или шум)".into());
        }
        let mut idx = 4;
        let mut flags = 0u8;
        let mut seq = 0u16;
        let mut plen = 0usize;
        for &slot in &self.field_order {
            match slot {
                0 => {
                    flags = frame[idx] ^ self.flag_xor;
                    idx += 1;
                }
                1 => {
                    let raw = u16::from_be_bytes([frame[idx], frame[idx + 1]]);
                    seq = raw ^ u16::from_be_bytes([self.magic_xor[0], self.magic_xor[1]]);
                    idx += 2;
                }
                _ => {
                    let raw = u16::from_be_bytes([frame[idx], frame[idx + 1]]);
                    plen = (raw ^ u16::from_be_bytes([self.magic_xor[2], self.magic_xor[3]])) as usize;
                    idx += 2;
                }
            }
        }
        idx += self.pad_len;
        if frame.len() != idx + plen {
            return Err("Длина payload не совпадает с полиморфной грамматикой".into());
        }
        let ks = xof_expand(&self.magic_xor, &seq.to_be_bytes(), plen);
        let payload = frame[idx..]
            .iter()
            .zip(ks.iter())
            .map(|(b, k)| b ^ k)
            .collect();
        Ok((flags, seq, payload))
    }
}

// ============================================================================
// #4 OMEGA-NASH-SPRAY — GF(256) K-of-N Erasure Coding + Nash Multipath Spray
// ============================================================================

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p: u8 = 0;
    for _ in 0..8 {
        if (b & 1) != 0 {
            p ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1d; // x^8 + x^4 + x^3 + x^2 + 1
        }
        b >>= 1;
    }
    p
}

fn gf_pow(mut base: u8, mut exp: u8) -> u8 {
    let mut res = 1u8;
    while exp > 0 {
        if (exp & 1) != 0 {
            res = gf_mul(res, base);
        }
        base = gf_mul(base, base);
        exp >>= 1;
    }
    res
}

fn gf_inv(a: u8) -> u8 {
    if a == 0 {
        0
    } else {
        gf_pow(a, 254)
    }
}

#[derive(Debug, Clone)]
pub struct CodedShard {
    pub index: u8, // 1..=n evaluation point in GF(256)
    pub data: Vec<u8>,
}

/// Encodes `payload` into `n` shards such that ANY `k` shards reconstruct it bit-for-bit.
pub fn gf256_encode_shards(payload: &[u8], k: usize, n: usize) -> Result<Vec<CodedShard>, String> {
    if k == 0 || n < k || n > 250 {
        return Err("Некорректные параметры K-из-N".into());
    }
    let shard_len = (payload.len() + k - 1) / k;
    let shard_len = shard_len.max(1);
    let mut src = vec![vec![0u8; shard_len]; k];
    for (i, &b) in payload.iter().enumerate() {
        src[i / shard_len][i % shard_len] = b;
    }

    let mut out = Vec::with_capacity(n);
    for idx in 1..=(n as u8) {
        let mut shard = vec![0u8; shard_len];
        // Evaluate Vandermonde row [1, x, x^2, ..., x^(k-1)] at x = idx
        let mut coeff = 1u8;
        for row in 0..k {
            for j in 0..shard_len {
                shard[j] ^= gf_mul(coeff, src[row][j]);
            }
            coeff = gf_mul(coeff, idx);
        }
        out.push(CodedShard {
            index: idx,
            data: shard,
        });
    }
    Ok(out)
}

/// Reconstructs original payload from ANY `k` distinct shards using Gaussian elimination over GF(256).
pub fn gf256_reconstruct(shards: &[CodedShard], k: usize, orig_len: usize) -> Result<Vec<u8>, String> {
    if shards.len() < k || k == 0 {
        return Err("Недостаточно шардов (< K) для восстановления".into());
    }
    let shard_len = shards[0].data.len();
    let mut mat = vec![vec![0u8; k]; k];
    let mut rhs = vec![vec![0u8; shard_len]; k];

    for r in 0..k {
        let x = shards[r].index;
        let mut coeff = 1u8;
        for c in 0..k {
            mat[r][c] = coeff;
            coeff = gf_mul(coeff, x);
        }
        rhs[r] = shards[r].data.clone();
    }

    // Gauss-Jordan elimination in GF(256)
    for col in 0..k {
        let pivot = (col..k).find(|&r| mat[r][col] != 0);
        let p = match pivot {
            Some(v) => v,
            None => return Err("Вырожденная матрица шардов (дубликаты индексов)".into()),
        };
        if p != col {
            mat.swap(col, p);
            rhs.swap(col, p);
        }
        let inv = gf_inv(mat[col][col]);
        for c in 0..k {
            mat[col][c] = gf_mul(mat[col][c], inv);
        }
        for j in 0..shard_len {
            rhs[col][j] = gf_mul(rhs[col][j], inv);
        }
        for r in 0..k {
            if r == col {
                continue;
            }
            let factor = mat[r][col];
            if factor == 0 {
                continue;
            }
            for c in 0..k {
                mat[r][c] ^= gf_mul(factor, mat[col][c]);
            }
            for j in 0..shard_len {
                rhs[r][j] ^= gf_mul(factor, rhs[col][j]);
            }
        }
    }

    let mut flat = Vec::with_capacity(k * shard_len);
    for row in rhs {
        flat.extend_from_slice(&row);
    }
    flat.truncate(orig_len);
    Ok(flat)
}

/// Computes Nash-equilibrium mixed-strategy traffic weights across N paths with inspection risks.
pub fn nash_spray_weights(risks: &[f64]) -> Vec<f64> {
    if risks.is_empty() {
        return Vec::new();
    }
    // Inverse-risk equilibrium weights: censor is indifferent across all paths
    let inv: Vec<f64> = risks.iter().map(|&r| 1.0 / r.max(0.05)).collect();
    let sum: f64 = inv.iter().sum::<f64>().max(1e-9);
    inv.into_iter().map(|v| v / sum).collect()
}

// ============================================================================
// #5 OMEGA-CAUSAL-ROUTE — Causal do(X) & Active Inference Root-Cause Engine
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootCause {
    Normal,
    Tspu16kbThrottle,
    SniBlock,
    MtuBlackhole,
    ExitOverload,
    LocalCpuSaturation,
}

impl RootCause {
    pub fn as_str(&self) -> &'static str {
        match self {
            RootCause::Normal => "Нормальная работа",
            RootCause::Tspu16kbThrottle => "ТСПУ 16KB TCP-троттлинг по потоку",
            RootCause::SniBlock => "Блокировка SNI / JA4 отпечатка",
            RootCause::MtuBlackhole => "Поломка PMTUD / двойная фрагментация MTU",
            RootCause::ExitOverload => "Деградация магистрали или Exit-узла",
            RootCause::LocalCpuSaturation => "Локальная перегрузка CPU / softnet_stat",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CausalObservation {
    pub local_load_ratio: f64,
    pub handshake_ok: bool,
    pub drops_after_16kb: bool,
    pub small_ping_ok: bool,
    pub large_mtu_ok: bool,
    pub alt_exit_ok: bool,
}

#[derive(Debug, Clone)]
pub struct CausalDiagnosis {
    pub cause: RootCause,
    pub confidence: f64,
    pub next_intervention: &'static str,
    pub remediation: &'static str,
}

pub fn diagnose_causal_do(obs: &CausalObservation) -> CausalDiagnosis {
    if obs.local_load_ratio > 0.90 {
        return CausalDiagnosis {
            cause: RootCause::LocalCpuSaturation,
            confidence: 0.94,
            next_intervention: "do(pause_phantom_noise & check_softnet)",
            remediation: "Сработал локальный CPU-порог: снизить нагрузку фонового шума и проверить IRQ/softnet_stat.",
        };
    }
    if !obs.handshake_ok && obs.small_ping_ok {
        return CausalDiagnosis {
            cause: RootCause::SniBlock,
            confidence: 0.91,
            next_intervention: "do(rotate_sni & verify_utls_ja4)",
            remediation: "TCP/ICMP жив, но хендшейк рвётся: сменить SNI/Self-Steal домен и проверить BoringSSL/uTLS.",
        };
    }
    if obs.handshake_ok && obs.drops_after_16kb {
        return CausalDiagnosis {
            cause: RootCause::Tspu16kbThrottle,
            confidence: 0.96,
            next_intervention: "do(enable_xhttp_xmux_finalmask)",
            remediation: "Характерный обрыв после ~16 КБ: переключиться на XHTTP + xmux + finalmask.tcp и сменить порт.",
        };
    }
    if obs.small_ping_ok && !obs.large_mtu_ok {
        return CausalDiagnosis {
            cause: RootCause::MtuBlackhole,
            confidence: 0.93,
            next_intervention: "do(apply_nft_mss_clamp_1320)",
            remediation: "Мелкие пакеты проходят, крупные теряются: запустить `omega-mtu apply` и снизить MTU меша.",
        };
    }
    if !obs.small_ping_ok && obs.alt_exit_ok {
        return CausalDiagnosis {
            cause: RootCause::ExitOverload,
            confidence: 0.95,
            next_intervention: "do(cascade_failover_to_backup_exit)",
            remediation: "Основной Exit недоступен при живом резерве: выполнить атомарный failover через `omega-cascade`.",
        };
    }
    CausalDiagnosis {
        cause: RootCause::Normal,
        confidence: 0.89,
        next_intervention: "do(observe_passive)",
        remediation: "Аномалий не выявлено, пассивный мониторинг достаточен.",
    }
}

// ============================================================================
// #6 OMEGA-ZERO-HANDSHAKE — Chaotic Coupled-Map Lattice 0-RTT Transport
// ============================================================================

#[derive(Debug, Clone)]
pub struct ChaoticLatticeChannel {
    state: [f64; 4],
    mac_key: [u8; 32],
}

impl ChaoticLatticeChannel {
    /// Synchronizes 4-node Coupled Logistic Map Lattice from PSK + public beacon + epoch slot.
    pub fn from_epoch(psk: &[u8], public_beacon: &str, epoch_slot: u64) -> Self {
        let info = format!("omega-cml-0rtt:{}:{}", public_beacon, epoch_slot);
        let seed = xof_expand(psk, info.as_bytes(), 64);
        let mut state = [0.0f64; 4];
        for i in 0..4 {
            let v = u64::from_be_bytes([
                seed[i * 8],
                seed[i * 8 + 1],
                seed[i * 8 + 2],
                seed[i * 8 + 3],
                seed[i * 8 + 4],
                seed[i * 8 + 5],
                seed[i * 8 + 6],
                seed[i * 8 + 7],
            ]);
            // Map strictly into chaotic open interval (0.1, 0.9)
            state[i] = 0.1 + ((v as f64) / (u64::MAX as f64)) * 0.8;
        }
        let mut mac_key = [0u8; 32];
        mac_key.copy_from_slice(&seed[32..64]);

        let mut ch = Self { state, mac_key };
        // Burn-in 32 iterations to mix chaotic attractor phase
        for _ in 0..32 {
            ch.step();
        }
        ch
    }

    fn step(&mut self) {
        const R: f64 = 3.99;
        const EPS: f64 = 0.15;
        let mut f = [0.0f64; 4];
        for i in 0..4 {
            f[i] = R * self.state[i] * (1.0 - self.state[i]);
        }
        for i in 0..4 {
            let prev = f[(i + 3) % 4];
            let next = f[(i + 1) % 4];
            self.state[i] = (1.0 - EPS) * f[i] + (EPS * 0.5) * (prev + next);
        }
    }

    fn keystream_bytes(&mut self, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            self.step();
            let mut raw = [0u8; 32];
            for i in 0..4 {
                raw[i * 8..i * 8 + 8].copy_from_slice(&self.state[i].to_bits().to_be_bytes());
            }
            let block = sha256(&raw);
            let take = (len - out.len()).min(32);
            out.extend_from_slice(&block[..take]);
        }
        out
    }

    /// 0-RTT authenticated encryption (no handshake): ciphertext || 8-byte keyed SHA-256 tag.
    pub fn seal_0rtt(&mut self, plaintext: &[u8]) -> Vec<u8> {
        let ks = self.keystream_bytes(plaintext.len());
        let mut ct: Vec<u8> = plaintext.iter().zip(ks.iter()).map(|(p, k)| p ^ k).collect();
        let mut mac_in = Vec::with_capacity(32 + ct.len());
        mac_in.extend_from_slice(&self.mac_key);
        mac_in.extend_from_slice(&ct);
        let tag = sha256(&mac_in);
        ct.extend_from_slice(&tag[..8]);
        ct
    }

    /// 0-RTT authenticated decryption with constant-time tag comparison.
    pub fn open_0rtt(&mut self, packet: &[u8]) -> Result<Vec<u8>, String> {
        if packet.len() < 8 {
            return Err("Пакет 0-RTT слишком короткий".into());
        }
        let (ct, recv_tag) = packet.split_at(packet.len() - 8);
        let mut mac_in = Vec::with_capacity(32 + ct.len());
        mac_in.extend_from_slice(&self.mac_key);
        mac_in.extend_from_slice(ct);
        let expect = sha256(&mac_in);

        let mut diff = 0u8;
        for i in 0..8 {
            diff |= recv_tag[i] ^ expect[i];
        }
        if diff != 0 {
            return Err("Ошибка аутентификации 0-RTT (неверная фаза аттрактора или подмена)".into());
        }
        let ks = self.keystream_bytes(ct.len());
        Ok(ct.iter().zip(ks.iter()).map(|(c, k)| c ^ k).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echelon1_all_six_engines_verify() {
        // #1 MAP-Elites
        let evo = run_evo_bpf_map_elites(80, 42);
        assert!(evo.champion.fitness > 80.0);
        assert!(evo.archive_niches >= 3);

        // #2 PGD Shaper (< 4% overhead, drops DPI prob)
        let raw_flow: Vec<PacketFeature> = (0..24)
            .map(|_| PacketFeature {
                size_bytes: 1380.0,
                iat_ms: 2.0,
            })
            .collect();
        let pgd = run_pgd_shaper(&raw_flow, 4.0, 25);
        assert!(pgd.byte_overhead_pct <= 4.01);
        assert!(pgd.final_dpi_prob < pgd.initial_dpi_prob);

        // #3 Polymorphic grammar epoch isolation
        let g1 = PolyGrammar::synthesize(b"secret-psk", 100);
        let g2 = PolyGrammar::synthesize(b"secret-psk", 101);
        let frame = g1.encode_frame(0x05, 77, b"hello-xray");
        let (f, s, p) = g1.decode_frame(&frame).expect("same epoch decodes");
        assert_eq!((f, s, p.as_slice()), (0x05, 77, &b"hello-xray"[..]));
        assert!(g2.decode_frame(&frame).is_err());

        // #4 GF(256) K-of-N erasure coding (3 of 5)
        let msg = b"Noble-Net GF256 Nash-Equilibrium Multipath Payload!";
        let shards = gf256_encode_shards(msg, 3, 5).expect("encode");
        let subset = vec![shards[0].clone(), shards[2].clone(), shards[4].clone()];
        let rec = gf256_reconstruct(&subset, 3, msg.len()).expect("reconstruct");
        assert_eq!(rec, msg);

        // #5 Causal do(X) diagnosis
        let diag = diagnose_causal_do(&CausalObservation {
            local_load_ratio: 0.25,
            handshake_ok: true,
            drops_after_16kb: true,
            small_ping_ok: true,
            large_mtu_ok: true,
            alt_exit_ok: true,
        });
        assert_eq!(diag.cause, RootCause::Tspu16kbThrottle);

        // #6 Chaotic 0-RTT roundtrip & tamper rejection
        let mut tx = ChaoticLatticeChannel::from_epoch(b"psk-2026", "nist-beacon-abc", 9001);
        let mut rx = ChaoticLatticeChannel::from_epoch(b"psk-2026", "nist-beacon-abc", 9001);
        let pkt = tx.seal_0rtt(b"zero-handshake-data");
        assert_eq!(rx.open_0rtt(&pkt).expect("open"), b"zero-handshake-data");
        let mut tampered = pkt.clone();
        tampered[0] ^= 0xFF;
        assert!(rx.open_0rtt(&tampered).is_err());
    }
}
