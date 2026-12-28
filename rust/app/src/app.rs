use crate::platform::{self, Event};
use eframe::egui::{self, Key, Modifiers, TextBuffer};
use jotta_text_core::{Document, Session, Workspace};
use std::{ops::Range, sync::mpsc, time::Duration};
mod dialogs;
mod workbench;

const SESSION_KEY: &str = "jotta-rust-session-v1";
type RecoveryStamp = (usize, Vec<(u64, u64, bool, Option<String>)>);

struct Buffer<'a>(&'a mut Document);
impl TextBuffer for Buffer<'_> {
    fn is_mutable(&self) -> bool {
        true
    }
    fn as_str(&self) -> &str {
        self.0.text()
    }
    fn insert_text(&mut self, text: &str, char_index: usize) -> usize {
        let index = char_index.min(self.0.len_chars());
        self.0.replace(index..index, text);
        text.chars().count()
    }
    fn delete_char_range(&mut self, range: Range<usize>) {
        self.0.replace(range, "");
    }
    fn clear(&mut self) {
        self.0.replace(0..self.0.len_chars(), "");
    }
    fn replace_with(&mut self, text: &str) {
        self.0.replace(0..self.0.len_chars(), text);
    }
    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Document>()
    }
    fn byte_index_from_char_index(&self, index: usize) -> usize {
        self.0.char_to_byte(index)
    }
}

pub struct EditorApp {
    workspace: Workspace,
    sender: mpsc::Sender<Event>,
    receiver: mpsc::Receiver<Event>,
    busy: bool,
    status: String,
    focus_editor: bool,
    reveal_caret: bool,
    deferred_input: Vec<egui::Event>,
    reveal_tab: bool,
    pending_close: Option<u64>,
    close_after_save: Option<u64>,
    last_recovery: Option<RecoveryStamp>,
    workbench: workbench::Workbench,
    last_ui_json: Option<String>,
    formatter: crate::formatter::Formatter,
    preview: crate::preview::Preview,
}

