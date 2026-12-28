# v0.8.2 migration and feature status

Rust is now the primary implementation of **Jotta Text v0.8.2** for desktop and
web. The Flatpak ID is `io.github.joaojotta.JottaText`, the binary is `jotta-text`,
and package names have no Preview/Rust suffix. Standard build entry points and
release CI build Rust on every platform.

```bash
bash scripts/build-native.sh
bash scripts/build-flatpak.sh
bash scripts/build-appimage.sh
bash scripts/build-web.sh
# On Windows with MSVC and NSIS:
bash scripts/build-windows.sh
```

The browser output is `dist/web`, packaged as `JottaText-0.8.2-web.zip`.
The Flatpak is `dist/JottaText-0.8.2-x86_64.flatpak`, built inside the Freedesktop
25.08 SDK. Build scripts accept `--offline` after dependencies are cached.
Rust-specific script names remain as developer-compatible aliases.

## Existing data

The primary application imports the former Rust Preview's settings and unsaved
recovery only when no corresponding main-version state exists. The old source
files are read-only and left intact. Native data uses eframe's main app ID;
Flatpak data is under `~/.var/app/io.github.joaojotta.JottaText/`. Windows portable
packages keep `user/app.ron`, while installed packages use the main app ID in
APPDATA. Browser storage keys stay unchanged for recovery compatibility.

The official Flatpak updates the old C/Lua package under its existing ID. Lua
sessions are not parsed or imported; their config/recovery files remain in
`config/litefront`. The former separate Preview installation can be removed after
verifying the new app, without deleting its data. Close running versions before
updating. Build recipes beginning `build-legacy-` are for the former C/Lua engine
and are not published as main-version artifacts.

## What works

- Search Project (Ctrl+Shift+F or the sidebar magnifying glass) searches the
  opened folder, including nested files and unsaved edits. The browser uses
  the imported folder. Click a result to open its tab and select the match.
  Aa toggles case sensitivity and .* enables regular expressions. Search runs
  as you type. Press Enter to refresh changes on disk. Search follows the
  Explorer's hidden file setting and skips binary and unreadable files.
  It shows up to 2,000 matches within the 10,000-entry project limit and uses
  the editor's 2 MiB limit for files read from storage.
- Web Live Preview (Ctrl+Alt+P, sidebar icon or Tools menu), stopped with
  Ctrl+Alt+Shift+P. Desktop starts the bundled local server in the default browser.
  HTML/CSS/JavaScript buffers update while typing or undoing, without writing the
  source files; saved project changes also trigger reload. An HTML file uses its
  containing folder or selected project; other languages use the project's index.
  Untitled HTML can be previewed, with a selected project supplying relative assets.
  PHP executes saved files only with an installed native `php-cgi` or
  `LITEFRONT_PHP_CGI`. PHP is not bundled in Flatpak or web builds.
- Browser Web Preview opens in a resizable sandbox beside the editor. Open Folder
  (Ctrl+Shift+O) imports the project explorer and relative CSS/scripts/images/fonts;
  source files remain unchanged. IndexedDB caches imported assets and saved
  downloads for reload. Local links and static fetch requests use that cache;
  scripts run without access to the editor's recovery storage. This static preview
  does not run build tools, server-side code or resolve module dependency graphs.
- Bundled Prettier formatting (Ctrl+Alt+Shift+F or the formatter icon) for
  JavaScript/JSX, TypeScript/TSX, JSON, HTML/Vue, CSS/SCSS/Less, Markdown, YAML
  and PHP. It formats the buffer without saving, preserves BOM/line endings
  and indentation settings, and undoes in one step. Cancel from the status
  bar, Tools menu or Ctrl+Alt+Shift+X. Changed or closed buffers reject late results.
- Find/Replace uses a compact, nonmodal widget at the editor’s top right and live match
  highlights. Enter/Shift+Enter or F3/Shift+F3 move between results; Aa and .*
  toggle case and regex matching. Replace and Replace All form one undo step.
  Regex replacements support $1 and ${name} captures.

- Editing UTF-8 text, selections, copy/paste, multiline input and basic undo/redo.
- New files, opening multiple files, switching tabs and closing with a dirty-file
  confirmation. Existing files are focused without overwriting their unsaved
  contents; new tabs append on the right and the selected tab scrolls into view.
- Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+W, Ctrl+Z and Ctrl+Shift+Z/Ctrl+Y
  (Command on macOS).
- Ctrl++ / Ctrl+= and Ctrl+- resize the editor font. Ctrl+scroll over the
  editor also zooms code text. Menus, tabs, sidebars and dialogs keep their
  existing size; the chosen code size is saved in Preferences.
- Desktop file dialogs and atomic saves that preserve existing permissions.
  UTF-8 content, BOM and existing line endings are preserved during file IO.
- Browser file imports and Save downloads. Imported project files use their
  relative paths; a standalone filename matches a unique project entry where
  available. Importing an already-open identity focuses that buffer. Downloads do
  not grant ongoing access to the source file on the device.
- Closing the window or choosing File → Quit keeps all open tabs without a save
  prompt. Recovery records tab order, active file and unsaved content, including
  untitled drafts, every two seconds and at shutdown. Undo history and cursor
  positions are not yet recovered. Native recovery is under eframe's Jotta Text
  app-data directory. Browser recovery uses `jotta-rust-session-v1` in localStorage.
- JetBrains Mono from the existing project fonts.
- The v0.7.2 workbench layout, with its original Rubik interface font, icon font,
  menu bar, action rail, explorer, tabs, status bar and Preferences layout.
  Original dark/light colors and 21 editor/UI palettes are shared through
  `tools/export-rust-visuals.py`; `scripts/check-rust.sh` checks that export.
