#!/usr/bin/env bats
# Unit tests for v8.50 SINGULARITY-2600 (2,500 Beyond-Human + 100 Best Human)

setup() {
    SCRIPT="$BATS_TEST_DIRNAME/../vps_optimizer.sh"
    [ -f "$SCRIPT" ] || skip "vps_optimizer.sh not found"
}

@test "v8.50 SINGULARITY-2600: SCRIPT_VERSION is 8.50" {
    run grep -E '^SCRIPT_VERSION="8\.50"' "$SCRIPT"
    [ "$status" -eq 0 ]
}

@test "v8.50 SINGULARITY-2600: catalog contains exactly 2500 BH and 100 HT unique entries" {
    run bash "$SCRIPT" omega-catalog verify
    [ "$status" -eq 0 ]
    [[ "$output" == *"total=2600 (BH=2500, HT=100, unique_ids=2600)"* ]]
}

@test "v8.50 SINGULARITY-2600: catalog JSON outputs valid 2600 totals" {
    run bash "$SCRIPT" omega-catalog json
    [ "$status" -eq 0 ]
    [[ "$output" == *'"total":2600'* ]]
    [[ "$output" == *'"beyond_human":2500'* ]]
    [[ "$output" == *'"human_best":100'* ]]
    [[ "$output" == *'"domains":55'* ]]
}

@test "v8.50 AETHER-Q v2: status --json runs read-only without root" {
    run bash "$SCRIPT" aether-q status --json
    [ "$status" -eq 0 ]
    [[ "$output" == *'"recommended_mode":'* ]]
}

@test "v8.50 PHANTOM-NOISE v2: status --json and entropy audit run read-only" {
    run bash "$SCRIPT" phantom-noise status --json
    [ "$status" -eq 0 ]
    [[ "$output" == *'"noise_technologies":500'* ]]
    run bash "$SCRIPT" phantom-noise entropy
    [ "$status" -eq 0 ]
    [[ "$output" == *"Pareto-Cadence Entropy"* ]]
}

@test "v8.50 Menu [11] AETHER-Q v2 and [12] PHANTOM-NOISE v2 exist" {
    run grep -E '^_menu_aether_q\(\)' "$SCRIPT"
    [ "$status" -eq 0 ]
    run grep -E '^_menu_phantom_noise\(\)' "$SCRIPT"
    [ "$status" -eq 0 ]
}

@test "v8.50 Prometheus metrics expose 2600/2500/100, aether_q, and phantom_noise gauges" {
    run bash "$SCRIPT" prom-metrics
    [ "$status" -eq 0 ]
    [[ "$output" == *"vps_omega_technologies_total 2600"* ]]
    [[ "$output" == *"vps_omega_beyond_human_total 2500"* ]]
    [[ "$output" == *"vps_omega_human_best_total 100"* ]]
    [[ "$output" == *"vps_aether_q_active"* ]]
    [[ "$output" == *"vps_phantom_noise_profile_ready"* ]]
}
