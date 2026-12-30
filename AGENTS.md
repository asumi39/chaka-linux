# AGENTS.md — chaka-linux · Agent Handoff Handbook

`chaka-linux` is the native Linux client scaffold for **Chaka** (`Rust` + `GTK4` / `Libadwaita` + StatusNotifier tray), designed to consume `chaka-core` over `/run/chaka/chaka.sock` using `protocol/v1`.

> Any AI agent taking over this repository should read this file together with `chaka-core/AGENTS.md`, `chaka-core/docs/ARCHITECTURE.md`, `chaka-core/docs/DESIGN-SYSTEM.md`, and `chaka-core/protocol/v1/SPEC.md`. No prior chat history is required.

## Ecosystem Map

| Repository | Visibility | Stack | Status |
| --- | --- | --- | --- |
| `asumi39/chaka-core` | Public (MIT) | Go 1.24 · `mihomo v1.19.36` · `sing-tun@v0.4.30` | **Production · `v0.1.1`** |
| `asumi39/chaka-macos` | Public (MIT) | SwiftPM · SwiftUI · AppKit · WKWebView | **Production · `v0.1.1`** |
| `asumi39/chaka-windows` | Public (MIT) | .NET 8 · WinUI 3 (`ARM64` + `x64`) · WebView2 · Inno Setup 6 | **Preview · `v0.1.1`** |
| `asumi39/chaka-linux` | Public (MIT) | Rust · GTK4 / Libadwaita · systemd | **Scaffold (not yet released)** |
| `asumi39/chaka-android` | Public (MIT) | Kotlin · Jetpack Compose · VpnService | **Preview · `v0.1.0`** |
| `asumi39/chaka-ios` | Public (MIT) | SwiftUI · `NEPacketTunnelProvider` | **Preview · `v0.1.0`** |

## Shared Product Principles & Non-Negotiable Invariants

- **"Less is More" minimalism** + **V2-2d Obsidian Indigo** design system (`#0E1320` canvas, `#161E31` surface, `#7B9CFF` accent), Chakana emblem, and intentional country flag emojis.
- **Versioning policy**: Major/minor bumps (`X.Y.0`) are full-stack feature updates synchronized across all repositories; patch bumps (`X.Y.Z`) are per-repo bug fixes and do **not** bump unrelated repositories. Client CI / `build-core.sh` checks validate major.minor (`X.Y.*`) compatibility against `chaka-core`.
- **Zero hardcoded service domains**: Never embed private backend hostnames, IPs, or tokens in public code, tests, docs, or release notes. All runtime configuration, update feeds, and announcements come from the backend live runtime JSON (no manual update-source override UI).
- **Least-privilege TUN & decoupled helper**: Run `chaka-daemon` under `systemd` with `User=chaka` and `AmbientCapabilities=CAP_NET_ADMIN CAP_NET_BIND_SERVICE` (no full root required), or decouple the user control plane from a capability-bearing TUN helper judged strictly by `(ProtocolVersion, HelperVersion, MihomoVersion)`.
- **Official Tailscale browser OAuth**: Single-active multi-tailnet switching via embedded `tsnet`, with optional desktop `tailscaled` detection (`/var/run/tailscale/tailscaled.sock`).
- **4-tier HTTPS latency color scale**: `< 300 ms` green `#3ECF8E`, `300–699 ms` amber `#F0B429`, `700–1199 ms` warm orange `#F0883E`, `>= 1200 ms` / timeout red `#EF7A82`.
- **Trilingual UI**: `en`, `zh-Hans`, `zh-Hant` with key-set parity tests.
- **Clean synchronous teardown**: Send `core.shutdown` on quit, restore proxy/DNS state, and keep LF-only `SHA256SUMS.txt` on releases.

## Current Repository Layout

- `Cargo.toml` / `Cargo.lock`: `gtk4` / `libadwaita` are gated behind the `gui` Cargo feature so non-Linux hosts can check IPC/protocol code.
- `src/main.rs`, `src/ipc.rs`, `src/protocol.rs`: Initial scaffold for Unix-socket JSON-RPC client.
- `packaging/systemd/chaka-daemon.service`: Sample `systemd` unit using `AmbientCapabilities`.
- `assets/icons/hicolor/` (`256x256`, `512x512`, `scalable`) and `assets/icons/tray/` (`chaka-tray-{off,proxy,tailnet}.svg`).

## Build & Check Commands

```bash
set -euo pipefail

# Cross-platform protocol/IPC check (works on macOS/Linux without GTK headers)
cargo check
cargo test

# Full Linux GUI build (requires gtk4 & libadwaita dev packages)
cargo build --release --features gui
```

## Known Pitfalls & Notes

- Keep `gtk4` / `libadwaita` strictly behind the `gui` feature flag so CI and developer machines without Linux GTK headers can still run `cargo check` and unit tests.
- Do not copy stale `protocol/v1` definitions; always mirror `chaka-core/protocol/v1/types.go` and `SPEC.md` (including `StateSnapshot.Helper`, `VersionInfo.{BinarySHA256,PID}`, and `core.shutdown`).
- Override the reverse-DNS GTK/application ID at build time via `CHAKA_BUNDLE_ID` (default `xyz.asumi.chaka`); never hardcode private identifiers in public source control.

## Current Status & Parity Roadmap

- **Current status**: Initial Rust scaffold + V2-2d icon assets (`fe55791`). No release yet.
- **Next steps to match `chaka-macos` / `chaka-windows` `v0.1.0`**:
  1. Update `src/protocol.rs` and `src/ipc.rs` to full `protocol/v1` parity (`core.shutdown`, `Helper`, `UpdateInfo`, announcements, tailnets, quota/activity).
  2. Implement Obsidian Indigo GTK4 / Libadwaita UI (Bootstrap, SignIn, Dashboard, 4-tab Settings, AddTailnet OAuth modal).
  3. Add StatusNotifier 3-state tray icon, XDG autostart (`.desktop` with `--silent`), `chaka://` handler, and single-instance D-Bus/socket activation.
  4. Add WebKitGTK announcement dialog with `#0E1320` background, injected `--chaka-*` tokens, and `window.chaka` bridge.
  5. Add trilingual l10n with parity tests, SHA-256 auto-updater, and GitHub Actions CI (`amd64` + `arm64`).
