#!/usr/bin/env bash

set -euo pipefail

APP="mpv-appletv"
DATA_DIR="$HOME/.local/share/$APP"

echo "Uninstalling $APP..."

rm -f "$HOME/.local/bin/$APP"
rm -f "$HOME/.local/share/applications/$APP.desktop"
rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/$APP.svg"

rm -f "$DATA_DIR/$APP"
rm -rf "$DATA_DIR/mpv"

read -r -p "Delete watch history, preferences and cached artwork? [y/N]: " answer

case "$answer" in
    y|Y|yes|YES)
        rm -rf "$DATA_DIR"
        rm -rf "$HOME/.config/$APP"
        rm -rf "$HOME/.cache/$APP"
        echo "Application data removed."
        ;;
    *)
        echo "Application data preserved."
        ;;
esac

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$HOME/.local/share/applications"
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t \
        "$HOME/.local/share/icons/hicolor" || true
fi

echo "Uninstallation completed!"