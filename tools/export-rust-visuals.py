#!/usr/bin/env python3
"""Export the v0.7.2 visual definitions for the shared Rust workbench."""

import json
import argparse
from pathlib import Path
import re
import struct

ROOT = Path(__file__).resolve().parent.parent
DEST = ROOT / "rust/app/assets/workbench.json"


def tables(name, text=None):
    text = text if text is not None else (ROOT / "profile/litefront" / name).read_text()
    result = {}
    for key, body in re.findall(r'\["([^"]+)"\]=(\{[^{}]+\})', text):
        fields = {}
        for field, value in re.findall(r'\["([^"]+)"\]=("[^"]*"|true|false)', body):
            fields[field] = json.loads(value)
        result[key] = fields
    return result


def font_scale(path):
    data = path.read_bytes()
    offsets = {}
    for index in range(struct.unpack_from(">H", data, 4)[0]):
        tag, _, offset, _ = struct.unpack_from(">4sIII", data, 12 + index * 16)
        offsets[tag] = offset
    units = struct.unpack_from(">H", data, offsets[b"head"] + 18)[0]
    ascent, descent = struct.unpack_from(">hh", data, offsets[b"hhea"] + 4)
    return (ascent - descent) / units


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    options = parser.parse_args()
    icons = {
        name: int(code)
        for name, code in re.findall(
            r'\["([^"]+)"\]=utf8.char\((\d+)\)',
            (ROOT / "profile/litefront/icon-map.lua").read_text(),
        )
    }
    icons_text = (ROOT / "profile/litefront/icon-palettes.lua").read_text()
    dark, light = icons_text.split('["light"]={', 1)
    result = {
        "palettes": tables("palettes.lua"),
        "interfaces": tables("interface-palettes.lua"),
        "file_colors": {"dark": tables("", dark), "light": tables("", light)},
        "icons": icons,
        "font_scale": {
            "ui": font_scale(ROOT / "fonts/Rubik-VariableFont_wght.ttf"),
            "code": font_scale(ROOT / "fonts/JetBrainsMono-VariableFont_wght.ttf"),
            "icons": font_scale(ROOT / "profile/assets/fonts/jotta-icons.ttf"),
        },
    }
    text = json.dumps(result, indent=2, ensure_ascii=False) + "\n"
    if options.check:
        if not DEST.is_file() or DEST.read_text() != text:
            raise SystemExit(
                "Rust visuals are stale; run python3 tools/export-rust-visuals.py"
            )
    else:
        DEST.parent.mkdir(parents=True, exist_ok=True)
        DEST.write_text(text)
    print(
        f"Exported {len(result['palettes'])} palettes and {len(icons)} original icons"
    )


if __name__ == "__main__":
    main()
