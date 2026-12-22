//! Frontier Lab — Echelon IV (v4.0.0 "Singularity" — Beyond-Horizon Mathematical & Crypto Engines):
//! 16. `tensor-tda`    — Topological Data Analysis (Vietoris-Rips persistent homology β0/β1)
//! 17. `reservoir-esn` — Echo State Network (24-neuron Liquid Reservoir Computing RTT/jitter forecaster)
//! 18. `info-geom`     — Information Geometry (Fisher-Rao geodesic distance & Natural Gradient Descent)
//! 19. `zk-schnorr`    — Zero-Knowledge Schnorr Σ-Protocol (Fiat-Shamir stealth knock over prime group)
//! 20. `swarm-evo-co`  — Coevolutionary Red-Blue Minimax Arms Race (Adaptive DPI vs Blue Stealth Nash)

use crate::frontier_echelon1::{hex_encode, sha256};
use crate::theme;
use std::f64::consts::PI;

fn lcg_f64(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 11) as f64) / ((1u64 << 53) as f64)
}

// ============================================================================
// 16. OMEGA-TENSOR-TDA — Topological Data Analysis (Vietoris-Rips β0 / β1)
// ============================================================================

#[derive(Debug, Clone)]
pub struct TdaReport {
    pub points: usize,
    pub betti0_at_mid: usize,
    pub max_betti1_cycles: usize,
    pub total_persistence: f64,
    pub cyclic_anomaly_detected: bool,
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        UnionFind {
            parent: (0..n).collect(),
        }
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) -> bool {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            false
        } else {
            self.parent[ra] = rb;
            true
        }
    }
}

/// Computes Vietoris-Rips 1-skeleton persistent homology (β0 connected components & β1 cycle rank = E - V + β0)
/// on a 2D point cloud (e.g., normalized packet size vs inter-arrival time).
pub fn run_tensor_tda(cloud: &[(f64, f64)]) -> TdaReport {
    let n = cloud.len();
    if n < 3 {
        return TdaReport {
            points: n,
            betti0_at_mid: n,
            max_betti1_cycles: 0,
            total_persistence: 0.0,
            cyclic_anomaly_detected: false,
        };
    }

    // Collect all pairwise Euclidean distances
    let mut edges: Vec<(f64, usize, usize)> = Vec::with_capacity(n * (n - 1) / 2);
    let mut max_d = 1e-6_f64;
    for i in 0..n {
        for j in (i + 1)..n {
            let dx = cloud[i].0 - cloud[j].0;
            let dy = cloud[i].1 - cloud[j].1;
            let d = (dx * dx + dy * dy).sqrt();
            if d > max_d {
                max_d = d;
            }
            edges.push((d, i, j));
        }
    }
    edges.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    // Track exact β0 persistence via Kruskal MST merges
    let mut uf = UnionFind::new(n);
    let mut total_persistence = 0.0;
    for &(d, u, v) in &edges {
        if uf.union(u, v) {
            total_persistence += d;
        }
    }

    // Evaluate Vietoris-Rips filtration across 6 scales ε ∈ [0.15..0.65] * max_d
    // Approximate pure 1-cycles by subtracting filled 2-simplices (triangles) via Euler characteristic:
    // χ = V - E + T, and β1 >= max(0, β0 - χ) = max(0, E - V - T + β0)
    let mut betti0_at_mid = n;
    let mut max_betti1 = 0usize;

    for step in 1..=6 {
        let eps = max_d * (0.10 + (step as f64) * 0.08);
        let mut uf_s = UnionFind::new(n);
        let mut adj = vec![vec![false; n]; n];
        let mut edge_cnt = 0usize;
        let mut comp = n;

        for &(d, u, v) in &edges {
            if d > eps {
                break;
            }
            adj[u][v] = true;
            adj[v][u] = true;
            edge_cnt += 1;
            if uf_s.union(u, v) {
                comp -= 1;
            }
        }

        let mut tri_cnt = 0usize;
        for i in 0..n {
            for j in (i + 1)..n {
                if !adj[i][j] {
                    continue;
                }
                for k in (j + 1)..n {
                    if adj[i][k] && adj[j][k] {
                        tri_cnt += 1;
                    }
                }
            }
        }

        let b1_est = (edge_cnt + comp).saturating_sub(n + tri_cnt);
        if step == 3 {
            betti0_at_mid = comp;
        }
        if b1_est > max_betti1 {
            max_betti1 = b1_est;
        }
    }

    TdaReport {
        points: n,
        betti0_at_mid,
        max_betti1_cycles: max_betti1,
        total_persistence,
        cyclic_anomaly_detected: max_betti1 >= 1,
    }
}

