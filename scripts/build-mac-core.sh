#!/bin/sh
# macOS only: builds dp-ffi for arm64 + x86_64, lipo, and wraps it in macos/build/DockPlusCore.xcframework.
set -eu
# Same floor as macos/project.yml, or the linker warns and the app may not load on older macOS.
export MACOSX_DEPLOYMENT_TARGET=14.0
# C parts (blake3) too: cc rebuilds when CFLAGS change, so a cached object built for a newer macOS is replaced.
export CFLAGS="${CFLAGS:-} -mmacosx-version-min=14.0"
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
for t in aarch64-apple-darwin x86_64-apple-darwin; do
    rustup target add "$t" >/dev/null
    cargo build -p dp-ffi --release --target "$t"
done
OUT=macos/build
mkdir -p "$OUT/universal" "$OUT/headers"
lipo -create target/aarch64-apple-darwin/release/libdockplus_core.a \
    target/x86_64-apple-darwin/release/libdockplus_core.a -output "$OUT/universal/libdockplus_core.a"
cargo run -q -p dp-ffi --bin uniffi-bindgen -- generate \
    --library target/aarch64-apple-darwin/release/libdockplus_core.dylib --language swift --out-dir macos/Shared/gen
cp macos/Shared/gen/dockplus_coreFFI.h "$OUT/headers/"
cp macos/Shared/gen/dockplus_coreFFI.modulemap "$OUT/headers/module.modulemap"
rm -rf "$OUT/DockPlusCore.xcframework"
xcodebuild -create-xcframework -library "$OUT/universal/libdockplus_core.a" -headers "$OUT/headers" \
    -output "$OUT/DockPlusCore.xcframework"
echo "built $OUT/DockPlusCore.xcframework"
