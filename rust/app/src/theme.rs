//! Original Jotta Text visual assets and metrics, exported from the Lua profile.
use eframe::egui::{self, Color32, FontFamily, FontId, Stroke};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

pub const MENU_HEIGHT: f32 = 29.0;
pub const TAB_HEIGHT: f32 = 28.0;
pub const STATUS_HEIGHT: f32 = 27.0;
pub const RAIL_WIDTH: f32 = 36.0;
pub const MINIMAP_WIDTH: f32 = 92.0;

#[derive(Deserialize)]
pub struct Assets {
    pub palettes: BTreeMap<String, BTreeMap<String, serde_json::Value>>,
    pub interfaces: BTreeMap<String, BTreeMap<String, serde_json::Value>>,
    pub file_colors: BTreeMap<String, BTreeMap<String, BTreeMap<String, serde_json::Value>>>,
    pub icons: BTreeMap<String, u32>,
    pub font_scale: BTreeMap<String, f32>,
}
pub fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/workbench.json"))
            .expect("bundled visual definitions")
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub light: bool,
    pub syntax_theme: String,
    pub ui_theme: String,
    pub ui_size: f32,
    pub code_size: f32,
    pub ui_font: Option<crate::fonts::FontChoice>,
    pub code_font: Option<crate::fonts::FontChoice>,
    #[serde(skip, default = "default_ui_font_scale")]
    pub ui_font_scale: f32,
    #[serde(skip, default = "default_code_font_scale")]
    pub code_font_scale: f32,
    pub line_height: f32,
    pub indent_size: usize,
    pub hard_tabs: bool,
    pub line_limit: usize,
    pub show_column_guide: bool,
    pub word_wrap: bool,
    pub minimap: bool,
    pub highlight_line: bool,
    pub cursor_blink: bool,
    pub explorer_visible: bool,
    pub explorer_width: f32,
    pub show_hidden: bool,
    pub project: Option<String>,
    pub color_overrides: BTreeMap<String, [u8; 3]>,
    pub scroll_past_end: bool,
    pub color_swatches: bool,
    pub diagnostics: bool,
    pub hover: bool,
    pub completion_chars: usize,
    pub restore_folders: bool,
    pub github_trial: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            light: false,
            syntax_theme: "auto".into(),
            ui_theme: "auto".into(),
            ui_size: 14.0,
            code_size: 14.0,
            ui_font: None,
            code_font: None,
            ui_font_scale: default_ui_font_scale(),
            code_font_scale: default_code_font_scale(),
            line_height: 1.55,
            indent_size: 2,
            hard_tabs: false,
            line_limit: 100,
            show_column_guide: true,
            word_wrap: false,
            minimap: true,
            highlight_line: true,
            cursor_blink: true,
            explorer_visible: true,
            explorer_width: 240.0,
            show_hidden: false,
            project: None,
            color_overrides: BTreeMap::new(),
            scroll_past_end: true,
            color_swatches: true,
            diagnostics: true,
            hover: true,
            completion_chars: 2,
            restore_folders: true,
            github_trial: false,
        }
    }
}
impl Preferences {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_legacy(paths: &[std::path::PathBuf]) -> Option<Self> {
        for path in paths {
            let appearance =
                std::fs::read_to_string(path.join("appearance.txt")).unwrap_or_default();
            let fonts = std::fs::read_to_string(path.join("fonts.txt")).unwrap_or_default();
            let settings =
                std::fs::read_to_string(path.join("preferences.json")).unwrap_or_default();
            if appearance.is_empty() && fonts.is_empty() && settings.is_empty() {
                continue;
            }
            let mut prefs = Self::default();
            let lines = appearance.lines().collect::<Vec<_>>();
            prefs.light = lines.first() == Some(&"light");
            if let Some(value) = lines.get(1) {
                prefs.syntax_theme = (*value).into();
            }
            if let Some(value) = lines.get(3) {
                prefs.ui_theme = (*value).into();
            }
            let lines = fonts.lines().collect::<Vec<_>>();
            prefs.ui_font = lines.first().filter(|path| !path.is_empty()).map(|path| {
                crate::fonts::FontChoice {
                    path: (*path).into(),
                    index: 0,
                }
            });
            prefs.code_font =
                lines
                    .get(1)
                    .filter(|path| !path.is_empty())
                    .map(|path| crate::fonts::FontChoice {
                        path: (*path).into(),
                        index: 0,
                    });
            prefs.ui_size = lines
                .get(2)
                .and_then(|line| line.parse::<f32>().ok())
                .unwrap_or(14.0)
                .clamp(8.0, 32.0);
            prefs.code_size = lines
                .get(3)
                .and_then(|line| line.parse::<f32>().ok())
                .unwrap_or(14.0)
                .clamp(8.0, 72.0);
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&settings) {
                for (key, field) in [
                    ("word_wrap", &mut prefs.word_wrap),
                    ("minimap", &mut prefs.minimap),
                    ("highlight_line", &mut prefs.highlight_line),
                    ("cursor_blink", &mut prefs.cursor_blink),
                    ("explorer_visible", &mut prefs.explorer_visible),
                    ("show_hidden", &mut prefs.show_hidden),
                    ("scroll_past_end", &mut prefs.scroll_past_end),
                    ("color_swatches", &mut prefs.color_swatches),
                    ("diagnostics", &mut prefs.diagnostics),
                    ("hover", &mut prefs.hover),
                    ("restore_folders", &mut prefs.restore_folders),
                    ("github_trial", &mut prefs.github_trial),
                ] {
                    if let Some(value) = value.get(key).and_then(|v| v.as_bool()) {
                        *field = value;
                    }
                }
                prefs.line_height = value
                    .get("line_height")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1.55)
                    .clamp(1.0, 2.2) as f32;
                prefs.explorer_width = value
                    .get("explorer_width")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(240.0)
                    .clamp(140.0, 600.0) as f32;
                prefs.indent_size = value
                    .get("indent_size")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(2)
                    .clamp(1, 8) as usize;
                prefs.line_limit = value
                    .get("line_limit")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(100)
                    .min(240) as usize;
                prefs.completion_chars = value
                    .get("completion_chars")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(2)
                    .clamp(1, 8) as usize;
                prefs.hard_tabs = value.get("tab_type").and_then(|v| v.as_str()) == Some("hard");
            }
            prefs.normalize();
            return Some(prefs);
        }
        None
    }
    pub fn normalize(&mut self) {
        self.line_height = if self.line_height.is_finite() {
            self.line_height.clamp(1.0, 2.2)
        } else {
            1.55
        };
        self.line_limit = self.line_limit.min(240);
        // Preserve the hidden guide in preferences saved before width 0 meant Off.
        if !self.show_column_guide {
            self.line_limit = 0;
        }
        self.show_column_guide = self.line_limit > 0;
        self.completion_chars = self.completion_chars.clamp(1, 8);
    }
    pub fn palette(&self) -> &str {
        if self.syntax_theme != "auto" && assets().palettes.contains_key(&self.syntax_theme) {
            &self.syntax_theme
        } else if self.light {
            "jotta-light"
        } else {
            "jotta-dark"
        }
    }
    pub fn interface(&self) -> &str {
        if self.ui_theme != "auto" && assets().interfaces.contains_key(&self.ui_theme) {
            &self.ui_theme
        } else {
            self.palette()
        }
    }
    pub fn line_pixels(&self) -> f32 {
        ((self.code_size * self.code_font_scale).round() * self.line_height)
            .floor()
            .max(12.0)
    }
}

