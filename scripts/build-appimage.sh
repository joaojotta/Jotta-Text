#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/lib.sh
read_app_version
APP_ARCH="$(uname -m)"
python3 tools/fetch-appimage-tools.py --arch "$APP_ARCH" "$@"
bash scripts/build-native.sh "$@"
APPDIR="$ROOT/dist/JottaText.AppDir"
TOOLS="$ROOT/vendor/appimage-tools/$APP_ARCH"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr"
cp -a dist/native/. "$APPDIR/usr/"
install -m755 scripts/appimage-launcher "$APPDIR/AppRun"
NO_STRIP=1 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOLS/linuxdeploy.AppImage" --verbosity=2 \
  --appdir "$APPDIR" --executable "$APPDIR/usr/bin/jotta-text" \
  --desktop-file "$APPDIR/usr/share/applications/io.github.joaojotta.JottaText.desktop" \
  --icon-file "$APPDIR/usr/share/icons/hicolor/256x256/apps/io.github.joaojotta.JottaText.png" \
  --custom-apprun "$ROOT/scripts/appimage-launcher"
install -m644 "$APPDIR/usr/share/icons/hicolor/256x256/apps/io.github.joaojotta.JottaText.png" \
  "$APPDIR/io.github.joaojotta.JottaText.png"
ln -sfn io.github.joaojotta.JottaText.png "$APPDIR/.DirIcon"
OUTPUT="$ROOT/dist/JottaText-$APP_VERSION-$APP_ARCH.AppImage"
ARCH="$APP_ARCH" VERSION="$APP_VERSION" APPIMAGE_EXTRACT_AND_RUN=1 \
  "$TOOLS/appimagetool.AppImage" --no-appstream --runtime-file "$TOOLS/runtime" \
  --mksquashfs-opt -processors --mksquashfs-opt 2 "$APPDIR" "$OUTPUT.tmp"
chmod 755 "$OUTPUT.tmp"
mv -f "$OUTPUT.tmp" "$OUTPUT"
(cd dist && sha256sum "$(basename "$OUTPUT")" > "$OUTPUT.sha256")
printf '\nBuilt: %s\n' "$OUTPUT"
