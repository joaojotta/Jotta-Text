#!/usr/bin/env python3
"""Verify official v0.8.0 packages contain the primary Rust application."""

import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parent.parent
version = (ROOT / "VERSION").read_text().strip()
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--windows", action="store_true")
parser.add_argument("--appimage", action="store_true")
parser.add_argument("--web", action="store_true")
options = parser.parse_args()
check_all = not (options.windows or options.appimage or options.web)


def verify_checksum(payload):
    with payload.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    checksum = payload.with_name(payload.name + ".sha256")
    assert checksum.read_text().split() == [digest, payload.name], checksum


web = ROOT / f"dist/JottaText-{version}-web.zip"
if options.web or (check_all and web.is_file()):
    verify_checksum(web)
    with zipfile.ZipFile(web) as archive:
        names = archive.namelist()
        assert "pkg/jotta_text_bg.wasm" in names
        assert "pkg/jotta_text.js" in names
        assert "preview.js" in names
        assert "formatter/worker.js" in names
        assert "formatter/emmet.js" in names
        assert "formatter/lib/emmet.js" in names
        assert "formatter/lib/emmet-LICENSE" in names
        assert "formatter/lib/prettier/LICENSE" in names
        assert "licenses/DEPENDENCIES.txt" in names
        assert not any("lite-xl." in name for name in names)
        assert "<title>Jotta Text</title>" in archive.read("index.html").decode()
        assert archive.read("VERSION").decode().strip() == version
if options.windows:
    archive = ROOT / f"dist/JottaText-{version}-windows-x64-portable.zip"
    verify_checksum(archive)
    verify_checksum(ROOT / f"dist/JottaText-{version}-windows-x64-setup.exe")
    with tempfile.TemporaryDirectory() as name, zipfile.ZipFile(archive) as package:
        package.extractall(name)
        folder = Path(name) / f"JottaText-{version}-windows-x64-portable"
        result = subprocess.check_output(
            [str(folder / "JottaText.exe"), "--version"], text=True
        )
        assert result.strip() == f"Jotta Text {version}"
        assert (folder / "user").is_dir()
        assert (folder / "share/jotta-text/licenses/DEPENDENCIES.txt").is_file()
        assert not any(folder.rglob("lite-xl.exe"))
        assert (folder / "share/jotta-text/formatter/node.exe").is_file()
        assert (folder / "share/jotta-text/formatter/lib/emmet.js").is_file()
if options.appimage:
    package = ROOT / f"dist/JottaText-{version}-x86_64.AppImage"
    verify_checksum(package)
    result = subprocess.check_output(
        [str(package), "--appimage-extract-and-run", "--version"], text=True
    )
    assert result.strip() == f"Jotta Text {version}", result
if check_all:
    for path in ROOT.glob(f"dist/JottaText-{version}-*.sha256"):
        if path.with_suffix("") != web:
            verify_checksum(path.with_suffix(""))
print("PASS: official package names, engine identity, licenses and checksums")
