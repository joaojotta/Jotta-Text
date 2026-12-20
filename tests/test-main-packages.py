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
options = parser.parse_args()
web=ROOT/f'dist/JottaText-{version}-web.zip'
if web.is_file():
    with zipfile.ZipFile(web)as archive:
        names=archive.namelist()
        assert 'pkg/jotta_text_bg.wasm' in names
        assert 'preview.js' in names
        assert 'formatter/worker.js' in names
        assert 'formatter/lib/prettier/LICENSE' in names
        assert 'licenses/DEPENDENCIES.txt' in names
        assert not any('lite-xl.' in name for name in names)
        assert '<title>Jotta Text</title>' in archive.read('index.html').decode()
if options.windows:
    archive = ROOT / f"dist/JottaText-{version}-windows-x64-portable.zip"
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
    assert (ROOT / f"dist/JottaText-{version}-windows-x64-setup.exe").is_file()
if options.appimage:
    package = ROOT / f"dist/JottaText-{version}-x86_64.AppImage"
    result = subprocess.check_output(
        [str(package), "--appimage-extract-and-run", "--version"], text=True
    )
    assert result.strip() == f"Jotta Text {version}", result
for path in ROOT.glob(f"dist/JottaText-{version}-*.sha256"):
    fields = path.read_text().split()
    payload = path.with_name(fields[1])
    if not payload.is_file():
        continue
    with payload.open("rb") as stream:
        assert hashlib.file_digest(stream, "sha256").hexdigest() == fields[0]
print("PASS: official package names, engine identity, licenses and checksums")
