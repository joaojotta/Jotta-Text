//! Workbench layout follows the v0.7.2 Lua profile, including its original assets.
use super::*;
mod about;
mod completion;
mod project_search;
mod search;
mod settings;
use crate::{
    syntax,
    theme::{self, Colors, Preferences},
};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq)]
enum Action {
    New,
    Open,
    Folder,
    Save,
    SaveAs,
    SaveAll,
    Close,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Find,
    Replace,
    ProjectSearch,
    Explorer,
    Minimap,
    Dark,
    Light,
    Themes,
    ZoomIn,
    ZoomOut,
    Settings,
    About,
    Commands,
    Outline,
    Format,
    CancelFormat,
    WebPreview,
    StopWebPreview,
    Unavailable,
}

struct Item {
    text: &'static str,
    key: &'static str,
    action: Action,
}
const fn item(text: &'static str, key: &'static str, action: Action) -> Item {
    Item { text, key, action }
}
fn menu(index: usize) -> Vec<Item> {
    use Action::*;
    match index {
        0 => vec![
            item("New File", "Ctrl+N", New),
            item("Open File…", "Ctrl+O", Open),
            item("Open Folder…", "Ctrl+Shift+O", Folder),
            item("", "", Unavailable),
            item("Save", "Ctrl+S", Save),
            item("Save As…", "Ctrl+Shift+S", SaveAs),
            item("Save All", "", SaveAll),
            item("", "", Unavailable),
            item("Close File", "Ctrl+W", Close),
            item("Quit", "", Quit),
        ],
        1 => vec![
            item("Undo", "Ctrl+Z", Undo),
            item("Redo", "Ctrl+Shift+Z", Redo),
            item("", "", Unavailable),
            item("Cut", "Ctrl+X", Cut),
            item("Copy", "Ctrl+C", Copy),
            item("Paste", "Ctrl+V", Paste),
            item("Select All", "Ctrl+A", SelectAll),
            item("", "", Unavailable),
            item("Find…", "Ctrl+F", Find),
            item("Replace…", "Ctrl+H", Replace),
        ],
        2 => vec![
            item("Toggle Explorer", "Ctrl+B", Explorer),
            item("Document outline", "", Outline),
            item("Split Right", "", Unavailable),
            item("Split Down", "", Unavailable),
            item("Toggle Minimap", "", Minimap),
            item("", "", Unavailable),
            item("Dark Theme", "", Dark),
            item("Light Theme", "", Light),
            item("Syntax Theme…", "", Themes),
            item("Explorer Icon Colors…", "", Unavailable),
            item("Increase Code Font", "Ctrl++", ZoomIn),
            item("Decrease Code Font", "Ctrl+-", ZoomOut),
        ],
        3 => vec![
            item("Edit Color at Cursor…", "", Unavailable),
            item("Format Document", "Ctrl+Alt+Shift+F", Format),
            item("Cancel Formatting", "Ctrl+Alt+Shift+X", CancelFormat),
            item("Markdown Preview", "Ctrl+Alt+M", Unavailable),
            item("Web Preview", "Ctrl+Alt+P", WebPreview),
            item("Stop Web Preview", "Ctrl+Alt+Shift+P", StopWebPreview),
            item("", "", Unavailable),
            item("Quick Open…", "Ctrl+P", Open),
            item("Search Project…", "Ctrl+Shift+F", ProjectSearch),
            item("Command Palette…", "Ctrl+Shift+P", Commands),
        ],
        4 => vec![
            item("Settings…", "Ctrl+,", Settings),
            item("", "", Unavailable),
            item("UI Font…", "", Settings),
            item("Increase UI Font", "", Settings),
            item("Decrease UI Font", "", Settings),
            item("Reset UI Font Size", "", Settings),
            item("", "", Unavailable),
            item("Code Editor Font…", "", Settings),
            item("Increase Code Font", "Ctrl++", ZoomIn),
            item("Decrease Code Font", "Ctrl+-", ZoomOut),
            item("Reset Code Font Size", "", Settings),
            item("", "", Unavailable),
            item("Reset Fonts", "", Settings),
        ],
        _ => vec![
            item("About Jotta Text", "", About),
            item("Application Log", "", Unavailable),
        ],
    }
}

struct LayoutCache {
    language: String,
    prefs: Preferences,
    width: f32,
    job: egui::text::LayoutJob,
    swatches: Vec<crate::color_swatches::Swatch>,
}

