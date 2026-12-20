# Build Jotta Text on Linux

v0.8.0 uses Rust for the main desktop and browser application. Install the pinned
Rust 1.92.0 toolchain from `rust-toolchain.toml`, a C linker, pkg-config and
X11/Wayland development headers. Build scripts use a project-local toolchain in
`dist/rust-cargo`/`dist/rust-toolchain` when available.
Install Node.js/npm as build prerequisites for the locked Prettier libraries.
The build bundles a pinned Node runtime for desktop users.

```bash
bash scripts/check-rust.sh
bash scripts/build-native.sh
./dist/native/bin/jotta-text
```

## Flatpak

Install Flatpak, Flatpak Builder, Python 3.11+ and the SDK/runtime once:

```bash
flatpak install --user flathub org.freedesktop.Platform//25.08 org.freedesktop.Sdk//25.08
rustup toolchain install 1.92.0 --profile minimal
```

Then build, verify, install and run:

```bash
bash scripts/build-flatpak.sh
python3 tests/test-rust-flatpak.py --gui
flatpak install --user --or-update ./dist/JottaText-0.8.0-x86_64.flatpak
flatpak run io.github.joaojotta.JottaText
```

The official app ID replaces the former C/Lua Flatpak. Existing C/Lua data stays
in its original config directory. Rust Preview recovery/preferences are imported
read-only on the first main-version run. Close running editor windows before
updating so two versions do not write the same main-version state.

Subsequent builds accept `--offline` after compiler/crates are cached. Compilation
and tests run inside the SDK; no Rust SDK extension or host installation changes
are needed. The output has a SHA-256 checksum beside it.

## AppImage and browser

```bash
bash scripts/build-appimage.sh
./dist/JottaText-0.8.0-x86_64.AppImage
bash scripts/build-web.sh
python3 -m http.server 8080 --directory dist/web
```

AppImage release builds run on Ubuntu 22.04 to keep the glibc floor consistent.
AppImages built on newer distributions inherit their system-library requirements.
The web build needs wasm-bindgen-cli matching Cargo.lock (currently 0.2.130).

See [the migration guide](docs/RUST_TRANSITION.md) for remaining feature work.
C/Lua recipes are explicitly named `scripts/build-legacy-*.sh`.
