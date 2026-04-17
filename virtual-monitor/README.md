# Virtual Monitor

A cross-platform, low-latency screen streaming system that turns a second
computer into a wireless/USB-connected external monitor.

## Architecture

```
┌─────────────┐         TCP (over USB or LAN)         ┌──────────────┐
│  vm-host    │ ──────────────────────────────────────▸│  vm-client   │
│             │   screen capture → LZ4+diff encode     │              │
│  (sender)   │   framed protocol over TCP             │  (receiver)  │
│  Rust       │                                        │  Rust + SDL2 │
└─────────────┘                                        └──────────────┘
```

### Components

| Crate | Purpose |
|-------|---------|
| `vm-shared` | Wire protocol, transport abstraction |
| `vm-host` | Screen capture + encode + stream |
| `vm-client` | Receive + decode + fullscreen display |

### Encoding Strategy

The MVP uses **LZ4 compression with XOR frame-diffing** instead of H.264:

- **Why**: Pure Rust, zero system dependencies, trivial build on all platforms
- **Performance**: LZ4 compresses at ~4 GB/s. Frame diffing makes unchanged
  regions compress to near-zero. Typical desktop frames compress 10–30x.
- **Bandwidth**: At 1080p/30fps with diffing, expect 20–80 Mbps — well within
  USB 2.0 (480 Mbps) and far below USB 3.x (5 Gbps).
- **Latency**: Encoding + decoding adds <2ms. Network adds ~1ms over USB.

H.264 hardware encoding can be added later behind a feature flag for
bandwidth-constrained scenarios (Wi-Fi).

## Prerequisites

- **Rust** 1.70+ (`rustup` recommended)
- **macOS**: Xcode Command Line Tools, screen recording permission
- **Windows**: Visual Studio Build Tools (for MSVC toolchain)
- **SDL2**: Bundled automatically via the `sdl2` crate's `bundled` feature

## Build

```bash
# Debug build
./scripts/build.sh debug all

# Release build
./scripts/build.sh release all

# Or directly with cargo
cargo build --release -p vm-host
cargo build --release -p vm-client
```

## Run

### 1. Start the host (on the machine whose screen you want to share)

```bash
# Default: listen on 0.0.0.0:9867, 30 FPS, native resolution
./target/release/vm-host

# Custom settings
./target/release/vm-host --listen 0.0.0.0:9867 --fps 60 --scale 0.5
```

On macOS, you'll be prompted for Screen Recording permission on first run.

### 2. Start the client (on the machine acting as the monitor)

```bash
# Connect to host (replace IP with host's address)
./target/release/vm-client --connect 192.168.1.100:9867

# For USB tethering, use the USB network interface IP (see below)
./target/release/vm-client --connect 172.20.10.1:9867
```

### Client Controls

| Key | Action |
|-----|--------|
| `F` | Toggle fullscreen |
| `Esc` | Quit |

## USB Tethering Setup

USB tethering creates a network interface over USB, so TCP "just works".

### iPhone USB Tethering (Mac ↔ Windows)

1. Connect iPhone to both machines via USB
2. Enable Personal Hotspot on iPhone
3. Both machines get IPs on the `172.20.10.x` subnet
4. Use those IPs for host/client connection

### Direct USB (Mac ↔ Mac via Thunderbolt/USB-C)

1. Connect machines with a Thunderbolt/USB-C cable
2. System Settings → Network → Thunderbolt Bridge
3. Set manual IPs (e.g., `10.0.0.1` and `10.0.0.2`)
4. Use those IPs for connection

### Windows USB RNDIS / NCM

1. Connect via USB and enable Internet Connection Sharing, or
2. Use a USB-Ethernet adapter and set manual IPs on both sides

### Fallback: Wi-Fi / LAN

Just use normal network IPs. Performance will be slightly worse than USB
but still functional at lower resolutions or with `--scale 0.5`.

## Packaging

```bash
# Creates .app bundles on macOS, .exe on Windows
./scripts/package.sh
# Output in dist/
```

## Project Structure

```
virtual-monitor/
├── Cargo.toml          # Workspace root
├── shared/             # Wire protocol + transport
│   └── src/
│       ├── lib.rs
│       ├── protocol.rs # Frame headers, control messages, codec
│       └── transport.rs# TCP transport (abstract trait)
├── host/               # Screen sender
│   └── src/
│       ├── main.rs     # CLI entry point
│       ├── capture.rs  # Platform screen capture via scrap
│       ├── encoder.rs  # LZ4 + XOR diff encoding
│       └── streamer.rs # Capture → encode → send loop
├── client/             # Screen receiver
│   └── src/
│       ├── main.rs     # CLI entry point
│       ├── decoder.rs  # LZ4 decompress + XOR reconstruct
│       └── renderer.rs # SDL2 window, texture rendering
└── scripts/
    ├── build.sh        # Build helper
    └── package.sh      # Packaging (.app / .exe)
```

## Tradeoffs & Limitations

| Decision | Tradeoff |
|----------|----------|
| LZ4+diff vs H.264 | Higher bandwidth but zero build complexity, lower latency |
| `scrap` crate | Cross-platform but uses older macOS APIs (CGDisplay, not ScreenCaptureKit) |
| SDL2 renderer | Minimal overhead but requires SDL2 libs (bundled) |
| Single TCP connection | Simple but no multiplexing of control + video |
| No virtual display driver | Can only mirror existing displays, not create new ones |
| Blocking IO in client recv | Simpler than async but uses a dedicated thread |

## Future Improvements

- [ ] H.264 hardware encoding (feature flag, via FFmpeg or platform APIs)
- [ ] ScreenCaptureKit on macOS for better performance + permissions UX
- [ ] Mouse/keyboard input forwarding (InputEvent message type is defined)
- [ ] Multi-monitor selection
- [ ] Virtual display driver (kernel extension / IddCx)
- [ ] Auto-discovery via mDNS/Bonjour
- [ ] Resolution negotiation (client requests preferred resolution)
- [ ] Encryption (TLS over the TCP transport)

## License

MIT