pub(super) struct Workbench {
    pub prefs: Preferences,
    pub project: Option<platform::Project>,
    pub(super) initialized: bool,
    applied: Option<Preferences>,
    logo: Option<egui::TextureHandle>,
    menu: Option<usize>,
    menu_at: Pos2,
    menu_selected: Option<usize>,
    settings: Option<Preferences>,
    settings_tab: usize,
    settings_rect: Option<Rect>,
    about: Option<about::About>,
    fonts: crate::fonts::SystemFonts,
    commands: bool,
    query: String,
    search: search::Search,
    completion: completion::Completion,
    project_search: project_search::ProjectSearch,
    tab_offset: usize,
    empty_tab_click: Option<(f64, Pos2)>,
    expanded: BTreeSet<String>,
    outline: bool,
    cursor: usize,
    selection: Option<(usize, usize)>,
    languages: BTreeMap<u64, String>,
    cache: Option<LayoutCache>,
    message: (String, f64),
    scroll_to: Option<f32>,
    saves: std::collections::VecDeque<u64>,
    current: Option<u64>,
}
impl Default for Workbench {
    fn default() -> Self {
        Self {
            prefs: Preferences::default(),
            project: None,
            initialized: false,
            applied: None,
            logo: None,
            menu: None,
            menu_at: Pos2::ZERO,
            menu_selected: None,
            settings: None,
            settings_tab: 0,
            settings_rect: None,
            about: None,
            fonts: crate::fonts::SystemFonts::default(),
            commands: false,
            query: String::new(),
            search: search::Search::default(),
            completion: completion::Completion::default(),
            project_search: project_search::ProjectSearch::default(),
            tab_offset: 0,
            empty_tab_click: None,
            expanded: BTreeSet::new(),
            outline: false,
            cursor: 0,
            selection: None,
            languages: BTreeMap::new(),
            cache: None,
            message: (String::new(), 0.0),
            scroll_to: None,
            saves: std::collections::VecDeque::new(),
            current: None,
        }
    }
}
impl Workbench {
    pub(super) fn modal_open(&self) -> bool {
        self.settings.is_some() || self.about.is_some() || self.commands
    }
    pub(super) fn open_settings(&mut self) {
        self.settings = Some(self.prefs.clone());
        self.menu = None;
    }
    pub(super) fn dismiss_overlays(&mut self) {
        if self.completion.dismiss() {
            return;
        }
        self.menu = None;
        self.commands = false;
        self.search.open = false;
        self.project_search.close();
        self.settings = None;
        self.about = None;
    }
    pub(super) fn search_has_focus(&self, ctx: &egui::Context) -> bool {
        (self.project_search.open
            && ctx.memory(|memory| memory.has_focus(egui::Id::new("project-query"))))
            || self.search.open
                && ctx.memory(|memory| {
                    memory.has_focus(egui::Id::new("find-query"))
                        || memory.has_focus(egui::Id::new("replace-text"))
                })
    }
    fn zoom_code(&mut self, delta: f32) {
        self.prefs.code_size = (self.prefs.code_size + delta).clamp(8.0, 72.0);
    }
    pub(super) fn zoom_shortcuts(&mut self, ctx: &egui::Context) {
        let steps = ctx.input_mut(|input| {
            let mut steps = 0.0;
            input.events.retain(|event| {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                    && (modifiers.ctrl || modifiers.command)
                    && !modifiers.alt
                {
                    match key {
                        Key::Plus | Key::Equals => steps += 1.0,
                        Key::Minus => steps -= 1.0,
                        _ => return true,
                    }
                    return false;
                }
                true
            });
            steps
        });
        self.zoom_code(steps);
    }
    pub(super) fn language(&self, app: &EditorApp) -> String {
        app.workspace
            .active()
            .map(|doc| {
                self.languages.get(&doc.id).cloned().unwrap_or_else(|| {
                    if doc.key.is_none() {
                        "Plain Text".into()
                    } else {
                        theme::file_kind(&doc.name).1.into()
                    }
                })
            })
            .unwrap_or_default()
    }
    fn enabled(&self, app: &EditorApp, action: Action) -> bool {
        use Action::*;
        match action {
            Unavailable => false,
            WebPreview => app.workspace.active().is_some() || self.project.is_some(),
            StopWebPreview => app.preview.running(),
            Format => app
                .workspace
                .active()
                .is_some_and(|doc| !app.formatter.running(doc.id)),
            CancelFormat => app
                .workspace
                .active()
                .is_some_and(|doc| app.formatter.running(doc.id)),
            Folder => !app.busy,
            Open => !app.busy,
            Save | SaveAs => app.workspace.active().is_some() && !app.busy,
            SaveAll => {
                !app.busy
                    && app
                        .workspace
                        .documents
                        .iter()
                        .any(|doc| doc.is_dirty() && doc.key.is_some())
            }
            Undo => app.workspace.active().is_some_and(Document::can_undo),
            Redo => app.workspace.active().is_some_and(Document::can_redo),
            Close | Cut | Copy | Paste | SelectAll | Find | Replace => {
                app.workspace.active().is_some()
            }
            _ => true,
        }
    }
    fn action(&mut self, app: &mut EditorApp, ctx: &egui::Context, action: Action) {
        use Action::*;
        if !self.enabled(app, action) {
            return;
        }
        self.menu = None;
        match action {
            ProjectSearch => self.begin_project_search(app, ctx),
            New => app.new_document(),
            WebPreview => app.open_web_preview(
                ctx,
                &self.language(app),
                self.project.as_ref().map(|project| project.key.as_str()),
            ),
            StopWebPreview => app.stop_web_preview(),
            Format => app.format_document(ctx, &self.language(app), &self.prefs),
            CancelFormat => app.cancel_formatting(),
            Open => app.open(ctx),
            Folder => {
                app.busy = true;
                platform::open_folder(app.sender.clone(), ctx.clone());
            }
            Save => app.save_document(ctx, false),
            SaveAll => self.saves.extend(
                app.workspace
                    .documents
                    .iter()
                    .filter(|doc| doc.is_dirty() && doc.key.is_some())
                    .map(|doc| doc.id),
            ),
            SaveAs => app.save_document(ctx, true),
            Close => {
                if let Some(doc) = app.workspace.active() {
                    app.request_close(doc.id);
                }
            }
            Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Undo | Redo => app.history(ctx, action == Redo),
            Explorer => {
                let was_search = self.project_search.open;
                self.project_search.close();
                if self.project.is_none() {
                    self.action(app, ctx, Folder);
                } else if was_search {
                    self.prefs.explorer_visible = true;
                    self.outline = false;
                } else {
                    self.prefs.explorer_visible = !self.prefs.explorer_visible;
                    self.outline = false;
                }
            }
            Outline => {
                self.project_search.close();
                self.outline = !self.outline;
                self.prefs.explorer_visible = true;
            }
            Minimap => self.prefs.minimap = !self.prefs.minimap,
            Dark | Light => {
                self.prefs.light = action == Light;
                self.prefs.syntax_theme = "auto".into();
                self.prefs.ui_theme = "auto".into();
            }
            ZoomIn => self.zoom_code(1.0),
            ZoomOut => self.zoom_code(-1.0),
            Settings => self.open_settings(),
            Themes => {
                self.settings_tab = 1;
                self.open_settings();
            }
            About => self.about = Some(about::About::default()),
            Commands => {
                self.commands = true;
                self.query.clear();
            }
            Find | Replace => {
                app.focus_editor = false;
                let selected = app.workspace.active().and_then(|doc| {
                    self.selection.map(|(start, end)| {
                        &doc.text()[doc.char_to_byte(start)..doc.char_to_byte(end)]
                    })
                });
                self.search.begin(
                    action == Replace,
                    selected,
                    self.selection.map_or(self.cursor, |range| range.0),
                    ctx,
                );
                self.settings = None;
                self.about = None;
                self.commands = false;
            }
            SelectAll => {
                if let Some(doc) = app.workspace.active() {
                    set_selection(ctx, doc.id, 0, doc.len_chars());
                    app.focus();
                }
            }
            Copy | Cut => {
                if let Some(doc) = app.workspace.active_mut() {
                    let (start, end) = self.selection.unwrap_or((self.cursor, self.cursor));
                    if start < end {
                        ctx.copy_text(
                            doc.text()[doc.char_to_byte(start)..doc.char_to_byte(end)].into(),
                        );
                        if action == Cut {
                            doc.replace(start..end, "");
                            set_selection(ctx, doc.id, start, start);
                        }
                    }
                    app.focus();
                }
            }
            Paste => {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                app.focus();
            }
            Unavailable => {}
        }
    }