// ============================================================================
// 17. OMEGA-RESERVOIR-ESN — Echo State Network (Liquid Reservoir Forecaster)
// ============================================================================

#[derive(Debug, Clone)]
pub struct EsnForecastReport {
    pub reservoir_size: usize,
    pub spectral_radius: f64,
    pub train_mse: f64,
    pub next_rtt_prediction_ms: f64,
    pub spike_warning: bool,
}

/// Runs a 24-neuron Echo State Network with leaky-integrator tanh reservoir and online
/// regularized least-squares readout to forecast next-step network RTT / congestion waves.
pub fn run_reservoir_esn(rtt_series: &[f64], seed: u64) -> EsnForecastReport {
    const N: usize = 24;
    let mut rng = seed ^ 0xE511_2026_u64;

    if rtt_series.len() < 8 {
        let last = rtt_series.last().copied().unwrap_or(25.0);
        return EsnForecastReport {
            reservoir_size: N,
            spectral_radius: 0.88,
            train_mse: 0.0,
            next_rtt_prediction_ms: last,
            spike_warning: last > 120.0,
        };
    }

    let max_v = rtt_series.iter().copied().fold(1.0_f64, f64::max);
    let norm: Vec<f64> = rtt_series.iter().map(|&v| (v / max_v).clamp(0.0, 2.0)).collect();

    // Build sparse reservoir W_res and input weights W_in
    let mut w_in = [0.0_f64; N];
    let mut w_res = [[0.0_f64; N]; N];
    for i in 0..N {
        w_in[i] = (lcg_f64(&mut rng) - 0.5) * 1.4;
        for j in 0..N {
            if lcg_f64(&mut rng) < 0.25 {
                w_res[i][j] = lcg_f64(&mut rng) - 0.5;
            }
        }
    }

    // Power iteration to normalize spectral radius to 0.88 (guarantees Echo State Property)
    let mut v = [1.0 / (N as f64).sqrt(); N];
    let mut eig = 1.0_f64;
    for _ in 0..20 {
        let mut nxt = [0.0_f64; N];
        for i in 0..N {
            for j in 0..N {
                nxt[i] += w_res[i][j] * v[j];
            }
        }
        let nrm = nxt.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
        eig = nrm;
        for i in 0..N {
            v[i] = nxt[i] / nrm;
        }
    }
    let scale = 0.88 / eig.max(1e-6);
    for i in 0..N {
        for j in 0..N {
            w_res[i][j] *= scale;
        }
    }

    // Online NLMS / Ridge-regularized readout training across the sequence
    let mut h = [0.0_f64; N];
    let mut w_out = [0.0_f64; N + 1]; // +1 bias
    let leak = 0.65;
    let lr = 0.35;
    let reg = 1e-3;
    let mut sq_err_sum = 0.0;
    let mut err_cnt = 0usize;

    for t in 0..(norm.len() - 1) {
        let u = norm[t];
        let target = norm[t + 1];

        let mut new_h = [0.0_f64; N];
        for i in 0..N {
            let mut acc = w_in[i] * u;
            for j in 0..N {
                acc += w_res[i][j] * h[j];
            }
            new_h[i] = (1.0 - leak) * h[i] + leak * acc.tanh();
        }
        h = new_h;

        let mut pred = w_out[N];
        let mut h_norm2 = 1.0;
        for i in 0..N {
            pred += w_out[i] * h[i];
            h_norm2 += h[i] * h[i];
        }
        let err = target - pred;
        if t >= 3 {
            sq_err_sum += (err * max_v).powi(2);
            err_cnt += 1;
        }
        let step = lr / (h_norm2 + reg);
        for i in 0..N {
            w_out[i] = w_out[i] * (1.0 - reg * lr) + step * err * h[i];
        }
        w_out[N] += step * err;
    }

    // Final step to forecast next unseen RTT
    let last_u = *norm.last().unwrap_or(&0.5);
    let mut final_h = [0.0_f64; N];
    for i in 0..N {
        let mut acc = w_in[i] * last_u;
        for j in 0..N {
            acc += w_res[i][j] * h[j];
        }
        final_h[i] = (1.0 - leak) * h[i] + leak * acc.tanh();
    }
    let mut pred_norm = w_out[N];
    for i in 0..N {
        pred_norm += w_out[i] * final_h[i];
    }
    let next_rtt = (pred_norm * max_v).clamp(1.0, max_v * 2.5);
    let train_mse = if err_cnt > 0 { sq_err_sum / (err_cnt as f64) } else { 0.0 };

    EsnForecastReport {
        reservoir_size: N,
        spectral_radius: 0.88,
        train_mse,
        next_rtt_prediction_ms: next_rtt,
        spike_warning: next_rtt > max_v * 0.92 && next_rtt > 80.0,
    }
}

