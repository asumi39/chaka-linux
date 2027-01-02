# chaka-linux

Native Linux client for **Chaka** (`Rust` + `GTK4` / `Libadwaita` + `WebKitGTK 6.0` + StatusNotifier tray), paired with `chaka-core v0.2.0` over Unix domain sockets (`protocol/v1`).

## Features (`v0.2.0`)

- **Obsidian Indigo (V2-2d) UI**: `396×640` main window (Loading, Error, Sign-In, Dashboard with Chakana dial, Priority Banner, Quota + 14-day activity strip, Tailnet chip strip, grouped lines with 4-tier HTTPS latency grading, Smart/Global & System/TUN footer).
- **Trilingual UI**: `en`, `zh-Hans`, `zh-Hant` + Follow System auto-detection.
- **System Tray & Desktop Integration**: 3-state StatusNotifierItem tray (`ksni`), single-instance UI socket forwarding, `chaka://` & `asumi://` URI handlers, and tri-state post-sign-in XDG autostart (`--silent`).
- **Hybrid TUN Helper**: User-space `chaka-daemon` auto-refresh (`BinarySHA256`) plus PolicyKit-installed `chaka-kernel-helper.service` (`CAP_NET_ADMIN` / `systemd`) for all-app TUN routing and `resolvectl` DNS flush.
- **Tailnet Multi-Profile**: Official Tailscale browser OAuth plus collapsible Advanced auth-key / custom server URL configuration.
- **WebKitGTK 6.0 Announcements**: Ephemeral dark announcement modal with injected `--chaka-*` CSS tokens and `window.chaka` bridge.
- **Hidden Debug Console**: Open via `Ctrl+Shift+D` or clicking the version label 5 times within 3 seconds in **Settings → Updates**. Streams redacted `core`, `mihomo`, `helper`, and `client` logs with live `RuntimeStats`, filters, pause/resume, copy, clear, and automatic reset to `warn` core level on close.
- **Auto-Updater**: Streaming HTTPS `.tar.gz` updater with mandatory SHA-256 verification and atomic swap.

## Install from Release Tarball

```bash
tar -xzf Chaka-0.2.0-linux-amd64.tar.gz
./Chaka-0.2.0-linux-amd64/install.sh
# Uninstall:
./Chaka-0.2.0-linux-amd64/install.sh --uninstall
```

## Build & Verify

```bash
set -euo pipefail

# Core protocol/IPC/l10n tests (no GTK headers required)
cargo test

# Full GUI tests (requires libgtk-4-dev, libadwaita-1-dev, libwebkitgtk-6.0-dev, libdbus-1-dev)
cargo test --features gui

# Build chaka-daemon + GUI release tarball + LF SHA256SUMS.txt
./scripts/package-linux.sh
```

Override the reverse-DNS application ID at build time with `CHAKA_BUNDLE_ID` (default `xyz.asumi.chaka`).
