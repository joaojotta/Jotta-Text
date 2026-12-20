#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/rust-env.sh
for argument in "$@"; do
  [[ "$argument" == --offline ]] || { printf 'Unknown option: %s\n' "$argument" >&2; exit 1; }
done
platform=linux
binary=jotta-text
if [[ "${OS:-}" == Windows_NT ]]; then
  platform=windows
  binary=jotta-text.exe
fi
python3 tools/prepare-formatter.py dist/formatter --target "$platform" "$@"
cargo build --locked --release -p jotta-text-app "$@"
printf '\nJotta Text: %s/release/%s\n' "$CARGO_TARGET_DIR${CARGO_BUILD_TARGET:+/$CARGO_BUILD_TARGET}" "$binary"
