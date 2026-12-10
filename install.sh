#!/usr/bin/env bash
set -euo pipefail

REPO="${NOBLE_NET_REPO:-lpxqwkjd65rjfn-dot/noble-net-warp}"
INSTALL_BIN="/usr/local/bin/noble-net"

if [[ "$(id -u)" -ne 0 ]]; then
  echo "Запустите установщик от root: sudo bash install.sh" >&2
  exit 1
fi

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) ASSET="noble-net-linux-amd64" ;;
  aarch64|arm64) ASSET="noble-net-linux-arm64" ;;
  *)
    echo "Неподдерживаемая архитектура: $ARCH" >&2
    exit 1
    ;;
esac

if [[ -f "./Cargo.toml" ]] && command -v cargo >/dev/null 2>&1; then
  echo "Локальная сборка noble-net (release)..."
  cargo build --release
  install -m 0755 target/release/noble-net "$INSTALL_BIN"
else
  URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
  echo "Скачивание ${ASSET} из ${URL}..."
  curl -fsSL "$URL" -o "$INSTALL_BIN"
  chmod 0755 "$INSTALL_BIN"
fi

echo "Установлено: $INSTALL_BIN"
exec "$INSTALL_BIN"