    pub(super) fn show(&mut self, app: &mut EditorApp, ctx: &egui::Context) {
        if !self.initialized {
            theme::install_fonts(ctx);
            self.initialized = true;
            ctx.request_repaint();
            return;
        }
        if self.settings.is_some() {
            self.fonts.request(ctx);
        }
        self.fonts.poll();
        if let Some(error) = self
            .fonts
            .sync(ctx, &mut self.prefs, self.settings.as_mut())
        {
            app.status = error;
        }
        if !app.busy
            && let Some(id) = self.saves.pop_front()
        {
            app.save_document_id(ctx, id, false);
        }
        let current = app.workspace.active().map(|doc| doc.id);
        if self.current != current {
            self.current = current;
            self.cursor = 0;
            self.selection = None;
            if let Some(id) = current
                && let Some(state) =
                    egui::TextEdit::load_state(ctx, egui::Id::new(("document", id)))
                && let Some(range) = state.cursor.char_range()
            {
                self.cursor = range.primary.index;
                self.selection = Some((
                    range.primary.index.min(range.secondary.index),
                    range.primary.index.max(range.secondary.index),
                ));
            }
        }
        self.finish_project_jump(app, ctx);
        if self.search.open
            && let Some(doc) = app.workspace.active()
        {
            self.search.refresh(doc);
        }
        let c = Colors::new(&self.prefs);
        if self.applied.as_ref() != Some(&self.prefs) {
            theme::apply(ctx, &self.prefs, &c);
            self.applied = Some(self.prefs.clone());
        }
        if self.logo.is_none() {
            let image = image::load_from_memory(include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../profile/assets/app-icons/jotta-text-256.png"
            )))
            .expect("bundled logo")
            .to_rgba8();
            self.logo = Some(ctx.load_texture(
                "jotta-logo",
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    image.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            ));
        }
        let title = app.workspace.active().map_or_else(
            || "Jotta Text".into(),
            |doc| format!("{} - Jotta Text", doc.name),
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        if app.pending_close.is_none() && !app.confirm_exit {
            if !self.modal_open()
                && ctx.input_mut(|input| {
                    input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::F)
                })
            {
                self.action(app, ctx, Action::ProjectSearch);
            }
            if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F)) {
                self.action(app, ctx, Action::Find);
            }
            if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::H)) {
                self.action(app, ctx, Action::Replace);
            }
            if ctx
                .input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::P))
            {
                self.action(app, ctx, Action::Commands);
            }
            for (index, key) in [Key::F, Key::E, Key::V, Key::T, Key::P, Key::H]
                .into_iter()
                .enumerate()
            {
                if ctx.input_mut(|input| input.consume_key(Modifiers::ALT, key)) {
                    self.menu = Some(index);
                    self.menu_at = pos2(44.0, theme::MENU_HEIGHT);
                }
            }
        }
        egui::TopBottomPanel::top("jotta-menu")
            .exact_height(theme::MENU_HEIGHT)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.header(ui, &c));
        egui::TopBottomPanel::bottom("jotta-status")
            .exact_height(theme::STATUS_HEIGHT)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.status(ui, app, &c));
        egui::SidePanel::left("jotta-rail")
            .exact_width(theme::RAIL_WIDTH + 1.0)
            .resizable(false)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.rail(ui, app, &c));
        if self.prefs.explorer_visible
            && (self.project.is_some() || self.outline || self.project_search.open)
        {
            let side = egui::SidePanel::left("jotta-explorer")
                .default_width(self.prefs.explorer_width + 1.0)
                .width_range(141.0..=601.0)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    if self.project_search.open {
                        self.project_search_panel(ui, app, &c);
                    } else {
                        self.explorer(ui, app, &c);
                    }
                });
            self.prefs.explorer_width = side.response.rect.width() - 1.0;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(c.background))
            .show(ctx, |ui| {
                let whole = ui.max_rect();
                let tabs = Rect::from_min_size(whole.min, vec2(whole.width(), theme::TAB_HEIGHT));
                self.tabs(ui, tabs, app, &c);
                let mut body = Rect::from_min_max(pos2(whole.left(), tabs.bottom()), whole.max);
                if self.language(app) == "Markdown" && app.workspace.active().is_some() {
                    body.min.y += self.markdown(ui, body, app, &c);
                }
                if app.workspace.active().is_none() {
                    self.welcome(ui, body, app, &c);
                } else {
                    self.editor(ui, body, app, &c);
                }
            });
        self.popup(ctx, app, &c);
        self.settings(ctx, app, &c);
        self.overlays(ctx, app, &c);
    }

    fn header(&mut self, ui: &mut Ui, c: &Colors) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, c.title);
        if let Some(logo) = &self.logo {
            ui.painter().image(
                logo.id(),
                Rect::from_min_size(rect.min + vec2(10.0, 4.0), vec2(20.0, 20.0)),
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min + vec2(36.0, 7.0), vec2(1.0, 14.0)),
            0,
            c.line,
        );
        let mut x = rect.left() + 44.0;
        for (index, label) in ["File", "Edit", "View", "Tools", "Preferences", "Help"]
            .into_iter()
            .enumerate()
        {
            let font = FontId::proportional(self.prefs.ui_size);
            let width = ui
                .painter()
                .layout_no_wrap(label.into(), font.clone(), c.text)
                .size()
                .x
                + 24.0;
            let bounds = Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height()));
            let response = ui.interact(bounds, egui::Id::new(("main-menu", index)), Sense::click());
            if response.hovered() || self.menu == Some(index) {
                ui.painter()
                    .rect_filled(bounds.shrink2(vec2(2.0, 3.0)), 4, c.hover);
            }
            ui.painter().text(
                bounds.center() - vec2(0.0, 1.5),
                Align2::CENTER_CENTER,
                label,
                font,
                c.text,
            );
            if response.clicked() {
                self.menu = if self.menu == Some(index) {
                    None
                } else {
                    Some(index)
                };
                self.menu_at = bounds.left_bottom();
                self.menu_selected = None;
            } else if response.hovered() && self.menu.is_some() {
                self.menu = Some(index);
                self.menu_at = bounds.left_bottom();
            }
            x += width;
        }
        ui.painter().rect_filled(
            Rect::from_min_size(
                pos2(rect.left(), rect.bottom() - 1.0),
                vec2(rect.width(), 1.0),
            ),
            0,
            c.line,
        );
    }

    fn rail(&mut self, ui: &mut Ui, app: &mut EditorApp, c: &Colors) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, c.surface);
        ui.painter().rect_filled(
            Rect::from_min_size(
                pos2(rect.right() - 2.0, rect.top()),
                vec2(2.0, rect.height()),
            ),
            0,
            c.line,
        );
        for (index, (icon, label, action)) in [
            (
                "folder",
                if self.project.is_some() {
                    "Toggle Explorer"
                } else {
                    "Open Folder…"
                },
                Action::Explorer,
            ),
            (
                "search",
                "Search Project (Ctrl+Shift+F)",
                Action::ProjectSearch,
            ),
            ("outline", "Document outline", Action::Outline),
            ("live-preview", "Web Preview", Action::WebPreview),
            ("formatter", "Format Document", Action::Format),
        ]
        .into_iter()
        .enumerate()
        {
            let button = Rect::from_min_size(
                rect.min + vec2(0.0, 8.0 + index as f32 * 40.0),
                vec2(36.0, 36.0),
            );
            let response = ui
                .interact(button, egui::Id::new(("rail", index)), Sense::click())
                .on_hover_text(label);
            let active = (action == Action::WebPreview && app.preview.running())
                || self.prefs.explorer_visible
                    && ((action == Action::ProjectSearch && self.project_search.open)
                        || (action == Action::Explorer
                            && self.project.is_some()
                            && !self.outline
                            && !self.project_search.open)
                        || (action == Action::Outline && self.outline));
            if active || response.hovered() {
                ui.painter()
                    .rect_filled(button.shrink2(vec2(3.0, 3.0)), 4, c.hover);
            }
            if active {
                ui.painter().rect_filled(
                    Rect::from_min_size(button.min + vec2(0.0, 8.0), vec2(2.0, 20.0)),
                    0,
                    c.accent,
                );
            }
            theme::icon(
                ui.painter(),
                icon,
                button.min + vec2(8.5, 8.5),
                19.0,
                if response.hovered() { c.text } else { c.dim },
            );
            if response.clicked() {
                self.action(app, ui.ctx(), action);
            }
        }
    }

    fn explorer(&mut self, ui: &mut Ui, app: &mut EditorApp, c: &Colors) {
        let rect = ui.max_rect();
        ui.set_min_size(rect.size());
        ui.painter().rect_filled(rect, 0, c.sidebar);
        ui.painter().rect_filled(
            Rect::from_min_size(
                pos2(rect.right() - 2.0, rect.top()),
                vec2(2.0, rect.height()),
            ),
            0,
            c.line,
        );
        let heading = if self.outline { "OUTLINE" } else { "EXPLORER" };
        ui.painter().text(
            rect.min + vec2(12.0, 17.0),
            Align2::LEFT_CENTER,
            heading,
            FontId::proportional(self.prefs.ui_size * 12.0 / 14.0),
            c.dim,
        );
        let close = Rect::from_min_size(
            pos2(rect.right() - 30.0, rect.top() + 4.0),
            vec2(26.0, 26.0),
        );
        theme::icon(
            ui.painter(),
            "close",
            close.min + vec2(5.0, 5.0),
            16.0,
            c.dim,
        );
        if ui
            .interact(close, egui::Id::new("explorer-close"), Sense::click())
            .clicked()
        {
            self.prefs.explorer_visible = false;
        }
        let content = Rect::from_min_max(
            pos2(rect.left(), rect.top() + 34.0),
            rect.max - vec2(2.0, 0.0),
        );
        let mut open = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("project-tree")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.outline {
                        if let Some(doc) = app.workspace.active() {
                            for (line, text) in doc.text().lines().enumerate() {
                                let trimmed = text.trim_start();
                                if ["fn ", "pub fn ", "function ", "class ", "def ", "#"]
                                    .iter()
                                    .any(|prefix| trimmed.starts_with(prefix))
                                {
                                    let (row, response) = ui.allocate_exact_size(
                                        vec2(content.width(), 28.0),
                                        Sense::click(),
                                    );
                                    if response.hovered() {
                                        ui.painter().rect_filled(row, 0, c.hover);
                                    }
                                    theme::icon(
                                        ui.painter(),
                                        "outline",
                                        row.min + vec2(12.0, 6.0),
                                        16.0,
                                        c.dim,
                                    );
                                    clipped_text(
                                        ui,
                                        row.shrink2(vec2(36.0, 0.0)),
                                        trimmed,
                                        FontId::proportional(13.0),
                                        c.text,
                                    );
                                    if response.clicked() {
                                        self.scroll_to =
                                            Some(line as f32 * self.prefs.line_pixels());
                                        app.focus_editor = true;
                                    }
                                }
                            }
                        }
                    } else if let Some(project) = &self.project {
                        let project_key = project.key.clone();
                        let collapsed = self.expanded.contains(&format!("!{project_key}"));
                        let (row, response) =
                            ui.allocate_exact_size(vec2(content.width(), 28.0), Sense::click());
                        theme::icon(
                            ui.painter(),
                            if collapsed {
                                "arrow-right"
                            } else {
                                "arrow-down"
                            },
                            row.min + vec2(8.0, 7.0),
                            12.0,
                            c.dim,
                        );
                        theme::icon(
                            ui.painter(),
                            "file-folder",
                            row.min + vec2(23.0, 5.0),
                            18.0,
                            theme::file_color(&self.prefs, "file-folder"),
                        );
                        clipped_text(
                            ui,
                            Rect::from_min_max(
                                row.min + vec2(47.0, 0.0),
                                row.max - vec2(10.0, 0.0),
                            ),
                            &project.name,
                            FontId::proportional(13.0),
                            c.text,
                        );
                        if response.clicked() {
                            let key = format!("!{project_key}");
                            if !self.expanded.remove(&key) {
                                self.expanded.insert(key);
                            }
                        }
                        if !collapsed {
                            let mut skip = None;
                            for entry in &project.entries {
                                if skip.is_some_and(|depth| entry.depth > depth) {
                                    continue;
                                }
                                skip = None;
                                if !self.prefs.show_hidden && entry.name.starts_with('.') {
                                    if entry.directory {
                                        skip = Some(entry.depth);
                                    }
                                    continue;
                                }
                                let (row, response) = ui.allocate_exact_size(
                                    vec2(content.width(), 28.0),
                                    Sense::click(),
                                );
                                if app.workspace.active().and_then(|doc| doc.key.as_ref())
                                    == Some(&entry.key)
                                {
                                    ui.painter().rect_filled(row, 0, c.selected_row);
                                } else if response.hovered() {
                                    ui.painter().rect_filled(row, 0, c.hover);
                                }
                                let indent = 8.0 + entry.depth as f32 * 14.0;
                                let icon = if entry.directory {
                                    "file-folder"
                                } else {
                                    theme::file_kind(&entry.name).0
                                };
                                if entry.directory {
                                    theme::icon(
                                        ui.painter(),
                                        if self.expanded.contains(&entry.key) {
                                            "arrow-down"
                                        } else {
                                            "arrow-right"
                                        },
                                        row.min + vec2(indent, 7.0),
                                        12.0,
                                        c.dim,
                                    );
                                }
                                theme::icon(
                                    ui.painter(),
                                    icon,
                                    row.min + vec2(indent + 15.0, 5.0),
                                    18.0,
                                    theme::file_color(&self.prefs, icon),
                                );
                                clipped_text(
                                    ui,
                                    Rect::from_min_max(
                                        row.min + vec2(indent + 39.0, 0.0),
                                        row.max - vec2(10.0, 0.0),
                                    ),
                                    &entry.name,
                                    FontId::proportional(13.0),
                                    c.text,
                                );
                                if response.clicked() {
                                    if entry.directory {
                                        if !self.expanded.remove(&entry.key) {
                                            self.expanded.insert(entry.key.clone());
                                        }
                                    } else {
                                        open = Some(entry.key.clone());
                                    }
                                }
                                if entry.directory && !self.expanded.contains(&entry.key) {
                                    skip = Some(entry.depth);
                                }
                            }
                        }
                    }
                });
        });
        if let Some(key) = open {
            app.busy = true;
            platform::open_path(app.sender.clone(), ui.ctx().clone(), key);
        }
    }

    fn tabs(&mut self, ui: &mut Ui, rect: Rect, app: &mut EditorApp, c: &Colors) {
        ui.painter().rect_filled(rect, 0, c.surface);
        ui.painter().rect_filled(
            Rect::from_min_size(
                pos2(rect.left(), rect.bottom() - 1.0),
                vec2(rect.width(), 1.0),
            ),
            0,
            c.line,
        );
        let markdown = self.language(app) == "Markdown";
        let tools = if markdown { 120.0 } else { 92.0 };
        let count = app.workspace.documents.len().max(1);
        let mut capacity = ((rect.width() - tools) / 100.0).floor().max(1.0) as usize;
        let overflow = count > capacity;
        if overflow {
            capacity = ((rect.width() - tools - 48.0) / 100.0).floor().max(1.0) as usize;
        }
        self.tab_offset = self.tab_offset.min(count.saturating_sub(capacity));
        if app.reveal_tab {
            if app.workspace.active < self.tab_offset {
                self.tab_offset = app.workspace.active;
            } else if app.workspace.active >= self.tab_offset + capacity {
                self.tab_offset = app.workspace.active - capacity + 1;
            }
            app.reveal_tab = false;
        }
        let tabs_width = rect.width() - tools - if overflow { 48.0 } else { 0.0 };
        let visible = count.min(capacity);
        let tab_width = (tabs_width / visible as f32).clamp(1.0, 140.0);
        let used = tab_width * visible as f32;
        let gap = Rect::from_min_size(
            rect.min + vec2(used, 0.0),
            vec2(tabs_width - used, rect.height()),
        );
        let gap_clicked = gap.is_positive()
            && ui
                .interact(gap, egui::Id::new("tab-gap"), Sense::CLICK)
                .clicked();
        // egui counts clicks across widgets. Require both clicks in the gap,
        // even when closing the last visible tab exposes space under the mouse.
        if ui.input(|i| i.pointer.any_click()) {
            let previous = self.empty_tab_click.take();
            if gap_clicked && let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                let now = ui.input(|i| i.time);
                let options = ui.ctx().options(|o| o.input_options);
                if previous.is_some_and(|(time, point)| {
                    now - time < options.max_double_click_delay
                        && pos.distance(point) <= options.max_click_dist
                }) {
                    self.action(app, ui.ctx(), Action::New);
                } else {
                    self.empty_tab_click = Some((now, pos));
                }
            }
        }
        let mut selected = None;
        let mut close = None;
        for index in self.tab_offset..count.min(self.tab_offset + capacity) {
            let bounds = Rect::from_min_size(
                rect.min + vec2((index - self.tab_offset) as f32 * tab_width, 0.0),
                vec2(tab_width, 28.0),
            );
            let active = index == app.workspace.active;
            let response = ui.interact(bounds, egui::Id::new(("tab", index)), Sense::click());
            ui.painter().rect_filled(
                bounds,
                0,
                if active {
                    c.background
                } else if response.hovered() {
                    c.hover
                } else {
                    c.surface
                },
            );
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(bounds.right() - 1.0, bounds.top()), vec2(1.0, 28.0)),
                0,
                c.line,
            );
            if active {
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        pos2(bounds.left(), bounds.bottom() - 1.0),
                        vec2(tab_width, 1.0),
                    ),
                    0,
                    c.accent,
                );
            }
            let doc = app.workspace.documents.get(index);
            let name = doc.map_or("Welcome", |doc| doc.name.as_str());
            let (icon, _, short) = theme::file_kind(name);
            if doc.is_some_and(|doc| doc.key.is_some()) && !short.is_empty() {
                ui.painter().text(
                    bounds.min + vec2(15.0, 14.0),
                    Align2::CENTER_CENTER,
                    short,
                    FontId::proportional(12.0),
                    theme::file_color(&self.prefs, icon),
                );
            } else {
                theme::icon(
                    ui.painter(),
                    if doc.is_some() { "file" } else { "code" },
                    bounds.min + vec2(6.0, 6.0),
                    16.0,
                    c.dim,
                );
            }
            clipped_text(
                ui,
                Rect::from_min_max(bounds.min + vec2(31.0, 0.0), bounds.max - vec2(23.0, 0.0)),
                name,
                FontId::proportional(13.0),
                if active { c.text } else { c.dim },
            );
            let close_bounds = Rect::from_center_size(
                pos2(bounds.right() - 13.0, bounds.center().y),
                vec2(20.0, 24.0),
            );
            if doc.is_some_and(Document::is_dirty) {
                ui.painter()
                    .circle_filled(close_bounds.center(), 3.0, c.accent);
            } else {
                let center = close_bounds.center();
                ui.painter().line_segment(
                    [center - vec2(3.0, 3.0), center + vec2(3.0, 3.0)],
                    Stroke::new(2.5, c.dim),
                );
                ui.painter().line_segment(
                    [center + vec2(-3.0, 3.0), center + vec2(3.0, -3.0)],
                    Stroke::new(2.5, c.dim),
                );
            }
            if ui
                .interact(
                    close_bounds,
                    egui::Id::new(("tab-close", index)),
                    Sense::click(),
                )
                .clicked()
            {
                close = doc.map(|doc| doc.id);
            } else if response.clicked() {
                selected = Some(index);
            }
        }
        if let Some(index) = selected {
            app.workspace.active = index;
            self.cursor = 0;
            self.selection = None;
            app.focus();
        }
        if let Some(id) = close {
            app.request_close(id);
        }
        if overflow {
            for (index, icon) in ["arrow-left", "arrow-right"].into_iter().enumerate() {
                let button = Rect::from_min_size(
                    pos2(
                        rect.right() - tools - 48.0 + index as f32 * 24.0,
                        rect.top(),
                    ),
                    vec2(24.0, 28.0),
                );
                if icon_button(ui, button, icon, icon, c, true).clicked() {
                    if index == 0 {
                        self.tab_offset = self.tab_offset.saturating_sub(1);
                    } else {
                        self.tab_offset = (self.tab_offset + 1).min(count.saturating_sub(capacity));
                    }
                }
            }
        }
        let mut buttons = vec![
            ("plus", "New File", Action::New),
            ("formatter", "Format Document", Action::Format),
        ];
        if markdown {
            buttons.push(("markdown-preview", "Markdown Preview", Action::Unavailable));
        }
        buttons.push(("", "Editor Actions", Action::Commands));
        ui.painter().rect_filled(
            Rect::from_min_size(pos2(rect.right() - tools, rect.top()), vec2(1.0, 28.0)),
            0,
            c.line,
        );
        for (index, (icon, label, action)) in buttons.into_iter().enumerate() {
            let button = Rect::from_min_size(
                pos2(
                    rect.right() - tools + 4.0 + index as f32 * 28.0,
                    rect.top() + 2.0,
                ),
                vec2(26.0, 24.0),
            );
            if icon_button(ui, button, icon, label, c, self.enabled(app, action)).clicked() {
                self.action(app, ui.ctx(), action);
            }
        }
    }

    fn welcome(&mut self, ui: &mut Ui, rect: Rect, app: &mut EditorApp, c: &Colors) {
        let width = 360.0_f32.min(rect.width() - 40.0).max(1.0);
        let left = rect.center().x - width / 2.0;
        let top = rect.top() + ((rect.height() - 480.0) / 2.0).max(20.0);
        if let Some(logo) = &self.logo {
            ui.painter().image(
                logo.id(),
                Rect::from_min_size(pos2(rect.center().x - 50.0, top), vec2(100.0, 100.0)),
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.painter().text(
            pos2(rect.center().x, top + 136.0),
            Align2::CENTER_CENTER,
            "Jotta Text",
            FontId::new(24.0, egui::FontFamily::Name("rubik-semibold".into())),
            c.text,
        );
        ui.painter().text(
            pos2(rect.center().x, top + 169.0),
            Align2::CENTER_CENTER,
            "A clean space for code.",
            FontId::proportional(14.0),
            c.dim,
        );
        for (index, (keys, label, action)) in [
            (vec!["Ctrl", "P"], "Quick open", Action::Open),
            (vec!["Ctrl", "Shift", "P"], "Commands", Action::Commands),
            (vec!["Ctrl", "O"], "Open file", Action::Open),
            (vec!["Ctrl", "Shift", "O"], "Open folder", Action::Folder),
            (vec!["Ctrl", "N"], "New file", Action::New),
        ]
        .into_iter()
        .enumerate()
        {
            let y = top + 204.0 + index as f32 * 36.0;
            let bounds = Rect::from_min_size(pos2(left - 8.0, y - 2.0), vec2(width + 16.0, 32.0));
            let response = ui.interact(bounds, egui::Id::new(("welcome", index)), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(bounds, 4, c.surface);
            }
            let mut x = left;
            for (i, key) in keys.into_iter().enumerate() {
                if i > 0 {
                    ui.painter().text(
                        pos2(x + 7.0, y + 13.0),
                        Align2::CENTER_CENTER,
                        "+",
                        FontId::proportional(12.0),
                        c.dim,
                    );
                    x += 14.0;
                }
                let font = FontId::proportional(12.0);
                let w = ui
                    .painter()
                    .layout_no_wrap(key.into(), font.clone(), c.dim)
                    .size()
                    .x
                    + 12.0;
                ui.painter()
                    .rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, 25.0)), 4, c.line);
                ui.painter().rect_filled(
                    Rect::from_min_size(pos2(x + 1.0, y + 1.0), vec2(w - 2.0, 22.0)),
                    3,
                    c.input,
                );
                ui.painter().text(
                    pos2(x + w / 2.0, y + 12.0),
                    Align2::CENTER_CENTER,
                    key,
                    font,
                    c.dim,
                );
                x += w + 5.0;
            }
            ui.painter().text(
                pos2(left + width, y + 13.0),
                Align2::RIGHT_CENTER,
                label,
                FontId::proportional(13.0),
                c.dim,
            );
            if response.clicked() {
                self.action(app, ui.ctx(), action);
            }
        }
    }

    fn editor(&mut self, ui: &mut Ui, rect: Rect, app: &mut EditorApp, c: &Colors) {
        self.search.editor_rect = Some(rect);
        let editor_interactive = self.menu.is_none()
            && !self.modal_open()
            && app.pending_close.is_none()
            && !app.confirm_exit;
        if !self.modal_open()
            && self.menu.is_none()
            && app.pending_close.is_none()
            && !app.confirm_exit
            && ui.rect_contains_pointer(rect)
        {
            let factor = ui.input(|input| input.zoom_delta());
            self.zoom_code(self.prefs.code_size * (factor - 1.0));
        }
        let language = self.language(app);
        let prefs = self.prefs.clone();
        let minimap = prefs.minimap && rect.width() >= 500.0;
        let text_rect = Rect::from_min_max(
            rect.min,
            rect.max - vec2(if minimap { theme::MINIMAP_WIDTH } else { 0.0 }, 0.0),
        );
        let doc = app.workspace.active_mut().unwrap();
        let id = egui::Id::new(("document", doc.id));
        let focus = editor_interactive
            && !(self.search.open && self.search.focus)
            && (app.focus_editor || ui.memory(|memory| memory.focused().is_none()))
            && ui.memory(|memory| memory.allows_interaction(ui.layer_id()));
        if focus && !ui.memory(|memory| memory.has_focus(id)) {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        if let Some(range) =
            egui::TextEdit::load_state(ui.ctx(), id).and_then(|state| state.cursor.char_range())
        {
            doc.select(range.secondary.index, range.primary.index);
        }
        let editing = editor_interactive && ui.memory(|m| m.has_focus(id));
        if editing {
            // egui sets the code editor's keyboard focus lock one frame after
            // gaining focus. Keep Tab and arrows in the editor even on that frame.
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            app.reveal_caret |=
                self.completion
                    .before(ui.ctx(), doc, &language, &prefs, &mut app.status);
        } else {
            self.completion.dismiss();
        }
        let mut popup_caret = None;
        let line_count = (doc.len_lines() - usize::from(doc.text().ends_with('\n'))).max(1);
        let char_width =
            ui.fonts_mut(|fonts| fonts.glyph_width(&FontId::monospace(prefs.code_size), '0'));
        let gutter = line_count.to_string().len() as f32 * char_width + 20.0;
        let line_height = prefs.line_pixels();
        let caret_line = doc.cursor_position(doc.selection().caret).0;
        let mut scroll = Vec2::ZERO;
        let mut content_height = 0.0;
        ui.scope_builder(egui::UiBuilder::new().max_rect(text_rect), |ui| {
            ui.set_clip_rect(text_rect);
            let mut area = egui::ScrollArea::both()
                .id_salt(("editor-scroll", doc.id))
                .auto_shrink([false, false]);
            if let Some(y) = self.scroll_to.take() {
                area = area.vertical_scroll_offset(y.max(0.0));
            }
            let output = area.show_viewport(ui, |ui, viewport| {
                let origin = ui.max_rect().min;
                if prefs.highlight_line {
                    let row = Rect::from_min_size(
                        pos2(
                            text_rect.left() + gutter,
                            origin.y + 5.0 + (caret_line - 1) as f32 * line_height,
                        ),
                        vec2(text_rect.width() - gutter, line_height),
                    );
                    ui.painter().rect_filled(row, 0, c.current_line);
                }
                let code = Rect::from_min_max(
                    origin
                        + vec2(
                            gutter,
                            5.0 + (line_height - (prefs.code_size * prefs.code_font_scale).round())
                                / 2.0,
                        ),
                    pos2(
                        (origin.x + viewport.width()).max(origin.x + gutter + 10.0),
                        origin.y + viewport.height(),
                    ),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(code), |ui| {
                    let cache = &mut self.cache;
                    let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, width: f32| {
                        let text = buffer.as_str();
                        let wrap = if prefs.word_wrap {
                            width
                        } else {
                            f32::INFINITY
                        };
                        if let Some(cache) = cache.as_ref()
                            && cache.language == language
                            && cache.prefs == prefs
                            && cache.width == wrap
                            && cache.job.text == text
                        {
                            let galley = ui.fonts_mut(|fonts| fonts.layout_job(cache.job.clone()));
                            return crate::color_swatches::wrapped_spacing(
                                galley,
                                &cache.swatches,
                                crate::color_swatches::gap(&prefs),
                            );
                        }
                        let mut job = syntax::layout(text, &language, &prefs, c);
                        let swatches = if prefs.color_swatches
                            && crate::color_swatches::supported(&language)
                        {
                            crate::color_swatches::find(text)
                        } else {
                            Vec::new()
                        };
                        let gap = crate::color_swatches::gap(&prefs);
                        crate::color_swatches::reserve(&mut job, &swatches, gap);
                        job.wrap.max_width = if prefs.word_wrap && !swatches.is_empty() {
                            (wrap - gap).max(1.0)
                        } else {
                            wrap
                        };
                        let galley = crate::color_swatches::wrapped_spacing(
                            ui.fonts_mut(|fonts| fonts.layout_job(job.clone())),
                            &swatches,
                            gap,
                        );
                        *cache = Some(LayoutCache {
                            language: language.clone(),
                            prefs: prefs.clone(),
                            width: wrap,
                            job,
                            swatches,
                        });
                        galley
                    };
                    let highlights = ui.painter().add(egui::Shape::Noop);
                    doc.begin_edit();
                    let mut result = egui::TextEdit::multiline(&mut Buffer(doc))
                        .id(id)
                        .cursor_at_end(false)
                        .code_editor()
                        .interactive(editor_interactive)
                        .frame(false)
                        .margin(egui::Margin::ZERO)
                        .font(FontId::monospace(prefs.code_size))
                        .desired_width(code.width())
                        .desired_rows(1)
                        .min_size(code.size())
                        .layouter(&mut layouter)
                        .show(ui);
                    if let Some(range) = result.cursor_range {
                        doc.select(range.secondary.index, range.primary.index);
                    }
                    doc.end_edit();
                    if editing {
                        self.completion
                            .after(doc, &language, &prefs, result.response.changed());
                        popup_caret = Some(
                            result
                                .galley
                                .pos_from_cursor(egui::text::CCursor::new(doc.selection().caret))
                                .translate(result.galley_pos.to_vec2()),
                        );
                    }
                    // A tab click also counts as a click outside TextEdit. Restore
                    // the requested focus after egui has processed that click.
                    if focus && app.focus_editor {
                        result.response.request_focus();
                        app.focus_editor = false;
                    }
                    if std::mem::take(&mut app.reveal_caret) {
                        let cursor = result
                            .galley
                            .pos_from_cursor(egui::text::CCursor::new(doc.selection().caret));
                        ui.scroll_to_rect(cursor.translate(result.galley_pos.to_vec2()), None);
                    }
                    if let Some((id, index)) = self.project_search.reveal
                        && id == doc.id
                    {
                        let cursor = result
                            .galley
                            .pos_from_cursor(egui::text::CCursor::new(index));
                        ui.scroll_to_rect(
                            cursor.translate(result.galley_pos.to_vec2()),
                            Some(egui::Align::Center),
                        );
                        self.project_search.reveal = None;
                    }
                    if self.search.open {
                        ui.painter().with_clip_rect(result.text_clip_rect).set(
                            highlights,
                            self.search.highlights(
                                &result.galley,
                                result.galley_pos,
                                result.text_clip_rect,
                                c,
                            ),
                        );
                        if self.search.reveal
                            && let Some(hit) = self.search.current()
                        {
                            let cursor = result
                                .galley
                                .pos_from_cursor(egui::text::CCursor::new(hit.chars.start));
                            ui.scroll_to_rect(
                                cursor.translate(result.galley_pos.to_vec2()),
                                Some(egui::Align::Center),
                            );
                            self.search.reveal = false;
                        }
                    }

                    let extra = if prefs.scroll_past_end {
                        (viewport.height() - line_height).max(0.0)
                    } else {
                        0.0
                    };
                    ui.expand_to_include_rect(Rect::from_min_size(
                        code.min,
                        vec2(code.width(), result.galley.size().y + extra),
                    ));
                    if let Some(cache) = cache.as_ref() {
                        let gap = crate::color_swatches::gap(&prefs);
                        let size = (gap - 6.0).max(4.0);
                        for (hit, cursor) in crate::color_swatches::visible(
                            &result.galley,
                            &cache.swatches,
                            result.galley_pos,
                            result.text_clip_rect,
                        ) {
                            let position = cursor.min
                                + vec2(
                                    -gap + 2.0,
                                    (cursor.height() - size) / 2.0
                                        - (line_height
                                            - (prefs.code_size * prefs.code_font_scale).round())
                                            / 2.0,
                                );
                            let square = Rect::from_min_size(position, vec2(size, size));
                            if !result.text_clip_rect.intersects(square) {
                                continue;
                            }
                            let painter = ui.painter().with_clip_rect(result.text_clip_rect);
                            painter.rect_filled(square.expand(1.0), 0, c.line);
                            let tile = size / 3.0;
                            for row in 0..3 {
                                for column in 0..3 {
                                    painter.rect_filled(
                                        Rect::from_min_size(
                                            position
                                                + vec2(column as f32 * tile, row as f32 * tile),
                                            vec2(tile, tile),
                                        ),
                                        0,
                                        if (row + column) % 2 == 0 {
                                            Color32::from_gray(220)
                                        } else {
                                            Color32::from_gray(150)
                                        },
                                    );
                                }
                            }
                            painter.rect_filled(square, 0, hit.color);
                            ui.interact(
                                square,
                                egui::Id::new(("color-swatch", doc.id, hit.bytes.start)),
                                Sense::hover(),
                            )
                            .on_hover_text(&cache.job.text[hit.bytes.clone()]);
                        }
                    }
                    if let Some(range) = result.cursor_range {
                        self.cursor = range.primary.index;
                        self.selection = Some((
                            range.primary.index.min(range.secondary.index),
                            range.primary.index.max(range.secondary.index),
                        ));
                    }
                    result.state.clear_undoer();
                    result.state.store(ui.ctx(), id);
                });
                let painter = ui.painter().with_clip_rect(text_rect);
                painter.rect_filled(
                    Rect::from_min_size(
                        pos2(text_rect.left(), origin.y),
                        vec2(gutter, ui.min_rect().height().max(text_rect.height())),
                    ),
                    0,
                    c.background,
                );
                let first = (viewport.top() / line_height).floor().max(0.0) as usize;
                let last = ((viewport.bottom() / line_height).ceil() as usize + 1)
                    .min(line_count.max(caret_line));
                for line in first..last {
                    painter.text(
                        pos2(
                            text_rect.left() + gutter - 10.0,
                            origin.y + 5.0 + line as f32 * line_height + line_height / 2.0,
                        ),
                        Align2::RIGHT_CENTER,
                        (line + 1).to_string(),
                        FontId::monospace(prefs.code_size),
                        if line + 1 == caret_line {
                            c.text
                        } else {
                            c.faint
                        },
                    );
                }
                if prefs.show_column_guide && prefs.line_limit > 0 {
                    let x = origin.x + gutter + prefs.line_limit as f32 * char_width;
                    if x < text_rect.right() {
                        painter.line_segment(
                            [pos2(x, text_rect.top()), pos2(x, text_rect.bottom())],
                            Stroke::new(1.0, c.line),
                        );
                    }
                }
            });
            scroll = output.state.offset;
            content_height = output.content_size.y;
        });
        if let Some(caret) = popup_caret
            && self.completion.show(ui.ctx(), caret, text_rect, c)
        {
            self.completion.click(ui.ctx(), doc, &prefs);
            app.focus_editor = true;
            app.reveal_caret = true;
        }
        if minimap {
            let map = Rect::from_min_max(pos2(text_rect.right(), rect.top()), rect.max);
            let painter = ui.painter().with_clip_rect(map);
            painter.rect_filled(map, 0, c.background);
            let ratio = 2.0 / line_height;
            let height = (text_rect.height() * ratio)
                .min(map.height())
                .min(line_count as f32 * 2.0 + 2.0)
                .max(6.0);
            let visible = Rect::from_min_size(
                pos2(map.left(), map.top() + 5.0 + scroll.y * ratio),
                vec2(map.width(), height),
            );
            painter.rect_filled(
                visible,
                0,
                Color32::from_rgba_unmultiplied(c.text.r(), c.text.g(), c.text.b(), 30),
            );
            painter.rect_filled(
                Rect::from_min_size(visible.min, vec2(visible.width(), 2.0)),
                0,
                c.accent,
            );
            if let Some(cache) = &self.cache {
                let job = &cache.job;
                let mut mesh = egui::Mesh::default();
                let mut line = 0;
                let mut column = 0;
                'sections: for section in &job.sections {
                    for ch in job.text[section.byte_range.clone()].chars() {
                        if line as f32 * 2.0 >= map.height() - 8.0 {
                            break 'sections;
                        }
                        if ch == '\n' {
                            line += 1;
                            column = 0;
                            continue;
                        }
                        if ch == '\r' {
                            continue;
                        }
                        if !ch.is_whitespace() && column < 120 {
                            mesh.add_colored_rect(
                                Rect::from_min_size(
                                    pos2(
                                        (map.left() + 1.0 + column as f32 * 0.8).round(),
                                        map.top() + 8.0 + line as f32 * 2.0,
                                    ),
                                    vec2(1.0, 1.0),
                                ),
                                section.format.color,
                            );
                        }
                        column += if ch == '\t' { prefs.indent_size } else { 1 };
                    }
                }
                painter.add(egui::Shape::mesh(mesh));
            }
            let response = ui.interact(map, egui::Id::new("minimap"), Sense::click_and_drag());
            if (response.clicked() || response.dragged())
                && content_height > text_rect.height()
                && let Some(point) = response.interact_pointer_pos()
            {
                self.scroll_to =
                    Some(((point.y - map.top()) / ratio - text_rect.height() / 2.0).max(0.0));
            }
        }
    }

    fn markdown(&mut self, ui: &mut Ui, rect: Rect, app: &mut EditorApp, c: &Colors) -> f32 {
        let names = [
            "heading",
            "bold",
            "italic",
            "underline",
            "strike",
            "subscript",
            "superscript",
            "link",
            "image",
            "code",
            "code-block",
            "quote",
            "list",
            "ordered-list",
            "task-list",
            "rule",
            "table",
            "braces",
        ];
        let mut x = rect.left() + 4.0;
        let mut y = rect.top() + 4.0;
        for name in names {
            if x + 28.0 > rect.right() {
                x = rect.left() + 4.0;
                y += 34.0;
            }
            let button = Rect::from_min_size(pos2(x, y), vec2(28.0, 26.0));
            if icon_button(ui, button, &format!("md-{name}"), name, c, true).clicked() {
                self.markdown_edit(app, ui.ctx(), name);
            }
            x += 30.0;
        }
        for (label, width) in [("HTML", 46.0), ("PDF", 38.0)] {
            if x + width > rect.right() {
                x = rect.left() + 4.0;
                y += 34.0;
            }
            ui.painter().text(
                pos2(x + width / 2.0, y + 13.0),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(13.0),
                c.dim,
            );
            x += width + 2.0;
        }
        y - rect.top() + 30.0
    }
    fn markdown_edit(&mut self, app: &mut EditorApp, ctx: &egui::Context, name: &str) {
        let Some(doc) = app.workspace.active_mut() else {
            return;
        };
        let (start, end) = self.selection.unwrap_or((self.cursor, self.cursor));
        let selected = &doc.text()[doc.char_to_byte(start)..doc.char_to_byte(end)];
        let body = if selected.is_empty() {
            "text"
        } else {
            selected
        };
        let text = match name {
            "bold" => format!("**{body}**"),
            "italic" => format!("*{body}*"),
            "underline" => format!("<u>{body}</u>"),
            "strike" => format!("~~{body}~~"),
            "subscript" => format!("<sub>{body}</sub>"),
            "superscript" => format!("<sup>{body}</sup>"),
            "code" => format!("`{body}`"),
            "code-block" => format!("\n```\n{body}\n```\n"),
            "heading" => format!("# {body}"),
            "link" => format!("[{body}](https://example.org)"),
            "image" => format!("![{body}](image.png)"),
            "quote" => format!("> {body}"),
            "list" => format!("- {body}"),
            "ordered-list" => format!("1. {body}"),
            "task-list" => format!("- [ ] {body}"),
            "rule" => "\n\n---\n\n".into(),
            "table" => "\n| Heading | Heading |\n| --- | --- |\n| Cell | Cell |\n".into(),
            _ => format!("{{{body}}}"),
        };
        doc.replace(start..end, &text);
        let cursor = start + text.chars().count();
        set_selection(ctx, doc.id, cursor, cursor);
        app.focus();
    }

    fn status(&mut self, ui: &mut Ui, app: &mut EditorApp, c: &Colors) {
        let rect = ui.max_rect();
        let font = FontId::proportional(13.0);
        ui.painter().rect_filled(rect, 0, c.surface);
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, vec2(rect.width(), 1.0)),
            0,
            c.line,
        );
        let toggle = Rect::from_min_size(pos2(rect.right() - 32.0, rect.top()), vec2(32.0, 26.0));
        ui.painter()
            .rect_filled(Rect::from_min_size(toggle.min, vec2(1.0, 26.0)), 0, c.line);
        if icon_button(ui, toggle, "theme", "Toggle light and dark theme", c, true).clicked() {
            self.prefs.light = !self.prefs.light;
            self.prefs.syntax_theme = "auto".into();
            self.prefs.ui_theme = "auto".into();
        }
        let language = self.language(app);
        let mut right = toggle.left() - 10.0;
        if let Some(doc) = app.workspace.active() {
            let position = doc.cursor_position(self.cursor);
            let language_width = ui
                .painter()
                .layout_no_wrap(language.clone(), font.clone(), c.dim)
                .size()
                .x
                + 25.0;
            let language_rect = Rect::from_min_size(
                pos2(right - language_width, rect.top()),
                vec2(language_width, 26.0),
            );
            ui.painter().text(
                language_rect.left_center(),
                Align2::LEFT_CENTER,
                &language,
                font.clone(),
                c.dim,
            );
            theme::icon(
                ui.painter(),
                "arrow-down",
                pos2(language_rect.right() - 16.0, rect.top() + 7.0),
                12.0,
                c.dim,
            );
            if ui
                .interact(
                    language_rect,
                    egui::Id::new("language-selector"),
                    Sense::click(),
                )
                .clicked()
            {
                self.commands = true;
                self.query = "Language: ".into();
            }
            right -= language_width + 18.0;
            for label in [
                if doc.text().contains("\r\n") {
                    "CRLF"
                } else {
                    "LF"
                }
                .to_owned(),
                "UTF-8".into(),
                format!(
                    "{}: {}",
                    if self.prefs.hard_tabs {
                        "Tabs"
                    } else {
                        "Spaces"
                    },
                    self.prefs.indent_size
                ),
                format!("Ln {}, Col {}", position.0, position.1),
            ] {
                let width = ui
                    .painter()
                    .layout_no_wrap(label.clone(), font.clone(), c.dim)
                    .size()
                    .x;
                ui.painter().text(
                    pos2(right, rect.center().y),
                    Align2::RIGHT_CENTER,
                    label,
                    font.clone(),
                    c.dim,
                );
                right -= width + 20.0;
            }
        }
        let now = ui.input(|input| input.time);
        if app.status != self.message.0 {
            self.message = (app.status.clone(), now);
        }
        let formatting = app
            .workspace
            .active()
            .is_some_and(|doc| app.formatter.running(doc.id));
        if formatting || (!app.status.is_empty() && now - self.message.1 < 5.0) {
            let progress = app
                .workspace
                .active()
                .map(|doc| format!("Formatting {}… Click to cancel", doc.name))
                .unwrap_or_default();
            let message_rect = Rect::from_min_max(
                rect.min + vec2(12.0, 0.0),
                pos2(right - 10.0, rect.bottom()),
            );
            clipped_text(
                ui,
                message_rect,
                if formatting { &progress } else { &app.status },
                font,
                if formatting { c.accent } else { c.text },
            );
            if formatting
                && ui
                    .interact(
                        message_rect,
                        egui::Id::new("cancel-formatting"),
                        Sense::click(),
                    )
                    .clicked()
            {
                app.cancel_formatting();
            }
        } else {
            let workspace = self
                .project
                .as_ref()
                .map_or("No folder open", |project| project.name.as_str());
            theme::icon(
                ui.painter(),
                "folder",
                rect.min + vec2(10.0, 5.0),
                16.0,
                c.dim,
            );
            let width = ui
                .painter()
                .layout_no_wrap(workspace.into(), font.clone(), c.text)
                .size()
                .x
                + 36.0;
            ui.painter().text(
                rect.min + vec2(32.0, 13.0),
                Align2::LEFT_CENTER,
                workspace,
                font.clone(),
                c.text,
            );
            if let Some(doc) = app.workspace.active() {
                let breadcrumb = doc
                    .key
                    .as_ref()
                    .map(|key| {
                        self.project
                            .as_ref()
                            .and_then(|p| key.strip_prefix(&p.key))
                            .unwrap_or(key)
                            .trim_start_matches('/')
                            .replace(['/', '\\'], "  ›  ")
                    })
                    .unwrap_or("Untitled".into());
                clipped_text(
                    ui,
                    Rect::from_min_max(
                        rect.min + vec2(width + 16.0, 0.0),
                        pos2(right - 10.0, rect.bottom()),
                    ),
                    &breadcrumb,
                    font,
                    c.text,
                );
            }
        }
    }

    fn popup(&mut self, ctx: &egui::Context, app: &mut EditorApp, c: &Colors) {
        let Some(index) = self.menu else {
            return;
        };
        let items = menu(index);
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            let start = self.menu_selected.map_or(0, |i| i + 1);
            self.menu_selected = (start..items.len())
                .chain(0..start.min(items.len()))
                .find(|i| !items[*i].text.is_empty() && self.enabled(app, items[*i].action));
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            let start = self.menu_selected.unwrap_or(items.len());
            self.menu_selected = (0..start)
                .rev()
                .chain((start..items.len()).rev())
                .find(|i| !items[*i].text.is_empty() && self.enabled(app, items[*i].action));
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
            && let Some(i) = self.menu_selected
        {
            self.action(app, ctx, items[i].action);
            return;
        }
        let mut selected = None;
        let popup_width = items
            .iter()
            .map(|item| {
                let label = ctx
                    .fonts_mut(|fonts| {
                        fonts.layout_no_wrap(item.text.into(), FontId::proportional(14.0), c.text)
                    })
                    .size()
                    .x;
                let binding = if item.key.is_empty() {
                    0.0
                } else {
                    32.0 + ctx
                        .fonts_mut(|fonts| {
                            fonts.layout_no_wrap(item.key.into(), FontId::proportional(14.0), c.dim)
                        })
                        .size()
                        .x
                };
                label + binding + 28.0
            })
            .fold(0.0_f32, f32::max);

        let output = egui::Area::new(egui::Id::new("main-popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(self.menu_at)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(c.surface)
                    .stroke(Stroke::new(1.0, c.line))
                    .corner_radius(5)
                    .inner_margin(egui::Margin::ZERO)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 5],
                        blur: 8,
                        spread: 2,
                        color: Color32::from_black_alpha(60),
                    })
                    .show(ui, |ui| {
                        for (i, item) in items.iter().enumerate() {
                            let (row, response) = ui.allocate_exact_size(
                                vec2(popup_width, if item.text.is_empty() { 11.0 } else { 33.0 }),
                                Sense::click(),
                            );
                            if item.text.is_empty() {
                                ui.painter().line_segment(
                                    [row.left_center(), row.right_center()],
                                    Stroke::new(1.0, c.line),
                                );
                                continue;
                            }
                            let enabled = self.enabled(app, item.action);
                            if enabled && (response.hovered() || self.menu_selected == Some(i)) {
                                ui.painter().rect_filled(row, 3, c.hover);
                            }
                            ui.painter().text(
                                row.left_center() + vec2(14.0, 0.0),
                                Align2::LEFT_CENTER,
                                item.text,
                                FontId::proportional(14.0),
                                if enabled { c.text } else { c.dim },
                            );
                            ui.painter().text(
                                row.right_center() - vec2(14.0, 0.0),
                                Align2::RIGHT_CENTER,
                                item.key,
                                FontId::proportional(13.0),
                                c.dim,
                            );
                            if response.clicked() && enabled {
                                selected = Some(item.action);
                            }
                        }
                    });
            });
        if let Some(action) = selected {
            self.action(app, ctx, action);
        } else if ctx.input(|input| input.pointer.any_pressed())
            && ctx
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|p| p.y > theme::MENU_HEIGHT && !output.response.rect.contains(p))
        {
            self.menu = None;
        }
    }

    fn overlays(&mut self, ctx: &egui::Context, app: &mut EditorApp, c: &Colors) {
        if let Some(about) = self.about.as_mut()
            && about.show(ctx, &self.prefs, c, self.logo.as_ref())
        {
            self.about = None;
            app.focus();
        }
        self.search_panel(ctx, app, c);
        if self.commands {
            let language = self.query.starts_with("Language: ");
            let mut chosen = None;
            egui::Window::new(if language {
                "Choose Language"
            } else {
                "Commands"
            })
            .id(egui::Id::new("commands"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_TOP, vec2(0.0, 80.0))
            .show(ctx, |ui| {
                ui.set_width(480.0);
                ui.add_sized(
                    vec2(480.0, 32.0),
                    egui::TextEdit::singleline(&mut self.query).hint_text("Type to search…"),
                );
                ui.add_space(8.0);
                if language {
                    for name in [
                        "Plain Text",
                        "HTML",
                        "Vue",
                        "CSS",
                        "JavaScript",
                        "TypeScript",
                        "JSON",
                        "Markdown",
                        "PHP",
                        "Rust",
                        "Python",
                        "Lua",
                        "TOML",
                        "YAML",
                    ] {
                        if ui
                            .add_sized(vec2(480.0, 28.0), egui::Button::new(name).frame(false))
                            .clicked()
                        {
                            if let Some(doc) = app.workspace.active() {
                                self.languages.insert(doc.id, name.into());
                            }
                            self.commands = false;
                            app.focus();
                        }
                    }
                } else {
                    let query = self.query.to_lowercase();
                    for item in [
                        item("New File", "Ctrl+N", Action::New),
                        item("Open File…", "Ctrl+O", Action::Open),
                        item("Open Folder…", "Ctrl+Shift+O", Action::Folder),
                        item("Settings…", "Ctrl+,", Action::Settings),
                        item("Dark Theme", "", Action::Dark),
                        item("Light Theme", "", Action::Light),
                        item("Find…", "Ctrl+F", Action::Find),
                        item("Search Project…", "Ctrl+Shift+F", Action::ProjectSearch),
                        item("Format Document", "Ctrl+Alt+Shift+F", Action::Format),
                        item("Web Preview", "Ctrl+Alt+P", Action::WebPreview),
                        item(
                            "Stop Web Preview",
                            "Ctrl+Alt+Shift+P",
                            Action::StopWebPreview,
                        ),
                    ] {
                        if item.text.to_lowercase().contains(&query)
                            && ui
                                .add_enabled(
                                    self.enabled(app, item.action),
                                    egui::Button::new(item.text).frame(false),
                                )
                                .clicked()
                        {
                            chosen = Some(item.action);
                        }
                    }
                }
            });
            if let Some(action) = chosen {
                self.commands = false;
                self.action(app, ctx, action);
            }
        }
        let _ = c;
    }
}