fn default_ui_font_scale() -> f32 {
    assets().font_scale["ui"]
}
fn default_code_font_scale() -> f32 {
    assets().font_scale["code"]
}

#[derive(Clone)]
pub struct Colors {
    pub background: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub sidebar: Color32,
    pub title: Color32,
    pub input: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub hover: Color32,
    pub selection: Color32,
    pub selected_row: Color32,
    pub current_line: Color32,
    pub syntax: BTreeMap<String, Color32>,
}
pub fn color(value: &str) -> Color32 {
    let value = value.trim_start_matches('#');
    let hex = u32::from_str_radix(value.get(..6).unwrap_or("808080"), 16).unwrap_or(0x808080);
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}
impl Colors {
    pub fn new(prefs: &Preferences) -> Self {
        let all = assets();
        let palette = &all.palettes[prefs.palette()];
        let interface = &all.interfaces[prefs.interface()];
        let ui = |name: &str| {
            if let Some(rgb) = prefs
                .color_overrides
                .get(&format!("{}:ui.{name}", prefs.interface()))
            {
                return Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            }
            color(
                interface
                    .get(name)
                    .and_then(|v| v.as_str())
                    .unwrap_or("#808080"),
            )
        };
        let token = |name: &str| {
            if let Some(rgb) = prefs
                .color_overrides
                .get(&format!("{}:{name}", prefs.palette()))
            {
                return Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            }
            color(
                palette
                    .get(name)
                    .and_then(|v| v.as_str())
                    .unwrap_or("#d8d8df"),
            )
        };
        let inherited = palette
            .get("inheritSyntax")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let light = palette["mode"] == "light";
        Self {
            background: token("background"),
            surface: ui("surface"),
            raised: ui("raised"),
            sidebar: ui("sidebar"),
            title: ui("title"),
            input: ui("surface-alt"),
            text: ui("ink"),
            dim: ui("muted"),
            faint: ui("faint"),
            line: ui("line"),
            accent: ui("accent"),
            hover: ui("active"),
            selection: if inherited {
                color(if light { "#ffedb0" } else { "#484229" })
            } else {
                blend(token("background"), token("accent"), 0.25)
            },
            selected_row: blend(ui("surface"), ui("accent"), 0.25),
            current_line: if inherited {
                color(if light { "#f0f0f2" } else { "#292a2e" })
            } else {
                blend(token("background"), token("widget"), 0.5)
            },
            syntax: [
                "foreground",
                "keyword",
                "string",
                "number",
                "comment",
                "function",
                "type",
                "variable",
                "tag",
                "attribute",
                "operator",
            ]
            .into_iter()
            .map(|name| (name.into(), token(name)))
            .collect(),
        }
    }
    pub fn token(&self, name: &str) -> Color32 {
        self.syntax.get(name).copied().unwrap_or(self.text)
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(bundled_fonts());
}

pub fn bundled_fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes, family, scale) in [
        (
            "rubik-semibold",
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../profile/assets/fonts/rubik-latin-600-normal.ttf"
            ))
            .as_slice(),
            FontFamily::Name("rubik-semibold".into()),
            1.0,
        ),
        (
            "rubik-semibold-ext",
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../profile/assets/fonts/rubik-latin-ext-600-normal.ttf"
            ))
            .as_slice(),
            FontFamily::Name("rubik-semibold".into()),
            1.0,
        ),
        (
            "rubik",
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fonts/Rubik-VariableFont_wght.ttf"
            ))
            .as_slice(),
            FontFamily::Proportional,
            1.0,
        ),
        (
            "jetbrains",
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fonts/JetBrainsMono-VariableFont_wght.ttf"
            ))
            .as_slice(),
            FontFamily::Monospace,
            1.0,
        ),
        (
            "jotta-icons",
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../profile/assets/fonts/jotta-icons.ttf"
            ))
            .as_slice(),
            FontFamily::Name("jotta-icons".into()),
            assets().font_scale["icons"],
        ),
    ] {
        let mut data = egui::FontData::from_static(bytes);
        data.tweak.scale = scale;
        fonts.font_data.insert(name.into(), Arc::new(data));
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.into());
    }
    for (name, family) in [
        ("font-preview-ui", FontFamily::Proportional),
        ("font-preview-code", FontFamily::Monospace),
    ] {
        fonts.families.insert(
            FontFamily::Name(name.into()),
            fonts.families[&family].clone(),
        );
    }
    fonts
}