impl EditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let current_session = cc
            .storage
            .and_then(|storage| storage.get_string(SESSION_KEY));
        let current_appearance = cc
            .storage
            .and_then(|storage| storage.get_string("jotta-rust-appearance-v1"));
        let previous = if current_session.is_none() || current_appearance.is_none() {
            crate::migration::previous()
        } else {
            Default::default()
        };
        let session = current_session
            .or_else(|| previous.get(SESSION_KEY).cloned())
            .and_then(|json| serde_json::from_str::<Session>(&json).ok())
            .unwrap_or_default();
        let workspace = Workspace::restore(session);
        let mut app = Self::from_workspace(workspace);
        crate::theme::install_fonts(&cc.egui_ctx);
        app.workbench.initialized = true;
        let appearance = current_appearance
            .or_else(|| previous.get("jotta-rust-appearance-v1").cloned())
            .and_then(|json| serde_json::from_str(&json).ok());
        #[cfg(not(target_arch = "wasm32"))]
        let appearance = appearance.or_else(|| {
            let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));
            crate::theme::Preferences::from_legacy(&[
                home.join(".var/app/io.github.joaojotta.JottaText/config/litefront"),
                config.join("litefront"),
            ])
        });
        app.workbench.prefs = appearance.unwrap_or_default();
        app.workbench.prefs.normalize();
        #[cfg(not(target_arch = "wasm32"))]
        for path in std::env::args_os().skip(1) {
            if std::path::Path::new(&path).is_dir() {
                match platform::scan_folder(std::path::Path::new(&path)) {
                    Ok(project) => {
                        app.workbench.prefs.project = Some(project.key.clone());
                        app.workbench.project = Some(project);
                    }
                    Err(error) => app.status = error,
                }
                continue;
            }
            match platform::read_path(std::path::Path::new(&path)) {
                Ok(file) => {
                    app.workspace.open(file.name, Some(file.key), &file.text);
                }
                Err(error) => app.status = error,
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if app.workbench.project.is_none()
            && app.workbench.prefs.restore_folders
            && let Some(path) = app.workbench.prefs.project.as_ref()
        {
            app.workbench.project = platform::scan_folder(std::path::Path::new(path)).ok();
        }
        #[cfg(target_arch = "wasm32")]
        if app.workbench.prefs.restore_folders
            && let Some(key) = app.workbench.prefs.project.clone()
        {
            platform::restore_folder(app.sender.clone(), cc.egui_ctx.clone(), key);
        }
        app
    }

    fn from_workspace(workspace: Workspace) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            workspace,
            sender,
            receiver,
            busy: false,
            status: String::new(),
            focus_editor: true,
            reveal_caret: false,
            deferred_input: Vec::new(),
            reveal_tab: true,
            pending_close: None,
            close_after_save: None,
            last_recovery: None,
            workbench: workbench::Workbench::default(),
            last_ui_json: None,
            formatter: crate::formatter::Formatter::default(),
            preview: crate::preview::Preview::default(),
        }
    }

    fn focus(&mut self) {
        self.focus_editor = true;
        self.reveal_tab = true;
    }
    fn new_document(&mut self) {
        self.workspace.new_document();
        self.focus();
    }
    fn open(&mut self, ctx: &egui::Context) {
        if !self.busy {
            self.busy = true;
            platform::open(self.sender.clone(), ctx.clone());
        }
    }

    fn save_document(&mut self, ctx: &egui::Context, save_as: bool) {
        if let Some(doc) = self.workspace.active() {
            self.save_document_id(ctx, doc.id, save_as);
        }
    }

    fn save_document_id(&mut self, ctx: &egui::Context, id: u64, save_as: bool) {
        if self.busy {
            return;
        }
        let Some(doc) = self.workspace.documents.iter().find(|doc| doc.id == id) else {
            return;
        };
        let other_keys = self
            .workspace
            .documents
            .iter()
            .filter(|other| other.id != doc.id)
            .filter_map(|other| other.key.clone())
            .collect();
        platform::save(
            self.sender.clone(),
            ctx.clone(),
            platform::SaveRequest {
                id: doc.id,
                revision: doc.revision(),
                name: doc.name.clone(),
                key: if save_as { None } else { doc.key.clone() },
                text: doc.text().to_owned(),
                other_keys,
            },
        );
        self.busy = true;
    }

    fn request_close(&mut self, id: u64) {
        let Some(doc) = self.workspace.documents.iter().find(|doc| doc.id == id) else {
            return;
        };
        if doc.is_dirty() {
            self.pending_close = Some(id);
        } else {
            self.workspace.close(id);
            self.focus();
        }
    }

    fn events(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(project) = platform::project_event() {
            let _ = self.sender.send(Event::ProjectOpened(Ok(Some(project))));
        }
        for message in self.formatter.poll(&mut self.workspace) {
            self.status = message;
        }
        while let Ok(event) = self.receiver.try_recv() {
            self.busy = false;
            match event {
                Event::ProjectOpened(result) => match result {
                    Ok(Some(project)) => {
                        #[cfg(target_arch = "wasm32")]
                        for index in 0..self.workspace.documents.len() {
                            let doc = &self.workspace.documents[index];
                            if doc.key.as_deref() != Some(doc.name.as_str()) {
                                continue;
                            }
                            let candidates: Vec<_> = project
                                .entries
                                .iter()
                                .filter(|entry| !entry.directory && entry.name == doc.name)
                                .collect();
                            if candidates.len() == 1
                                && !self.workspace.documents.iter().any(|other| {
                                    other.id != doc.id
                                        && other.key.as_ref() == Some(&candidates[0].key)
                                })
                            {
                                self.workspace.documents[index].key =
                                    Some(candidates[0].key.clone());
                            }
                        }
                        self.workbench.prefs.project = Some(project.key.clone());
                        self.workbench.project = Some(project);
                        self.workbench.prefs.explorer_visible = true;
                        if self.workbench.refocus_project_search() {
                            self.focus_editor = false;
                            continue;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => self.status = format!("Open folder failed: {error}"),
                },
                Event::Opened(result) => match result {
                    Ok(files) => {
                        for file in files {
                            self.workspace.open(file.name, Some(file.key), &file.text);
                        }
                    }
                    Err(error) => self.status = format!("Open failed: {error}"),
                },
                Event::Saved {
                    id,
                    revision,
                    result,
                } => {
                    match result {
                        Ok(Some((name, key))) => {
                            if let Some(doc) =
                                self.workspace.documents.iter_mut().find(|doc| doc.id == id)
                            {
                                doc.name = name;
                                doc.key = Some(key);
                                doc.mark_saved(revision);
                                self.status = format!("Saved {}", doc.name);
                                if self.close_after_save == Some(id) && !doc.is_dirty() {
                                    self.workspace.close(id);
                                }
                            }
                        }
                        Ok(None) => self.status = "Save cancelled".into(),
                        Err(error) => self.status = format!("Save failed: {error}"),
                    }
                    self.close_after_save = None;
                }
            }
            self.focus();
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.pending_close.is_some()
            || self.workbench.modal_open()
            || self.workbench.search_has_focus(ctx)
        {
            return;
        }
        self.workbench.zoom_shortcuts(ctx);
        if ctx.input_mut(|input| {
            input.consume_key(Modifiers::CTRL | Modifiers::ALT | Modifiers::SHIFT, Key::P)
        }) {
            self.stop_web_preview();
        } else if ctx.input_mut(|input| input.consume_key(Modifiers::CTRL | Modifiers::ALT, Key::P))
        {
            let language = self.workbench.language(self);
            let project = self
                .workbench
                .project
                .as_ref()
                .map(|project| project.key.clone());
            self.open_web_preview(ctx, &language, project.as_deref());
        }
        if ctx.input_mut(|input| {
            input.consume_key(Modifiers::CTRL | Modifiers::ALT | Modifiers::SHIFT, Key::F)
        }) {
            let language = self.workbench.language(self);
            let prefs = self.workbench.prefs.clone();
            self.format_document(ctx, &language, &prefs);
        }
        if ctx.input_mut(|input| {
            input.consume_key(Modifiers::CTRL | Modifiers::ALT | Modifiers::SHIFT, Key::X)
        }) {
            self.cancel_formatting();
        }
        let pressed = |key| ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, key));
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Comma)) {
            self.workbench.open_settings();
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::O))
            && !self.busy
        {
            self.busy = true;
            platform::open_folder(self.sender.clone(), ctx.clone());
        }
        if pressed(Key::B) {
            self.workbench.prefs.explorer_visible = !self.workbench.prefs.explorer_visible;
        }
        if pressed(Key::N) {
            self.new_document();
        }
        if pressed(Key::O) {
            self.open(ctx);
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S)) {
            self.save_document(ctx, true);
        } else if pressed(Key::S) {
            self.save_document(ctx, false);
        }
        if pressed(Key::W)
            && let Some(doc) = self.workspace.active()
        {
            self.request_close(doc.id);
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))
            || pressed(Key::Y)
        {
            self.history(ctx, true);
        } else if pressed(Key::Z) {
            self.history(ctx, false);
        }
    }

    fn history(&mut self, ctx: &egui::Context, redo: bool) {
        if let Some(doc) = self.workspace.active_mut() {
            let changed = if redo { doc.redo() } else { doc.undo() };
            if changed {
                let selection = doc.selection();
                workbench::set_selection(ctx, doc.id, selection.anchor, selection.caret);
                self.reveal_caret = true;
                self.focus();
                ctx.request_repaint();
            }
        }
    }

    fn format_document(
        &mut self,
        ctx: &egui::Context,
        language: &str,
        prefs: &crate::theme::Preferences,
    ) {
        if let Some(doc) = self.workspace.active() {
            self.status = match self.formatter.start(doc, language, prefs, ctx) {
                Ok(()) => format!("Formatting {}… Click to cancel", doc.name),
                Err(error) => error,
            };
        }
    }
    fn open_web_preview(&mut self, ctx: &egui::Context, language: &str, project: Option<&str>) {
        self.status = match self.preview.open(&self.workspace, language, project, ctx) {
            Ok(()) if cfg!(target_arch = "wasm32") => "Web Preview is open.".into(),
            Ok(()) => "Starting Web Preview…".into(),
            Err(error) => error,
        };
    }
    fn stop_web_preview(&mut self) {
        self.preview.stop();
        self.status = "Web preview stopped.".into();
    }
    fn cancel_formatting(&mut self) {
        if let Some(doc) = self.workspace.active()
            && self.formatter.cancel(doc.id)
        {
            self.status = "Formatting cancelled.".into();
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let colors = crate::theme::Colors::new(&self.workbench.prefs);
        if let Some(id) = self.pending_close {
            let filename = self
                .workspace
                .documents
                .iter()
                .find(|doc| doc.id == id)
                .map_or("", |doc| doc.name.as_str());
            match dialogs::warning(
                ctx,
                "close-file",
                "Save changes before closing?",
                &format!("{filename}\nYour unsaved changes will be lost if you discard them."),
                &[("Cancel", true), ("Discard", true), ("Save", !self.busy)],
                &colors,
            ) {
                Some(2) => {
                    self.workspace.active = self
                        .workspace
                        .documents
                        .iter()
                        .position(|doc| doc.id == id)
                        .unwrap();
                    self.close_after_save = Some(id);
                    self.save_document(ctx, false);
                    self.pending_close = None;
                }
                Some(1) => {
                    self.workspace.close(id);
                    self.pending_close = None;
                    self.focus();
                }
                Some(0) => {
                    self.pending_close = None;
                    self.focus();
                }
                _ => {}
            }
        }
    }
}

