#!/usr/bin/env bash
# gettext pipeline for the plasmoid's own UI strings.
#
# Plasma binds one translation domain per applet — `plasma_applet_` + the
# package's KPlugin.Id — and looks for its catalog at
# contents/locale/<lang>/LC_MESSAGES/<domain>.mo inside the package. Nothing in
# the QML has to change for a language to appear: `i18n()` already resolves
# through that domain, so compiling the catalog is the whole install.
#
# The compiled tree (package/contents/locale) is generated and gitignored.
set -euo pipefail

DOMAIN="plasma_applet_io.github.akitaonrails.ai-usagebar"
HERE="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PO_DIR="$HERE/po"
POT="$PO_DIR/$DOMAIN.pot"
LOCALE_DIR="$HERE/package/contents/locale"
BUGS_URL="https://github.com/akitaonrails/ai-usagebar/issues"

usage() {
    printf '%s\n' \
        'Usage: build-translations.sh [--optional | --update-pot | --check]' \
        '  no option    compile all catalogs into the package' \
        '  --optional   skip compilation only when msgfmt is missing' \
        '  --update-pot re-extract the template from the QML' \
        '  --check      validate catalogs without writing any files'
}

die() {
    echo "✗ $*" >&2
    exit 1
}

# gettext is a build-time dependency only; say which tool is missing instead of
# letting a bare "command not found" surface in the middle of the loop.
need() {
    command -v -- "$1" >/dev/null 2>&1 \
        || die "$1 not found — install GNU gettext to build translations"
}

update_pot() (
    need xgettext
    cd -- "$HERE"
    # Stable relative source names and ordering in the `#:` catalog comments.
    export LC_ALL=C
    shopt -s nullglob
    sources=(package/contents/{config,ui}/*.qml)
    [ "${#sources[@]}" -gt 0 ] || die "no QML sources found"
    xgettext \
        --from-code=UTF-8 \
        --language=C++ --kde \
        --keyword=i18n:1 \
        --add-comments=i18n \
        --package-name=ai-usagebar \
        --msgid-bugs-address="$BUGS_URL" \
        --output="$POT" \
        "${sources[@]}"
    echo "✓ $POT"
)

compile_catalog() {
    local po="$1"
    local lang out
    lang="$(basename -- "$po" .po)"
    out="$2/$lang/LC_MESSAGES/$DOMAIN.mo"
    mkdir -p -- "$(dirname -- "$out")"
    msgfmt --check -o "$out" "$po"
}

compile_all() (
    if [[ "${1:-}" == --optional ]] && ! command -v msgfmt >/dev/null; then
        echo "msgfmt not found; installing the KDE plasmoid without translations" >&2
        rm -rf -- "$LOCALE_DIR"
        exit 0
    fi
    need msgfmt
    staged=$(mktemp -d -- "$HERE/.locale.XXXXXX")
    trap 'rm -rf -- "$staged"' EXIT
    chmod 755 -- "$staged"
    local po found=0
    for po in "$PO_DIR"/*.po; do
        [ -e "$po" ] || continue
        found=1
        compile_catalog "$po" "$staged"
        echo "✓ $po"
    done
    [ "$found" -eq 1 ] || die "no .po catalog in $PO_DIR"
    # Keep the old complete tree if any catalog fails to compile. Replacing the
    # tree also drops catalogs for languages removed from po/.
    rm -rf -- "$LOCALE_DIR"
    mv -- "$staged" "$LOCALE_DIR"
)

check_all() {
    need msgfmt
    local po found=0
    for po in "$PO_DIR"/*.po; do
        [ -e "$po" ] || continue
        found=1
        msgfmt --check -o /dev/null "$po" \
            || die "$po is invalid"
        echo "✓ $po"
    done
    [ "$found" -eq 1 ] || die "no .po catalog in $PO_DIR"
}

case "${1:-}" in
    "")          compile_all ;;
    --optional)  compile_all --optional ;;
    --update-pot) update_pot ;;
    --check)     check_all ;;
    -h|--help)   usage ;;
    *)           usage >&2; exit 2 ;;
esac
