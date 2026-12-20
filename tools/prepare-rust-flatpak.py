#!/usr/bin/env python3
"""Stage the Rust sources, pinned compiler, vendored crates and license notices."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parent.parent
STAGE = ROOT / 'dist/rust-flatpak-stage'
APP_ID = 'io.github.joaojotta.JottaText'


def copy(source, destination):
    destination.parent.mkdir(parents=True, exist_ok=True)
    if source.is_dir():
        shutil.copytree(source, destination, dirs_exist_ok=True)
    else:
        shutil.copy2(source, destination)


def license_notices(packages, destination):
    lines = ['Jotta Text: dependency license notices', '']
    for package in sorted(packages, key=lambda item: (item['name'], item['version'])):
        if not package.get('source'):
            continue
        name = f"{package['name']}-{package['version']}"
        lines.append(f"{name}: {package.get('license') or 'See included license files'}")
        source = Path(package['manifest_path']).parent
        for path in source.rglob('*'):
            if path.is_file() and path.name.upper().startswith(('LICENSE', 'LICENCE', 'COPYING', 'NOTICE', 'UNLICENSE')):
                copy(path, destination / 'dependencies' / name / path.relative_to(source))
        if package.get('license_file'):
            path = source / package['license_file']
            if path.is_file():
                copy(path, destination / 'dependencies' / name / path.name)
    (destination / 'DEPENDENCIES.txt').write_text('\n'.join(lines) + '\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--offline', action='store_true')
    options = parser.parse_args()
    version = (ROOT / 'VERSION').read_text().strip()
    toolchain_version = tomllib.loads((ROOT / 'rust-toolchain.toml').read_text())['toolchain']['channel']
    # Use the official rustup compiler, whose host ABI also works in the SDK.
    # A distro compiler may require a newer host glibc than the runtime provides.
    rustc = Path(subprocess.check_output(['rustup', 'which', '--toolchain', toolchain_version, 'rustc'], text=True).strip())
    details = subprocess.check_output([str(rustc), '-vV'], text=True)
    host = re.search(r'^host: (.+)$', details, re.MULTILINE).group(1)
    if not host.endswith('-unknown-linux-gnu'):
        raise SystemExit('Build the Flatpak on a GNU/Linux host with the official pinned rustup toolchain.')
    sysroot = Path(subprocess.check_output([str(rustc), '--print', 'sysroot'], text=True).strip())
    cargo = sysroot / 'bin/cargo'
    if not re.search(rf'^release: {re.escape(toolchain_version)}$', details, re.MULTILINE):
        raise SystemExit('The compiler version does not match rust-toolchain.toml')
    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True)
    subprocess.run(['python3', str(ROOT / 'tools/prepare-formatter.py'), str(STAGE / 'formatter'), *(['--offline'] if options.offline else [])], check=True)
    for name in ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'VERSION', 'rust', 'fonts']:
        copy(ROOT / name, STAGE / name)
    for name in ['profile/assets/fonts/jotta-icons.ttf', 'profile/assets/fonts/rubik-latin-600-normal.ttf',
                 'profile/assets/fonts/rubik-latin-ext-600-normal.ttf', 'profile/assets/app-icons/jotta-text-256.png']:
        copy(ROOT / name, STAGE / name)
    for name in [f'flatpak/{APP_ID}.desktop', 'flatpak/io.github.joaojotta.JottaText.svg', 'scripts/install-rust-flatpak.sh']:
        copy(ROOT / name, STAGE / name)
    date = re.search(rf'^## Jotta Text v{re.escape(version)} — (\d{{4}}-\d{{2}}-\d{{2}})$',
                     (ROOT / 'CHANGELOG.md').read_text(), re.MULTILINE)
    if not date:
        raise SystemExit(f'Add a dated changelog entry for v{version} before packaging')
    metadata = (ROOT / f'flatpak/{APP_ID}.metainfo.xml.in').read_text()
    (STAGE / f'flatpak/{APP_ID}.metainfo.xml').write_text(metadata.replace('@VERSION@', version).replace('@DATE@', date[1]))
    offline = ['--offline'] if options.offline else []
    subprocess.run([str(cargo), 'vendor', '--quiet', '--locked', '--versioned-dirs', *offline, str(STAGE / 'vendor')],
                   cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
    config = STAGE / '.cargo/config.toml'
    config.parent.mkdir()
    config.write_text('[source.crates-io]\nreplace-with = "vendored-sources"\n'
                      '[source.vendored-sources]\ndirectory = "vendor"\n[net]\noffline = true\n')
    print('Staging pinned Rust compiler for offline SDK compilation...', flush=True)
    shutil.copytree(sysroot, STAGE / 'toolchain',
                    ignore=shutil.ignore_patterns('wasm32-unknown-unknown', 'clippy-driver', 'cargo-clippy', 'rustfmt', 'cargo-fmt'))
    licenses = STAGE / 'licenses'
    copy(ROOT / 'LICENSE', licenses / 'Jotta-Text-GPL-2.0.txt')
    copy(ROOT / 'profile/assets/licenses/JetBrainsMono-OFL.txt', licenses / 'JetBrainsMono-OFL.txt')
    for name in ['Rubik-OFL.txt', 'Jotta-Edit-GPL-2.0-or-later.txt', 'Jotta-Edit-third-party-notices.md']:
        copy(ROOT / 'profile/assets/licenses' / name, licenses / name)
    copy(ROOT / 'profile/assets/NOTICE.md', licenses / 'ASSETS-NOTICE.md')
    for path in (sysroot / 'share/doc/rust').iterdir():
        if path.name.startswith('COPYRIGHT') or path.name == 'licenses':
            copy(path, licenses / 'rust' / path.name)
    metadata = subprocess.check_output([str(cargo), 'metadata', '--locked', '--offline', '--format-version', '1',
                                        '--filter-platform', host], cwd=ROOT, text=True)
    license_notices(json.loads(metadata)['packages'], licenses)
    print(f'Staged Jotta Text v{version} for {host}: {STAGE.relative_to(ROOT)}')


if __name__ == '__main__':
    main()
