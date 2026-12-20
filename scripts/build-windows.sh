#!/usr/bin/env bash
# Run in Bash on Windows with the pinned Rust MSVC toolchain and NSIS.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/rust-env.sh
source scripts/lib.sh
read_app_version
require_commands '' cargo python3 makensis
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C target-feature=+crt-static"
bash scripts/build-rust.sh "$@"
python3 tools/package-rust.py windows
python3 tools/package-windows-installer.py "dist/JottaText-$APP_VERSION-windows-x64-portable"
