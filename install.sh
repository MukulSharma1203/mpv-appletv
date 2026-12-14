#!/usr/bin/env bash

set -euo pipefail

cd "$(dirname "$(realpath "$0")")"

APP="mpv-appletv"
DATA_DIR="$HOME/.local/share/$APP"
BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
DESKTOP_DIR="$HOME/.local/share/applications"

echo "Installing dependencies..."

source /etc/os-release

case "$ID" in
    fedora)
        sudo dnf install -y \
            gcc pkgconf-pkg-config \
            gtk4-devel libadwaita-devel \
            sqlite-devel mpv ffmpeg curl
        ;;
    ubuntu|debian|linuxmint|pop)
        sudo apt update
        sudo apt install -y \
            build-essential pkg-config \
            libgtk-4-dev libadwaita-1-dev \
            libsqlite3-dev mpv ffmpeg curl
        ;;
    arch|endeavouros|manjaro)
        sudo pacman -S --needed --noconfirm \
            base-devel pkgconf gtk4 libadwaita \
            sqlite mpv ffmpeg curl
        ;;
    *)
        echo "Unsupported distribution: $ID"
        exit 1
        ;;
esac

if ! command -v cargo >/dev/null 2>&1; then
    echo "Installing Rust..."
    curl --proto '=https' --tlsv1.2 -sSf \
        https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
fi

echo "Building application..."

cargo build --release --locked

mkdir -p "$DATA_DIR/mpv"
mkdir -p "$BIN_DIR"
mkdir -p "$ICON_DIR"
mkdir -p "$DESKTOP_DIR"

echo "Installing application..."

install -m 755 "target/release/$APP" "$DATA_DIR/$APP"

cp -a mpv/. "$DATA_DIR/mpv/"

install -m 644 assets/icon.svg "$ICON_DIR/$APP.svg"

cat > "$BIN_DIR/$APP" <<'EOF'
#!/usr/bin/env bash

export MPV_APPLETV_CONFIG_DIR="$HOME/.local/share/mpv-appletv/mpv"

exec "$HOME/.local/share/mpv-appletv/mpv-appletv" "$@"
EOF

chmod +x "$BIN_DIR/$APP"

sed "s|^Exec=.*|Exec=$BIN_DIR/$APP|" \
    "$APP.desktop" > "$DESKTOP_DIR/$APP.desktop"

chmod 644 "$DESKTOP_DIR/$APP.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$DESKTOP_DIR"
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t \
        "$HOME/.local/share/icons/hicolor" || true
fi

echo ""
echo "Installation completed!"
echo "Launch MPV Apple TV from your application menu."