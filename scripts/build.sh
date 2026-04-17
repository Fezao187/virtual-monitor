#!/usr/bin/env bash
# Build script for Virtual Monitor – all platforms.
# Usage:
#   ./scripts/build.sh [release|debug] [host|client|all]
set -euo pipefail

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
