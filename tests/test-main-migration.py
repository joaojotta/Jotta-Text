#!/usr/bin/env python3
"""First-run migration from the old preview is read-only and preserves buffers."""

import argparse
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--flatpak-build", type=Path)
options = parser.parse_args()
with tempfile.TemporaryDirectory(prefix="jotta-migration-") as name:
    temp = Path(name)
    old = temp / "data/io.github.joaojotta.jottatext.rustpreview"
    old.mkdir(parents=True)
    session = {
        "documents": [
            {
                "name": "Untitled 7",
                "key": None,
                "text": "Recovered unsaved 🦀",
                "dirty": True,
            }
        ],
        "active": 0,
    }
    original = json.dumps(
        {
            "jotta-rust-session-v1": json.dumps(session),
            "jotta-rust-appearance-v1": json.dumps(
                {"line_height": 1.0, "restore_folders": False}
            ),
        }
    )
    (old / "app.ron").write_text(original)
    env = os.environ.copy()
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("WAYLAND_SOCKET", None)
    if options.flatpak_build:
        # Flatpak needs the host XDG_DATA_HOME to find user-installed runtimes.
        # Only the sandboxed editor should see the temporary session directory.
        command = [
            "flatpak",
            "build",
            "--runtime",
            "--readonly",
            "--die-with-parent",
            "--share=ipc",
            "--socket=x11",
            f"--filesystem={temp}",
            f"--env=XDG_DATA_HOME={temp}/data",
            f"--env=XDG_CONFIG_HOME={temp}/config",
            "--env=LIBGL_ALWAYS_SOFTWARE=1",
            "--unset-env=WAYLAND_DISPLAY",
            "--unset-env=WAYLAND_SOCKET",
            str(options.flatpak_build.resolve()),
            "/app/bin/jotta-text",
        ]
    else:
        env.update(
            XDG_DATA_HOME=str(temp / "data"),
            XDG_CONFIG_HOME=str(temp / "config"),
            LIBGL_ALWAYS_SOFTWARE="1",
        )
        command = [str(ROOT / "dist/rust-target/release/jotta-text")]
    child = subprocess.Popen(
        command,
        env=env,
        stdout=subprocess.DEVNULL,
        start_new_session=True,
    )
    try:
        current = temp / "data/io.github.joaojotta.jottatext/app.ron"
        deadline = time.monotonic() + 25
        while time.monotonic() < deadline:
            if current.is_file() and "Recovered unsaved" in current.read_text():
                break
            if child.poll() is not None:
                break
            time.sleep(0.1)
        assert current.is_file() and "Recovered unsaved" in current.read_text(), (
            "Saved buffers were not migrated"
        )
        assert (old / "app.ron").read_text() == original, (
            "Migration modified the old storage"
        )
    finally:
        try:
            os.killpg(child.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        child.wait(timeout=10)
print("PASS: primary identity and read-only recovery/settings migration")
