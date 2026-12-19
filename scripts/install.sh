#!/usr/bin/env sh
set -eu

REPO="${FORGEFLOW_REPO:-GNTI-X/forgeflow}"
INSTALL_DIR="${FORGEFLOW_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${FORGEFLOW_VERSION:-latest}"
ONNX="${FORGEFLOW_ONNX:-0}"
DESKTOP="${FORGEFLOW_DESKTOP:-0}"

usage() {
  cat <<'EOF'
Install prebuilt ForgeFlow binaries from GitHub Releases (no local compilation).

Usage: install.sh [--onnx] [--desktop]

  --onnx      Install the EmbeddingGemma 2 ONNX-enabled forgeflow binary
              (also FORGEFLOW_ONNX=1). Installed as `forgeflow`.
  --desktop   Install the ForgeFlow Desktop Mission Control binary
              (also FORGEFLOW_DESKTOP=1). Installed as `forgeflow-desktop`.

Environment:
  FORGEFLOW_VERSION      Release version (e.g. 0.1.2 or v0.1.2; default latest)
  FORGEFLOW_INSTALL_DIR  Destination directory (default ~/.local/bin)
  FORGEFLOW_REPO         GitHub repo override (default GNTI-X/forgeflow)
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --onnx) ONNX=1 ;;
    --desktop) DESKTOP=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
  shift
done

case "$ONNX" in 1|true|yes|on|TRUE|YES|ON) ONNX=1 ;; *) ONNX=0 ;; esac
case "$DESKTOP" in 1|true|yes|on|TRUE|YES|ON) DESKTOP=1 ;; *) DESKTOP=0 ;; esac

if [ "$ONNX" = "1" ] && [ "$DESKTOP" = "1" ]; then
  echo "error: --onnx and --desktop select different binaries; install them one at a time." >&2
  exit 2
fi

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

if [ "$DESKTOP" = "1" ]; then
  if [ "$OS" = "Linux" ] && [ "$ARCH" != "x86_64" ]; then
    echo "error: no prebuilt ForgeFlow Desktop asset for Linux ${ARCH}. Build from source: cd desktop && cargo build --release" >&2
    exit 1
  fi
  ASSET="forgeflow-desktop-${TARGET}"
  BIN_NAME="forgeflow-desktop"
elif [ "$ONNX" = "1" ]; then
  if [ "$TARGET" = "x86_64-apple-darwin" ]; then
    echo "error: no prebuilt ONNX-enabled ForgeFlow asset for Intel macOS (upstream ort-sys 2.0.0-rc.13 has no x86_64-apple-darwin ONNX Runtime). Use the default build or compile from source: cargo install --path crates/cli --features onnx" >&2
    exit 1
  fi
  ASSET="forgeflow-onnx-${TARGET}"
  BIN_NAME="forgeflow"
else
  ASSET="forgeflow-${TARGET}"
  BIN_NAME="forgeflow"
fi

case "$VERSION" in
  latest) BASE_URL="https://github.com/${REPO}/releases/latest/download" ;;
  v*) BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}" ;;
  *) VERSION="v${VERSION}"; BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}" ;;
esac

URL="${BASE_URL}/${ASSET}"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Installing ${BIN_NAME} ${VERSION} (${ASSET}) to ${INSTALL_DIR}/${BIN_NAME}..."
curl -fsSL "$URL" -o "${TMP_DIR}/${BIN_NAME}"

# Verify SHA256 when the release publishes checksums.
if curl -fsSL "${BASE_URL}/SHA256SUMS" -o "${TMP_DIR}/SHA256SUMS" 2>/dev/null; then
  expected="$(awk -v asset="$ASSET" '{ name=$2; sub(/^\*/, "", name) } name == asset { print $1; exit }' "${TMP_DIR}/SHA256SUMS")"
  if [ -n "$expected" ]; then
    actual=""
    if command -v sha256sum >/dev/null 2>&1; then
      actual="$(sha256sum "${TMP_DIR}/${BIN_NAME}" | awk '{print $1}')"
    elif command -v shasum >/dev/null 2>&1; then
      actual="$(shasum -a 256 "${TMP_DIR}/${BIN_NAME}" | awk '{print $1}')"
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
  else
    echo "warning: SHA256SUMS has no entry for ${ASSET}; skipping checksum verification" >&2
  fi
else
  echo "warning: SHA256SUMS not available for ${VERSION}; skipping checksum verification" >&2
fi

mkdir -p "$INSTALL_DIR"
chmod +x "${TMP_DIR}/${BIN_NAME}"
mv "${TMP_DIR}/${BIN_NAME}" "${INSTALL_DIR}/${BIN_NAME}"

echo "✓ Installed ${BIN_NAME} to ${INSTALL_DIR}/${BIN_NAME}"
if [ "$DESKTOP" = "1" ]; then
  echo "Run \`forgeflow-desktop\` to open Mission Control for your registered ForgeFlow projects."
elif [ "$ONNX" = "1" ]; then
  echo "This is the ONNX-enabled build. Run \`forgeflow init --indexer text-only\` (or multimodal) to use EmbeddingGemma 2 embeddings."
else
  echo "Run \`forgeflow init\` inside any project directory to get started."
fi
