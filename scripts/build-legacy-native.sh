#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/lib.sh
python3 tools/fetch-dependencies.py "$@"
python3 tools/build-app-icons.py
if ! is_offline "$@"; then download_meson_subprojects; fi
mkdir -p dist/legacy-native/bin
# Use the pinned Lua runtime: distribution builds can omit symbols exported by
# Lite XL's native API even when their reported Lua version matches.
meson_setup dist/legacy-native-build vendor/lite-xl --buildtype=release --wrap-mode=nodownload \
  -Dportable=false -Duse_system_lua=false --prefix="$ROOT/dist/legacy-native"
meson compile -C dist/legacy-native-build
meson install -C dist/legacy-native-build
python3 tools/prepare-bundle.py dist/legacy-native/share/lite-xl
read -r -a gio_flags <<< "$(pkg-config --cflags --libs gio-2.0)"
cc -O2 -Wall -Wextra -o dist/legacy-native/bin/litefront-file-dialog tools/native/file-dialog.c "${gio_flags[@]}"
install -m755 scripts/native-launcher dist/legacy-native/bin/jotta-text
ln -sf jotta-text dist/legacy-native/bin/litefront
ln -sf jotta-text dist/legacy-native/bin/jottaxl
# Native distribution desktop assets use the same Jotta Text identity as Flatpak.
install -Dm644 flatpak/io.github.joaojotta.JottaText.desktop dist/legacy-native/share/applications/io.github.joaojotta.JottaText.desktop
install -Dm644 flatpak/io.github.joaojotta.JottaText.svg dist/legacy-native/share/icons/hicolor/scalable/apps/io.github.joaojotta.JottaText.svg
for size in 32 48 64 128 256 512; do
  install -Dm644 "profile/assets/app-icons/jotta-text-$size.png" "dist/legacy-native/share/icons/hicolor/${size}x${size}/apps/io.github.joaojotta.JottaText.png"
done
rm -f dist/legacy-native/share/applications/org.lite_xl.lite_xl.desktop
rm -f dist/legacy-native/share/applications/dev.jottaxl.JottaXL.desktop
rm -f dist/legacy-native/share/metainfo/org.lite_xl.lite_xl.appdata.xml
printf '\nReady: %s/dist/legacy-native/bin/jotta-text\n' "$ROOT"
