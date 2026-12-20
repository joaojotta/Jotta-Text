#!/usr/bin/env bash
# Shared Rust preview setup; source after setting ROOT to the repository root.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-dist/rust-target}"
# A project-local toolchain can be used without modifying the system Rust.
if [[ -z "${CARGO_HOME:-}" && -z "${RUSTUP_HOME:-}" && -x "$ROOT/dist/rust-cargo/bin/rustup" ]]; then
  export CARGO_HOME="$ROOT/dist/rust-cargo"
  export RUSTUP_HOME="$ROOT/dist/rust-toolchain"
  export PATH="$CARGO_HOME/bin:$PATH"
fi
command -v cargo >/dev/null || { printf 'Install Rust; see docs/RUST_TRANSITION.md.\n' >&2; exit 1; }
