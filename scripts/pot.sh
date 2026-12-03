#!/bin/sh
# Rebuilds po/dockplus.pot from po/POTFILES with xgettext (--check: fail if it is out of date). Needs gettext.
set -eu
cd "$(dirname "$0")/.."
command -v xgettext >/dev/null || { echo "pot: xgettext missing (apt install gettext)"; exit 1; }
OUT=po/dockplus.pot
TMP=$(mktemp)
grep -v '^#' po/POTFILES | xargs xgettext --from-code=UTF-8 --language=JavaScript --keyword=_ --keyword=ngettext:1,2 \
    --package-name=DockPlus --omit-header --sort-by-file --add-location=file -o "$TMP"
if [ "${1:-}" = "--check" ]; then
    diff -q "$TMP" "$OUT" >/dev/null || { echo "po/dockplus.pot is stale: run scripts/pot.sh"; rm -f "$TMP"; exit 1; }
    rm -f "$TMP"; echo "pot ok"
else
    mv "$TMP" "$OUT"; echo "wrote $OUT"
fi
