# AGENTS.md — chaka-linux · Agent Handoff Handbook

`chaka-linux` is the native Linux client for **Chaka** (`Rust` + `GTK4` / `Libadwaita` + `WebKitGTK 6.0` + `ksni` StatusNotifier tray), driving `chaka-core` over Unix domain sockets using `protocol/v1`.

> Any AI agent taking over this repository should read this file together with `chaka-core/AGENTS.md`, `chaka-core/docs/ARCHITECTURE.md`, `chaka-core/docs/DESIGN-SYSTEM.md`, and `chaka-core/protocol/v1/SPEC.md`. No prior chat history is required.

## Ecosystem Map

| Repository | Visibility | Stack | Status |
| --- | --- | --- | --- |
| `asumi39/chaka-core` | Public (MIT) | Go 1.24 · `mihomo v1.19.36` · `sing-tun@v0.4.30` | **Production · `v0.2.0`** |
| `asumi39/chaka-macos` | Public (MIT) | SwiftPM · SwiftUI · AppKit · WKWebView | **Production · `v0.2.0`** |
| `asumi39/chaka-windows` | Public (MIT) | .NET 8 · WinUI 3 (`ARM64` + `x64`) · WebView2 · Inno Setup 6 | **Preview · `v0.2.0`** |
| `asumi39/chaka-linux` | Public (MIT) | Rust · GTK4 / Libadwaita / WebKitGTK 6.0 · systemd | **Preview · `v0.2.0`** |
| `asumi39/chaka-android` | Public (MIT) | Kotlin · Jetpack Compose · VpnService | **Preview · `v0.2.0`** |
| `asumi39/chaka-ios` | Public (MIT) | SwiftUI · `NEPacketTunnelProvider` | **Preview · `v0.2.0`** |

## Shared Product Principles & Non-Negotiable Invariants

- **"Less is More" minimalism** + **V2-2d Obsidian Indigo** palette (`#0E1320` canvas, `#161D2E` surface, `#4E77CE`/`#6E96E8` accent, `#41D1E0` glacier), Chakana emblem, and intentional country flag emojis.
- **Versioning policy**: Major/minor bumps (`X.Y.0`) are full-stack feature updates synchronized across all repositories; patch bumps (`X.Y.Z`) are per-repo bug fixes and do **not** bump unrelated repositories. `scripts/package-linux.sh` validates major.minor (`X.Y.*`) compatibility against `chaka-core`.
- **Zero hardcoded service domains**: Never embed private backend hostnames, IPs, or tokens in public code, tests, docs, CI logs, or release notes. All runtime configuration, update feeds, and announcements come from backend live runtime JSON (no manual update-source override UI).
- **Decoupled daemon vs. capability-bearing TUN helper**:
  - User-space `chaka-daemon` runs on `$XDG_RUNTIME_DIR/chaka/chaka.sock` and refreshes silently when bundled `BinarySHA256` changes.
  - Privileged `chaka-kernel-helper.service` runs on `/var/run/chaka-kernel.sock` (`--socket-uid <uid>`, `CAP_NET_ADMIN CAP_NET_BIND_SERVICE`) installed/removed via `pkexec` from Settings → Network or footer TUN toggle. Staleness is judged exclusively by `(ProtocolVersion, HelperVersion, MihomoVersion)` — never `BinarySHA256`.
- **Official Tailscale browser OAuth**: Single-active multi-tailnet switching via embedded `tsnet`, with optional desktop `tailscaled` detection.
- **4-tier HTTPS latency color scale**: `< 300 ms` green `#3ECF8E`, `300–699 ms` amber `#F0B429`, `700–1199 ms` warm orange `#F0883E`, `>= 1200 ms` / timeout red `#EF7A82`.
- **Trilingual UI**: `en`, `zh-Hans`, `zh-Hant` (`src/l10n.rs`) with key-set and placeholder parity tests.
- **Post-sign-in startup defaults**: `launch_at_login` and `silent_launch` use tri-state persistence (`src/prefs.rs`) — disabled before sign-in, auto-enabled once after sign-in when unset, and always respecting explicit user toggles.
- **Clean synchronous teardown**: On explicit Quit, stop Debug Console polling, shut down tray, invoke `core.shutdown` synchronously (with `kernel.stop` fallback), remove `ui.sock`, and exit GTK.
- **Cross-platform release hygiene**: Publish LF-only `SHA256SUMS.txt` alongside `Chaka-<ver>-linux-{amd64,arm64}.tar.gz`.

