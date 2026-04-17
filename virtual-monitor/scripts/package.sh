#!/usr/bin/env bash
# Package script – creates distributable bundles.
# macOS: .app bundle   Windows: .exe (just copies the binary)
set -euo pipefail

cd "$(dirname "$0")/.."
DIST="dist"
rm -rf "$DIST"
mkdir -p "$DIST"

# Build release first
./scripts/build.sh release all

OS="$(uname -s)"
case "$OS" in
  Darwin)
    echo "==> Packaging for macOS..."

    # --- Host ---
    APP="$DIST/VirtualMonitorHost.app/Contents/MacOS"
    mkdir -p "$APP"
    cp target/release/vm-host "$APP/vm-host"
    cat > "$DIST/VirtualMonitorHost.app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>VirtualMonitorHost</string>
  <key>CFBundleExecutable</key><string>vm-host</string>
  <key>CFBundleIdentifier</key><string>com.virtualmonitor.host</string>
  <key>CFBundleVersion</key><string>0.1.0</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSScreenCaptureUsageDescription</key>
  <string>Virtual Monitor needs screen capture permission to stream your display.</string>
</dict>
</plist>
PLIST

    # --- Client ---
    APP="$DIST/VirtualMonitorClient.app/Contents/MacOS"
    mkdir -p "$APP"
    cp target/release/vm-client "$APP/vm-client"
    cat > "$DIST/VirtualMonitorClient.app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>VirtualMonitorClient</string>
  <key>CFBundleExecutable</key><string>vm-client</string>
  <key>CFBundleIdentifier</key><string>com.virtualmonitor.client</string>
  <key>CFBundleVersion</key><string>0.1.0</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
</dict>
</plist>
PLIST
    echo "==> macOS .app bundles in $DIST/"
    ;;

  MINGW*|MSYS*|CYGWIN*|Windows*)
    echo "==> Packaging for Windows..."
    cp target/release/vm-host.exe "$DIST/"
    cp target/release/vm-client.exe "$DIST/"
    echo "==> Windows executables in $DIST/"
    ;;

  Linux)
    echo "==> Packaging for Linux..."
    cp target/release/vm-host "$DIST/"
    cp target/release/vm-client "$DIST/"
    echo "==> Linux binaries in $DIST/"
    ;;

  *)
    echo "Unknown OS: $OS"
    exit 1
    ;;
esac

echo "==> Packaging complete."