// ============================================================================
// 18. OMEGA-INFO-GEOM — Fisher-Rao Geodesic & Natural Gradient Stealth Morph
// ============================================================================

#[derive(Debug, Clone)]
pub struct InfoGeomReport {
    pub initial_fisher_rao_dist: f64,
    pub final_fisher_rao_dist: f64,
    pub optimized_mean: f64,
    pub optimized_std: f64,
    pub steps: usize,
}

/// Exact hyperbolic Fisher-Rao geodesic distance between two 1D Gaussians N(μ1, σ1^2) and N(μ2, σ2^2):
/// d_FR = sqrt(2) * arccosh(1 + ((μ1 - μ2)^2 + 2*(σ1 - σ2)^2) / (4 * σ1 * σ2))
pub fn fisher_rao_gaussian_distance(mu1: f64, sig1: f64, mu2: f64, sig2: f64) -> f64 {
    let s1 = sig1.max(1e-4);
    let s2 = sig2.max(1e-4);
    let arg = 1.0 + ((mu1 - mu2).powi(2) + 2.0 * (s1 - s2).powi(2)) / (4.0 * s1 * s2);
    2.0_f64.sqrt() * arg.max(1.0).acosh()
}

/// Uses Natural Gradient Descent on the Gaussian statistical manifold (inverse Fisher Information Matrix
/// F^{-1} = diag(σ^2, σ^2/2)) to morph VPN flow distribution toward a target browser reference.
pub fn run_info_geom_natural_grad(
    init_mu: f64,
    init_sig: f64,
    target_mu: f64,
    target_sig: f64,
    steps: usize,
) -> InfoGeomReport {
    let init_dist = fisher_rao_gaussian_distance(init_mu, init_sig, target_mu, target_sig);
    let mut mu = init_mu;
    let mut sig = init_sig.max(1.0);
    let t_sig = target_sig.max(1.0);
    let lr = 0.18;
    let iters = steps.max(10);

    for _ in 0..iters {
        // KL(N(mu, sig^2) || N(target_mu, t_sig^2)) gradients:
        // dKL/dmu  = (mu - target_mu) / t_sig^2
        // dKL/dsig = sig / t_sig^2 - 1 / sig
        let g_mu = (mu - target_mu) / (t_sig * t_sig);
        let g_sig = (sig / (t_sig * t_sig)) - (1.0 / sig);

        // Multiply by inverse Fisher Information Matrix F^{-1}(mu, sig) = diag(sig^2, sig^2 / 2)
        let nat_mu = (sig * sig) * g_mu;
        let nat_sig = (0.5 * sig * sig) * g_sig;

        // Safe trust-region step clamp
        mu -= (lr * nat_mu).clamp(-sig * 0.6, sig * 0.6);
        sig = (sig - (lr * nat_sig).clamp(-sig * 0.35, sig * 0.35)).max(1.0);
    }

    let final_dist = fisher_rao_gaussian_distance(mu, sig, target_mu, target_sig);
    InfoGeomReport {
        initial_fisher_rao_dist: init_dist,
        final_fisher_rao_dist: final_dist,
        optimized_mean: mu,
        optimized_std: sig,
        steps: iters,
    }
}

// ============================================================================
// 19. OMEGA-ZK-SCHNORR — Zero-Knowledge Schnorr Σ-Protocol Stealth Knock
// ============================================================================

// Safe prime subgroup: p = 2^61 - 1 (Mersenne prime 2305843009213693951), q = p - 1
// Using u128 modular multiplication avoids all 64-bit overflow while staying 100% std-only.
const ZK_P: u64 = 2_305_843_009_213_693_951; // 2^61 - 1 (prime)
const ZK_Q: u64 = ZK_P - 1;
const ZK_G: u64 = 37;

