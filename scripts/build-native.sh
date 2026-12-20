#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/rust-env.sh
bash scripts/build-rust.sh "$@"
python3 tools/package-rust.py native
