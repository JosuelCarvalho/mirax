#!/usr/bin/env bash
# Instala o Mirax para o usuário atual (sem sudo), em ~/.local.
#
# Funciona de dois jeitos:
#   - no pacote .tar.gz da release: usa os binários prontos de ./bin/;
#   - no código-fonte (scripts/install.sh): compila com o cargo antes.
#
# Também remove uma instalação anterior com o nome antigo ("Retícula") em
# ~/.local — binários, atalho, ícone e autostart. As configurações antigas em
# ~/.config/reticula/ NÃO são tocadas: o Mirax as importa sozinho na primeira
# execução.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON_ROOT="$DATA_DIR/icons/hicolor"
APP_DIR="$DATA_DIR/applications"
AUTOSTART_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"

info() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mAviso:\033[0m %s\n' "$*" >&2; }
fail() { printf '\033[1;31mErro:\033[0m %s\n' "$*" >&2; exit 1; }

# --- Origem dos arquivos ------------------------------------------------------

if [ -x "$SCRIPT_DIR/bin/mirax" ] && [ -x "$SCRIPT_DIR/bin/mirax-overlay" ]; then
    # Pacote da release: binários prontos.
    ROOT="$SCRIPT_DIR"
    BIN_SRC="$ROOT/bin"
else
    # Código-fonte: compila.
    ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
    BIN_SRC="$ROOT/target/release"

    # Sessões novas podem ainda não ter o cargo no PATH.
    if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
        # shellcheck disable=SC1091
        . "$HOME/.cargo/env"
    fi
    if ! command -v cargo >/dev/null 2>&1; then
        fail "o 'cargo' (Rust) não foi encontrado.
Instale o Rust com o rustup:

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

Depois abra um novo terminal (ou rode: source \"\$HOME/.cargo/env\") e execute este script de novo.
Ou baixe o pacote pronto (.deb ou .tar.gz) na página de Releases."
    fi

    info "Compilando em modo release…"
    (cd "$ROOT" && cargo build --release --locked)
fi

for bin in mirax mirax-overlay; do
    [ -x "$BIN_SRC/$bin" ] || fail "binário não encontrado: $BIN_SRC/$bin"
done
BRAND="$ROOT/assets/brand"
[ -f "$BRAND/mirax-icon.svg" ] || fail "ícones não encontrados em $BRAND"
[ -f "$ROOT/assets/mirax.desktop" ] || fail "atalho não encontrado: $ROOT/assets/mirax.desktop"

# --- Remove a instalação antiga ("Retícula") ---------------------------------

legacy_found=0
legacy_overlay_was_running=0
legacy_autostart=0
if [ -e "$BIN_DIR/reticula" ] || [ -e "$BIN_DIR/reticula-overlay" ] \
    || [ -e "$APP_DIR/reticula.desktop" ] || [ -e "$AUTOSTART_DIR/reticula-overlay.desktop" ]; then
    legacy_found=1
    info "Removendo a instalação anterior (Retícula)…"
    # O kernel trunca o nome do processo em 15 caracteres.
    if command -v pgrep >/dev/null 2>&1 && pgrep -x 'reticula-overla' >/dev/null 2>&1; then
        legacy_overlay_was_running=1
    fi
    if [ -x "$BIN_DIR/reticula" ]; then
        "$BIN_DIR/reticula" stop >/dev/null 2>&1 || true
    fi
    if [ -e "$AUTOSTART_DIR/reticula-overlay.desktop" ]; then
        legacy_autostart=1
    fi
    for old in \
        "$BIN_DIR/reticula" \
        "$BIN_DIR/reticula-overlay" \
        "$APP_DIR/reticula.desktop" \
        "$ICON_ROOT/scalable/apps/reticula.svg" \
        "$AUTOSTART_DIR/reticula-overlay.desktop"; do
        if [ -e "$old" ]; then
            rm -f -- "$old"
            info "Removido: $old"
        fi
    done
    info "Configurações antigas em ~/.config/reticula/ mantidas (o Mirax as importa)."
fi

# --- Instala ------------------------------------------------------------------

info "Instalando binários em $BIN_DIR"
mkdir -p "$BIN_DIR"
install -m 755 "$BIN_SRC/mirax" "$BIN_DIR/mirax"
install -m 755 "$BIN_SRC/mirax-overlay" "$BIN_DIR/mirax-overlay"

info "Instalando ícones em $ICON_ROOT"
install -D -m 644 "$BRAND/mirax-icon.svg" "$ICON_ROOT/scalable/apps/mirax.svg"
install -D -m 644 "$BRAND/mirax-icon-symbolic.svg" "$ICON_ROOT/symbolic/apps/mirax-symbolic.svg"
for size in 16 24 32 48 64 128 256; do
    install -D -m 644 "$BRAND/png/mirax-icon-$size.png" \
        "$ICON_ROOT/${size}x${size}/apps/mirax.png"
done

info "Instalando atalho do menu em $APP_DIR"
mkdir -p "$APP_DIR"
sed "s|^Exec=.*|Exec=$BIN_DIR/mirax|" "$ROOT/assets/mirax.desktop" > "$APP_DIR/mirax.desktop"
chmod 644 "$APP_DIR/mirax.desktop"

# O overlay antigo iniciava com a sessão: mantém a preferência.
if [ "$legacy_autostart" = 1 ] && [ ! -e "$AUTOSTART_DIR/mirax-overlay.desktop" ]; then
    mkdir -p "$AUTOSTART_DIR"
    cat > "$AUTOSTART_DIR/mirax-overlay.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Mirax (overlay)
Comment=Mira sobreposta à tela
Exec=$BIN_DIR/mirax-overlay
Terminal=false
NoDisplay=true
X-GNOME-Autostart-enabled=true
EOF
    info "Iniciar com a sessão: mantido (agora com o Mirax)."
fi

# Atualiza caches, se as ferramentas existirem (falhas não são fatais).
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$APP_DIR" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t "$ICON_ROOT" || true
fi

# O overlay antigo estava rodando: deixa o novo no lugar dele.
if [ "$legacy_overlay_was_running" = 1 ]; then
    "$BIN_DIR/mirax" start >/dev/null 2>&1 || warn "não foi possível iniciar o overlay; rode: mirax start"
fi

case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *)
        warn "$BIN_DIR não está no seu PATH.
Adicione ao ~/.bashrc (ou ~/.profile):

    export PATH=\"\$HOME/.local/bin:\$PATH\"

e abra um novo terminal. Até lá, use o caminho completo: $BIN_DIR/mirax"
        ;;
esac

if [ "$legacy_found" = 1 ]; then
    warn "atalhos de teclado que chamam 'reticula toggle' precisam ser trocados para 'mirax toggle'."
fi

info "Pronto! Abra \"Mirax\" pelo menu ou rode: mirax"
info "Atalho sugerido para mostrar/ocultar: mirax toggle"
