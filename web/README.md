# Jotta Text web edition

The main v0.8.0 browser editor is Rust/WebAssembly.

```bash
bash scripts/build-web.sh
python3 -m http.server 8080 --directory dist/web
```

Install wasm-bindgen-cli 0.2.130 first. The ZIP is `dist/JottaText-0.8.0-web.zip`.
See [the project README](../README.md) and [migration guide](../docs/RUST_TRANSITION.md).
The old Emscripten/Lua recipe is `scripts/build-legacy-web.sh`.

Open Folder (Ctrl+Shift+O) imports a site's files and assets. Web Live Preview
(Ctrl+Alt+P or Tools → Web Preview) opens in a resizable sandbox beside the editor,
with HTML/CSS/JavaScript changes shown as you type. Stop with Ctrl+Alt+Shift+P or
the panel's Close button. Imported assets are cached in IndexedDB; text recovery
uses localStorage. Downloads leave the original files unchanged. Static preview
does not run PHP, build tools or resolve module dependency graphs.
