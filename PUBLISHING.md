# Publishing Jotta Text

v0.8.0 is the main Rust application, named Jotta Text on every platform.
`VERSION`, the Cargo workspace version, changelog heading and any v-prefixed tag
must agree. Every package is built from the same commit.

## GitHub Actions builds

The [Build Jotta Text workflow](.github/workflows/build.yml) runs on pushes and
pull requests. For a build without a release, open **Actions → Build Jotta Text
→ Run workflow**, select a branch and start the run. Open the run summary and
download the platform you want under **Artifacts**.

After the version check, four jobs run independently. A failed platform leaves
the other jobs running. Each successful job provides its packages and a
`.sha256` file for each one. Replace `<version>` with the value in `VERSION`.

| Job | Files in the artifact |
| --- | --- |
| Flatpak | `JottaText-<version>-x86_64.flatpak` |
| AppImage | `JottaText-<version>-x86_64.AppImage` |
| Windows | `JottaText-<version>-windows-x64-portable.zip` and `JottaText-<version>-windows-x64-setup.exe` |
| Web | `JottaText-<version>-web.zip` |

After extracting the artifact, use `chmod +x JottaText-*.AppImage` to make the
AppImage executable. For the web edition, extract the inner ZIP and serve its
contents over HTTP or HTTPS.

## Releases

No C/Lua package is published as the main v0.8.0 release. Explicit legacy recipes
remain for reference and screenshot comparisons.

Only pushes to `main` or a matching `v<version>` tag can publish a GitHub
Release. All four builds, lint, Rust checks, Chromium and Firefox tests, and
Flatpak UI and migration tests must pass. The release job verifies the five
named packages against their checksums and uses the matching changelog entry.
It skips existing releases. An existing tag must point at the same commit.

Local builds do not install applications, upload files or create releases.
See BUILD_UBUNTU.md and BUILD_WINDOWS.md for build/install commands.
