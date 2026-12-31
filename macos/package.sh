#!/usr/bin/env bash
# Run from repository root on a Mac with Xcode command line tools.
set -euo pipefail
export MACOSX_DEPLOYMENT_TARGET=12.0
root="$(mktemp -d)"
app="$root/Velin.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" dist
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --locked --release --target "$target" -p velin-desktop
done
lipo -create target/{aarch64,x86_64}-apple-darwin/release/velin -output "$app/Contents/MacOS/Velin"
lipo "$app/Contents/MacOS/Velin" -verify_arch arm64 x86_64
cp assets/velin.icns "$app/Contents/Resources/Velin.icns"
cp macos/Info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$root/Applications"
hdiutil create -quiet -volname Velin -srcfolder "$root" -format UDZO -ov dist/Velin-macOS.dmg
hdiutil verify dist/Velin-macOS.dmg
