#!/bin/sh
# The disk image people download: Tailtest.app (the release build, Python inside) and a link to Applications.
#
# It is NOT signed with a Developer ID and not notarised (neither has been done), so another Mac asks before
# it opens the app. The bundle gets an ad hoc signature here: the build signs only the main binary, and macOS
# calls a bundle whose resources are not sealed "damaged". The image is made with hdiutil alone, no Finder.
#
#   cd app && bunx tauri build --bundles app --config src-tauri/tauri.bundle.conf.json
#   sh scripts/make_dmg.sh
set -eu
cd "$(dirname "$0")/.."
APP=target/release/bundle/macos/Tailtest.app
[ -d "$APP" ] || { echo "there is no release app yet: build it first (see the top of this file)" >&2; exit 1; }
VERSION=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$APP/Contents/Info.plist")
ARCH=$(lipo -archs "$APP/Contents/MacOS/tailtest-app" | sed 's/arm64/aarch64/; s/ /_/g')
STAGE=target/release/bundle/dmg-stage
OUT=target/release/bundle/dmg/Tailtest_${VERSION}_${ARCH}.dmg
rm -rf "$STAGE"
mkdir -p "$STAGE" "$(dirname "$OUT")"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
codesign --force --deep --sign - "$STAGE/Tailtest.app" 2>/dev/null
codesign --verify --deep --strict "$STAGE/Tailtest.app"
# the app in the image must run the starter bot with its own Python and get the golden figure
"$STAGE/Tailtest.app/Contents/MacOS/tailtest-app" --self-check
rm -f "$OUT"
hdiutil create -volname Tailtest -srcfolder "$STAGE" -ov -format UDZO -fs HFS+ "$OUT" >/dev/null
hdiutil verify "$OUT" >/dev/null 2>&1
rm -rf "$STAGE"
ls -l "$OUT" | awk '{ printf "%s  %.1f MB\n", $NF, $5 / 1000000 }'
shasum -a 256 "$OUT" | awk '{ print "sha256 " $1 }'
