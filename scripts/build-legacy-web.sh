#!/usr/bin/env bash
# Compile the existing Lite XL/Jotta Text editor for the browser using Emscripten.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/lib.sh
require_commands 'Activate the Emscripten SDK first; see web/README.md.' emcc emar meson ninja python3
for argument in "$@"; do
  case "$argument" in
    --offline) export EM_FROZEN_CACHE=1 ;;
    *) die "Unknown option: $argument" ;;
  esac
done
python3 tools/fetch-dependencies.py --target web "$@"
python3 tools/build-app-icons.py
if ! is_offline "$@"; then download_meson_subprojects; fi
python3 tools/prepare-bundle.py dist/legacy-web-data/data --target web
python3 tools/prepare-legacy-web.py
python3 tools/configure-legacy-web.py
meson_setup dist/legacy-web-build vendor/lite-xl --cross-file dist/legacy-web-cross.ini --buildtype=release --wrap-mode=nodownload \
  -Dportable=true -Duse_system_lua=false -Ddirmonitor_backend=dummy -Dpcre2:jit=disabled
# Lua/assets are preloaded at link time. Recreate them even when C is unchanged.
rm -f dist/legacy-web-build/src/lite-xl.js dist/legacy-web-build/src/lite-xl.wasm dist/legacy-web-build/src/lite-xl.data
meson compile -C dist/legacy-web-build
python3 tools/package-legacy-web.py
printf '\nServe the browser build: python3 -m http.server 8080 --directory dist/legacy-web\n'