impl EditorApp {
    // Shortcut handlers run before TextEdit. When input is batched, let the
    // widget finish earlier navigation/typing before applying a later command.
    fn order_editor_input(&mut self, ctx: &egui::Context) {
        ctx.input_mut(|input| {
            if !self.deferred_input.is_empty() {
                input.events.splice(0..0, self.deferred_input.drain(..));
            }
            // Find and project search route subsequent text to their own
            // input, including the first pass that measures the search panel.
            if input.events.iter().any(|e| {
                matches!(e, egui::Event::Key {
                key: Key::F | Key::H, pressed: true, modifiers, ..
            } if modifiers.command)
            }) {
                return;
            }
            let mut edited = false;
            let mut moved = false;
            let mut command = false;
            for (index, event) in input.events.iter().enumerate() {
                let boundary = match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if (modifiers.command && matches!(key, Key::Z | Key::Y | Key::Space))
                        || (*key == Key::Tab && modifiers.is_none()) =>
                    {
                        let split = moved || edited || command;
                        command = true;
                        split
                    }
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if matches!(
                        key,
                        Key::Home
                            | Key::End
                            | Key::ArrowUp
                            | Key::ArrowDown
                            | Key::ArrowLeft
                            | Key::ArrowRight
                            | Key::PageUp
                            | Key::PageDown
                    ) || (*key == Key::A && modifiers.command) =>
                    {
                        moved = true;
                        edited
                    }
                    egui::Event::Text(_)
                    | egui::Event::Ime(_)
                    | egui::Event::Paste(_)
                    | egui::Event::Cut
                    | egui::Event::Key {
                        key: Key::Backspace | Key::Delete | Key::Enter,
                        pressed: true,
                        ..
                    } => {
                        edited = true;
                        moved
                    }
                    _ => false,
                };
                if boundary {
                    self.deferred_input = input.events.split_off(index);
                    break;
                }
            }
        });
        if !self.deferred_input.is_empty() {
            ctx.request_repaint();
        }
    }

    fn update_ui(&mut self, ctx: &egui::Context) {
        // Code zoom belongs to the editor; egui's default shortcuts scale every panel.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        ctx.request_repaint_after(Duration::from_secs(2));
        self.events();
        if !self.deferred_input.is_empty()
            || (self.workspace.active().is_some()
                && !self.workbench.search_has_focus(ctx)
                && !self.workbench.modal_open()
                && self.pending_close.is_none())
        {
            self.order_editor_input(ctx);
        }
        // Dismiss search/settings before dispatching editor shortcuts queued
        // after Escape, so an immediate Undo cannot be swallowed by the overlay.
        if self.pending_close.is_none()
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.workbench.dismiss_overlays();
            self.focus();
        }
        self.shortcuts(ctx);
        let mut workbench = std::mem::take(&mut self.workbench);
        workbench.show(self, ctx);
        self.workbench = workbench;
        if let Some(message) = self.preview.poll(&self.workspace, ctx) {
            self.status = message;
            ctx.request_repaint();
        }
        self.dialogs(ctx);
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update_ui(ctx);
    }

    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(2)
    }
    fn persist_egui_memory(&self) -> bool {
        false
    }

    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    // eframe calls this on desktop shutdown as well as on the autosave timer.
    // Keep every open buffer in recovery, independently of the file import limit.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Ok(json) = serde_json::to_string(&self.workbench.prefs)
            && self.last_ui_json.as_ref() != Some(&json)
        {
            storage.set_string("jotta-rust-appearance-v1", json.clone());
            self.last_ui_json = Some(json);
        }

        let stamp = (
            self.workspace.active,
            self.workspace
                .documents
                .iter()
                .map(|doc| (doc.id, doc.revision(), doc.is_dirty(), doc.key.clone()))
                .collect(),
        );
        if self.last_recovery.as_ref() == Some(&stamp) {
            return;
        }
        let json = serde_json::to_string(&self.workspace.session())
            .expect("session contains only JSON-compatible document fields");
        #[cfg(not(target_arch = "wasm32"))]
        storage.set_string(SESSION_KEY, json);
        #[cfg(target_arch = "wasm32")]
        {
            let result = web_sys::window()
                .and_then(|window| window.local_storage().ok().flatten())
                .ok_or_else(|| "Browser storage is unavailable".to_owned())
                .and_then(|storage| {
                    storage
                        .set_item(SESSION_KEY, &json)
                        .map_err(|error| format!("{error:?}"))
                });
            if let Err(error) = result {
                self.status =
                    format!("Recovery failed. Download your files before closing. {error}");
                self.last_recovery = None;
                return;
            }
        }
        self.last_recovery = Some(stamp);
    }
}

