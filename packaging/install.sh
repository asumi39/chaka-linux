#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
LIB_DIR="$HOME/.local/lib/chaka"
BIN_DIR="$HOME/.local/bin"
APP_DIR="$DATA_HOME/applications"
ICON_BASE="$DATA_HOME/icons/hicolor"

resolve_app_id() {
  local bin_path="$1"
  if [[ -x "$bin_path" ]]; then
    local out re
    out="$("$bin_path" --version 2>/dev/null || true)"
    re='app_id=([^,[:space:])]+)'
    if [[ "$out" =~ $re ]]; then
      printf '%s\n' "${BASH_REMATCH[1]}"
      return
    fi
  fi
  printf '%s\n' "${CHAKA_BUNDLE_ID:-xyz.asumi.chaka}"
}

uninstall_chaka() {
  local app_id
  app_id="$(resolve_app_id "$LIB_DIR/chaka")"

  if [[ -x "$LIB_DIR/chaka" ]]; then
    "$LIB_DIR/chaka" --quit >/dev/null 2>&1 || true
  fi

  rm -f "$BIN_DIR/chaka"
  rm -rf "$LIB_DIR"
  rm -f "$APP_DIR/${app_id}.desktop"
  rm -f "$CONFIG_HOME/autostart/${app_id}.desktop"
  rm -f "$ICON_BASE/256x256/apps/${app_id}.png"
  rm -f "$ICON_BASE/512x512/apps/${app_id}.png"
  rm -f "$ICON_BASE/scalable/apps/${app_id}.svg"
  rm -f "$ICON_BASE/scalable/status/chaka-tray-off.svg"
  rm -f "$ICON_BASE/scalable/status/chaka-tray-proxy.svg"
  rm -f "$ICON_BASE/scalable/status/chaka-tray-tailnet.svg"

  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$ICON_BASE" >/dev/null 2>&1 || true
  fi

  echo "Uninstalled Chaka ($app_id) from user prefix."
  echo "Note: if you enabled the TUN kernel helper, remove it via Settings -> Network or systemctl disable --now chaka-kernel-helper.service."
}

if [[ "${1:-}" == "--uninstall" ]]; then
  uninstall_chaka
  exit 0
fi

if [[ ! -x "$SCRIPT_DIR/chaka" || ! -x "$SCRIPT_DIR/chaka-daemon" ]]; then
  echo "Error: run install.sh from the extracted Chaka Linux tarball directory." >&2
  exit 1
fi

APP_ID="$(resolve_app_id "$SCRIPT_DIR/chaka")"

mkdir -p "$LIB_DIR" "$BIN_DIR" "$APP_DIR" \
  "$ICON_BASE/256x256/apps" \
  "$ICON_BASE/512x512/apps" \
  "$ICON_BASE/scalable/apps" \
  "$ICON_BASE/scalable/status"

install -m 0755 "$SCRIPT_DIR/chaka" "$LIB_DIR/chaka"
install -m 0755 "$SCRIPT_DIR/chaka-daemon" "$LIB_DIR/chaka-daemon"
ln -sf "$LIB_DIR/chaka" "$BIN_DIR/chaka"

# Install app icons under baked APP_ID so desktop entries and window icons match.
if [[ -f "$SCRIPT_DIR/icons/hicolor/256x256/apps/xyz.asumi.chaka.png" ]]; then
  install -m 0644 "$SCRIPT_DIR/icons/hicolor/256x256/apps/xyz.asumi.chaka.png" \
    "$ICON_BASE/256x256/apps/${APP_ID}.png"
fi
if [[ -f "$SCRIPT_DIR/icons/hicolor/512x512/apps/xyz.asumi.chaka.png" ]]; then
  install -m 0644 "$SCRIPT_DIR/icons/hicolor/512x512/apps/xyz.asumi.chaka.png" \
    "$ICON_BASE/512x512/apps/${APP_ID}.png"
fi
if [[ -f "$SCRIPT_DIR/icons/hicolor/scalable/apps/xyz.asumi.chaka.svg" ]]; then
  install -m 0644 "$SCRIPT_DIR/icons/hicolor/scalable/apps/xyz.asumi.chaka.svg" \
    "$ICON_BASE/scalable/apps/${APP_ID}.svg"
fi

for state in off proxy tailnet; do
  if [[ -f "$SCRIPT_DIR/icons/tray/chaka-tray-${state}.svg" ]]; then
    install -m 0644 "$SCRIPT_DIR/icons/tray/chaka-tray-${state}.svg" \
      "$ICON_BASE/scalable/status/chaka-tray-${state}.svg"
  fi
done

cat > "$APP_DIR/${APP_ID}.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Chaka
Comment=Minimal cross-platform proxy and Tailnet client
Exec="$LIB_DIR/chaka" %u
Icon=${APP_ID}
Terminal=false
Categories=Network;
StartupWMClass=${APP_ID}
MimeType=x-scheme-handler/chaka;x-scheme-handler/asumi;
EOF

if command -v xdg-mime >/dev/null 2>&1; then
  xdg-mime default "${APP_ID}.desktop" x-scheme-handler/chaka >/dev/null 2>&1 || true
  xdg-mime default "${APP_ID}.desktop" x-scheme-handler/asumi >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$ICON_BASE" >/dev/null 2>&1 || true
fi

echo "Installed Chaka ($APP_ID) to $LIB_DIR"
echo "Launcher: $BIN_DIR/chaka"
echo "Desktop entry: $APP_DIR/${APP_ID}.desktop"
