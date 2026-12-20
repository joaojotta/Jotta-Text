//! Desktop font discovery and lazy loading. Browser builds retain bundled fonts.
use crate::theme::{self, Preferences};
use eframe::egui::{self, FontData, FontFamily};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FontChoice {
    pub path: String,
    pub index: u32,
}

pub struct FontEntry {
    pub choice: FontChoice,
    pub label: String,
    pub monospace: bool,
}

struct LoadedFont {
    data: Arc<FontData>,
    line_scale: f32,
}

#[derive(Default)]
pub struct SystemFonts {
    pub entries: Vec<FontEntry>,
    pub loading: bool,
    requested: bool,
    selection: Option<[Option<FontChoice>; 4]>,
    files: BTreeMap<FontChoice, Result<LoadedFont, String>>,
    #[cfg(not(target_arch = "wasm32"))]
    receiver: Option<std::sync::mpsc::Receiver<Vec<FontEntry>>>,
}

impl SystemFonts {
    /// Discovery only starts when Preferences opens and never blocks the UI.
    pub fn request(&mut self, ctx: &egui::Context) {
        if self.requested {
            return;
        }
        self.requested = true;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (sender, receiver) = std::sync::mpsc::channel();
            self.receiver = Some(receiver);
            self.loading = true;
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let entries = discover(&system_directories());
                let _ = sender.send(entries);
                ctx.request_repaint();
            });
        }
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }

    pub fn poll(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(entries) => {
                    self.entries = entries;
                    self.loading = false;
                    self.receiver = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.loading = false;
                    self.receiver = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn options(
        &self,
        code: bool,
        selected: &Option<FontChoice>,
    ) -> Vec<(Option<FontChoice>, String)> {
        let mut entries = self.entries.iter().collect::<Vec<_>>();
        if code {
            entries.sort_by_key(|entry| !entry.monospace);
        }
        let bundled = if code {
            "JetBrains Mono (bundled)"
        } else {
            "Rubik (bundled)"
        };
        let mut options = vec![(None, bundled.into())];
        options.extend(
            entries
                .into_iter()
                .map(|entry| (Some(entry.choice.clone()), entry.label.clone())),
        );
        if let Some(choice) = selected
            && !options.iter().any(|(key, _)| key == selected)
        {
            let name = std::path::Path::new(&choice.path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            options.push((selected.clone(), name.into_owned()));
        }
        options
    }

    /// Keep a small cache of selected faces, rather than loading the whole catalog.
    pub fn sync(
        &mut self,
        ctx: &egui::Context,
        prefs: &mut Preferences,
        mut draft: Option<&mut Preferences>,
    ) -> Option<String> {
        let preview = draft.as_deref().unwrap_or(prefs);
        let selection = [
            prefs.ui_font.clone(),
            prefs.code_font.clone(),
            preview.ui_font.clone(),
            preview.code_font.clone(),
        ];
        if self.selection.as_ref() == Some(&selection) {
            return None;
        }
        self.files
            .retain(|key, _| selection.iter().any(|choice| choice.as_ref() == Some(key)));
        let mut definitions = theme::bundled_fonts();
        let mut errors = Vec::new();
        let mut scales = [
            theme::assets().font_scale["ui"],
            theme::assets().font_scale["code"],
            theme::assets().font_scale["ui"],
            theme::assets().font_scale["code"],
        ];
        for (index, choice) in selection.iter().enumerate() {
            let family = match index {
                0 => FontFamily::Proportional,
                1 => FontFamily::Monospace,
                2 => FontFamily::Name("font-preview-ui".into()),
                _ => FontFamily::Name("font-preview-code".into()),
            };
            let Some(choice) = choice else {
                continue;
            };
            match self
                .files
                .entry(choice.clone())
                .or_insert_with(|| load(choice))
            {
                Ok(font) => {
                    let name = format!("selected-font-{index}");
                    definitions
                        .font_data
                        .insert(name.clone(), font.data.clone());
                    definitions
                        .families
                        .entry(family)
                        .or_default()
                        .insert(0, name.clone());
                    if index == 0 {
                        definitions
                            .families
                            .entry(FontFamily::Name("rubik-semibold".into()))
                            .or_default()
                            .insert(0, name);
                    }
                    scales[index] = font.line_scale;
                }
                Err(error) => {
                    if !errors.contains(error) {
                        errors.push(error.clone());
                    }
                }
            }
        }
        prefs.ui_font_scale = scales[0];
        prefs.code_font_scale = scales[1];
        if let Some(draft) = draft.as_mut() {
            draft.ui_font_scale = scales[2];
            draft.code_font_scale = scales[3];
        }
        self.selection = Some(selection);
        ctx.set_fonts(definitions);
        ctx.request_repaint();
        (!errors.is_empty()).then(|| format!("{} Using bundled fonts instead.", errors.join(" ")))
    }
}

#[cfg(target_arch = "wasm32")]
fn load(_: &FontChoice) -> Result<LoadedFont, String> {
    Err("System fonts are available in the desktop app.".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_font(path: &std::path::Path) -> Result<Vec<u8>, std::io::Error> {
    use std::io::Read;
    const LIMIT: u64 = 64 * 1024 * 1024;
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() > LIMIT {
        return Err(std::io::Error::other("Font file is too large"));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(std::io::Error::other("Font file is too large"));
    }
    Ok(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn load(choice: &FontChoice) -> Result<LoadedFont, String> {
    let name = std::path::Path::new(&choice.path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let bytes = read_font(std::path::Path::new(&choice.path))
        .map_err(|error| format!("Could not load {name}: {error}."))?;
    let face = ttf_parser::Face::parse(&bytes, choice.index)
        .map_err(|_| format!("Unsupported font: {name}."))?;
    // Bitmap/color-only fonts cannot supply the outlines used by the text renderer.
    if face.tables().glyf.is_none() && face.tables().cff.is_none() && face.tables().cff2.is_none() {
        return Err(format!("Font has no supported outlines: {name}."));
    }
    let line_scale = ((f32::from(face.ascender()) - f32::from(face.descender()))
        / f32::from(face.units_per_em()))
    .clamp(0.5, 3.0);
    let mut data = FontData::from_owned(bytes);
    data.index = choice.index;
    Ok(LoadedFont {
        data: Arc::new(data),
        line_scale,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn system_directories() -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;
    let mut paths = [
        "/usr/share/fonts",
        "/usr/local/share/fonts",
        "/run/host/fonts",
        "/run/host/local-fonts",
        "/run/host/user-fonts",
        "/System/Library/Fonts",
        "/Library/Fonts",
    ]
    .map(PathBuf::from)
    .to_vec();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        paths.extend([
            home.join(".fonts"),
            home.join(".local/share/fonts"),
            home.join("Library/Fonts"),
        ]);
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        paths.push(PathBuf::from(data).join("fonts"));
    }
    #[cfg(target_os = "windows")]
    {
        paths.push(
            PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
                .join("Fonts"),
        );
        if let Some(data) = std::env::var_os("LOCALAPPDATA") {
            paths.push(PathBuf::from(data).join("Microsoft/Windows/Fonts"));
        }
    }
    paths
}

#[cfg(not(target_arch = "wasm32"))]
fn discover(roots: &[std::path::PathBuf]) -> Vec<FontEntry> {
    use std::{collections::BTreeSet, path::PathBuf};
    let mut pending = roots
        .iter()
        .map(|path| (path.clone(), 0))
        .collect::<Vec<_>>();
    let mut files = BTreeSet::new();
    let mut visited = BTreeSet::new();
    while let Some((directory, depth)) = pending.pop() {
        if depth > 16 || files.len() >= 20_000 {
            continue;
        }
        let Ok(canonical) = directory.canonicalize() else {
            continue;
        };
        if !visited.insert(canonical) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push((path, depth + 1));
            } else if path.extension().is_some_and(|ext| {
                matches!(
                    ext.to_string_lossy().to_ascii_lowercase().as_str(),
                    "ttf" | "otf" | "ttc" | "otc"
                )
            }) && let Ok(path) = path.canonicalize()
            {
                files.insert(path);
            }
        }
    }
    let mut result = Vec::new();
    for path in files {
        let Ok(bytes) = read_font(&path) else {
            continue;
        };
        for index in 0..ttf_parser::fonts_in_collection(&bytes).unwrap_or(1).min(64) {
            let Ok(face) = ttf_parser::Face::parse(&bytes, index) else {
                continue;
            };
            if face.tables().glyf.is_none()
                && face.tables().cff.is_none()
                && face.tables().cff2.is_none()
            {
                continue;
            }
            let full_name = face
                .names()
                .into_iter()
                .filter(|name| name.name_id == ttf_parser::name_id::FULL_NAME)
                .find_map(|name| name.to_string());
            let label = full_name.unwrap_or_else(|| {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            });
            result.push(FontEntry {
                choice: FontChoice {
                    path: path.to_string_lossy().into_owned(),
                    index,
                },
                label,
                monospace: face.is_monospaced(),
            });
        }
    }
    result.sort_by(|a, b| {
        a.label
            .to_lowercase()
            .cmp(&b.label.to_lowercase())
            .then(a.choice.cmp(&b.choice))
    });
    // Give repeated names enough context to choose the intended installation.
    let counts = result
        .iter()
        .fold(BTreeMap::<String, usize>::new(), |mut counts, entry| {
            *counts.entry(entry.label.clone()).or_default() += 1;
            counts
        });
    for entry in &mut result {
        if counts[&entry.label] > 1 {
            entry.label = format!(
                "{} — {}",
                entry.label,
                PathBuf::from(&entry.choice.path).display()
            );
        }
    }
    result
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn discovers_installs_and_restores_selected_fonts_with_safe_fallback() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("chosen.ttf");
        std::fs::write(
            &path,
            include_bytes!("../../../fonts/JetBrainsMono-VariableFont_wght.ttf"),
        )
        .unwrap();
        std::fs::write(directory.path().join("broken.otf"), b"not a font").unwrap();
        let catalog = discover(&[directory.path().into(), directory.path().into()]);
        assert_eq!(catalog.len(), 1);
        assert!(catalog[0].monospace);
        assert!(catalog[0].label.contains("JetBrains"));
        let choice = catalog[0].choice.clone();
        let prefs = Preferences {
            ui_font: Some(choice.clone()),
            code_font: Some(choice),
            ..Default::default()
        };
        let mut prefs: Preferences =
            serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        let ctx = egui::Context::default();
        let mut fonts = SystemFonts::default();
        let mut applied = Preferences::default();
        assert!(fonts.sync(&ctx, &mut applied, Some(&mut prefs)).is_none());
        let _ = ctx.run(Default::default(), |ctx| {
            ctx.fonts_mut(|fonts| {
                let applied = egui::FontId::proportional(14.0);
                let preview = egui::FontId::new(14.0, FontFamily::Name("font-preview-ui".into()));
                assert!(
                    fonts.glyph_width(&applied, 'W') > fonts.glyph_width(&applied, 'i') + 1.0,
                    "Preview must keep the applied UI font"
                );
                assert!(
                    (fonts.glyph_width(&preview, 'W') - fonts.glyph_width(&preview, 'i')).abs()
                        < 0.01,
                    "Preview must show the selected font"
                );
            });
        });
        assert!(fonts.sync(&ctx, &mut prefs, None).is_none());
        let _ = ctx.run(Default::default(), |ctx| {
            let (narrow, wide) = ctx.fonts_mut(|fonts| {
                let font = egui::FontId::proportional(14.0);
                (fonts.glyph_width(&font, 'i'), fonts.glyph_width(&font, 'W'))
            });
            assert!(
                (narrow - wide).abs() < 0.01,
                "Selected monospace font must replace the proportional face"
            );
        });
        std::fs::remove_file(path).unwrap();
        let mut fonts = SystemFonts::default();
        assert!(
            fonts
                .sync(&ctx, &mut prefs, None)
                .unwrap()
                .contains("Using bundled fonts")
        );
        let _ = ctx.run(Default::default(), |ctx| {
            let (narrow, wide) = ctx.fonts_mut(|fonts| {
                let font = egui::FontId::proportional(14.0);
                (fonts.glyph_width(&font, 'i'), fonts.glyph_width(&font, 'W'))
            });
            assert!(
                wide > narrow + 1.0,
                "Missing font must restore bundled Rubik"
            );
        });
    }
}
