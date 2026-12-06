#!/usr/bin/env bash
# Gera o pacote binário da release:
#   dist/mirax-<versão>-x86_64-linux.tar.gz  (binários + ícones + install.sh …)
#   dist/SHA256SUMS                          (de todos os artefatos em dist/)
#
# A versão vem de [workspace.package] no Cargo.toml.
#
# Contrato de nomes (usado pelo release.yml e pelo atualizador do app,
# crates/mirax-infrastructure/src/update/assets.rs):
#   mirax-<versão>-x86_64-linux.tar.gz   pacote para ~/.local (install.sh)
#   mirax_<versão>-1_amd64.deb           pacote Debian (cargo deb -p mirax-editor)
#   SHA256SUMS                           formato do sha256sum: "<hash>  <arquivo>"
#
# Se já houver um .deb em target/debian/ (cargo deb rodado antes), ele é
# copiado para dist/ e entra no SHA256SUMS. Use --skip-build para reaproveitar
# um build release existente.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

info() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mErro:\033[0m %s\n' "$*" >&2; exit 1; }

skip_build=0
for arg in "$@"; do
    case "$arg" in
        --skip-build) skip_build=1 ;;
        *) fail "opção desconhecida: $arg" ;;
    esac
done

VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\([^"]*\)".*/\1/p}' Cargo.toml | head -n1)"
[ -n "$VERSION" ] || fail "não foi possível ler a versão em Cargo.toml"

ARCH="x86_64"
[ "$(uname -m)" = "$ARCH" ] || fail "este script gera pacotes $ARCH (máquina: $(uname -m))"

NAME="mirax-$VERSION-$ARCH-linux"
DIST="$ROOT/dist"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"

if [ "$skip_build" = 0 ]; then
    info "Compilando $NAME (release)…"
    cargo build --release --locked --workspace
fi
for bin in mirax mirax-overlay; do
    [ -x "$TARGET_DIR/release/$bin" ] || fail "binário não encontrado: $TARGET_DIR/release/$bin"
done

STAGE="$(mktemp -d)"
trap 'rm -rf -- "$STAGE"' EXIT
PKG="$STAGE/$NAME"

info "Montando $NAME"
install -d "$PKG/bin" "$PKG/assets/brand/png"
install -m 755 "$TARGET_DIR/release/mirax" "$TARGET_DIR/release/mirax-overlay" "$PKG/bin/"
install -m 644 assets/mirax.desktop "$PKG/assets/"
install -m 644 assets/brand/*.svg assets/brand/BRAND.md "$PKG/assets/brand/"
install -m 644 assets/brand/png/mirax-icon-*.png "$PKG/assets/brand/png/"
install -m 755 scripts/install.sh scripts/uninstall.sh "$PKG/"
install -m 644 README.md LICENSE CHANGELOG.md "$PKG/"

mkdir -p "$DIST"
TARBALL="$DIST/$NAME.tar.gz"
rm -f -- "$TARBALL"
# Dono/ordem/mtime fixos: o tarball não depende de quem o gera.
tar --sort=name --owner=0 --group=0 --numeric-owner \
    --mtime="@${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct 2>/dev/null || date +%s)}" \
    -C "$STAGE" -czf "$TARBALL" "$NAME"

DEB="$TARGET_DIR/debian/mirax_${VERSION}-1_amd64.deb"
if [ -f "$DEB" ]; then
    cp -f -- "$DEB" "$DIST/"
fi

info "Gerando SHA256SUMS"
(
    cd "$DIST"
    rm -f SHA256SUMS
    files=()
    for f in "mirax-$VERSION-"*.tar.gz "mirax_${VERSION}-"*.deb; do
        [ -f "$f" ] && files+=("$f")
    done
    sha256sum "${files[@]}" > SHA256SUMS
)

info "Pronto:"
ls -l "$DIST"
cat "$DIST/SHA256SUMS"