#[cfg(target_arch = "wasm32")]
impl EditorApp {
    pub(crate) fn recovery_at_risk(&self) -> bool {
        self.last_recovery.is_none() && self.workspace.documents.iter().any(Document::is_dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_cancels_document_warnings_without_losing_edits() {
        let mut app = app();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        app.workspace.active_mut().unwrap().replace(0..0, "unsaved");
        app.pending_close = Some(app.workspace.active().unwrap().id);
        let escape = || egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = ctx.run(escape(), |ctx| app.update_ui(ctx));
        assert!(app.pending_close.is_none());
        assert_eq!(app.workspace.active().unwrap().text(), "unsaved");
        assert!(app.workspace.active().unwrap().is_dirty());
    }

    fn app() -> EditorApp {
        let mut workspace = Workspace::default();
        workspace.new_document();
        EditorApp::from_workspace(workspace)
    }

    #[test]
    fn composed_text_is_committed_before_moving_to_the_next_snippet_field() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::default();
        workspace.open("starter.html".into(), Some("starter.html".into()), "!");
        let mut app = EditorApp::from_workspace(workspace);
        let frame = |app: &mut EditorApp, events| {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| app.update_ui(ctx),
            );
        };
        let tab = egui::Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        workbench::set_selection(&ctx, 0, 1, 1);
        frame(&mut app, vec![tab.clone()]);
        let mut input = Vec::new();
        for value in ["pt", "Olá", "here"] {
            input.extend([
                egui::Event::Ime(egui::ImeEvent::Enabled),
                egui::Event::Ime(egui::ImeEvent::Preedit(value.into())),
                egui::Event::Ime(egui::ImeEvent::Commit(value.into())),
                tab.clone(),
            ]);
        }
        input.pop();
        frame(&mut app, input);
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        let result = app.workspace.active().unwrap().text();
        assert!(result.contains("<html lang=\"pt\">"), "{result:?}");
        assert!(result.contains("<title>Olá</title>"));
        assert!(result.contains("<body>\n  here\n</body>"));
    }

