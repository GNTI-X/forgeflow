#!/usr/bin/env sh
set -eu

REPO="${FORGEFLOW_REPO:-GNTI-X/forgeflow}"
INSTALL_DIR="${FORGEFLOW_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${FORGEFLOW_VERSION:-latest}"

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

case "$VERSION" in
  latest) BASE_URL="https://github.com/${REPO}/releases/latest/download" ;;
  v*) BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}" ;;
  *) VERSION="v${VERSION}"; BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}" ;;
esac

ASSET="forgeflow-${TARGET}"
URL="${BASE_URL}/${ASSET}"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Installing forgeflow ${VERSION} (${TARGET}) to ${INSTALL_DIR}/forgeflow..."
curl -fsSL "$URL" -o "${TMP_DIR}/forgeflow"

# Verify SHA256 when the release publishes checksums.
if curl -fsSL "${BASE_URL}/SHA256SUMS" -o "${TMP_DIR}/SHA256SUMS" 2>/dev/null; then
  expected="$(awk -v asset="$ASSET" '{ name=$2; sub(/^\*/, "", name) } name == asset { print $1; exit }' "${TMP_DIR}/SHA256SUMS")"
  if [ -n "$expected" ]; then
    actual=""
    if command -v sha256sum >/dev/null 2>&1; then
      actual="$(sha256sum "${TMP_DIR}/forgeflow" | awk '{print $1}')"
    elif command -v shasum >/dev/null 2>&1; then
      actual="$(shasum -a 256 "${TMP_DIR}/forgeflow" | awk '{print $1}')"
    else
      echo "warning: sha256sum/shasum not found; skipping checksum verification" >&2
    fi
    if [ -n "$actual" ] && [ "$actual" != "$expected" ]; then
      echo "error: checksum mismatch for ${ASSET} (expected ${expected}, got ${actual})" >&2
      exit 1
    fi
    if [ -n "$actual" ]; then
      echo "✓ Verified SHA256 checksum"
    fi
  fi
else
  echo "warning: SHA256SUMS not available for ${VERSION}; skipping checksum verification" >&2
fi

mkdir -p "$INSTALL_DIR"
chmod +x "${TMP_DIR}/forgeflow"
mv "${TMP_DIR}/forgeflow" "${INSTALL_DIR}/forgeflow"

echo "✓ Installed forgeflow to ${INSTALL_DIR}/forgeflow"
echo "Run \`forgeflow init\` inside any project directory to get started."
