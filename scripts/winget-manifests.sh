#!/usr/bin/env bash
# Gera os manifestos do winget de uma release publicada, a partir dos modelos
# em packaging/winget/. Preenche versão, URL do instalador, data e SHA-256
# (lido do SHA256SUMS da própria release).
#
# Uso:
#   scripts/winget-manifests.sh 0.1.5                  # baixa o SHA256SUMS da release v0.1.5
#   scripts/winget-manifests.sh 0.1.5 --sums ./SHA256SUMS   # usa um SHA256SUMS local
#   scripts/winget-manifests.sh 0.1.5 --date 2026-12-20     # data da release (padrão: hoje, UTC)
#   scripts/winget-manifests.sh 0.1.5 --out /caminho        # destino (padrão: dist/winget/<versão>)
#
# Saída: <destino>/JosuelCarvalho.Mirax{,.installer,.locale.pt-BR}.yaml, prontos
# para copiar para manifests/j/JosuelCarvalho/Mirax/<versão>/ de um fork do
# microsoft/winget-pkgs (veja docs/WINDOWS-ASSINATURA.md, seção "winget").
# Valida com `winget validate <destino>` no Windows.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO="JosuelCarvalho/mirax"
TEMPLATES="$ROOT/packaging/winget"

fail() { printf '\033[1;31mErro:\033[0m %s\n' "$*" >&2; exit 1; }

version=""; sums=""; date_="$(date -u +%F)"; out=""
while [ $# -gt 0 ]; do
    case "$1" in
        --sums) sums="${2:?--sums precisa de um arquivo}"; shift 2 ;;
        --date) date_="${2:?--date precisa de AAAA-MM-DD}"; shift 2 ;;
        --out)  out="${2:?--out precisa de uma pasta}"; shift 2 ;;
        -h|--help) sed -n '2,15p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) fail "opção desconhecida: $1" ;;
        *)  [ -z "$version" ] || fail "versão duplicada: $1"; version="${1#v}"; shift ;;
    esac
done

[ -n "$version" ] || fail "informe a versão (ex.: scripts/winget-manifests.sh 0.1.5)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "versão inválida: $version (esperado x.y.z)"
[[ "$date_" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] || fail "data inválida: $date_ (esperado AAAA-MM-DD)"
out="${out:-$ROOT/dist/winget/$version}"

setup="mirax-$version-x86_64-windows-setup.exe"
url="https://github.com/$REPO/releases/download/v$version/$setup"

if [ -z "$sums" ]; then
    tmp="$(mktemp)"; trap 'rm -f "$tmp"' EXIT
    curl -fsSL "https://github.com/$REPO/releases/download/v$version/SHA256SUMS" -o "$tmp" \
        || fail "não foi possível baixar o SHA256SUMS da release v$version"
    sums="$tmp"
fi
[ -f "$sums" ] || fail "arquivo não encontrado: $sums"

# Formato do sha256sum: "<hash>  <arquivo>" (aceita CRLF por garantia).
hash="$(tr -d '\r' < "$sums" | awk -v f="$setup" '$2 == f { print tolower($1) }')"
[ "$(printf '%s' "$hash" | grep -c .)" -eq 1 ] || fail "$setup não aparece exatamente uma vez no SHA256SUMS"
[[ "$hash" =~ ^[0-9a-f]{64}$ ]] || fail "SHA-256 inválido para $setup: $hash"

mkdir -p "$out"
for tpl in "$TEMPLATES"/JosuelCarvalho.Mirax*.yaml; do
    sed -e "s|__VERSION__|$version|g" \
        -e "s|__INSTALLER_URL__|$url|g" \
        -e "s|__INSTALLER_SHA256__|$(printf '%s' "$hash" | tr a-f A-F)|g" \
        -e "s|__RELEASE_DATE__|$date_|g" \
        "$tpl" > "$out/$(basename "$tpl")"
done

if grep -rn '__[A-Z0-9_]*__' "$out"; then fail "sobrou placeholder sem preencher"; fi
echo "OK: manifestos de Mirax $version em $out"
echo "  instalador: $url"
echo "  sha256:     $hash"
