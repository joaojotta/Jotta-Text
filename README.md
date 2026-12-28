<p align="center">
  <img src="profile/assets/app-icons/jotta-text-256.png" width="96" height="96" alt="Jotta Text icon">
</p>

<h1 align="center">Jotta Text</h1>

<p align="center">
  <a href="CHANGELOG.md"><img src="docs/version.svg" alt="Version 0.8.2"></a>
</p>

<p align="center">
  A focused editor for code, Markdown and web projects.<br>
  <strong>Linux · Windows · Web</strong>
</p>

## Build and run

The desktop and browser editions share the same Rust editing core. The official
Flatpak ID is `io.github.joaojotta.JottaText` and the executable is `jotta-text`.

The project pins Rust 1.92.0. Linux builds need a C linker, pkg-config and
X11/Wayland development headers.
Builds also need Node.js/npm to fetch the locked formatter libraries. Desktop
packages include their own Node runtime; users do not need to install it.

```bash
bash scripts/build-native.sh
./dist/native/bin/jotta-text
```

Build and install the main Flatpak:

```bash
bash scripts/build-flatpak.sh
flatpak install --user --or-update ./dist/JottaText-0.8.2-x86_64.flatpak
flatpak run io.github.joaojotta.JottaText
```

For local packaging, see [BUILD_UBUNTU.md](BUILD_UBUNTU.md) and
[BUILD_WINDOWS.md](BUILD_WINDOWS.md). The [GitHub Actions build guide](PUBLISHING.md)
explains how to get the Flatpak, AppImage, Windows installer and portable ZIP,
and web ZIP from a workflow run. See the [migration guide](docs/RUST_TRANSITION.md)
for feature coverage.

## Editing and appearance

- Unicode editing, selections, clipboard, undo/redo and atomic desktop saves.
- Files open in rightmost tabs; reopening a file focuses its existing buffer.
- Double-click empty space on the tab bar to open a new untitled file.
- Quit without a save prompt. On restart, Jotta Text restores your open tabs,
  including untitled files and unsaved edits, without changing files on disk.
- Project explorer, basic syntax colors, find/replace, outline and minimap.
- Search Project from the magnifying glass in the sidebar, Tools menu or
  Ctrl+Shift+F. Open a folder, type a query and click a match to jump to it.
  Search includes unsaved edits in project files. Use Aa for case sensitivity
  and .* for regular expressions.
- Original Rubik/JetBrains Mono fonts, icons, dark/light themes and color schemes.
- Ctrl+scroll over the editor and Ctrl++ / Ctrl+- resize code text; Ctrl+= also
  zooms in. The interface stays the same size, and the code size is saved.
- Draggable/resizable Preferences, system font selection, editable theme colors,
  line spacing, optional column guide and inline CSS color squares.
- Closing an individual tab with unsaved edits still asks whether to save.
- Type to see local completions or press Ctrl+Space. Use ↑/↓ to select,
  Tab or Enter to accept, and Escape to dismiss. Adjust the trigger length
  under Preferences → Language Servers.
- In HTML, type `!` and press Tab for a starter page. Tab moves through
  the language, title and body. Emmet also expands abbreviations such as
  `ul>li.item$*3` in HTML or JSX and `m10` in CSS. For an untitled file, choose
  the language in the status bar first.
- Undo and redo restore the caret and selection for each edit and tab.
- Bundled Prettier formatting from the toolbar or Ctrl+Alt+Shift+F, with
  progress/cancel and a single undo step. Formatting uses unsaved text.
- A compact VS Code-style Find/Replace widget at the editor’s top right,
  with live highlights for every match,
  next/previous navigation, case/regex options and Replace All.
- Web Live Preview from the sidebar, Tools menu or Ctrl+Alt+P, with live
  updates from unsaved HTML, CSS and JavaScript. Ctrl+Alt+Shift+P stops it.

Desktop preview opens your default browser using a local server and also reloads
when project files change on disk. Open an HTML file or a site folder; from CSS
or JavaScript, the folder's index page is used. Preview never saves your buffers.
Native PHP preview runs saved files with an installed `php-cgi` (or
`LITEFRONT_PHP_CGI`); PHP is not bundled in the Flatpak or supported in the browser.

Opening files currently has a 2 MiB per-file limit. Language servers, GitHub sync,
Markdown previews, media views and translations are still being
migrated; their saved preferences do not imply those integrations are active.
The current editor lays out the active document in full, so Rust alone is not
a claim of large-file performance.

## Browser edition

```bash
cargo install wasm-bindgen-cli --version 0.2.130 --locked
bash scripts/build-web.sh
python3 -m http.server 8080 --directory dist/web
```

Open `http://localhost:8080`. WebGL2 is required. File imports and downloads use
browser APIs; recovery stays in localStorage. Serve the whole `dist/web` folder.
Web Preview opens beside the editor in a sandboxed, resizable panel. Use Open
Folder (Ctrl+Shift+O) to import relative styles, scripts, images and fonts. Imported
assets and saved downloads are cached in IndexedDB for preview after reload;
clearing site data removes that cache. This is a static preview, without a build
tool or server-side runtime. Downloads leave the original device files unchanged.

## Checks

```bash
bash scripts/check-rust.sh
python3 tests/test-rust-flatpak.py --gui
```

The first main-version run imports settings and recovery from the former Rust
Preview when no main-version state exists. Source data is left unchanged.
C/Lua recovery is kept in its original directory; its Lua session format is
not imported. The C/Lua source and explicitly named `build-legacy-*.sh` recipes
remain available for reference and do not produce the main release artifacts.

GPL-2.0-or-later. Interface inspired by Jotta Edit; original C/Lua editor based
on Lite XL. Font and dependency notices are included in packaged builds.
