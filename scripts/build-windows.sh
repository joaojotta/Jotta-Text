#!/usr/bin/env bash
# Run in Bash on Windows with the pinned Rust MSVC toolchain and NSIS.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/rust-env.sh
source scripts/lib.sh
read_app_version
require_commands '' cargo python3 makensis
# Keep the static CRT flags off host build scripts and procedural macros.
export CARGO_BUILD_TARGET=x86_64-pc-windows-msvc
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C target-feature=+crt-static"
bash scripts/build-rust.sh "$@"
python3 tools/package-rust.py windows --binary "$CARGO_TARGET_DIR/$CARGO_BUILD_TARGET/release/jotta-text.exe"
python3 tools/package-windows-installer.py "dist/JottaText-$APP_VERSION-windows-x64-portable"
