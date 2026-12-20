#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/rust-env.sh
for argument in "$@"; do
  [[ "$argument" == --offline ]] || { printf 'Unknown option: %s\n' "$argument" >&2; exit 1; }
done
binding_version="$(python3 - <<'PY'
import tomllib
from pathlib import Path
lock=tomllib.loads(Path('Cargo.lock').read_text())
print(next(item['version'] for item in lock['package'] if item['name']=='wasm-bindgen'))
PY
)"
binding="$(command -v wasm-bindgen || true)"
if [[ -z "$binding" && -x "$ROOT/dist/rust-tools/wasm-bindgen-$binding_version-x86_64-unknown-linux-musl/wasm-bindgen" ]]; then
  binding="$ROOT/dist/rust-tools/wasm-bindgen-$binding_version-x86_64-unknown-linux-musl/wasm-bindgen"
fi
if [[ -z "$binding" || "$("$binding" --version)" != "wasm-bindgen $binding_version" ]]; then
  printf 'Install matching browser tooling: cargo install wasm-bindgen-cli --version %s --locked\n' "$binding_version" >&2
  exit 1
fi
cargo build --locked --release -p jotta-text-app --lib --target wasm32-unknown-unknown "$@"
rm -rf dist/web
mkdir -p dist/web/assets
cp fonts/Rubik-VariableFont_wght.ttf dist/web/assets/rubik.ttf
cp rust/web/index.html dist/web/index.html
cp rust/web/preview.js dist/web/preview.js
python3 tools/prepare-formatter.py dist/web/formatter --target web "$@"
"$binding" --target web --out-name jotta_text --out-dir dist/web/pkg "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/jotta_text_app.wasm"
python3 tools/package-rust.py web
printf '\nServe Jotta Text: python3 -m http.server 8080 --directory dist/web\n'
