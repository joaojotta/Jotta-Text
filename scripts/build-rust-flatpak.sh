#!/usr/bin/env bash
# Stage locked sources on the host; compile inside the Freedesktop SDK offline.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source scripts/lib.sh
source scripts/rust-env.sh
read_app_version
require_commands 'See docs/RUST_TRANSITION.md.' flatpak flatpak-builder python3 rustup
for argument in "$@"; do
  [[ "$argument" == --offline ]] || die "Unknown option: $argument"
done
for dependency in org.freedesktop.Platform//25.08 org.freedesktop.Sdk//25.08; do
  flatpak info "$dependency" >/dev/null 2>&1 || die "Missing $dependency. See docs/RUST_TRANSITION.md."
done
python3 tools/check-source.py
python3 tools/prepare-rust-flatpak.py "$@"
flatpak-builder --user --force-clean --disable-download --disable-rofiles-fuse \
  --state-dir=dist/rust-flatpak-state --repo=dist/flatpak-repo \
  --subject="Jotta Text v$APP_VERSION" \
  dist/build flatpak/io.github.joaojotta.JottaText.json
BUILT_VERSION="$(tr -d '\r\n' < dist/build/files/share/jotta-text/VERSION)"
[[ "$BUILT_VERSION" == "$APP_VERSION" ]] || die "Expected version $APP_VERSION, built $BUILT_VERSION."
BUNDLE="JottaText-$APP_VERSION-$(uname -m).flatpak"
rm -f "dist/$BUNDLE.tmp"
flatpak build-bundle dist/flatpak-repo "dist/$BUNDLE.tmp" io.github.joaojotta.JottaText master
mv -f "dist/$BUNDLE.tmp" "dist/$BUNDLE"
(cd dist && sha256sum "$BUNDLE" > "$BUNDLE.sha256")
printf '\nBuilt: %s/dist/%s\n' "$ROOT" "$BUNDLE"
printf 'Install: flatpak install --user --or-update ./dist/%s\n' "$BUNDLE"
printf 'Run: flatpak run io.github.joaojotta.JottaText\n'
