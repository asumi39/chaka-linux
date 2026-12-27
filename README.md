# chaka-linux

Native Linux client for **Chaka** (`Rust` + `GTK4` / `Libadwaita` + StatusNotifier tray), consuming `chaka-core` via `protocol/v1` over `/run/chaka/chaka.sock`.

## Architecture

- Unprivileged GUI (`chaka-linux`) talks to `chaka-daemon` running under `systemd` with `User=chaka` and `AmbientCapabilities=CAP_NET_ADMIN CAP_NET_BIND_SERVICE` (no full root required).
- Optional desktop `tailscaled` auto-detection via `/var/run/tailscale/tailscaled.sock` alongside embedded `tsnet` profiles.
- `gtk4` / `libadwaita` dependencies are behind the `gui` Cargo feature so protocol/IPC code checks cleanly on non-Linux hosts too.

## Build & Check

```bash
cargo check
# On Linux with gtk4 & libadwaita dev headers installed:
cargo build --release --features gui
```
