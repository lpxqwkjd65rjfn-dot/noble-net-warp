# Noble-Net Rust Edition (v2.0.0 Transcendent Frontier)

Высокопроизводительный однофайловый сетевой оптимизатор, stealth-комбайн и исследовательская лаборатория на чистом Rust (`std`-only, 0 внешних crate-зависимостей, сборка офлайн за секунды).

## Базовый боевой стек (`v1.0` — `v1.2`)
- `omega-turbo` — комплексная оптимизация VPS в 1 клик (`--dry-run` для превью).
- `omega-dash` — живой `btop`-дашборд (пинг-спарклайн, RX/TX Мбит/с и PPS, `softnet_stat`, сокеты, алерты).
- `omega-cascade` — контроллер отказоустойчивости `Entry -> Mesh -> Multi-Exit` с гистерезисом, cooldown и атомарным патчем Xray.
- `omega-xdp` — ядерный `eBPF/XDP`-щит (`xdp/noble_net_xdp.c` + `Makefile`) + `TC egress TTL=64`.
- `sysctl-tune`, `AETHER-Q v3`, `PHANTOM-NOISE v2.1` (ChromeOS + BoringSSL `curl-impersonate`), `omega-stealth`, `omega-redteam`, `omega-decoy`, `omega-ping`, `omega-mtu`, `metrics`.

## Frontier Lab (`noble-net omega-frontier`, 10 технологий Эшелонов I и II)

### Эшелон I — Боевой передний край (Rust / eBPF)
1. **`evo-bpf`** — эволюционный оптимизатор MAP-Elites для eBPF/TC-генома (минимизация $W_1$ до ChromeOS и p95).
2. **`pgd-shaper`** — адверсариальный PGD микро-шейпер (< 4% оверхеда) против ML-DPI.
3. **`poly-grammar`** — полиморфная грамматика протокола на базе SHA-256 XOF с изоляцией эпох.
4. **`nash-spray`** — $K$-из-$N$ стирающее кодирование в $GF(2^8)$ (Reed-Solomon/Vandermonde) + веса равновесия Нэша.
5. **`causal-route`** — каузальный контроллер `do(X)` и Active Inference (отличает ТСПУ 16KB / SNI / MTU / Exit / CPU).
6. **`zero-handshake`** — 0-RTT аутентифицированный канал на хаотической решётке связанных отображений (CML).

### Эшелон II — Транс-горизонтные архитектуры (R&D + физические пределы)
7. **`meteor-codec`** — семантическая метаморфоза трафика в валидный JSON API без потерь.
8. **`stc-media`** — матричное встраивание Hamming(7,4) STC + предел Square Root Law ($O(\sqrt{n})$).
9. **`smt-verifier`** — формальный DPLL SAT/SMT-доказатель 6 инвариантов безопасности стека.
10. **`phantom-swarm`** — эфемерный рандеву-планировщик без фиксированного VPN IP по равновесию Нэша.

## Быстрый старт

```bash
cargo test
cargo build --release
sudo ./target/release/noble-net                        # Русское интерактивное TUI-меню
./target/release/noble-net omega-frontier demo-all     # Проверка всех 10 движков Эшелонов I и II
```
