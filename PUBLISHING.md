# Publishing Jotta Text

v0.8.0 is the main Rust application, named Jotta Text on every platform.
`VERSION`, the Cargo workspace version, changelog heading and any v-prefixed tag
must agree. Every package is built from the same commit.

The build workflow checks Rust, runs real Chromium/Firefox editing tests, verifies
Flatpak UI/recovery/migration, and produces five main packages with checksums:

- Linux AppImage
- Linux Flatpak (`io.github.joaojotta.JottaText`)
- Windows portable ZIP
- Windows per-user installer
- Browser ZIP

No C/Lua package is published as the main v0.8.0 release. Explicit legacy recipes
remain for reference and screenshot comparisons.

A successful push to main (or a v-prefixed tag) publishes a GitHub Release only
when that version does not already exist. Existing tags must point at the same
commit. Check package tests and release notes before pushing. The workflow retains
exactly five checksum files and verifies each before publishing.

Local builds do not install applications, upload files or create releases.
See BUILD_UBUNTU.md and BUILD_WINDOWS.md for build/install commands.