pub(super) fn set_selection(ctx: &egui::Context, id: u64, start: usize, end: usize) {
    let id = egui::Id::new(("document", id));
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(start),
            egui::text::CCursor::new(end),
        )));
    state.store(ctx, id);
}
fn clipped_text(ui: &Ui, rect: Rect, text: &str, font: FontId, color: Color32) {
    if rect.width() > 0.0 {
        let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
        job.wrap.max_width = rect.width();
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
        ui.painter().with_clip_rect(rect).galley(
            pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }
}
fn icon_button(
    ui: &Ui,
    rect: Rect,
    name: &str,
    label: &str,
    c: &Colors,
    enabled: bool,
) -> egui::Response {
    let response = ui
        .interact(
            rect,
            egui::Id::new((label, rect.min.x.to_bits(), rect.min.y.to_bits())),
            Sense::click(),
        )
        .on_hover_text(label);
    if response.hovered() {
        ui.painter()
            .rect_filled(rect.shrink2(vec2(2.0, 2.0)), 4, c.hover);
    }
    if name.is_empty() {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "…",
            FontId::proportional(14.0),
            c.dim,
        );
    } else {
        theme::icon(
            ui.painter(),
            name,
            rect.center() - vec2(8.0, 8.0),
            16.0,
            if enabled && response.hovered() {
                c.text
            } else {
                c.dim
            },
        );
    }
    if !enabled {
        response.on_hover_text("Not available yet")
    } else {
        response
    }
}
