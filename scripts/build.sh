#!/usr/bin/env bash
# Build script for Virtual Monitor – all platforms.
# Usage:
#   ./scripts/build.sh [release|debug] [host|client|all]
set -euo pipefail

# Ensure Cargo is available (needed for non-interactive shells)
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

# On macOS, add Homebrew library paths for SDL2 and other deps
if command -v brew &>/dev/null; then
  SDL2_PREFIX="$(brew --prefix sdl2 2>/dev/null || true)"
  if [ -n "$SDL2_PREFIX" ]; then
    export LIBRARY_PATH="${SDL2_PREFIX}/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
  fi
fi

MODE="${1:-release}"
TARGET="${2:-all}"
FLAGS=""

if [ "$MODE" = "release" ]; then
  FLAGS="--release"
fi

cd "$(dirname "$0")/.."

build_host() {
  echo "==> Building host ($MODE)..."
  cargo build -p vm-host $FLAGS
}

build_client() {
  echo "==> Building client ($MODE)..."
  cargo build -p vm-client $FLAGS
}

case "$TARGET" in
  host)   build_host ;;
  client) build_client ;;
  all)    build_host; build_client ;;
  *)      echo "Usage: $0 [release|debug] [host|client|all]"; exit 1 ;;
esac

echo "==> Build complete."
echo "    Binaries in: target/$MODE/"
