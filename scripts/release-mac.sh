#!/bin/sh
# macOS release (run on a Mac): archive, Developer ID sign, notarize + staple a DMG, sign it for Sparkle, update appcast.xml.
# Needs: Xcode, xcodegen, a "Developer ID Application" identity, `xcrun notarytool store-credentials dockplus`,
# Sparkle's bin/ on PATH (sign_update, generate_appcast) with the EdDSA key in the login keychain.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
VERSION=${1:?usage: release-mac.sh <version>}
IDENTITY=${DEVELOPER_ID:-"Developer ID Application"}
OUT="$ROOT/dist-pkg/mac"
mkdir -p "$OUT"
cd "$ROOT"
scripts/build-mac-core.sh
(cd macos && xcodegen generate)
xcodebuild -project macos/DockPlus.xcodeproj -scheme DockPlus -configuration Release \
    -archivePath "$OUT/DockPlus.xcarchive" MARKETING_VERSION="$VERSION" archive
APP="$OUT/DockPlus.xcarchive/Products/Applications/DockPlus.app"
codesign --force --deep --options runtime --timestamp --sign "$IDENTITY" "$APP"
codesign --verify --strict --verbose=2 "$APP"
DMG="$OUT/DockPlus-$VERSION.dmg"
rm -f "$DMG"
hdiutil create -volname DockPlus -srcfolder "$APP" -ov -format UDZO "$DMG"
codesign --sign "$IDENTITY" --timestamp "$DMG"
xcrun notarytool submit "$DMG" --keychain-profile dockplus --wait
xcrun stapler staple "$DMG"
spctl --assess --type open --context context:primary-signature -v "$DMG"
sign_update "$DMG"
generate_appcast --download-url-prefix "https://github.com/Gaming-RF/DocksPlus/releases/download/v$VERSION/" "$OUT"
echo "Upload $DMG to the v$VERSION release and publish $OUT/appcast.xml at the SUFeedURL."
