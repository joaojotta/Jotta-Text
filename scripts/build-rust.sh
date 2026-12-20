#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/rust-env.sh
for argument in "$@"; do
  [[ "$argument" == --offline ]] || { printf 'Unknown option: %s\n' "$argument" >&2; exit 1; }
done
python3 tools/prepare-formatter.py dist/formatter --target "$(if [[ "${OS:-}" == Windows_NT ]]; then echo windows; else echo linux; fi)" "$@"
cargo build --locked --release -p jotta-text-app "$@"
printf '\nJotta Text: %s/release/jotta-text\n' "$CARGO_TARGET_DIR"
