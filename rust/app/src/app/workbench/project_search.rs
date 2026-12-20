use super::*;
use crate::project_search::{self as engine, Engine, Hit, Query, Results};

type Stamp = (String, Query, bool, Vec<(u64, u64, Option<String>)>);
#[derive(Default)]
pub(super) struct ProjectSearch {
    pub open: bool,
    focus: bool,
    query: Query,
    engine: Engine,
    stamp: Option<Stamp>,
    due: Option<f64>,
    results: Results,
    error: Option<String>,
    cancelled: bool,
    pending: Option<Jump>,
    pub reveal: Option<(u64, usize)>,
}

struct Jump {
    key: String,
    hit: Hit,
    query: Query,
}
impl ProjectSearch {
    pub fn close(&mut self) {
        self.open = false;
        self.engine.cancel();
        self.due = None;
        self.stamp = None;
        self.pending = None;
        self.reveal = None;
    }
    fn update(
        &mut self,
        project: Option<&platform::Project>,
        app: &EditorApp,
        hidden: bool,
        ctx: &egui::Context,
    ) {
        if !self.open {
            return;
        }
        let next = (
            project.map_or_else(String::new, |project| project.key.clone()),
            self.query.clone(),
            hidden,
            app.workspace
                .documents
                .iter()
                .map(|doc| (doc.id, doc.revision(), doc.key.clone()))
                .collect(),
        );
        if self.stamp.as_ref() != Some(&next) {
            self.engine.cancel();
            self.results = Results::default();
            self.error = None;
            self.cancelled = false;
            self.due = (!self.query.text.is_empty() && project.is_some())
                .then(|| ctx.input(|input| input.time) + 0.2);
            self.stamp = Some(next);
        }
        if let Some(due) = self.due {
            if ctx.input(|input| input.time) >= due {
                self.due = None;
                if let Some(project) = project {
                    self.error = self
                        .engine
                        .start(
                            project.clone(),
                            self.query.clone(),
                            engine::buffers(&project.key, &app.workspace),
                            hidden,
                            ctx.clone(),
                        )
                        .err();
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        if let Some(result) = self.engine.poll() {
            match result {
                Ok(results) => self.results = results,
                Err(error) => self.error = Some(error),
            }
        }
        if self.engine.running {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}

impl Workbench {
    pub(in crate::app) fn refocus_project_search(&mut self) -> bool {
        if !self.project_search.open {
            return false;
        }
        self.project_search.focus = true;
        self.project_search.stamp = None;
        true
    }
    pub(super) fn begin_project_search(&mut self, app: &mut EditorApp, ctx: &egui::Context) {
        self.project_search.open = true;
        self.project_search.focus = true;
        self.prefs.explorer_visible = true;
        self.outline = false;
        self.search.open = false;
        self.menu = None;
        self.commands = false;
        if let Some(doc) = app.workspace.active()
            && let Some((start, end)) = self.selection.filter(|(start, end)| start < end)
        {
            let selected = &doc.text()[doc.char_to_byte(start)..doc.char_to_byte(end)];
            if !selected.contains(['\n', '\r']) && selected.len() <= 4096 {
                self.project_search.query.text = if self.project_search.query.regex {
                    regex::escape(selected)
                } else {
                    selected.into()
                };
            }
        }
        app.focus_editor = false;
        ctx.memory_mut(|memory| memory.request_focus(egui::Id::new("project-query")));
    }
    pub(super) fn project_search_panel(&mut self, ui: &mut Ui, app: &mut EditorApp, c: &Colors) {
        let rect = ui.max_rect();
        ui.set_min_size(rect.size());
        ui.painter().rect_filled(rect, 0, c.sidebar);
        ui.painter().line_segment(
            [rect.right_top(), rect.right_bottom()],
            Stroke::new(1.0, c.line),
        );
        ui.painter().text(
            rect.min + vec2(12.0, 17.0),
            Align2::LEFT_CENTER,
            "SEARCH PROJECT",
            FontId::proportional(12.0),
            c.dim,
        );
        let close = Rect::from_min_size(rect.right_top() + vec2(-30.0, 4.0), vec2(26.0, 26.0));
        theme::icon(
            ui.painter(),
            "close",
            close.min + vec2(5.0, 5.0),
            16.0,
            c.dim,
        );
        if ui
            .interact(close, egui::Id::new("project-search-close"), Sense::click())
            .on_hover_text("Close project search")
            .clicked()
        {
            self.project_search.close();
            self.prefs.explorer_visible = false;
            app.focus();
        }
        let field =
            Rect::from_min_size(rect.min + vec2(12.0, 40.0), vec2(rect.width() - 24.0, 30.0));
        let mut refresh = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
            let id = egui::Id::new("project-query");
            if self.project_search.focus {
                ui.memory_mut(|memory| memory.request_focus(id));
                let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(self.project_search.query.text.chars().count()),
                    )));
                state.store(ui.ctx(), id);
            }
            refresh = ui.memory(|memory| memory.has_focus(id))
                && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
            let response = ui.add_sized(
                field.size(),
                egui::TextEdit::singleline(&mut self.project_search.query.text)
                    .id(id)
                    .hint_text("Search project…")
                    .font(FontId::proportional(14.0)),
            );
            // Opening from the rail also delivers a click outside this field.
            // Restore focus after TextEdit has handled that pointer event.
            if self.project_search.focus {
                response.request_focus();
                self.project_search.focus = false;
                ui.ctx().request_repaint();
            }
        });
        let options =
            Rect::from_min_size(rect.min + vec2(12.0, 77.0), vec2(rect.width() - 24.0, 28.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(options), |ui| {
            ui.horizontal(|ui| {
                ui.toggle_value(&mut self.project_search.query.case_sensitive, "Aa")
                    .on_hover_text("Match case");
                ui.toggle_value(&mut self.project_search.query.regex, ".*")
                    .on_hover_text("Regular expression");
                if self.project_search.engine.running || self.project_search.due.is_some() {
                    if ui.button("Cancel").clicked() {
                        self.project_search.engine.cancel();
                        self.project_search.due = None;
                        self.project_search.cancelled = true;
                    }
                } else {
                    refresh |= ui
                        .button("Search")
                        .on_hover_text("Search again (Enter)")
                        .clicked();
                }
            });
        });
        self.project_search
            .update(self.project.as_ref(), app, self.prefs.show_hidden, ui.ctx());
        if refresh && self.project.is_some() && !self.project_search.query.text.is_empty() {
            self.project_search.engine.cancel();
            self.project_search.cancelled = false;
            self.project_search.results = Results::default();
            self.project_search.error = None;
            self.project_search.due = Some(0.0);
            ui.ctx().request_repaint();
        }
        let searching = self.project_search.engine.running || self.project_search.due.is_some();
        let results = &self.project_search.results;
        let summary = if self.project_search.error.is_some() {
            "Search failed".into()
        } else if self.project.is_none() {
            "Open a folder to search its files".into()
        } else if searching {
            "Searching…".into()
        } else if self.project_search.cancelled {
            "Search cancelled".into()
        } else if self.project_search.query.text.is_empty() {
            "Type to search".into()
        } else if results.count == 0 && !results.limited {
            "No results".into()
        } else {
            format!(
                "{} {} in {} {}{}",
                results.count,
                if results.count == 1 {
                    "result"
                } else {
                    "results"
                },
                results.files.len(),
                if results.files.len() == 1 {
                    "file"
                } else {
                    "files"
                },
                if results.limited {
                    " (limit reached)"
                } else {
                    ""
                }
            )
        };
        let summary_rect = Rect::from_min_size(
            rect.min + vec2(12.0, 110.0),
            vec2(rect.width() - 24.0, 22.0),
        );
        clipped_text(
            ui,
            summary_rect,
            &summary,
            FontId::proportional(12.0),
            c.dim,
        );
        ui.interact(
            summary_rect,
            egui::Id::new("project-search-summary"),
            Sense::hover(),
        )
        .on_hover_text(format!(
            "{summary}\n{} unreadable, binary or oversized files skipped.\n\
                 Up to 2,000 matches and 10,000 project entries. Files up to 2 MiB.\n\
                 Hidden files follow Explorer settings. Use Search to refresh disk changes.",
            results.skipped
        ));
        let content = Rect::from_min_max(rect.min + vec2(8.0, 140.0), rect.max - vec2(8.0, 0.0));
        let mut chosen = None;
        let mut folder = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
            if let Some(error) = &self.project_search.error {
                ui.colored_label(c.accent, error);
            } else if self.project.is_none() {
                folder = ui.button("Open Folder…").clicked();
            } else {
                let mut rows = Vec::new();
                for (file_index, file) in results.files.iter().enumerate() {
                    rows.push((file_index, None));
                    rows.extend(
                        (0..file.hits.len()).map(|hit_index| (file_index, Some(hit_index))),
                    );
                }
                egui::ScrollArea::vertical()
                    .id_salt("project-search-results")
                    .auto_shrink([false, false])
                    .show_rows(ui, 26.0, rows.len(), |ui, range| {
                        for row_index in range {
                            let (file_index, hit_index) = rows[row_index];
                            let file = &results.files[file_index];
                            let (row, response) =
                                ui.allocate_exact_size(vec2(content.width(), 26.0), Sense::click());
                            if let Some(hit_index) = hit_index {
                                let hit = &file.hits[hit_index];
                                if response.hovered() {
                                    ui.painter().rect_filled(row, 3, c.hover);
                                }
                                let mut job = egui::text::LayoutJob::default();
                                let font = FontId::proportional(12.0);
                                // Keep the match visible even far into a long line.
                                let before = hit.before.trim_start();
                                let context = ((row.width() - 70.0).max(0.0) / 18.0) as usize;
                                let before = match before.char_indices().rev().nth(context) {
                                    Some((index, ch)) => {
                                        format!("…{}", &before[index + ch.len_utf8()..])
                                    }
                                    None => before.to_owned(),
                                };
                                for (text, color, background) in [
                                    (
                                        format!("{}:{}  ", hit.line, hit.column),
                                        c.dim,
                                        Color32::TRANSPARENT,
                                    ),
                                    (before.replace('\t', " "), c.text, Color32::TRANSPARENT),
                                    (
                                        hit.matched.replace('\t', " "),
                                        c.text,
                                        c.accent.gamma_multiply(0.25),
                                    ),
                                    (hit.after.replace('\t', " "), c.text, Color32::TRANSPARENT),
                                ] {
                                    job.append(
                                        &text,
                                        0.0,
                                        egui::TextFormat {
                                            font_id: font.clone(),
                                            color,
                                            background,
                                            ..Default::default()
                                        },
                                    );
                                }
                                job.wrap.max_width = f32::INFINITY;
                                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                                ui.painter().with_clip_rect(row).galley(
                                    row.left_center() + vec2(10.0, -galley.size().y / 2.0),
                                    galley,
                                    c.text,
                                );
                                let response = response.on_hover_text(format!(
                                    "{}:{}:{}\n{}{}{}",
                                    file.relative,
                                    hit.line,
                                    hit.column,
                                    hit.before,
                                    hit.matched,
                                    hit.after
                                ));
                                if response.clicked() && !app.busy {
                                    chosen = Some(Jump {
                                        key: file.key.clone(),
                                        hit: hit.clone(),
                                        query: self.project_search.query.clone(),
                                    });
                                }
                            } else {
                                let (icon, _, _) = theme::file_kind(&file.relative);
                                theme::icon(
                                    ui.painter(),
                                    icon,
                                    row.min + vec2(2.0, 5.0),
                                    16.0,
                                    c.dim,
                                );
                                clipped_text(
                                    ui,
                                    Rect::from_min_max(row.min + vec2(24.0, 0.0), row.max),
                                    &format!("{} ({})", file.relative, file.hits.len()),
                                    FontId::proportional(13.0),
                                    c.text,
                                );
                                response.on_hover_text(&file.key);
                            }
                        }
                    });
            }
        });
        if folder {
            self.action(app, ui.ctx(), Action::Folder);
        }
        if let Some(jump) = chosen {
            if let Some(index) = app
                .workspace
                .documents
                .iter()
                .position(|doc| doc.key.as_ref() == Some(&jump.key))
            {
                app.workspace.active = index;
            } else {
                app.busy = true;
                platform::open_path(app.sender.clone(), ui.ctx().clone(), jump.key.clone());
            }
            self.project_search.pending = Some(jump);
            // Apply after the result click is consumed, so it cannot make the
            // editor surrender the focus that navigation just requested.
            ui.ctx().request_repaint();
        }
    }
    pub(super) fn finish_project_jump(&mut self, app: &mut EditorApp, ctx: &egui::Context) {
        let Some(jump) = self.project_search.pending.as_ref() else {
            return;
        };
        if let Some(doc) = app
            .workspace
            .active()
            .filter(|doc| doc.key.as_ref() == Some(&jump.key))
        {
            let hits = jump
                .query
                .compile()
                .map(|regex| {
                    engine::matches(
                        doc.text(),
                        &regex,
                        engine::MAX_RESULTS,
                        &std::sync::atomic::AtomicBool::new(false),
                    )
                })
                .unwrap_or_default();
            if let Some(hit) = hits
                .iter()
                .min_by_key(|hit| hit.range.start.abs_diff(jump.hit.range.start))
            {
                set_selection(ctx, doc.id, hit.range.start, hit.range.end);
                self.cursor = hit.range.end;
                self.selection = Some((hit.range.start, hit.range.end));
                self.project_search.reveal = Some((doc.id, hit.range.start));
                self.search.open = false;
                app.focus();
            } else {
                app.status = "This match changed. Search the project again.".into();
            }
            self.project_search.pending = None;
        } else if !app.busy {
            self.project_search.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_and_immediate_typing_stay_in_project_search_and_jump_keeps_edits() {
        let mut workspace = Workspace::default();
        workspace.open(
            "sample.txt".into(),
            Some("sample.txt".into()),
            "🦀 café CAFÉ",
        );
        let mut app = EditorApp::from_workspace(workspace);
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        }
        let modifiers = Modifiers::COMMAND | Modifiers::CTRL | Modifiers::SHIFT;
        let _ = ctx.run(
            egui::RawInput {
                modifiers,
                events: vec![
                    egui::Event::Key {
                        key: Key::F,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    },
                    egui::Event::Text("café".into()),
                ],
                ..Default::default()
            },
            |ctx| app.update_ui(ctx),
        );
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Text("!".into())],
                ..Default::default()
            },
            |ctx| app.update_ui(ctx),
        );
        assert!(app.workbench.project_search.open);
        assert!(!app.workbench.search.open);
        assert_eq!(app.workbench.project_search.query.text, "café!");
        assert_eq!(app.workspace.active().unwrap().text(), "🦀 café CAFÉ");
        let query = Query {
            text: "café".into(),
            case_sensitive: true,
            ..Default::default()
        };
        let hit = engine::matches(
            app.workspace.active().unwrap().text(),
            &query.compile().unwrap(),
            1,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .remove(0);
        app.workspace.active_mut().unwrap().replace(0..0, "prefix ");
        let mut workbench = std::mem::take(&mut app.workbench);
        workbench.project_search.pending = Some(Jump {
            key: "sample.txt".into(),
            hit,
            query,
        });
        workbench.finish_project_jump(&mut app, &ctx);
        assert_eq!(workbench.selection, Some((9, 13)));
        assert!(app.workspace.active().unwrap().is_dirty());
        assert_eq!(
            app.workspace.active().unwrap().text(),
            "prefix 🦀 café CAFÉ"
        );
    }
}
