#!/usr/bin/env bash
# Compila e instala a Retícula para o usuário atual (sem sudo).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
APP_DIR="$HOME/.local/share/applications"

info() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mAviso:\033[0m %s\n' "$*" >&2; }
fail() { printf '\033[1;31mErro:\033[0m %s\n' "$*" >&2; exit 1; }

# Sessões novas podem ainda não ter o cargo no PATH.
if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
fi

if ! command -v cargo >/dev/null 2>&1; then
    fail "o 'cargo' (Rust) não foi encontrado.
Instale o Rust com o rustup:

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

Depois abra um novo terminal (ou rode: source \"\$HOME/.cargo/env\") e execute este script de novo."
fi

info "Compilando em modo release…"
cd "$ROOT"
cargo build --release

for bin in reticula reticula-overlay; do
    [ -x "target/release/$bin" ] || fail "binário não encontrado: target/release/$bin"
done

info "Instalando binários em $BIN_DIR"
mkdir -p "$BIN_DIR"
install -m 755 target/release/reticula "$BIN_DIR/reticula"
install -m 755 target/release/reticula-overlay "$BIN_DIR/reticula-overlay"

info "Instalando ícone em $ICON_DIR"
mkdir -p "$ICON_DIR"
install -m 644 assets/reticula.svg "$ICON_DIR/reticula.svg"

info "Instalando atalho do menu em $APP_DIR"
mkdir -p "$APP_DIR"
sed "s|^Exec=.*|Exec=$BIN_DIR/reticula|" assets/reticula.desktop > "$APP_DIR/reticula.desktop"
chmod 644 "$APP_DIR/reticula.desktop"

# Atualiza caches, se as ferramentas existirem (falhas não são fatais).
command -v update-desktop-database >/dev/null 2>&1 \
    && update-desktop-database -q "$APP_DIR" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 \
    && gtk-update-icon-cache -q -t "$HOME/.local/share/icons/hicolor" || true

case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *)
        warn "$BIN_DIR não está no seu PATH.
Adicione ao ~/.bashrc (ou ~/.profile):

    export PATH=\"\$HOME/.local/bin:\$PATH\"

e abra um novo terminal. Até lá, use o caminho completo: $BIN_DIR/reticula"
        ;;
esac

info "Pronto! Abra \"Retícula\" pelo menu ou rode: reticula"
info "Atalho sugerido para mostrar/ocultar: reticula toggle"
