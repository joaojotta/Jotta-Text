#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/rust-env.sh
python3 tools/prepare-formatter.py dist/formatter --target "$(if [[ "${OS:-}" == Windows_NT ]]; then echo windows; else echo linux; fi)" "$@"
python3 tools/export-rust-visuals.py --check
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked "$@" -- -D warnings
cargo test --workspace --locked "$@"
cargo test -p jotta-text-app --locked "$@" preview::tests::live_buffers_undo_discard_save_as_and_shutdown_preserve_source_files -- --ignored
cargo check -p jotta-text-app --lib --locked --target wasm32-unknown-unknown "$@"