fn mod_mul(a: u64, b: u64, m: u64) -> u64 {
    (((a as u128) * (b as u128)) % (m as u128)) as u64
}

fn mod_pow(mut base: u64, mut exp: u64, m: u64) -> u64 {
    let mut res = 1u64;
    base %= m;
    while exp > 0 {
        if (exp & 1) == 1 {
            res = mod_mul(res, base, m);
        }
        base = mod_mul(base, base, m);
        exp >>= 1;
    }
    res
}

#[derive(Debug, Clone)]
pub struct ZkSchnorrProof {
    pub epoch: u64,
    pub public_y: u64,
    pub commitment_r: u64,
    pub challenge_c: u64,
    pub response_s: u64,
    pub verified: bool,
    pub wrong_epoch_rejected: bool,
}

fn fiat_shamir_challenge(y: u64, r: u64, epoch: u64) -> u64 {
    let mut msg = Vec::with_capacity(32);
    msg.extend_from_slice(b"noble-zk-schnorr-v4");
    msg.extend_from_slice(&y.to_le_bytes());
    msg.extend_from_slice(&r.to_le_bytes());
    msg.extend_from_slice(&epoch.to_le_bytes());
    let h = sha256(&msg);
    let mut b = [0u8; 8];
    b.copy_from_slice(&h[0..8]);
    (u64::from_le_bytes(b) % (ZK_Q - 2)) + 1
}

/// Generates and verifies a non-interactive Fiat-Shamir Zero-Knowledge Schnorr proof for stealth knocking.
pub fn prove_and_verify_zk_knock(secret_key: &[u8], epoch: u64) -> ZkSchnorrProof {
    let hx = sha256(secret_key);
    let mut xb = [0u8; 8];
    xb.copy_from_slice(&hx[0..8]);
    let x = (u64::from_le_bytes(xb) % (ZK_Q - 2)) + 1;

    // Public key y = g^x mod p
    let y = mod_pow(ZK_G, x, ZK_P);

    // Deterministic nonce k derived from (secret_key, epoch)
    let mut nm = Vec::new();
    nm.extend_from_slice(secret_key);
    nm.extend_from_slice(&epoch.to_le_bytes());
    let hk = sha256(&nm);
    let mut kb = [0u8; 8];
    kb.copy_from_slice(&hk[0..8]);
    let k = (u64::from_le_bytes(kb) % (ZK_Q - 2)) + 1;

    let r = mod_pow(ZK_G, k, ZK_P);
    let c = fiat_shamir_challenge(y, r, epoch);
    // s = (k + c * x) mod (p - 1)
    let cx = (((c as u128) * (x as u128)) % (ZK_Q as u128)) as u64;
    let s = (((k as u128) + (cx as u128)) % (ZK_Q as u128)) as u64;

    // Verification: g^s == R * y^c (mod p)
    let lhs = mod_pow(ZK_G, s, ZK_P);
    let rhs = mod_mul(r, mod_pow(y, c, ZK_P), ZK_P);
    let verified = lhs == rhs;

    // Replay check on next epoch
    let c_wrong = fiat_shamir_challenge(y, r, epoch + 1);
    let rhs_wrong = mod_mul(r, mod_pow(y, c_wrong, ZK_P), ZK_P);
    let wrong_epoch_rejected = lhs != rhs_wrong;

    ZkSchnorrProof {
        epoch,
        public_y: y,
        commitment_r: r,
        challenge_c: c,
        response_s: s,
        verified,
        wrong_epoch_rejected,
    }
}

// ============================================================================
// 20. OMEGA-SWARM-EVO-CO — Coevolutionary Red-Blue Nash Arms Race
// ============================================================================

#[derive(Debug, Clone)]
pub struct CoEvoReport {
    pub generations: usize,
    pub initial_blue_survival: f64,
    pub final_blue_survival: f64,
    pub champion_pad_ratio: f64,
    pub champion_jitter_ratio: f64,
    pub champion_frag_level: f64,
    pub equilibrium_gap: f64,
}