pub fn apply(ctx: &egui::Context, prefs: &Preferences, c: &Colors) {
    #[cfg(target_arch = "wasm32")]
    if let Some(root) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
    {
        let variables = [
            ("surface", c.surface),
            ("text", c.text),
            ("line", c.line),
            ("input", c.input),
            ("raised", c.raised),
            ("accent", c.accent),
        ]
        .into_iter()
        .map(|(name, color)| {
            format!(
                "--jotta-{name}:#{:02x}{:02x}{:02x}",
                color.r(),
                color.g(),
                color.b()
            )
        })
        .collect::<Vec<_>>()
        .join(";");
        let _ = root.set_attribute("style", &variables);
    }
    ctx.set_theme(if prefs.light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    let mut style = (*ctx.style()).clone();
    for (kind, size) in [
        (egui::TextStyle::Body, prefs.ui_size),
        (egui::TextStyle::Button, prefs.ui_size),
        (egui::TextStyle::Small, prefs.ui_size * 12.0 / 14.0),
        (egui::TextStyle::Heading, prefs.ui_size * 24.0 / 14.0),
    ] {
        style.text_styles.insert(kind, FontId::proportional(size));
    }
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        FontId::monospace(prefs.code_size),
    );
    style.spacing.item_spacing = egui::vec2(0.0, 0.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.scroll.bar_width = 10.0;
    style.spacing.scroll.floating_width = 5.0;
    style.spacing.scroll.bar_inner_margin = 0.0;
    style.spacing.scroll.bar_outer_margin = 0.0;
    style.visuals.override_text_color = Some(c.text);
    style.visuals.panel_fill = c.background;
    style.visuals.window_fill = c.surface;
    style.visuals.window_stroke = Stroke::new(1.0, c.line);
    style.visuals.window_corner_radius = egui::CornerRadius::same(6);
    style.visuals.extreme_bg_color = c.input;
    style.visuals.faint_bg_color = c.surface;
    style.visuals.code_bg_color = c.raised;
    style.visuals.selection.bg_fill = c.selection;
    style.visuals.selection.stroke = Stroke::new(1.0, c.text);
    style.visuals.text_cursor.stroke = Stroke::new(2.0, c.accent);
    style.visuals.text_cursor.blink = prefs.cursor_blink;
    style.visuals.text_cursor.on_duration = 0.5;
    style.visuals.text_cursor.off_duration = 0.5;
    for state in [
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.inactive,
    ] {
        state.bg_fill = c.input;
        state.weak_bg_fill = c.surface;
        state.bg_stroke = Stroke::new(1.0, c.line);
        state.fg_stroke = Stroke::new(1.0, c.text);
        state.corner_radius = egui::CornerRadius::same(4);
    }
    for state in [
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        state.bg_fill = c.hover;
        state.weak_bg_fill = c.hover;
        state.bg_stroke = Stroke::new(1.0, c.line);
        state.fg_stroke = Stroke::new(1.0, c.text);
        state.corner_radius = egui::CornerRadius::same(4);
    }
    ctx.set_style(style);
}

pub fn icon(painter: &egui::Painter, name: &str, position: egui::Pos2, size: f32, tint: Color32) {
    let glyph = assets()
        .icons
        .get(name)
        .copied()
        .and_then(char::from_u32)
        .unwrap_or('\u{e009}');
    painter.text(
        position - egui::vec2(2.0, 0.0),
        egui::Align2::LEFT_TOP,
        glyph,
        FontId::new(size, FontFamily::Name("jotta-icons".into())),
        tint,
    );
}
pub fn file_kind(name: &str) -> (&'static str, &'static str, &'static str) {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" | "xhtml" => ("file-html5", "HTML", "<>"),
        "vue" => ("file-html5", "Vue", "<>"),
        "css" | "scss" | "less" => ("file-css3", "CSS", "#"),
        "js" | "mjs" | "cjs" | "jsx" => ("file-js", "JavaScript", "JS"),
        "ts" | "tsx" => ("file-file-code", "TypeScript", "TS"),
        "json" => ("file-json", "JSON", "{}"),
        "md" | "markdown" => ("file-markdown", "Markdown", "MD"),
        "php" => ("file-php", "PHP", "php"),
        "rs" => ("file-file-code", "Rust", "Rs"),
        "lua" => ("file-file-code", "Lua", "Lua"),
        "py" => ("file-file-code", "Python", "py"),
        "toml" => ("file-file-code", "TOML", ""),
        "yaml" | "yml" => ("file-file-code", "YAML", ""),
        "txt" => ("file-txt", "Plain Text", ""),
        _ => ("file-file", "Plain Text", ""),
    }
}
pub fn file_color(prefs: &Preferences, icon: &str) -> Color32 {
    let mode = if prefs.light { "light" } else { "dark" };
    let palette = assets().file_colors[mode]
        .get(prefs.palette())
        .unwrap_or(&assets().file_colors[mode]["jotta-dark"]);
    let name = icon.trim_start_matches("file-");
    let name = match name {
        "file" => "file",
        "file-code" => "txt",
        other => other,
    };
    color(
        palette
            .get(&format!("{name}.svg"))
            .or_else(|| palette.get("file.svg"))
            .and_then(|v| v.as_str())
            .unwrap_or("#ABB2C1"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_upgrade_preserves_hidden_guides_and_saved_toggle_choices() {
        let mut prefs:Preferences=serde_json::from_str(r#"{"line_limit":80,"show_column_guide":false,"line_height":1.0,"diagnostics":false,"hover":false,"completion_chars":4,"restore_folders":false,"github_trial":true}"#).unwrap();
        prefs.normalize();
        assert_eq!(prefs.line_limit, 0);
        assert!(!prefs.show_column_guide);
        assert_eq!(prefs.line_height, 1.0);
        let saved = serde_json::to_string(&prefs).unwrap();
        let restored: Preferences = serde_json::from_str(&saved).unwrap();
        assert!(!restored.diagnostics);
        assert!(!restored.hover);
        assert_eq!(restored.completion_chars, 4);
        assert!(!restored.restore_folders);
        assert!(restored.github_trial);
        let mut off: Preferences =
            serde_json::from_str(r#"{"line_limit":0,"line_height":0.8}"#).unwrap();
        off.normalize();
        assert!(!off.show_column_guide);
        assert_eq!(off.line_height, 1.0);
    }

    #[test]
    fn original_assets_and_workbench_metrics_are_preserved() {
        let prefs = Preferences::default();
        let colors = Colors::new(&prefs);
        assert_eq!(assets().palettes.len(), 21);
        assert_eq!(assets().icons.len(), 73);
        assert_eq!(colors.background, color("#1f2023"));
        assert_eq!(colors.surface, color("#242529"));
        assert_eq!(colors.accent, color("#ffc107"));
        assert_eq!(file_color(&prefs, "file-folder"), color("#ffc107"));
        assert_eq!(
            (MENU_HEIGHT, TAB_HEIGHT, RAIL_WIDTH, STATUS_HEIGHT),
            (29.0, 28.0, 36.0, 27.0)
        );
        assert_eq!(prefs.line_pixels(), 27.0);
        let light = Preferences {
            light: true,
            ..Default::default()
        };
        assert_eq!(Colors::new(&light).background, Color32::WHITE);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn appearance_migration_reads_only_visual_settings_and_preserves_original_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        let appearance = "dark\nauto\nauto\njotta-dark\n";
        let fonts = "\n\n14\n20\n";
        let prefs = r#"{"line_height":1.1,"word_wrap":true,"explorer_visible":false,"tab_type":"hard","indent_size":2}"#;
        std::fs::write(path.join("appearance.txt"), appearance).unwrap();
        std::fs::write(path.join("fonts.txt"), fonts).unwrap();
        std::fs::write(path.join("preferences.json"), prefs).unwrap();
        std::fs::write(path.join("documents.lua"), "do not import or modify").unwrap();
        let migrated = Preferences::from_legacy(&[path.into()]).unwrap();
        assert_eq!(migrated.code_size, 20.0);
        assert_eq!(migrated.line_height, 1.1);
        assert!(migrated.word_wrap);
        assert!(migrated.hard_tabs);
        assert!(!migrated.explorer_visible);
        assert!(migrated.project.is_none());
        assert_eq!(
            std::fs::read_to_string(path.join("fonts.txt")).unwrap(),
            fonts
        );
        assert_eq!(
            std::fs::read_to_string(path.join("preferences.json")).unwrap(),
            prefs
        );
        assert_eq!(
            std::fs::read_to_string(path.join("documents.lua")).unwrap(),
            "do not import or modify"
        );
    }
}