## Repository Layout

- `src/main.rs`: CLI flags (`--version`, `--self-test`, `--silent`, `--quit`, `--socket`, `--status`) and `#[cfg(feature = "gui")]` entrypoint.
- `src/{identity,protocol,latency,flag,l10n,prefs,logs,ipc,platform,daemon,updater}.rs`: Platform-neutral core layer covering full `protocol/v1`, ring-buffer `ClientLogBuffer`, XDG/autostart/URI/single-instance IPC, `DaemonManager` + PolicyKit `systemd` unit renderer, and SHA-256 `.tar.gz` updater.
- `src/ui/` (gated behind Cargo feature `gui`):
  - `mod.rs`: `adw::Application` bootstrap (`NON_UNIQUE`, `ForceDark`, `app.hold()`), tray command bridge, single-instance listener, clean quit.
  - `theme.rs`: V2-2d Obsidian Indigo CSS, Cairo D4 Chakana emblem, 14-day daily activity strip.
  - `state.rs`: `AppStore` with `mpsc` + 40ms GLib pump, polling, post-sign-in defaults, announcements, update staging, and log tailing.
  - `tray.rs`: `ksni` 3-state StatusNotifierItem tray with procedural ARGB32 Chakana pixmaps (`22x22`, `44x44`) and localized menu.
  - `main_window.rs`: `396×640` `adw::ApplicationWindow` (Loading, Error, Sign-In, Dashboard, priority banners, tailnet strip, grouped lines list, footer, shortcuts, close-to-tray).
  - `settings_window.rs`: `480×520` 4-tab Settings window with 5-click version label trigger for Debug Console.
  - `tailnet_window.rs`: Official Tailscale OAuth modal + collapsible Advanced auth-key section.
  - `announcement_window.rs`: Ephemeral `webkit6::WebView` H5 announcement dialog with `--chaka-*` tokens and `window.chaka` bridge.
  - `debug_console.rs`: Hidden `780×540` real-time Debug Console (`logs.tail`/`logs.clear`/`logs.setLevel`, `RuntimeStats`, filters, pause/resume, copy, auto-reset to `warn` on close).
- `packaging/systemd/`: Sample `chaka-daemon.service` and `chaka-kernel-helper.service`.
- `packaging/install.sh`: Per-user installer/uninstaller resolving baked `APP_ID` dynamically from `./chaka --version`.
- `scripts/package-linux.sh`: Compatibility check, Go daemon + Rust release GUI build, ELF arch check, `--self-test`, tarball + LF `SHA256SUMS.txt`.
- `.github/workflows/ci.yml`: Core tests, `amd64` + `arm64` matrix builds, LF checksum packaging, and tagged GitHub Releases.

## Build & Verification Commands

```bash
set -euo pipefail
cargo test
cargo test --features gui
./scripts/package-linux.sh
```

## Known Pitfalls & Notes

- Keep `gtk4`, `libadwaita`, `webkit6`, and `ksni` strictly behind the `gui` Cargo feature so headless CI and non-Linux hosts can run `cargo test`.
- Keep `gtk4 = "0.9"`, `libadwaita = "0.7"`, and `webkit6 = "0.4"` aligned (`gdk4 ^0.9`, `gio ^0.20`, `glib ^0.20`) for Ubuntu 24.04 system libraries.
- `ksni 0.3` requires `features = ["blocking", "async-io"]` so `zbus 5` compiles cleanly.
- Call `app.run_with_args::<&str>(&[])` so GTK does not reject `--silent`, `--socket`, or `chaka://` arguments.
- Override reverse-DNS app ID at build time via `CHAKA_BUNDLE_ID` (default `xyz.asumi.chaka`).

## Current Status & Next Steps

- **Current status**: `v0.2.0` preview (paired with `chaka-core v0.2.0`) — full feature parity with `chaka-macos` / `chaka-windows` `v0.2.0`, including GTK4/Libadwaita UI, WebKitGTK 6.0 announcements, `ksni` tray, PolicyKit `chaka-kernel-helper.service`, hidden real-time Debug Console, and SHA-256 `.tar.gz` auto-updater.
- **Next steps**: Run real-desktop smoke tests on Ubuntu 24.04 (GNOME) and KDE Plasma (Wayland/X11) covering tray icon, PolicyKit TUN helper, `chaka://` deep links, WebKitGTK announcements, Tailscale OAuth, and Debug Console.
