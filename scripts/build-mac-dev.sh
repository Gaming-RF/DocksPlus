#!/bin/sh
# macOS without Xcode: builds the core for this Mac and the app with swiftc (Command Line Tools only) into macos/build/dev/DockPlus.app, unsigned, no Sparkle.
set -eu
export MACOSX_DEPLOYMENT_TARGET=14.0
export CFLAGS="${CFLAGS:-} -mmacosx-version-min=14.0"
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
cargo build -p dp-ffi --release
OUT=macos/build/dev
APP="$OUT/DockPlus.app/Contents"
mkdir -p "$OUT/headers" "$APP/MacOS"
cargo run -q -p dp-ffi --bin uniffi-bindgen -- generate \
    --library target/release/libdockplus_core.dylib --language swift --out-dir "$OUT/gen"
cp "$OUT/gen/dockplus_coreFFI.h" "$OUT/headers/"
cp "$OUT/gen/dockplus_coreFFI.modulemap" "$OUT/headers/module.modulemap"
# Committed bindings must match what the core exports, or the app fails its checksum check at launch.
cmp -s "$OUT/gen/dockplus_core.swift" macos/Shared/gen/dockplus_core.swift \
    || echo "warning: macos/Shared/gen/dockplus_core.swift is stale; run just gen" >&2
swiftc -O -parse-as-library -target "$(uname -m)-apple-macos14.0" -module-name DockPlus \
    -I "$OUT/headers" -L target/release -Xlinker target/release/libdockplus_core.a -lc++ \
    $(find macos/App macos/Shared macos/Modules -name '*.swift') -o "$APP/MacOS/DockPlus"
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>DockPlus</string>
<key>CFBundleIdentifier</key><string>io.github.gaming-rf.DockPlus</string>
<key>CFBundleName</key><string>DockPlus</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.0.0-dev</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><true/>
</dict></plist>
PLIST
codesign -s - --force "$OUT/DockPlus.app" 2>/dev/null || true
echo "built $OUT/DockPlus.app (open it with: open $OUT/DockPlus.app)"
