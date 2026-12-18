#!/usr/bin/env sh
set -eu

REPO="${FORGEFLOW_REPO:-GNTI-X/forgeflow}"
INSTALL_DIR="${FORGEFLOW_INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)
    case "$ARCH" in
      x86_64) TARGET="x86_64-unknown-linux-gnu" ;;
      aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
      *) echo "Unsupported Linux architecture: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  Darwin)
    case "$ARCH" in
      arm64) TARGET="aarch64-apple-darwin" ;;
      x86_64) TARGET="x86_64-apple-darwin" ;;
      *) echo "Unsupported macOS architecture: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  *)
    echo "Unsupported OS: $OS (use install.ps1 on Windows)" >&2
    exit 1
    ;;
esac

mkdir -p "$INSTALL_DIR"
URL="https://github.com/${REPO}/releases/latest/download/forgeflow-${TARGET}"
echo "Installing forgeflow (${TARGET}) to ${INSTALL_DIR}/forgeflow..."
curl -fsSL "$URL" -o "${INSTALL_DIR}/forgeflow"
chmod +x "${INSTALL_DIR}/forgeflow"

echo "✓ Installed forgeflow to ${INSTALL_DIR}/forgeflow"
echo "Run \`forgeflow init\` inside any project directory to get started."
