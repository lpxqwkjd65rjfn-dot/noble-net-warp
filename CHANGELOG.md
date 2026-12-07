# Changelog

All notable changes to `noble-net-warp` are documented in this file.

## [9.0.0] - 2026-12-07 — CHIMERA-APEX

### Added
- **One-Liner Installer (`install.sh`)**: Single-command GitHub (`bash <(curl -fsSL ...)`) and local (`sudo bash install.sh`) installer deploying to `/opt/noble-net-warp`, creating `/usr/local/bin/noble-warp` + `/usr/local/bin/vps-optimizer`, validating syntax, and opening the menu immediately.
- **Stealth Port-Cloak (`port-cloak apply|status|off`)**: Atomic `nftables` firewall (`inet noble_cloak`) with Zero-RST DROP, auto-detection of `sshd` and active `$SSH_CONNECTION` port, kernel-level SSH brute-force rate-limiter, wire-speed anti-scan (Xmas/Null/SYN-FIN/SYN-RST), PMTUD-safe ICMP rules, Cloud Egress Hygiene (blocks `169.254.169.254` SSRF & outbound SMTP `25/465/587`), and connectivity auto-rollback.
- **TSPU / ML-DPI Shield (`tspu-shield apply|audit|status|off`)**: L4 TCP/TTL Fingerprint Lock (`TTL=64`, `SACK`, `ECN=2`, `SYN cookies`), Cascade TCP MSS Clamping (`1340` bytes via `nftables mangle` / `iptables` fallback), and read-only **0–100 Stealth Readiness Audit** (plain text + `--json`).
- **Xray-core 2026+ Guard (`xray-guard check|snippet-finalmask|snippet-selfsteal`)**: Offline JSON config auditor catching `xPaddingPlacement: "query"`, legacy `freedom.fragment`, missing `bittorrent`/`geoip:private` blocks, plus ready-to-use XHTTP+REALITY+FinalMask and Nginx Self-Steal snippets.
- **Main Menu `[10] Security & TSPU Shield (v9.0)`**: Unified interactive control panel for Port-Cloak, TSPU Shield, Zero-Lockout Hardening, and Xray Guard.
- **GitHub Community Health Files**: `CHANGELOG.md`, `.gitignore`, `.github/ISSUE_TEMPLATE/bug_report.md`, `.github/ISSUE_TEMPLATE/feature_request.md`, `.github/PULL_REQUEST_TEMPLATE.md`.

### Fixed
- **Critical `SC2318` bug in `run_user_hooks()`**: Split `local phase="$1"` and `local hdir="$HOOK_DIR/${phase}.d" hook` so `/etc/vps-optimizer.d/{pre,post}-apply.d` hooks actually execute instead of resolving to `/.d`.
- **`SC1090` ShellCheck warning in `_menu_network_tuning()`**: Added `# shellcheck source=/dev/null` for clean CI (`0 warnings`).
- **SSH Lockout Risk in `harden_ssh()`**: Added Zero-Lockout SSH Key Guard checking for an active `authorized_keys` entry before disabling `PasswordAuthentication` (override with `--force`).

## [8.22.0] - 2026-06-27 — PHOENIX-Z++ / ULTRACODE
- Safe XanMod BBRv3 kernel installer with 6-layer GRUB recordfail + commit-guard.
- Per-direction `noble-aqm` bandwidth shaping and dedicated `[9] Network Tuning` menu.
- UCB1 self-learning AI autotuner + RU native iOS-app white-noise mesh.
