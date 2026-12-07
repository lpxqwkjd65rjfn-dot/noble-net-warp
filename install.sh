#!/bin/bash
# ==============================================================================
# noble-net-warp v9.0 CHIMERA-APEX — One-Liner Installer & Instant Launcher
# Usage (GitHub one-liner):
#   bash <(curl -fsSL https://raw.githubusercontent.com/lpxqwkjd65rjfn-dot/noble-net-warp/main/install.sh)
# Usage (local folder one-liner):
#   sudo bash install.sh
# Options:
#   --no-run        Install only, do not open the interactive menu immediately
#   --dir <path>    Custom install directory (default: /opt/noble-net-warp)
#   --repo <owner/repo>  Custom GitHub repo for remote download
# ==============================================================================
set -euo pipefail

INSTALL_DIR="${NOBLE_INSTALL_DIR:-/opt/noble-net-warp}"
REPO_SLUG="${NOBLE_REPO:-lpxqwkjd65rjfn-dot/noble-net-warp}"
BRANCH="${NOBLE_BRANCH:-main}"
AUTO_RUN=1

while [ $# -gt 0 ]; do
    case "$1" in
        --no-run) AUTO_RUN=0 ;;
        --dir)    INSTALL_DIR="${2:-/opt/noble-net-warp}"; shift ;;
        --repo)   REPO_SLUG="${2:-$REPO_SLUG}"; shift ;;
        --branch) BRANCH="${2:-main}"; shift ;;
        -h|--help)
            echo "noble-net-warp v9.0 installer"
            echo "Usage: sudo bash install.sh [--no-run] [--dir /opt/noble-net-warp] [--repo owner/repo]"
            exit 0
            ;;
        *) echo "[!] Unknown option: $1"; exit 1 ;;
    esac
    shift
done

if [ "$(id -u)" -ne 0 ]; then
    if command -v sudo >/dev/null 2>&1; then
        exec sudo -E bash "$0" "$@"
    else
        echo "[!] Root privileges required. Run with sudo."
        exit 1
    fi
fi

mkdir -p "$INSTALL_DIR"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" 2>/dev/null && pwd || pwd)"
TARGET="$INSTALL_DIR/vps_optimizer.sh"

if [ -f "$SCRIPT_DIR/vps_optimizer.sh" ]; then
    echo "[*] Installing from local folder: $SCRIPT_DIR/vps_optimizer.sh -> $TARGET"
    cp -f "$SCRIPT_DIR/vps_optimizer.sh" "$TARGET"
else
    RAW_URL="https://raw.githubusercontent.com/${REPO_SLUG}/${BRANCH}/vps_optimizer.sh"
    echo "[*] Downloading vps_optimizer.sh from $RAW_URL ..."
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$RAW_URL" -o "$TARGET"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$TARGET" "$RAW_URL"
    else
        echo "[!] Neither curl nor wget is installed."
        exit 1
    fi
fi

chmod 755 "$TARGET"
if ! bash -n "$TARGET"; then
    echo "[!] Syntax verification failed on $TARGET — aborting."
    exit 1
fi

ln -sf "$TARGET" /usr/local/bin/noble-warp
ln -sf "$TARGET" /usr/local/bin/vps-optimizer

echo "[+] Installed successfully!"
echo "    Command available anywhere: sudo noble-warp  (or sudo vps-optimizer)"

if [ "$AUTO_RUN" = "1" ] && [ -t 0 ]; then
    exec "$TARGET"
fi