- Desktop system fonts for both the interface and editor, under Preferences →
  Settings → Editor. Font lists are searchable; changes preview before Apply
  and persist across launches. Installed TTF/OTF fonts and faces in TTC/OTC
  collections are discovered in the background. Flatpak includes host system
  and user fonts through `/run/host/fonts`, `/run/host/local-fonts` and
  `/run/host/user-fonts`, as described in the
  [Flatpak desktop integration guide](https://docs.flatpak.org/en/latest/desktop-integration.html#fonts).
  Missing or unsupported fonts fall back to the bundled fonts. The browser
  continues to use bundled fonts.
- The original About card, with the icon, version badge, platform, typography
  credits and Copy Details button. Engine details identify the Rust build.
- Basic syntax colors, line numbers, current-line highlighting, minimap,
  find/replace and document outline. Desktop folder browsing opens files in
  the same tab strip. Settings include font sizes, colors and explorer options.
- Drag Preferences by its header or resize its edges and corners. Theme Editor
  groups editor/interface colors, with editable hex values and a reset for each
  color. The layout uses one column in narrower windows. Window placement is
  remembered while the app remains open and constrained to the available space.
- Scroll past end and inline CSS color squares (hex, RGB/RGBA and HSL/HSLA) are
  active under Editor settings. Preferred line width has an Off button; typing
  `0` or `Off` also hides the line. Line spacing supports 1.0 through 2.2.
  Previously hidden column guides stay hidden when preferences are upgraded.
  Color decorations do not alter file text.
- Language Servers and General toggles are saved with Apply and restored on
  startup. Restore folders controls automatic project reopening; an explicitly
  requested folder still opens. Completion trigger length controls local
  suggestions. Diagnostics, hover and the GitHub trial choice are stored for
  the remaining integration work. Reset section restores defaults for the
  selected page only.
- Local completion combines nearby document words, language keywords, common
  JavaScript members and the HTML/CSS vocabulary in `rust/app/assets/completions.json`.
  Regenerate that file with `node tools/export-completions.cjs` after updating
  the locked language services. Ctrl+Space requests suggestions immediately.
  Project-wide type inference and language-server diagnostics remain pending.
- Desktop and web builds bundle Emmet alongside Prettier. Type an abbreviation
  and press Tab. The result applies only if the active document, revision and
  selection still match the request.

On the first desktop run, appearance settings are read from the existing
Flatpak's `config/litefront` directory, or native `$XDG_CONFIG_HOME/litefront`.
Font selections, sizes, palettes and supported display options are copied into
the Rust preferences. Later runs use the Rust copy. The original settings remain
unchanged, and document sessions are kept separate. The Rust Flatpak has
read-only access to those two appearance locations for this migration.
Different font rasterizers can produce small antialiasing differences even
when using the same font files and layout measurements.

Jotta Text currently opens UTF-8 files up to 2 MiB each. The combined recovery
session can exceed that size. The web edition saves the session when you leave
the page. If browser storage fails, the status bar reports the error and the
browser may warn before closing with unsaved edits. Clearing site data or
ending a private browsing session can remove recovery data.

Markdown previews, language servers, Git, media, translations
and the remaining advanced settings have not moved to Rust yet. Their controls
are disabled where shown. The initial egui text widget still flattens the active
rope and lays out its full text; this version does not claim large-file UI speed
or feature parity with the current app.

## Architecture and next milestones

`rust/core` owns platform-independent documents and tab behavior. Rope snapshots
provide bounded undo history, and monotonically allocated revision IDs prevent
an asynchronous save from marking newer edits clean. Core editing works on
Unicode scalar offsets. `rust/app` adapts that core to egui/eframe, desktop IO and
browser imports/downloads. IO runs outside the native UI thread; the browser
uses asynchronous APIs. Rendering is driven by egui's repaint requests.

The next milestones are a virtualized editor surface, cursor/selection recovery,
full syntax rules and Markdown previews. Then desktop language
servers and Git can move across.
Keep native and browser tests passing at each step. Replace the existing release
packages only after feature and responsiveness checks support the switch.

## Verification and performance

```bash
bash scripts/check-rust.sh
cargo bench -p jotta-text-core --bench editing --locked

bash scripts/build-web.sh
npm install --prefix dist/browser-test --no-save --ignore-scripts --no-audit --no-fund playwright@1.56.1
dist/browser-test/node_modules/.bin/playwright install chromium firefox
node tests/test-rust-web.mjs chromium
node tests/test-rust-web.mjs firefox
node tests/test-rust-preview-web.mjs chromium
node tests/test-rust-preview-web.mjs firefox
node tests/test-rust-project-search.mjs chromium
node tests/test-rust-project-search.mjs firefox
node --test tests/test-preview.mjs

# Linux desktop appearance comparison, with the full-editor Flatpak built:
python3 tests/test-rust-workbench.py --reference-build dist/legacy-build
# Or compare the packaged Rust build:
python3 tests/test-rust-workbench.py --flatpak-build dist/build --reference-build dist/legacy-build

# Exercise fonts, resizing, theme colors, display toggles and editor zoom on a private X11 display:
xvfb-run -a python3 tests/test-rust-workbench.py --flatpak-build dist/build --reference-build dist/legacy-build --exercise-fonts --exercise-preferences --exercise-zoom --exercise-preview
```

On Linux runners without a display, Firefox can fail to initialize WebGL2.
To reproduce the web workflow on Ubuntu, use Xvfb and Mesa for the Firefox
tests after building the web app and installing Playwright.

```bash
sudo apt-get install -y xvfb xauth libgl1-mesa-dri libglx-mesa0 libegl-mesa0
(
  set -e
  export JOTTA_FIREFOX_HEADED=1 GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
  xvfb-run -a node tests/test-rust-web.mjs firefox
  xvfb-run -a node tests/test-rust-preview-web.mjs firefox
  xvfb-run -a node tests/test-rust-project-search.mjs firefox
)
```

The appearance check captures dark/light workbenches, Preferences and About under
`dist/visual-parity/`, checks original palette pixels and geometry, and compares
the code baseline with the C/Lua editor. It needs X11 (or `xvfb-run`), Pillow and
libX11. The font and Preferences interaction checks also need libXtst. They use isolated test
settings and a temporary user-font directory, and does not change user documents.
Live-preview integration checks require localhost sockets. `scripts/check-rust.sh`
runs the ignored localhost integration test explicitly on the host; the ordinary
unit suite can run inside the network-isolated Flatpak build sandbox.

The core benchmark performs 1,000 measured insert/undo pairs at the middle of
roughly 100 KiB, 1 MiB and 10 MiB documents, following 100 warmup operations. It
reports p50/p95/p99 in microseconds and excludes initial loading, UI text layout,
the contiguous text cache and session serialization. Keep those numbers separate
from input-to-paint measurements and comparisons against the existing C/Lua app.
Rust alone is not evidence that the whole editor is faster.

Rust dependencies are locked in `Cargo.lock`; their license metadata remains in
the dependency sources. The new code uses the project's GPL-2.0-or-later license.
