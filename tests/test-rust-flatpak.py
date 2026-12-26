#!/usr/bin/env python3
"""Verify the Rust Flatpak's metadata, runtime ABI, licenses and optional real GUI."""
import argparse
import configparser
import hashlib
import json
import os
from pathlib import Path
import platform
import signal
import subprocess
import tempfile
import time
import tomllib
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
APP_ID = 'io.github.joaojotta.JottaText'
version = (ROOT / 'VERSION').read_text().strip()
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--flatpak-build', type=Path, default=ROOT / 'dist/build')
parser.add_argument('--bundle', type=Path, default=ROOT / f'dist/JottaText-{version}-{platform.machine()}.flatpak')
parser.add_argument('--gui', action='store_true', help='Launch a real window; use xvfb-run on headless CI')
options = parser.parse_args()
build = options.flatpak_build.resolve()
bundle = options.bundle.resolve()
metadata = configparser.ConfigParser()
metadata.read(build / 'metadata')
assert metadata['Application']['name'] == APP_ID
assert metadata['Application']['command'] == 'jotta-text'
assert metadata['Application']['runtime'].startswith('org.freedesktop.Platform/')
assert 'network' in metadata['Context']['shared'].split(';')
files = build / 'files'
share = files / 'share/jotta-text'
assert (share / 'VERSION').read_text().strip() == version
assert (share / 'Cargo.lock').read_bytes() == (ROOT / 'Cargo.lock').read_bytes()
assert (share / 'formatter/node').is_file()
assert (share / 'formatter/preview.mjs').read_bytes() == (ROOT / 'tools/preview.mjs').read_bytes()
assert (share / 'formatter/NODE-LICENSE').is_file()
assert (share / 'formatter/lib/emmet-LICENSE').is_file()
invocation = ['flatpak', 'build', '--runtime', '--readonly', '--nofilesystem=host', str(build)]
expanded = subprocess.run([*invocation, '/app/share/jotta-text/formatter/node',
                           '/app/share/jotta-text/formatter/run.mjs'],
                          input=json.dumps({'emmet':True, 'line':'ul>li*2', 'syntax':'html',
                                            'indent':'  ', 'newline':'\n'})+'\n',
                          check=True, capture_output=True, text=True, timeout=30)
assert json.loads(expanded.stdout)['text'] == '<ul>\n  <li></li>\n  <li></li>\n</ul>'
assert (share / 'formatter/lib/prettier/LICENSE').is_file()
desktop = (files / f'share/applications/{APP_ID}.desktop').read_text()
assert 'Name=Jotta Text' in desktop.splitlines()
assert 'Exec=jotta-text %F' in desktop
assert f'Icon={APP_ID}' in desktop and f'StartupWMClass={APP_ID}' in desktop
assert (files / f'share/icons/hicolor/scalable/apps/{APP_ID}.svg').is_file()
appstream = ET.parse(files / f'share/metainfo/{APP_ID}.metainfo.xml').getroot()
assert appstream.findtext('id') == APP_ID
assert appstream.findtext('name') == 'Jotta Text'
assert appstream.findtext('launchable') == f'{APP_ID}.desktop'
assert appstream.find('releases/release').attrib['version'] == version
licenses = share / 'licenses'
assert 'GNU GENERAL PUBLIC LICENSE' in (licenses / 'Jotta-Text-GPL-2.0.txt').read_text()
assert 'JetBrains Mono Project Authors' in (licenses / 'JetBrainsMono-OFL.txt').read_text()
assert (licenses / 'rust/COPYRIGHT-library.html').is_file()
notices = (licenses / 'DEPENDENCIES.txt').read_text()
for package in tomllib.loads((ROOT / 'Cargo.lock').read_text())['package']:
    if package['name'] in ('eframe', 'egui', 'ropey', 'rfd'):
        assert f"{package['name']}-{package['version']}" in notices
assert any((licenses / 'dependencies').rglob('LICENSE*'))
assert not (files / 'share/lite-xl').exists(), 'The Rust package contains the legacy editor'
assert not (files / 'toolchain').exists(), 'The compiler was shipped in the application'
assert not (files / 'vendor').exists(), 'Build-only crate sources were shipped in the application'
with bundle.open('rb') as stream:
    digest = hashlib.file_digest(stream, 'sha256').hexdigest()
checksum = Path(str(bundle) + '.sha256').read_text().split()
assert checksum == [digest, bundle.name], 'Bundle checksum or portable filename mismatch'

result = subprocess.run([*invocation, '/app/bin/jotta-text', '--version'], check=True,
                        capture_output=True, text=True, timeout=30)
assert result.stdout.strip() == f'Jotta Text {version}', result
result = subprocess.run([*invocation, 'ldd', '/app/bin/jotta-text'], check=True,
                        capture_output=True, text=True, timeout=30)
assert 'not found' not in result.stdout, result.stdout
formatted = subprocess.run([*invocation, '/app/share/jotta-text/formatter/node',
                           '/app/share/jotta-text/formatter/run.mjs'],
                          input=json.dumps({'source':'const answer=42','parser':'babel','tabWidth':2,'useTabs':False})+'\n',
                          check=True, capture_output=True, text=True, timeout=30)
assert formatted.stdout == 'const answer = 42;\n', formatted
print('PASS: Rust Flatpak identity, launcher, metadata, notices, checksum and Platform runtime linkage')

if options.gui:
    diagnostics = ROOT / 'dist/test-results/rust-flatpak'
    diagnostics.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='Jotta Rust Flatpak test ') as directory:
        temp = Path(directory)
        fixture = temp / 'unicode sample.txt'
        original = 'Olá Rust Flatpak\n'
        fixture.write_text(original)
        state = temp / 'state'
        state.mkdir()
        command = ['flatpak', 'build', '--runtime', '--readonly', '--die-with-parent', '--nofilesystem=host',
                   '--share=ipc', '--socket=x11', '--unset-env=WAYLAND_DISPLAY', '--unset-env=WAYLAND_SOCKET',
                   '--env=LIBGL_ALWAYS_SOFTWARE=1', '--env=GALLIUM_DRIVER=llvmpipe',
                   f'--filesystem={temp}', f'--env=XDG_DATA_HOME={state}', f'--env=XDG_CONFIG_HOME={temp}/config',
                   f'--env=XDG_CACHE_HOME={temp}/cache', str(build), '/app/bin/jotta-text', str(fixture)]
        with (diagnostics / 'stdout.log').open('wb') as stdout, (diagnostics / 'stderr.log').open('wb') as stderr:
            child = subprocess.Popen(command, stdout=stdout, stderr=stderr, start_new_session=True)
            recovered = False
            try:
                deadline = time.monotonic() + 30
                while time.monotonic() < deadline:
                    for snapshot in state.rglob('app.ron'):
                        if 'jotta-rust-session-v1' in snapshot.read_text() and original.strip() in snapshot.read_text():
                            recovered = True
                            break
                    if recovered or child.poll() is not None:
                        break
                    time.sleep(.1)
            finally:
                try:
                    os.killpg(child.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                try:
                    child.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(child.pid, signal.SIGKILL)
                    child.wait(timeout=10)
        report = (diagnostics / 'stderr.log').read_text(errors='replace')
        assert recovered, f'The Platform runtime could not open the editor and persist the file: {report}'
        assert fixture.read_text() == original, 'Preview modified the source file during the test'
        assert (state / APP_ID.lower() / 'app.ron').is_file(), 'Recovery used the wrong app identity'
    print('PASS: real Rust Flatpak window, software GL, file opening and isolated recovery')
