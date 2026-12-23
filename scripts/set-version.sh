#!/bin/sh
# Writes a version into every file that carries one (crates, rpm spec, AppStream, extension). The release workflow runs it
# on its own checkout; nothing is committed, so the git tag is what says which version a commit is.
set -eu
V=${1:?usage: set-version.sh X.Y.Z}
echo "$V" | grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+' || { echo "not a version: $V"; exit 1; }
cd "$(dirname "$0")/.."
for f in Cargo.toml gnome/files-app/Cargo.toml gnome/settings-app/Cargo.toml cosmic/Cargo.toml; do
    sed -i "s/^version = \".*\"/version = \"$V\"/" "$f"
    grep -qx "version = \"$V\"" "$f" || { echo "no version line in $f"; exit 1; }
done
sed -i "s/^\(Version: *\).*/\1$V/" packaging/linux/dockplus.spec
sed -i "s/<release version=\"[^\"]*\" date=\"[^\"]*\">/<release version=\"$V\" date=\"$(date -u +%F)\">/" gnome/files-app/data/*.metainfo.xml
META=gnome/extension/metadata.json
sed -i "/\"version-name\"/d; s/^  \"name\": .*/&\n  \"version-name\": \"$V\",/" "$META"
grep -q "\"version-name\": \"$V\"" "$META" || { echo "no version-name in $META"; exit 1; }
echo "version $V"
