#!/usr/bin/env bash
# gettext pipeline for the plasmoid's own UI strings.
#
# Plasma binds one translation domain per applet — `plasma_applet_` + the
# package's KPlugin.Id — and looks for its catalog at
# contents/locale/<lang>/LC_MESSAGES/<domain>.mo inside the package. Nothing in
# the QML has to change for a language to appear: `i18n()` already resolves
# through that domain, so compiling the catalog is the whole install.
#
# Usage:
#   build-translations.sh              compile every po/*.po into the package
#   build-translations.sh --update-pot re-extract the template from the QML
#   build-translations.sh --check      validate every po/ without writing a file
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
    sed -n '3,13s/^# \{0,1\}//p' -- "${BASH_SOURCE[0]}"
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

# Relative to kde-plasmoid/, sorted with LC_ALL=C, so the `#:` references in the
# template are identical between runs regardless of the caller's cwd or locale.
qml_sources() {
    (
        cd -- "$HERE"
        find package/contents/config package/contents/ui \
            -maxdepth 1 -name '*.qml' -print | LC_ALL=C sort
    )
}

update_pot() {
    need xgettext
    local sources
    mapfile -t sources < <(qml_sources)
    mkdir -p -- "$PO_DIR"
    (
        cd -- "$HERE"
        xgettext \
            --from-code=UTF-8 \
            --language=JavaScript \
            --keyword=i18n:1 \
            --add-comments=i18n \
            --package-name=ai-usagebar \
            --msgid-bugs-address="$BUGS_URL" \
            --output="$POT" \
            "${sources[@]}"
    )
    echo "✓ $POT"
}

compile_catalog() {
    local po="$1"
    local lang out
    lang="$(basename -- "$po" .po)"
    out="$LOCALE_DIR/$lang/LC_MESSAGES/$DOMAIN.mo"
    mkdir -p -- "$(dirname -- "$out")"
    msgfmt --check -o "$out" "$po"
}

compile_all() {
    need msgfmt
    local po found=0
    for po in "$PO_DIR"/*.po; do
        [ -e "$po" ] || continue
        found=1
        compile_catalog "$po"
        echo "✓ $po"
    done
    [ "$found" -eq 1 ] || die "no .po catalog in $PO_DIR"
}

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
    --update-pot) update_pot ;;
    --check)     check_all ;;
    -h|--help)   usage ;;
    *)           usage >&2; exit 2 ;;
esac
