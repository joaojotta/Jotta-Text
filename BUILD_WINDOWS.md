# Build Jotta Text for Windows

The main v0.8.0 application is built with Rust. Use 64-bit Windows 10/11 with
Rust 1.92.0 (MSVC toolchain), Visual Studio C++ Build Tools, Python 3.11+, Pillow
and NSIS. Install Node.js/npm for the locked formatter libraries; the finished
desktop packages include their own runtime. Run the scripts from Bash with
cargo, python3 and makensis on PATH.
The GitHub Actions Windows runner provides the MSVC build environment.

```bash
python -m pip install Pillow==12.0.0
bash scripts/check-rust.sh
bash scripts/build-windows.sh
```

Outputs:

- `dist/JottaText-0.8.0-windows-x64-portable.zip`
- `dist/JottaText-0.8.0-windows-x64-setup.exe`

The portable ZIP runs `JottaText.exe` and keeps settings/recovery in `user/`.
The per-user installer keeps state under
`%APPDATA%\io.github.joaojotta.JottaText\data`. Upgrades retain state. The first
run can import former Rust Preview state without modifying its source.

The main Windows packages are built on Windows; the archived C/Lua cross-build
is `scripts/build-legacy-windows-cross.sh`. It does not build the main release.
See [the migration guide](docs/RUST_TRANSITION.md) for current feature limits.
