#!/usr/bin/env python3
"""Package the primary Jotta Text binary, metadata and dependency licenses."""

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parent.parent
VERSION = (ROOT / "VERSION").read_text().strip()
APP_ID = "io.github.joaojotta.JottaText"


def checksum(path):
    with path.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    Path(str(path) + ".sha256").write_text(f"{digest}  {path.name}\n", newline="\n")


def licenses(destination, target=None):
    spec = importlib.util.spec_from_file_location(
        "flatpak_stage", ROOT / "tools/prepare-rust-flatpak.py"
    )
    stage = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(stage)
    host = (
        subprocess.check_output(["rustc", "-vV"], text=True)
        .split("host: ", 1)[1]
        .splitlines()[0]
    )
    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--locked",
                "--offline",
                "--format-version",
                "1",
                "--filter-platform",
                target or host,
            ],
            cwd=ROOT,
            text=True,
        )
    )
    destination.mkdir(parents=True, exist_ok=True)
    for source, name in [
        (ROOT / "LICENSE", "Jotta-Text-GPL-2.0.txt"),
        (ROOT / "profile/assets/NOTICE.md", "ASSETS-NOTICE.md"),
    ]:
        shutil.copy2(source, destination / name)
    shutil.copytree(
        ROOT / "profile/assets/licenses", destination / "assets", dirs_exist_ok=True
    )
    stage.license_notices(metadata["packages"], destination)
    sysroot = Path(
        subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    )
    notices = sysroot / "share/doc/rust"
    if notices.is_dir():
        for path in notices.iterdir():
            if path.name.startswith("COPYRIGHT") or path.name == "licenses":
                stage.copy(path, destination / "rust" / path.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("format", choices=["native", "windows", "web"])
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--destination", type=Path)
    options = parser.parse_args()
    if options.format == "web":
        source = ROOT / "dist/web"
        licenses(source / "licenses", "wasm32-unknown-unknown")
        shutil.copy2(ROOT / "VERSION", source / "VERSION")
        archive = ROOT / f"dist/JottaText-{VERSION}-web.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as output:
            for path in sorted(source.rglob("*")):
                if path.is_file():
                    output.write(path, path.relative_to(source))
        checksum(archive)
        print(f"Packaged {archive.name}")
        return
    windows = options.format == "windows"
    destination = options.destination or ROOT / (
        "dist/JottaText-" + VERSION + "-windows-x64-portable"
        if windows
        else "dist/native"
    )
    if destination.exists():
        shutil.rmtree(destination)
    executable = destination / ("JottaText.exe" if windows else "bin/jotta-text")
    executable.parent.mkdir(parents=True, exist_ok=True)
    binary = options.binary or ROOT / Path(
        os.environ.get("CARGO_TARGET_DIR", "dist/rust-target")
    ) / "release" / ("jotta-text.exe" if windows else "jotta-text")
    shutil.copy2(binary, executable)
    share = destination / "share/jotta-text"
    share.mkdir(parents=True)
    shutil.copytree(ROOT / "dist/formatter", share / "formatter")
    for name in ["VERSION", "Cargo.lock"]:
        shutil.copy2(ROOT / name, share / name)
    licenses(share / "licenses")
    if windows:
        (destination / "user").mkdir()
        (destination / "README.txt").write_text(
            "Jotta Text for Windows 10/11 x64\nRun JottaText.exe. Settings and unsaved recovery stay in user/. Keep this folder when upgrading.\n"
        )
        archive = Path(str(destination) + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as output:
            for path in sorted(destination.rglob("*")):
                if path.is_file():
                    output.write(path, path.relative_to(destination.parent))
            output.writestr(destination.name + "/user/", "")
        checksum(archive)
        print(f"Packaged {archive.name}")
    else:
        for source, target in [
            (
                ROOT / f"flatpak/{APP_ID}.desktop",
                destination / f"share/applications/{APP_ID}.desktop",
            ),
            (
                ROOT / f"flatpak/{APP_ID}.svg",
                destination / f"share/icons/hicolor/scalable/apps/{APP_ID}.svg",
            ),
            (
                ROOT / "profile/assets/app-icons/jotta-text-256.png",
                destination / f"share/icons/hicolor/256x256/apps/{APP_ID}.png",
            ),
        ]:
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, target)
        print(f"Packaged {destination}")


if __name__ == "__main__":
    main()
