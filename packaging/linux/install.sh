#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PREFIX="${YIJI_PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
DATA_DIR="${XDG_DATA_HOME:-$PREFIX/share}"
APP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/512x512/apps"
EXEC_PATH="$BIN_DIR/yiji"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
install -m 755 "$SCRIPT_DIR/yiji" "$BIN_DIR/yiji"
install -m 644 "$SCRIPT_DIR/yiji.png" "$ICON_DIR/yiji.png"

cat > "$APP_DIR/yiji.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Yiji
Comment=A minimal notepad with AI translation
Exec="$EXEC_PATH" %F
Icon=yiji
Terminal=false
Categories=Utility;TextEditor;
MimeType=text/plain;
StartupWMClass=org.wgxls.yiji
Keywords=notepad;editor;translation;
EOF
chmod 644 "$APP_DIR/yiji.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q "$DATA_DIR/icons/hicolor" >/dev/null 2>&1 || true
fi

printf 'Installed Yiji to %s\n' "$BIN_DIR/yiji"
printf 'Desktop entry installed to %s\n' "$APP_DIR/yiji.desktop"
