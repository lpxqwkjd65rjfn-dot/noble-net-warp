use noble_net::{frontier_echelon1 as e1, frontier_echelon2 as e2};

#[test]
fn integration_echelon1_end_to_end() {
    // 1. MAP-Elites eBPF/TC evolution
    let evo = e1::run_evo_bpf_map_elites(100, 1337);
    assert!(evo.champion.fitness > 80.0);
    assert!(evo.champion.w1_distance < 0.25);

    // 2. PGD Adversarial Micro-Shaper (< 4% overhead)
    let raw: Vec<e1::PacketFeature> = (0..28)
        .map(|_| e1::PacketFeature {
            size_bytes: 1380.0,
            iat_ms: 2.0,
        })
        .collect();
    let pgd = e1::run_pgd_shaper(&raw, 4.0, 30);
    assert!(pgd.byte_overhead_pct <= 4.01);
    assert!(pgd.latency_overhead_pct <= 4.01);
    assert!(pgd.final_dpi_prob < pgd.initial_dpi_prob);

    // 3. Polymorphic Grammar XOF
    let g_now = e1::PolyGrammar::synthesize(b"master-key", 5000);
    let g_next = e1::PolyGrammar::synthesize(b"master-key", 5001);
    let wire = g_now.encode_frame(0x07, 1234, b"stealth-frame-2026");
    let (fl, sq, pl) = g_now.decode_frame(&wire).expect("decode same epoch");
    assert_eq!((fl, sq, pl.as_slice()), (0x07, 1234, &b"stealth-frame-2026"[..]));
    assert!(g_next.decode_frame(&wire).is_err());

    // 4. GF(256) K-of-N Erasure Coding (K=3, N=5 -> drop 2 arbitrary shards)
    let data = b"Zero-downtime multipath erasure-coded tunnel payload across 5 ASNs!";
    let shards = e1::gf256_encode_shards(data, 3, 5).expect("encode");
    let recovered = e1::gf256_reconstruct(
        &[shards[0].clone(), shards[1].clone(), shards[4].clone()],
        3,
        data.len(),
    )
    .expect("reconstruct");
    assert_eq!(recovered, data);

    // 5. Causal do(X) Diagnosis
    let mtu_diag = e1::diagnose_causal_do(&e1::CausalObservation {
        local_load_ratio: 0.15,
        handshake_ok: true,
        drops_after_16kb: false,
        small_ping_ok: true,
        large_mtu_ok: false,
        alt_exit_ok: true,
    });
    assert_eq!(mtu_diag.cause, e1::RootCause::MtuBlackhole);

    // 6. Chaotic Coupled-Map Lattice 0-RTT
    let mut a = e1::ChaoticLatticeChannel::from_epoch(b"shared-psk", "beacon-99", 42);
    let mut b = e1::ChaoticLatticeChannel::from_epoch(b"shared-psk", "beacon-99", 42);
    let sealed = a.seal_0rtt(b"first-packet-no-handshake");
    assert_eq!(b.open_0rtt(&sealed).expect("open 0rtt"), b"first-packet-no-handshake");
}

#[test]
fn integration_echelon2_end_to_end() {
    // 7. Meteor Semantic JSON Steganography
    let secret = b"Noble-Net-v2-Meteor-Codec";
    let json_doc = e2::meteor_encode_json(secret);
    let back = e2::meteor_decode_json(&json_doc).expect("lossless json decode");
    assert_eq!(back, secret);

    // 8. STC Hamming(7,4) + Square Root Law
    let cover: Vec<u8> = (0..105).map(|i| ((i * 19 + 7) % 256) as u8).collect();
    let bits: Vec<u8> = vec![1, 0, 0, 1, 1, 1, 0, 1, 0, 0, 1, 1, 0, 1, 1];
    let (stego, rep) = e2::stc_hamming74_embed(&cover, &bits).expect("stc embed");
    assert!(rep.modified_samples <= 5);
    assert_eq!(e2::stc_hamming74_extract(&stego, bits.len()), bits);
    assert!(rep.square_root_bound_bits > 1.0);

    // 9. DPLL Formal SAT/SMT Stack Verifier
    let ok = e2::verify_stack_smt(true, true, false, false, false, true);
    assert!(ok.proven_safe);
    assert!(ok.counterexamples.is_empty());

    let fail = e2::verify_stack_smt(false, true, true, false, false, true);
    assert!(!fail.proven_safe);
    assert_eq!(fail.counterexamples.len(), 2);

    // 10. Phantom Swarm Nash Equilibrium
    let plan = e2::plan_phantom_swarm(b"swarm-secret-2026", 888);
    assert_eq!(plan.rendezvous_key.len(), 24);
    let prob_sum: f64 = plan.transport_probs.iter().map(|(_, p)| *p).sum();
    assert!((prob_sum - 1.0).abs() < 1e-6);
    assert!(plan.expected_survival_pct > 85.0);
}
