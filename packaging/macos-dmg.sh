#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --locked --target "$target"
done
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="$stage/RustyPub.app/Contents"
iconset=$(mktemp -d "$stage/icons.XXXXXX")/RustyPub.iconset
mkdir -p "$app/MacOS" "$app/Resources" "$iconset" dist
install -m 644 LICENSE "$app/Resources/LICENSE"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" assets/rustypub.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  twice=$((size * 2))
  sips -z "$twice" "$twice" assets/rustypub.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Resources/RustyPub.icns"
rm -rf "$(dirname "$iconset")"
target_dir=${CARGO_TARGET_DIR:-target}
lipo -create "$target_dir/aarch64-apple-darwin/release/rustypub" "$target_dir/x86_64-apple-darwin/release/rustypub" -output "$app/MacOS/rustypub"
chmod 755 "$app/MacOS/rustypub"
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>RustyPub</string>
  <key>CFBundleName</key><string>RustyPub</string>
  <key>CFBundleExecutable</key><string>rustypub</string>
  <key>CFBundleIdentifier</key><string>info.vexx.rustypub</string>
  <key>CFBundleIconFile</key><string>RustyPub.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$stage/RustyPub.app"
ln -s /Applications "$stage/Applications"
hdiutil create -ov -fs HFS+ -format UDZO -volname RustyPub -srcfolder "$stage" "dist/RustyPub-$version-universal.dmg"
