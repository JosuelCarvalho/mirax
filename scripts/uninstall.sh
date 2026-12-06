#!/usr/bin/env bash
# Remove a Retícula instalada por scripts/install.sh.
set -euo pipefail

BIN_DIR="$HOME/.local/bin"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/reticula"
AUTOSTART_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/reticula-overlay.desktop"

info() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }

# Encerra o overlay, se estiver rodando.
if [ -x "$BIN_DIR/reticula" ]; then
    info "Encerrando o overlay…"
    "$BIN_DIR/reticula" stop >/dev/null 2>&1 || true
fi

remove() {
    if [ -e "$1" ]; then
        rm -f -- "$1"
        info "Removido: $1"
    fi
}

remove "$BIN_DIR/reticula"
remove "$BIN_DIR/reticula-overlay"
remove "$HOME/.local/share/icons/hicolor/scalable/apps/reticula.svg"
remove "$HOME/.local/share/applications/reticula.desktop"
remove "$AUTOSTART_FILE"

command -v update-desktop-database >/dev/null 2>&1 \
    && update-desktop-database -q "$HOME/.local/share/applications" || true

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

info "Retícula desinstalada."
