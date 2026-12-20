#!/usr/bin/env python3
"""Stage the locked Prettier engine shared by the Rust desktop and web apps."""
import argparse
import importlib.util
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parent.parent


def stage(destination, target="linux", offline=True):
    spec = importlib.util.spec_from_file_location("dependencies", ROOT / "tools/fetch-dependencies.py")
    dependencies = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(dependencies)
    dependencies.install_node_modules(offline)
    if target != "web":
        dependencies.fetch_node_runtime(target, offline)
    if destination.exists():
        shutil.rmtree(destination)
    destination.mkdir(parents=True)
    for path in (ROOT / "rust/formatter").iterdir():
        shutil.copy2(path, destination / path.name)
    modules = ROOT / "vendor/litefront/tooling/node_modules"
    prettier = destination / "lib/prettier"
    (prettier / "plugins").mkdir(parents=True)
    for name in ["standalone.mjs", "LICENSE", "THIRD-PARTY-NOTICES.md"]:
        shutil.copy2(modules / "prettier" / name, prettier / name.replace(".mjs", ".js"))
    for name in ["babel", "estree", "typescript", "html", "postcss", "markdown", "yaml"]:
        shutil.copy2(modules / f"prettier/plugins/{name}.mjs", prettier / f"plugins/{name}.js")
    shutil.copy2(modules / "@prettier/plugin-php/standalone.js", destination / "lib/php.js")
    shutil.copy2(modules / "@prettier/plugin-php/LICENSE", destination / "lib/php-LICENSE")
    (destination / "package.json").write_text('{"type":"module","private":true}\n')
    if target != "web":
        shutil.copy2(ROOT / "tools/preview.mjs", destination / "preview.mjs")
        runtime = ROOT / "vendor/litefront" / ("node-windows" if target == "windows" else "node")
        shutil.copy2(runtime / ("node.exe" if target == "windows" else "node"), destination / ("node.exe" if target == "windows" else "node"))
        shutil.copy2(runtime / "LICENSE", destination / "NODE-LICENSE")
    print(f"Staged bundled formatter: {destination}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--target", choices=["linux", "windows", "web"], default="linux")
    parser.add_argument("--offline", action="store_true")
    options = parser.parse_args()
    stage(options.destination, options.target, options.offline)
