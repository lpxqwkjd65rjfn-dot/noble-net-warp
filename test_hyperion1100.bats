#!/usr/bin/env bats
# Unit tests for v8.40 HYPERION-1100 & AETHER-Q (1,000 Beyond-Human + 100 Best Human)

setup() {
    SCRIPT="$BATS_TEST_DIRNAME/../vps_optimizer.sh"
    [ -f "$SCRIPT" ] || skip "vps_optimizer.sh not found"
}

@test "v8.40 HYPERION-1100: SCRIPT_VERSION is 8.40" {
    run grep -E '^SCRIPT_VERSION="8\.40"' "$SCRIPT"
    [ "$status" -eq 0 ]
}

@test "v8.40 HYPERION-1100: catalog contains exactly 1000 BH and 100 HT unique entries" {
    run bash "$SCRIPT" omega-catalog verify
    [ "$status" -eq 0 ]
    [[ "$output" == *"total=1100 (BH=1000, HT=100, unique_ids=1100)"* ]]
}

@test "v8.40 HYPERION-1100: catalog JSON outputs valid totals" {
    run bash "$SCRIPT" omega-catalog json
    [ "$status" -eq 0 ]
    [[ "$output" == *'"total":1100'* ]]
    [[ "$output" == *'"beyond_human":1000'* ]]
    [[ "$output" == *'"human_best":100'* ]]
    [[ "$output" == *'"domains":25'* ]]
}

@test "v8.40 AETHER-Q: status --json runs read-only without root" {
    run bash "$SCRIPT" aether-q status --json
    [ "$status" -eq 0 ]
    [[ "$output" == *'"recommended_mode":'* ]]
    [[ "$output" == *'"passive_srtt_ms":'* ]]
}

@test "v8.40 AETHER-Q: menu [11] and _menu_aether_q exist" {
    run grep -E '^_menu_aether_q\(\)' "$SCRIPT"
    [ "$status" -eq 0 ]
    run grep -F '[11]' "$SCRIPT"
    [ "$status" -eq 0 ]
}

@test "v8.40 HYPERION-1100: Apex 5-Agent Swarm Council runs read-only" {
    run bash "$SCRIPT" omega-swarm json
    [ "$status" -eq 0 ]
    [[ "$output" == *'"swarm_score":'* ]]
}

@test "v8.40 HYPERION-1100: Cascade MTU solver calculates wg-vxlan-fec correctly" {
    run bash "$SCRIPT" omega-mtu calc 1500 wg-vxlan-fec
    [ "$status" -eq 0 ]
    [[ "$output" == *"1360"* ]]
    [[ "$output" == *"1280"* ]]
}

@test "v8.40 HYPERION-1100: Prometheus metrics expose 1100/1000/100 and aether_q gauges" {
    run bash "$SCRIPT" prom-metrics
    [ "$status" -eq 0 ]
    [[ "$output" == *"vps_omega_technologies_total 1100"* ]]
    [[ "$output" == *"vps_omega_beyond_human_total 1000"* ]]
    [[ "$output" == *"vps_omega_human_best_total 100"* ]]
    [[ "$output" == *"vps_aether_q_active"* ]]
}
