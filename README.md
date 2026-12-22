# Noble-Net v4.0.0 ("Singularity")

Высокопроизводительный Rust-инструментарий без внешних зависимостей (`std`-only) для оптимизации, защиты, маскировки и AI/ML-автонастройки Linux VPS-серверов.

## Что нового в v4.0.0 Singularity

1. **AI/ML Глобальный тест и Автоприменение (`noble-net auto-apply`)**
   - Проводит сквозную диагностику VPS: системный профиль (CPU/RAM/ядро/виртуализация), `softnet_stat`, текущие щиты/демоны, Red-Team DPI-скоринг, квантовую оценку MTU, 1024-битный HDC-вердикт, ESN-прогноз RTT и TDA-топологию.
   - Преобразует телеметрию в 12-мерный нормализованный тензор и прогоняет его через встроенную лёгкую нейросеть **MLP (`12 -> 16 Swish -> 8 Sigmoid`)**, выдавая откалиброванные вероятности применения 8 системных улучшений (`sysctl`, `ZRAM`, `IRQ/RPS`, `AETHER-Q`, `MSS Clamp`, `Cloud Hygiene Shield`, `PHANTOM-NOISE`, `DNS+DoT`).
   - Поддерживает безопасный режим превью (`--dry-run`) и транзакционное автоприменение под `root` с автоматическим откатом.

2. **Глобальный аудит системы и движков (`noble-net audit`)**
   - Единая самопроверка всех 20 Frontier-движков (Эшелоны I–IV), подсистем `theme`, `sys`, `mtu`, `redteam`, `metrics` и встроенного AI MLP.

3. **Эшелон IV ("Singularity" — 5 новых математических и криптографических движков, всего 20)**
   - **#16 `tensor-tda`** — Персистентная гомология (Vietoris-Rips $\beta_0 / \beta_1$) для обнаружения скрытых циклов и петель в трафике.
   - **#17 `reservoir-esn`** — Резервуарные вычисления (24-нейронная Echo State Network, спектральный радиус $\rho=0.88$, онлайн-NLMS) для предсказания всплесков RTT.
   - **#18 `info-geom`** — Информационная геометрия Фишера-Рао (гиперболическая геодезическая дистанция + Natural Gradient Descent на гауссовом многообразии).
   - **#19 `zk-schnorr`** — Zero-Knowledge Schnorr $\Sigma$-протокол с преобразованием Фиата-Шамира на простом числе Мерсенна $p = 2^{61} - 1$ и защитой от replay-атак по эпохам.
   - **#20 `swarm-evo-co`** — Состязательная коэволюция 12×12 (Red ML-DPI против Blue Stealth) к минимаксному равновесию Нэша.

4. **Обновлённый Linux TUI (5 комфортных SSH-тем)**
   - Добавлена 5-я тема **Tokyo Night (`tokyo`)** в дополнение к `nord`, `catppuccin`, `cyber` и `mono` (`NO_COLOR`/ASCII-безопасная).
   - В главное меню вынесен блок быстрого старта: `[G]` AI Auto-Apply, `[V]` Глобальный аудит, `[X]` Эшелон IV, `[T]` мгновенное переключение темы.

## Быстрый старт на Linux VPS

```bash
# Сборка без доступа к интернету (Rust 1.63+, 0 внешних крейтов)
cargo build --release

# Запуск интерактивной панели (TUI v4.0)
./target/release/noble-net

# Глобальный тест + AI/ML автоприменение (безопасный превью)
./target/release/noble-net auto-apply --dry-run

# Реальное автоприменение (под root)
sudo ./target/release/noble-net auto-apply

# Глобальный аудит всех 20 движков
./target/release/noble-net audit

# Запуск всех 5 движков Эшелона IV (Singularity)
./target/release/noble-net echelon4 demo-echelon4

# Смена цветовой темы SSH
./target/release/noble-net theme set tokyo
```

## Тестирование

```bash
RUSTFLAGS="-D warnings" cargo test --all-targets
```