    #[test]
    fn navigation_and_undo_in_one_frame_restore_the_edit_position() {
        let ctx = egui::Context::default();
        let mut app = app();
        let frame = |app: &mut EditorApp, events| {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| app.update_ui(ctx),
            );
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND | Modifiers::CTRL,
        };
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("ab".into())]);
        workbench::set_selection(&ctx, 0, 1, 1);
        frame(&mut app, vec![egui::Event::Text("🦀".into())]);
        frame(&mut app, vec![key(Key::End), key(Key::Z)]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("!".into())]);
        assert_eq!(app.workspace.active().unwrap().text(), "a!b");
    }

    fn tab_bar_click(ctx: &egui::Context, app: &mut EditorApp, x: f32) {
        let pos = egui::pos2(x, 42.0);
        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| app.update_ui(ctx),
            );
        }
    }

    #[test]
    fn double_click_only_in_empty_tab_space_opens_and_focuses_a_new_file() {
        let ctx = egui::Context::default();
        let mut app = app();
        for _ in 0..3 {
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        }
        tab_bar_click(&ctx, &mut app, 90.0);
        tab_bar_click(&ctx, &mut app, 90.0);
        assert_eq!(app.workspace.documents.len(), 1);
        tab_bar_click(&ctx, &mut app, 420.0);
        assert_eq!(app.workspace.documents.len(), 1);
        tab_bar_click(&ctx, &mut app, 420.0);
        assert_eq!(app.workspace.documents.len(), 2);
        assert_eq!(app.workspace.active, 1);
        let doc = app.workspace.active().unwrap();
        assert_eq!(doc.name, "Untitled 2");
        assert!(doc.text().is_empty());
        assert!(ctx.memory(|m| m.has_focus(egui::Id::new(("document", doc.id)))));

        // Close the rightmost tab and click again in the space it vacated.
        let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        tab_bar_click(&ctx, &mut app, 304.0);
        assert_eq!(app.workspace.documents.len(), 1);
        let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        tab_bar_click(&ctx, &mut app, 304.0);
        assert_eq!(app.workspace.documents.len(), 1);
    }

    #[test]
    fn tab_click_and_lost_focus_allow_immediate_typing_and_undo() {
        let ctx = egui::Context::default();
        let mut app = app();
        app.new_document();
        let frame = |app: &mut EditorApp, events| {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| app.update_ui(ctx),
            );
        };
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        tab_bar_click(&ctx, &mut app, 90.0);
        assert_eq!(app.workspace.active, 0);
        let id = egui::Id::new(("document", 0_u64));
        assert!(ctx.memory(|m| m.has_focus(id)));
        frame(&mut app, vec![egui::Event::Text("a🦀b".into())]);
        ctx.memory_mut(|m| m.surrender_focus(id));
        workbench::set_selection(&ctx, 0, 2, 1);
        frame(&mut app, vec![egui::Event::Text("c".into())]);
        assert_eq!(app.workspace.active().unwrap().text(), "acb");
        workbench::set_selection(&ctx, 0, 0, 0);
        app.history(&ctx, false);
        frame(&mut app, vec![]);
        let range = egui::TextEdit::load_state(&ctx, id)
            .unwrap()
            .cursor
            .char_range()
            .unwrap();
        assert_eq!((range.secondary.index, range.primary.index), (2, 1));
        app.history(&ctx, true);
        frame(&mut app, vec![egui::Event::Text("!".into())]);
        assert_eq!(app.workspace.active().unwrap().text(), "ac!b");
        assert_eq!(app.workspace.documents[1].text(), "");
    }

    #[test]
    fn menu_shortcuts_and_confirmation_keys_do_not_type_into_the_document() {
        let mut app = app();
        app.workspace
            .active_mut()
            .unwrap()
            .replace(0..0, "keep this");
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        }
        let _ = ctx.run(
            egui::RawInput {
                events: vec![
                    egui::Event::Key {
                        key: Key::H,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::ALT,
                    },
                    egui::Event::Text("h".into()),
                ],
                modifiers: Modifiers::ALT,
                ..Default::default()
            },
            |ctx| app.update_ui(ctx),
        );
        for key in [Key::ArrowDown, Key::Enter] {
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ctx| app.update_ui(ctx),
            );
        }
        assert_eq!(app.workspace.active().unwrap().text(), "keep this");
    }

    #[test]
    fn zoom_keys_resize_code_without_changing_ui_or_text() {
        let mut app = app();
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        }
        let original = app.workbench.prefs.clone();
        let ui_font = ctx.style().text_styles[&egui::TextStyle::Body].clone();
        let control = Modifiers::CTRL | Modifiers::COMMAND;
        for (key, modifiers, expected) in [
            (Key::Equals, control, 15.0),
            (Key::Plus, control | Modifiers::SHIFT, 16.0),
            (Key::Minus, control, 15.0),
            (Key::Minus, Modifiers::COMMAND, 14.0),
            (Key::Equals, control | Modifiers::ALT, 14.0),
        ] {
            let input = egui::RawInput {
                modifiers,
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.update_ui(ctx));
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
            assert_eq!(app.workbench.prefs.code_size, expected);
            assert_eq!(ctx.zoom_factor(), 1.0);
            assert_eq!(ctx.style().text_styles[&egui::TextStyle::Body], ui_font);
            assert_eq!(app.workspace.active().unwrap().text(), "");
        }
        assert_eq!(app.workbench.prefs, original);

        // A modal must not turn these shortcuts into whole-application zoom.
        app.pending_close = Some(app.workspace.active().unwrap().id);
        let _ = ctx.run(
            egui::RawInput {
                modifiers: control,
                events: vec![egui::Event::Key {
                    key: Key::Plus,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: control,
                }],
                ..Default::default()
            },
            |ctx| app.update_ui(ctx),
        );
        let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        assert_eq!(app.workbench.prefs, original);
        assert_eq!(ctx.zoom_factor(), 1.0);
    }

    #[test]
    fn control_wheel_zooms_only_over_the_editor_and_respects_limits() {
        let mut app = app();
        let ctx = egui::Context::default();
        let control = Modifiers::CTRL | Modifiers::COMMAND;
        let input = |position, delta, modifiers| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100.0, 760.0),
            )),
            modifiers,
            events: vec![
                egui::Event::PointerMoved(position),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, delta),
                    modifiers,
                },
            ],
            ..Default::default()
        };
        let editor = egui::pos2(500.0, 150.0);
        for _ in 0..2 {
            let _ = ctx.run(input(editor, 0.0, control), |ctx| app.update_ui(ctx));
        }
        let original = app.workbench.prefs.clone();
        let _ = ctx.run(input(editor, 7.0, control), |ctx| app.update_ui(ctx));
        assert!(app.workbench.prefs.code_size > original.code_size);
        let _ = ctx.run(input(editor, -7.0, control), |ctx| app.update_ui(ctx));
        assert!((app.workbench.prefs.code_size - original.code_size).abs() < 0.001);
        let size = app.workbench.prefs.code_size;
        for (position, modifiers) in [
            (editor, Modifiers::NONE),
            (egui::pos2(500.0, 12.0), control),
            (egui::pos2(20.0, 150.0), control),
        ] {
            let _ = ctx.run(input(position, 7.0, modifiers), |ctx| app.update_ui(ctx));
            assert_eq!(app.workbench.prefs.code_size, size);
        }
        app.pending_close = Some(app.workspace.active().unwrap().id);
        let _ = ctx.run(input(editor, 7.0, control), |ctx| app.update_ui(ctx));
        assert_eq!(app.workbench.prefs.code_size, size);
        app.pending_close = None;
        let _ = ctx.run(input(editor, 0.0, control), |ctx| app.update_ui(ctx));
        for (start, delta, limit) in [(72.0, 7.0, 72.0), (8.0, -7.0, 8.0)] {
            app.workbench.prefs.code_size = start;
            let _ = ctx.run(input(editor, delta, control), |ctx| app.update_ui(ctx));
            assert_eq!(app.workbench.prefs.code_size, limit);
        }
        assert_eq!(ctx.zoom_factor(), 1.0);
        assert_eq!(app.workbench.prefs.ui_size, original.ui_size);
        assert_eq!(app.workspace.active().unwrap().text(), "");
    }

    #[test]
    fn typing_in_the_same_frame_as_new_tab_reaches_the_new_document() {
        let mut app = app();
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.update_ui(ctx));
        let modifiers = Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        let input = egui::RawInput {
            events: vec![
                egui::Event::Key {
                    key: Key::N,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
                egui::Event::Text("fast 🦀".into()),
            ],
            modifiers,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.update_ui(ctx));
        assert_eq!(app.workspace.documents.len(), 2);
        assert_eq!(app.workspace.documents[0].text(), "");
        assert_eq!(app.workspace.active().unwrap().text(), "fast 🦀");
    }

    #[test]
    fn completed_save_keeps_newer_edits_and_another_tabs_focus() {
        let mut app = app();
        let doc = app.workspace.active_mut().unwrap();
        doc.replace(0..0, "saved");
        let id = doc.id;
        let revision = doc.revision();
        doc.replace(5..5, " newer");
        app.close_after_save = Some(id);
        let other = app.workspace.new_document();
        app.sender
            .send(Event::Saved {
                id,
                revision,
                result: Ok(Some(("saved.txt".into(), "/saved.txt".into()))),
            })
            .unwrap();
        app.events();
        assert_eq!(app.workspace.documents.len(), 2);
        assert!(app.workspace.documents[0].is_dirty());
        assert_eq!(app.workspace.documents[0].text(), "saved newer");
        assert_eq!(app.workspace.active().unwrap().id, other);
    }

    #[test]
    fn dirty_tab_close_requires_a_decision() {
        let mut app = app();
        app.workspace.active_mut().unwrap().replace(0..0, "keep me");
        let id = app.workspace.active().unwrap().id;
        app.request_close(id);
        assert_eq!(app.pending_close, Some(id));
        assert_eq!(app.workspace.documents.len(), 1);
    }

    #[derive(Default)]
    struct Storage(Vec<String>);
    impl eframe::Storage for Storage {
        fn get_string(&self, _key: &str) -> Option<String> {
            None
        }
        fn set_string(&mut self, key: &str, value: String) {
            if key == SESSION_KEY {
                self.0.push(value);
            }
        }
        fn flush(&mut self) {}
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn quitting_recovers_dirty_files_and_untitled_tabs_without_prompting() {
        let mut app = app();
        let mut storage = Storage::default();
        app.workspace
            .active_mut()
            .unwrap()
            .replace(0..0, "draft 🦀");
        app.workspace
            .open("notes.txt".into(), Some("/notes.txt".into()), "original");
        eframe::App::save(&mut app, &mut storage);
        app.workspace.active_mut().unwrap().replace(0..0, "edited ");
        app.workspace.active = 0;

        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .events
            .push(egui::ViewportEvent::Close);
        let output = egui::Context::default().run(input, |ctx| app.update_ui(ctx));
        assert!(
            !output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .iter()
                .any(|cmd| matches!(cmd, egui::ViewportCommand::CancelClose))
        );
        assert!(app.pending_close.is_none());

        eframe::App::save(&mut app, &mut storage);
        let restored = Workspace::restore(serde_json::from_str(storage.0.last().unwrap()).unwrap());
        assert_eq!(restored.documents.len(), 2);
        assert_eq!(restored.active, 0);
        assert_eq!(restored.documents[0].key, None);
        assert_eq!(restored.documents[0].text(), "draft 🦀");
        assert_eq!(restored.documents[1].key.as_deref(), Some("/notes.txt"));
        assert_eq!(restored.documents[1].text(), "edited original");
        assert!(restored.documents.iter().all(Document::is_dirty));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recovery_keeps_sessions_larger_than_the_file_import_limit() {
        let mut app = app();
        let mut storage = Storage::default();
        let text = "a".repeat(1024 * 1024 + 1);
        app.workspace.active_mut().unwrap().replace(0..0, &text);
        app.workspace.new_document();
        app.workspace.active_mut().unwrap().replace(0..0, &text);
        eframe::App::save(&mut app, &mut storage);
        let restored = Workspace::restore(serde_json::from_str(&storage.0[0]).unwrap());
        assert_eq!(restored.documents.len(), 2);
        assert!(
            restored
                .documents
                .iter()
                .all(|doc| doc.text() == text && doc.is_dirty())
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn unchanged_sessions_are_not_reserialized_on_every_autosave() {
        let mut storage = Storage::default();
        let mut app = app();
        eframe::App::save(&mut app, &mut storage);
        eframe::App::save(&mut app, &mut storage);
        assert_eq!(storage.0.len(), 1);
        app.workspace.active_mut().unwrap().replace(0..0, "new");
        eframe::App::save(&mut app, &mut storage);
        assert_eq!(storage.0.len(), 2);
        assert!(storage.0[1].contains("new"));
    }
}
