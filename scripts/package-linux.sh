#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n1)"
if [[ -z "$VERSION" ]]; then
  echo "Error: could not read version from Cargo.toml" >&2
  exit 1
fi
MAJOR_MINOR="${VERSION%.*}"

CORE_DIR="${CHAKA_CORE_DIR:-$ROOT_DIR/../chaka-core}"
if [[ ! -d "$CORE_DIR" ]]; then
  echo "Error: chaka-core not found at $CORE_DIR (set CHAKA_CORE_DIR)" >&2
  exit 1
fi

CORE_ESC="${MAJOR_MINOR//./\\.}"
if ! grep -Eq "CoreVersion[[:space:]]*=[[:space:]]*\"${CORE_ESC}\\.[0-9]+\"" "$CORE_DIR/engine/engine.go"; then
  echo "Error: chaka-core CoreVersion is not compatible with ${MAJOR_MINOR}.x" >&2
  exit 1
fi
if ! grep -Eq "ClientVersion[[:space:]]*=[[:space:]]*\"${CORE_ESC}\\.[0-9]+\"" "$CORE_DIR/sub/client.go"; then
  echo "Error: chaka-core ClientVersion is not compatible with ${MAJOR_MINOR}.x" >&2
  exit 1
fi

HOST_UNAME="$(uname -m)"
if [[ -n "${CHAKA_ARCH:-}" ]]; then
  ARCH="$CHAKA_ARCH"
else
  case "$HOST_UNAME" in
    x86_64|amd64) ARCH="amd64" ;;
    aarch64|arm64) ARCH="arm64" ;;
    *)
      echo "Error: unsupported architecture $HOST_UNAME (set CHAKA_ARCH=amd64|arm64)" >&2
      exit 1
      ;;
  esac
fi

case "$ARCH" in
  amd64) EXPECTED_ELF="X86-64" ;;
  arm64) EXPECTED_ELF="AArch64" ;;
  *)
    echo "Error: CHAKA_ARCH must be amd64 or arm64 (got $ARCH)" >&2
    exit 1
    ;;
esac

BUNDLE_ID="${CHAKA_BUNDLE_ID:-xyz.asumi.chaka}"
DIST_DIR="$ROOT_DIR/dist"
PKG_NAME="Chaka-${VERSION}-linux-${ARCH}"
STAGE_DIR="$DIST_DIR/$PKG_NAME"
TARBALL="$DIST_DIR/${PKG_NAME}.tar.gz"

rm -rf "$STAGE_DIR" "$TARBALL"
mkdir -p "$STAGE_DIR"

echo "==> Building chaka-daemon (linux/${ARCH}) from $CORE_DIR..."
(
  cd "$CORE_DIR"
  CGO_ENABLED=0 GOOS=linux GOARCH="$ARCH" \
    go build -tags with_gvisor -trimpath -ldflags "-s -w" \
    -o "$STAGE_DIR/chaka-daemon" ./cmd/chaka-daemon
)

echo "==> Building chaka GUI (version=${VERSION}, app_id=${BUNDLE_ID}, arch=${ARCH})..."
CHAKA_BUNDLE_ID="$BUNDLE_ID" cargo build --release --features gui
cp "$ROOT_DIR/target/release/chaka" "$STAGE_DIR/chaka"
chmod 0755 "$STAGE_DIR/chaka" "$STAGE_DIR/chaka-daemon"

echo "==> Verifying ELF machine headers (${EXPECTED_ELF})..."
verify_elf() {
  local bin="$1"
  local machine
  if command -v readelf >/dev/null 2>&1; then
    machine="$(readelf -h "$bin" | awk -F: '/Machine:/ {gsub(/^[[:space:]]+|[[:space:]]+$/, "", $2); print $2}')"
    echo "  $bin -> $machine"
    if [[ "$machine" != *"$EXPECTED_ELF"* ]]; then
      echo "Error: ELF machine mismatch for $bin: expected $EXPECTED_ELF, got $machine" >&2
      exit 1
    fi
  else
    file "$bin" | grep -iq "$EXPECTED_ELF" || {
      echo "Error: ELF arch check failed for $bin" >&2
      exit 1
    }
  fi
}
verify_elf "$STAGE_DIR/chaka"
verify_elf "$STAGE_DIR/chaka-daemon"

echo "==> Running binary self-test..."
"$STAGE_DIR/chaka" --version
"$STAGE_DIR/chaka" --self-test

install -m 0755 "$ROOT_DIR/packaging/install.sh" "$STAGE_DIR/install.sh"
cp -R "$ROOT_DIR/assets/icons" "$STAGE_DIR/icons"
cp -R "$ROOT_DIR/packaging/systemd" "$STAGE_DIR/systemd"
cp "$ROOT_DIR/README.md" "$STAGE_DIR/README.md"
if [[ -f "$ROOT_DIR/LICENSE" ]]; then
  cp "$ROOT_DIR/LICENSE" "$STAGE_DIR/LICENSE"
fi

echo "==> Packing $TARBALL..."
tar -C "$DIST_DIR" -czf "$TARBALL" "$PKG_NAME"
rm -rf "$STAGE_DIR"

(
  cd "$DIST_DIR"
  sha256sum "${PKG_NAME}.tar.gz" > SHA256SUMS.txt
  # Ensure LF-only line endings.
  tr -d '\r' < SHA256SUMS.txt > SHA256SUMS.tmp && mv SHA256SUMS.tmp SHA256SUMS.txt
  sha256sum -c SHA256SUMS.txt
)

echo "==> Packaged $TARBALL"
cat "$DIST_DIR/SHA256SUMS.txt"
