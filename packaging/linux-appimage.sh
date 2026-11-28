#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
tool=${APPIMAGETOOL:-appimagetool}
architecture=$(uname -m)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
binary=${CARGO_TARGET_DIR:-target}/release/rustypub
cargo build --release --locked
mkdir -p dist
stage=$(mktemp -d "$PWD/dist/.rustypub-build.XXXXXX")
trap 'rm -rf "$stage"' EXIT
appdir="$stage/RustyPub.AppDir"
install -Dm755 "$binary" "$appdir/usr/bin/rustypub"
install -Dm644 packaging/rustypub.desktop "$appdir/rustypub.desktop"
install -Dm644 assets/rustypub.png "$appdir/rustypub.png"
install -Dm644 LICENSE "$appdir/usr/share/licenses/rustypub/LICENSE"
ln -s rustypub.png "$appdir/.DirIcon"
cat > "$appdir/AppRun" <<'SH'
#!/bin/sh
set -eu
APPDIR=${APPDIR:-$(dirname "$(readlink -f "$0")")}
exec "$APPDIR/usr/bin/rustypub" "$@"
SH
chmod 755 "$appdir/AppRun"
options=(--no-appstream --mksquashfs-opt -processors --mksquashfs-opt 2)
if [[ -n "${APPIMAGE_RUNTIME:-}" ]]; then
  options+=(--runtime-file "$APPIMAGE_RUNTIME")
fi
filename="RustyPub-$version-$architecture.AppImage"
ARCH="$architecture" VERSION="$version" APPIMAGE_EXTRACT_AND_RUN=1 \
  "$tool" "${options[@]}" "$appdir" "$stage/$filename"
mv -f "$stage/$filename" "dist/$filename"
