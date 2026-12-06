#!/usr/bin/env bash
# Remove o Mirax instalado por install.sh (em ~/.local).
# Não afeta uma instalação feita pelo pacote .deb (em /usr).
set -euo pipefail

BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON_ROOT="$DATA_DIR/icons/hicolor"
APP_DIR="$DATA_DIR/applications"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/mirax"
AUTOSTART_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/mirax-overlay.desktop"

info() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }

# Encerra o overlay, se estiver rodando.
if [ -x "$BIN_DIR/mirax" ]; then
    info "Encerrando o overlay…"
    "$BIN_DIR/mirax" stop >/dev/null 2>&1 || true
fi

remove() {
    if [ -e "$1" ]; then
        rm -f -- "$1"
        info "Removido: $1"
    fi
}

remove "$BIN_DIR/mirax"
remove "$BIN_DIR/mirax-overlay"
remove "$ICON_ROOT/scalable/apps/mirax.svg"
remove "$ICON_ROOT/symbolic/apps/mirax-symbolic.svg"
for size in 16 24 32 48 64 128 256; do
    remove "$ICON_ROOT/${size}x${size}/apps/mirax.png"
done
remove "$APP_DIR/mirax.desktop"
remove "$AUTOSTART_FILE"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$APP_DIR" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t "$ICON_ROOT" || true
fi

if [ -d "$CONFIG_DIR" ]; then
    printf 'Apagar também suas configurações e presets em %s? [s/N] ' "$CONFIG_DIR"
    read -r answer || answer=""
    case "$answer" in
        [sS] | [sS][iI][mM])
            rm -rf -- "$CONFIG_DIR"
            info "Removido: $CONFIG_DIR"
            ;;
        *)
            info "Configurações mantidas em $CONFIG_DIR"
            ;;
    esac
fi

info "Mirax desinstalado."