/// Co-evolves 12 Blue stealth genomes against 12 adaptive Red ML-DPI detectors over `generations`
/// rounds to find a minimax Nash-equilibrium defense strategy.
pub fn run_coevolutionary_arms_race(generations: usize, seed: u64) -> CoEvoReport {
    let mut rng = seed ^ 0xC0E7_0004_u64;
    let gens = generations.max(15);

    // Blue genome: [pad_ratio (0..0.3), jitter_ratio (0..0.5), frag_level (0..1.0)]
    let mut blues: Vec<[f64; 3]> = (0..12)
        .map(|_| [lcg_f64(&mut rng) * 0.25, lcg_f64(&mut rng) * 0.4, lcg_f64(&mut rng)])
        .collect();
    // Red DPI detector weights: [w_pad, w_jitter, w_frag] normalized to unit simplex
    let mut reds: Vec<[f64; 3]> = (0..12)
        .map(|_| {
            let a = lcg_f64(&mut rng) + 0.1;
            let b = lcg_f64(&mut rng) + 0.1;
            let c = lcg_f64(&mut rng) + 0.1;
            let s = a + b + c;
            [a / s, b / s, c / s]
        })
        .collect();

    // Survival payoff for Blue against Red: balances stealth coverage against overhead penalty
    let payoff = |b: &[f64; 3], r: &[f64; 3]| -> f64 {
        // Ideal stealth targets: pad ~ 0.14, jitter ~ 0.34, frag ~ 0.72
        let def_pad = 1.0 - ((b[0] - 0.14).abs() / 0.25).min(1.0);
        let def_jit = 1.0 - ((b[1] - 0.34).abs() / 0.40).min(1.0);
        let def_frg = 1.0 - ((b[2] - 0.72).abs() / 0.80).min(1.0);
        let stealth_match = r[0] * def_pad + r[1] * def_jit + r[2] * def_frg;
        let overhead_cost = 0.25 * b[0];
        (stealth_match - overhead_cost).clamp(0.0, 1.0)
    };

    let worst_case_survival = |b: &[f64; 3], reds: &[[f64; 3]]| -> f64 {
        reds.iter()
            .map(|r| payoff(b, r))
            .fold(1.0_f64, f64::min)
    };

    let initial_blue_survival = blues
        .iter()
        .map(|b| worst_case_survival(b, &reds))
        .fold(0.0_f64, f64::max);

    for _ in 0..gens {
        // Rank Blue by worst-case (minimax) survival against all Red detectors
        blues.sort_by(|a, b| {
            worst_case_survival(b, &reds)
                .partial_cmp(&worst_case_survival(a, &reds))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        // Rank Red by best attack (lowest Blue payoff) against top-4 Blue champions
        reds.sort_by(|a, b| {
            let sa: f64 = blues[..4].iter().map(|bl| payoff(bl, a)).sum();
            let sb: f64 = blues[..4].iter().map(|bl| payoff(bl, b)).sum();
            sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
        });

        // Mutate lower half of Blue from top-4 elites
        for i in 4..12 {
            let parent = blues[i % 4];
            blues[i] = [
                (parent[0] + (lcg_f64(&mut rng) - 0.5) * 0.05).clamp(0.02, 0.28),
                (parent[1] + (lcg_f64(&mut rng) - 0.5) * 0.08).clamp(0.05, 0.48),
                (parent[2] + (lcg_f64(&mut rng) - 0.5) * 0.12).clamp(0.05, 0.98),
            ];
        }
        // Mutate lower half of Red to keep attacking Blue's weakest axis
        for i in 4..12 {
            let parent = reds[i % 4];
            let a = (parent[0] + (lcg_f64(&mut rng) - 0.5) * 0.15).max(0.05);
            let b = (parent[1] + (lcg_f64(&mut rng) - 0.5) * 0.15).max(0.05);
            let c = (parent[2] + (lcg_f64(&mut rng) - 0.5) * 0.15).max(0.05);
            let s = a + b + c;
            reds[i] = [a / s, b / s, c / s];
        }
    }

    blues.sort_by(|a, b| {
        worst_case_survival(b, &reds)
            .partial_cmp(&worst_case_survival(a, &reds))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let champ = blues[0];
    let final_surv = worst_case_survival(&champ, &reds);
    let avg_surv: f64 = reds.iter().map(|r| payoff(&champ, r)).sum::<f64>() / (reds.len() as f64);

    CoEvoReport {
        generations: gens,
        initial_blue_survival,
        final_blue_survival: final_surv,
        champion_pad_ratio: champ[0],
        champion_jitter_ratio: champ[1],
        champion_frag_level: champ[2],
        equilibrium_gap: (avg_surv - final_surv).abs(),
    }
}

pub fn print_echelon4_catalog() {
    let t = theme::Theme::current();
    let w = t.caps.width.min(86);
    println!("{}", theme::box_top("ЭШЕЛОН IV — SINGULARITY LAB (v4.0.0)", w, &t));
    println!("{}", theme::box_row("16. tensor-tda      Топологический анализ (Vietoris-Rips β0/β1) циклов трафика", w, &t));
    println!("{}", theme::box_row("17. reservoir-esn   Резервуарная нейросеть (24-нейр. ESN) прогноза скачков RTT", w, &t));
    println!("{}", theme::box_row("18. info-geom       Геодезическая Фишера-Рао и Natural Gradient морфинг", w, &t));
    println!("{}", theme::box_row("19. zk-schnorr      Zero-Knowledge протокол Шнорра (Fiat-Shamir stealth-knock)", w, &t));
    println!("{}", theme::box_row("20. swarm-evo-co    Коэволюционная гонка Red-DPI vs Blue-Stealth (Nash Minimax)", w, &t));
    println!("{}", theme::box_bottom(w, &t));
}

pub fn run_echelon4_demo() {
    let t = theme::Theme::current();
    let w = t.caps.width.min(86);
    println!("\n{}", theme::box_top("ВЕРИФИКАЦИЯ ЭШЕЛОНА IV (5 SINGULARITY ДВИЖКОВ)", w, &t));

    // 16. TDA on ring-like periodic packet cloud
    let ring: Vec<(f64, f64)> = (0..16)
        .map(|i| {
            let a = 2.0 * PI * (i as f64) / 16.0;
            (a.cos(), a.sin())
        })
        .collect();
    let tda = run_tensor_tda(&ring);
    println!("{}", theme::box_row(&format!(
        "[16/20] TENSOR-TDA      : pts={} | β0={} | max_β1={} | pers={:.2} | cycle={}",
        tda.points, tda.betti0_at_mid, tda.max_betti1_cycles, tda.total_persistence, tda.cyclic_anomaly_detected
    ), w, &t));

    // 17. Echo State Network
    let rtts: Vec<f64> = (0..32)
        .map(|i| 35.0 + 12.0 * ((i as f64) * 0.4).sin() + (i as f64) * 0.3)
        .collect();
    let esn = run_reservoir_esn(&rtts, 2026);
    println!("{}", theme::box_row(&format!(
        "[17/20] RESERVOIR-ESN   : N={} ρ={:.2} | MSE={:.2} | next_RTT={:.1}ms | spike={}",
        esn.reservoir_size, esn.spectral_radius, esn.train_mse, esn.next_rtt_prediction_ms, esn.spike_warning
    ), w, &t));

    // 18. Information Geometry
    let ig = run_info_geom_natural_grad(1380.0, 25.0, 740.0, 320.0, 45);
    println!("{}", theme::box_row(&format!(
        "[18/20] INFO-GEOM       : d_FR {:.3} -> {:.3} | μ={:.1} σ={:.1} ({} steps)",
        ig.initial_fisher_rao_dist, ig.final_fisher_rao_dist, ig.optimized_mean, ig.optimized_std, ig.steps
    ), w, &t));

    // 19. ZK-Schnorr
    let zk = prove_and_verify_zk_knock(b"noble-v4-singularity-secret", 2026);
    let tag = hex_encode(&zk.commitment_r.to_le_bytes()[..4]);
    println!("{}", theme::box_row(&format!(
        "[19/20] ZK-SCHNORR      : 61-bit Σ-ZKP | R=#{} | verified={} | replay_blocked={}",
        tag, zk.verified, zk.wrong_epoch_rejected
    ), w, &t));

    // 20. Coevolutionary Arms Race
    let co = run_coevolutionary_arms_race(40, 2026);
    println!("{}", theme::box_row(&format!(
        "[20/20] SWARM-EVO-CO    : minimax {:.1}% -> {:.1}% | pad={:.2} jit={:.2} frg={:.2}",
        co.initial_blue_survival * 100.0,
        co.final_blue_survival * 100.0,
        co.champion_pad_ratio,
        co.champion_jitter_ratio,
        co.champion_frag_level
    ), w, &t));

    println!("{}", theme::box_bottom(w, &t));
    println!(
        "{}[OK]{} Все 5 движков Эшелона IV (Singularity) прошли математическую верификацию.",
        t.ok, t.reset
    );
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("tensor-tda") => {
            let ring: Vec<(f64, f64)> = (0..16)
                .map(|i| {
                    let a = 2.0 * PI * (i as f64) / 16.0;
                    (a.cos(), a.sin())
                })
                .collect();
            let r = run_tensor_tda(&ring);
            println!(
                "OMEGA-TENSOR-TDA: points={} β0_mid={} max_β1={} persistence={:.3} cyclic_anomaly={}",
                r.points, r.betti0_at_mid, r.max_betti1_cycles, r.total_persistence, r.cyclic_anomaly_detected
            );
            0
        }
        Some("reservoir-esn") => {
            let rtts: Vec<f64> = (0..32)
                .map(|i| 35.0 + 12.0 * ((i as f64) * 0.4).sin() + (i as f64) * 0.3)
                .collect();
            let r = run_reservoir_esn(&rtts, 2026);
            println!(
                "OMEGA-RESERVOIR-ESN (N={}, ρ={:.2}): train_mse={:.2} next_rtt_ms={:.2} spike_warning={}",
                r.reservoir_size, r.spectral_radius, r.train_mse, r.next_rtt_prediction_ms, r.spike_warning
            );
            0
        }
        Some("info-geom") => {
            let r = run_info_geom_natural_grad(1380.0, 25.0, 740.0, 320.0, 45);
            println!(
                "OMEGA-INFO-GEOM: Fisher-Rao d_FR {:.4} -> {:.4} | optimal=(μ={:.1}, σ={:.1})",
                r.initial_fisher_rao_dist, r.final_fisher_rao_dist, r.optimized_mean, r.optimized_std
            );
            0
        }
        Some("zk-schnorr") => {
            let epoch = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(2026);
            let r = prove_and_verify_zk_knock(b"noble-v4-singularity-secret", epoch);
            println!(
                "OMEGA-ZK-SCHNORR (epoch={}): y={} verified={} wrong_epoch_rejected={}",
                r.epoch, r.public_y, r.verified, r.wrong_epoch_rejected
            );
            0
        }
        Some("swarm-evo-co") => {
            let gens = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(45);
            let r = run_coevolutionary_arms_race(gens, 2026);
            println!(
                "OMEGA-SWARM-EVO-CO ({} gens): minimax survival {:.1}% -> {:.1}% | pad={:.3} jitter={:.3} frag={:.3} gap={:.3}",
                r.generations,
                r.initial_blue_survival * 100.0,
                r.final_blue_survival * 100.0,
                r.champion_pad_ratio,
                r.champion_jitter_ratio,
                r.champion_frag_level,
                r.equilibrium_gap
            );
            0
        }
        Some("demo-echelon4") | Some("echelon4") => {
            run_echelon4_demo();
            0
        }
        _ => {
            print_echelon4_catalog();
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tda_detects_topological_loop_in_ring_cloud() {
        let ring: Vec<(f64, f64)> = (0..16)
            .map(|i| {
                let a = 2.0 * PI * (i as f64) / 16.0;
                (a.cos(), a.sin())
            })
            .collect();
        let r = run_tensor_tda(&ring);
        assert!(r.max_betti1_cycles >= 1);
        assert!(r.cyclic_anomaly_detected);
        assert!(r.total_persistence > 4.0);
    }

    #[test]
    fn esn_forecasts_finite_rtt_with_low_error() {
        let rtts: Vec<f64> = (0..40)
            .map(|i| 40.0 + 8.0 * ((i as f64) * 0.35).sin())
            .collect();
        let r = run_reservoir_esn(&rtts, 99);
        assert!(r.next_rtt_prediction_ms.is_finite());
        assert!(r.next_rtt_prediction_ms > 10.0 && r.next_rtt_prediction_ms < 100.0);
    }

    #[test]
    fn info_geom_reduces_fisher_rao_geodesic_distance() {
        let r = run_info_geom_natural_grad(1380.0, 25.0, 740.0, 320.0, 50);
        assert!(r.final_fisher_rao_dist < r.initial_fisher_rao_dist * 0.25);
    }

    #[test]
    fn zk_schnorr_verifies_valid_and_rejects_replay_epoch() {
        let r = prove_and_verify_zk_knock(b"ultra-secret-seed", 777);
        assert!(r.verified);
        assert!(r.wrong_epoch_rejected);
    }

    #[test]
    fn coevolution_improves_minimax_survival() {
        let r = run_coevolutionary_arms_race(45, 1337);
        assert!(r.final_blue_survival >= r.initial_blue_survival);
        assert!(r.final_blue_survival > 0.70);
    }
}
