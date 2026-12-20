#!/usr/bin/env bash
# Runs inside the SDK, with only the staged source tree available.
set -euo pipefail
app_id=io.github.joaojotta.JottaText
install -Dm755 target/release/jotta-text /app/bin/jotta-text
install -Dm644 "flatpak/$app_id.desktop" "/app/share/applications/$app_id.desktop"
install -Dm644 flatpak/io.github.joaojotta.JottaText.svg "/app/share/icons/hicolor/scalable/apps/$app_id.svg"
install -Dm644 "flatpak/$app_id.metainfo.xml" "/app/share/metainfo/$app_id.metainfo.xml"
install -Dm644 VERSION /app/share/jotta-text/VERSION
install -Dm644 Cargo.lock /app/share/jotta-text/Cargo.lock
cp -a licenses /app/share/jotta-text/licenses
cp -a formatter /app/share/jotta-text/formatter
/app/bin/jotta-text --version
