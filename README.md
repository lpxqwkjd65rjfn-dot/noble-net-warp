<div align="center">

# ⚡ noble-net-warp (v9.0 CHIMERA-APEX)

### Next-Gen Linux VPS Network Optimizer · TSPU / ML-DPI Shield · Stealth Port-Cloak · Self-Learning AI Core

Максимальная производительность сети, невидимость для активного сканирования и обход ТСПУ/облачного DPI — в одном автономном Bash-скрипте с защитой от блокировки сервера.

![version](https://img.shields.io/badge/version-9.0.0_CHIMERA--APEX-blueviolet?style=for-the-badge)
![shell](https://img.shields.io/badge/bash-ShellCheck_0_warnings-2ea44f?style=for-the-badge&logo=gnu-bash&logoColor=white)
![target](https://img.shields.io/badge/Ubuntu-22.04_·_24.04_·_Debian_12+-E95420?style=for-the-badge&logo=ubuntu&logoColor=white)
![license](https://img.shields.io/badge/license-GPL--3.0-blue?style=for-the-badge)

</div>

## ⚡ Запуск в одну строчку (One-Liner)

### Вариант 1 — Прямо с GitHub (установит и сразу откроет меню)

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/lpxqwkjd65rjfn-dot/noble-net-warp/main/install.sh)
```

### Вариант 2 — Если вы уже скопировали папку на сервер

```bash
sudo bash install.sh
```

После установки в любой папке сервера доступна глобальная команда:

```bash
sudo noble-warp
```

> Установка без автозапуска меню (для CI/автоматизации): `sudo bash install.sh --no-run`

## 🚀 Что нового в v9.0 CHIMERA-APEX

| Модуль | Что делает | Зачем это нужно |
| :--- | :--- | :--- |
| 🛡️ **Port-Cloak (`port-cloak`)** | Атомарный `nftables` Stealth-фаервол (`inet noble_cloak`) с **Zero-RST DROP**, автодетектом активного SSH-порта (`$SSH_CONNECTION`), ядерным rate-limiter на SSH (`4/min`), защитой от Xmas/Null/SYN-FIN сканов и PMTUD-безопасным ICMP. | Закрытые порты полностью невидимы для `masscan`, `zmap` и Active Probing. Встроенный **Connectivity Auto-Rollback** гарантирует, что вы никогда не потеряете доступ к серверу. |
| 🧬 **TSPU Shield (`tspu-shield`)** | **Full-Stack L4 Fingerprint Lock** (`TTL=64`, `SACK`, `ECN=2`, `SYN cookies`) + **Cascade TCP MSS Clamping** (`1340` байт через `nftables mangle`) + аудит готовности **Stealth Score (0–100)**. | Снимает 16KB TCP-дросселирование ТСПУ и PMTUD-обрывы в каскадах `XHTTP / REALITY / FinalMask / AmneziaWG / VXLAN`. |
| ☁️ **Cloud Egress Hygiene** | Автоматическая блокировка исходящего SSRF к `169.254.169.254/32` и спам-портов SMTP (`25, 465, 587`) + аудит открытых админ-панелей (`2053`, `54321`, `3000`, `8080`, `9090`). | Защищает VPS в VK Cloud, Yandex Cloud и зарубежных облаках от антифрод-банов и утечек метаданных. |
| 🔍 **Xray-core 2026+ Guard (`xray-guard`)** | Офлайн-аудит любого `config.json` (ловит баг `xPaddingPlacement: "query"`, устаревшие `freedom.fragment` без `finalmask`, отсутствие блокировки `bittorrent`/`geoip:private`) + генератор шаблонов **XHTTP+REALITY+FinalMask** и **Nginx Self-Steal**. | Защита от типовых ошибок конфигурации Xray-core 2026+ до выкатки в продакшн. |
| 🔐 **Zero-Lockout SSH Guard** | В `harden ssh` добавлена проверка наличия живого SSH-ключа в `authorized_keys` перед отключением парольного входа. | Исключает случайную потерю SSH-доступа на свежем VPS. |
| 🐛 **Критический фикс хуков (`SC2318`)** | Исправлен баг в `run_user_hooks()`, из-за которого `${phase}` в одном `local` не разворачивался, и хуки `/etc/vps-optimizer.d/{pre,post}-apply.d` не запускались. | Полная работоспособность пользовательских хуков + **0 предупреждений ShellCheck**. |

## 📋 Основные команды CLI

```bash
# Интерактивное меню (главная панель управления)
sudo noble-warp

# Безопасность, скрытие портов и анти-ТСПУ (v9.0)
sudo noble-warp port-cloak apply           # Включить Zero-RST Stealth Firewall + Cloud Hygiene
noble-warp port-cloak status               # Статус и открытые сокеты (без root)
sudo noble-warp port-cloak off             # Отключить Port-Cloak

sudo noble-warp tspu-shield apply          # Включить L4 Fingerprint Lock + TCP MSS Clamp (1340)
noble-warp tspu-shield audit               # Офлайн-аудит Stealth Readiness Score 0-100 (без root)
noble-warp tspu-shield audit --json        # Тот же аудит в JSON для CI/мониторинга

noble-warp xray-guard check /etc/xray/config.json   # Аудит Xray-конфига (без root)
noble-warp xray-guard snippet-finalmask             # Шаблон XHTTP + REALITY + FinalMask (2026+)
noble-warp xray-guard snippet-selfsteal             # Шаблон Nginx Self-Steal (Unix-сокет)

# Сеть, AI-автотюнер и белый шум (v8.22+)
sudo noble-warp apply                      # Применить оптимизации (sysctl, RPS/XPS, ZRAM, qdisc)
sudo noble-warp nettune on                 # Включить UCB1 self-learning AI-автотюнер
sudo noble-warp noise on                   # Запустить iOS + RU + APT белый шум
noble-warp status --json                   # Дашборд состояния в JSON (без root)
noble-warp fingerprint-audit               # Офлайн-аудит консистентности iOS/Chrome заголовков
```

## 🎛️ Переменные окружения (v9.0)

| Переменная | По умолчанию | Назначение |
| :--- | :--- | :--- |
| `CLOAK_ALLOW_TCP` | `443` | Список открытых TCP-портов в Port-Cloak (через запятую или пробел, например `"443,8443"`) |
| `CLOAK_ALLOW_UDP` | `443` | Список открытых UDP-портов в Port-Cloak (QUIC / Hysteria2 / MASQUE / AmneziaWG) |
| `CLOAK_SSH_RATE` | `4/minute` | Лимит новых SSH-подключений с одного IP на уровне ядра (`nftables meter`) |
| `CLOAK_BLOCK_EGRESS_ABUSE` | `1` | Блокировать исходящий трафик на `169.254.169.254` (metadata) и SMTP `25/465/587` |
| `TSPU_MSS_CLAMP` | `1340` | Ограничение TCP SYN MSS (байт) для защиты туннельных каскадов от фрагментации и ТСПУ |
| `QDISC_MODE` | `auto` | Выбор планировщика очереди: `auto`, `fq`, `fq_codel`, `cake`, `noble` |
| `BBR_FORCE` | `auto` | Принудительный выбор CC: `auto`, `bbr`, `bbr2`, `bbr3`, `cubic`, `reno` |

## 🧪 Проверка качества и CI

Репозиторий настроен на автоматический прогон в GitHub Actions (`.github/workflows/ci.yml`):

```bash
bash -n vps_optimizer.sh install.sh
shellcheck -S warning vps_optimizer.sh install.sh
bats tests/
```

## 🛡️ Безопасность и отказоустойчивость

- **Никогда не блокирует доступ:** `port-cloak` автоматически определяет порт `sshd` и порт текущей SSH-сессии (`$SSH_CONNECTION`), валидирует синтаксис через `nft -c` до применения и делает мгновенный авто-откат, если пропала связность.
- **Zero-Lockout SSH:** `harden ssh` не отключит вход по паролю, если на сервере не найден активный публичный SSH-ключ.
- **BBRv3 с 6-уровневой страховкой:** установка ядра XanMod защищена `grub-reboot` и post-reboot commit-guard.
