#!/usr/bin/env python3
"""Fail early when a source checkout is incomplete or contains broken gitlinks."""
import argparse
from pathlib import Path
import subprocess
import re

ROOT=Path(__file__).resolve().parent.parent
REQUIRED=(
    '.gitattributes', 'VERSION', 'tools/lite-xl.patch', 'tools/lite-xl-files.json',
    'tools/dependencies.lock.json', 'tools/github-cli.lock.json',
    'tools/github-trial.mjs', 'tools/github-setup.mjs', 'tools/lua-LICENSE.txt',
    'profile/init.lua', 'profile/litefront/session.lua',
    'profile/litefront/completion_context.lua',
    'icons/icon.svg', 'fonts/Rubik-VariableFont_wght.ttf',
    'fonts/JetBrainsMono-VariableFont_wght.ttf',
    'vendor/litefront/tooling/package.json',
    'vendor/litefront/tooling/package-lock.json',
    'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', '.cargo/config.toml',
    'rust/core/Cargo.toml', 'rust/core/src/lib.rs',
    'rust/app/Cargo.toml', 'rust/app/src/lib.rs', 'rust/app/src/main.rs',
    'rust/app/src/browser.js',
    'rust/app/src/theme.rs', 'rust/app/src/syntax.rs', 'rust/app/src/app/workbench.rs',
    'rust/app/src/fonts.rs', 'rust/app/src/app/workbench/about.rs',
    'rust/app/src/color_swatches.rs',
    'rust/app/src/migration.rs','rust/app/src/app/dialogs.rs',
    'rust/app/src/formatter.rs', 'rust/app/src/preview.rs',
    'rust/app/src/project_search.rs', 'rust/app/src/app/workbench/project_search.rs',
    'tests/rust-web-browser.mjs', 'tests/test-rust-web.mjs', 'tests/test-rust-project-search.mjs',
    'rust/app/src/app/workbench/search.rs', 'tools/preview.mjs',
    'rust/formatter/core.js', 'rust/formatter/run.mjs', 'rust/formatter/worker.js',
    'rust/formatter/emmet.js', 'rust/app/src/app/workbench/completion.rs',
    'rust/app/assets/completions.json', 'tools/export-completions.cjs',
    'tools/prepare-formatter.py',
    'tools/package-rust.py','tests/test-main-migration.py','tests/test-main-packages.py',
    'rust/app/src/app/workbench/settings.rs', 'rust/app/assets/workbench.json',
    'tools/export-rust-visuals.py',
    'rust/web/index.html', 'rust/web/preview.js', 'tests/test-rust-preview-web.mjs',
    'flatpak/io.github.joaojotta.JottaText.json',
    'flatpak/io.github.joaojotta.JottaText.desktop',
    'flatpak/io.github.joaojotta.JottaText.metainfo.xml.in',
    'scripts/build-rust-flatpak.sh', 'scripts/install-rust-flatpak.sh',
    'tools/prepare-rust-flatpak.py', 'profile/assets/licenses/JetBrainsMono-OFL.txt',
)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root',type=Path,default=ROOT)
    root=parser.parse_args().root.resolve()
    errors=[f'Missing source file: {name}' for name in REQUIRED if not (root/name).is_file()]
    if (root/'Cargo.toml').is_file() and (root/'VERSION').is_file():
        version=(root/'VERSION').read_text().strip()
        manifest=(root/'Cargo.toml').read_text()
        package=manifest.split('[workspace.package]',1)[-1].split('[',1)[0]
        match=re.search(r'^version\s*=\s*"([^"]+)"',package,re.MULTILINE)
        if not match or match[1]!=version:
            errors.append('Rust workspace version must match VERSION')
    if (root/'.git').exists():
        configured=set()
        if (root/'.gitmodules').is_file():
            result=subprocess.run(['git','config','-f',str(root/'.gitmodules'),'--get-regexp',r'^submodule\..*\.path$'],capture_output=True,text=True)
            configured={line.split(None,1)[1] for line in result.stdout.splitlines() if len(line.split(None,1))==2}
        result=subprocess.run(['git','-C',str(root),'ls-files','--stage','-z'],capture_output=True,text=True,check=True)
        for entry in result.stdout.split('\0'):
            if entry.startswith('160000 '):
                name=entry.split('\t',1)[1]
                if name not in configured:errors.append(f'Unconfigured nested repository: {name}. Remove its Git index entry; keep its local files.')
    if errors:
        raise SystemExit('\n'.join(errors)+'\nCommit the complete project source before running the builds.')
    print('PASS: required source files and repository layout')

if __name__=='__main__':
    main()
