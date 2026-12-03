#!/bin/sh
# Builds the extensions.gnome.org upload zip (dist-pkg/<uuid>.shell-extension.zip): bundle, metadata, styles, schema sources, locale.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
UUID=dockplus@gaming-rf.github.io
OUT="$ROOT/dist-pkg"
cd "$ROOT/gnome/extension"
node build.mjs
mkdir -p "$OUT"
rm -f "$OUT/$UUID.shell-extension.zip"
# GNOME 44+ compiles schemas on install; EGO review asks for the XML only.
(cd dist && zip -qr "$OUT/$UUID.shell-extension.zip" . -x 'schemas/gschemas.compiled')
unzip -l "$OUT/$UUID.shell-extension.zip" | tail -n +4 | head -n -2
echo "EGO zip: $OUT/$UUID.shell-extension.zip (upload at https://extensions.gnome.org/upload/)"
