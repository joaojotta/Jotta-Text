use super::*;
use regex::{Regex, RegexBuilder};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Search {
    pub open: bool,
    pub replace: bool,
    pub query: String,
    pub replacement: String,
    pub focus: bool,
    pub reveal: bool,
    pub editor_rect: Option<Rect>,
    pub active: Option<usize>,
    pub matches: Vec<Hit>,
    pub error: Option<String>,
    case_sensitive: bool,
    regex: bool,
    compiled: Option<Regex>,
    stamp: Option<(u64, u64, String, bool, bool)>,
    anchor: usize,
    deferred_input: Vec<egui::Event>,
}
pub(super) struct Hit {
    pub bytes: Range<usize>,
    pub chars: Range<usize>,
}
#[derive(Default)]
struct Intent {
    next: bool,
    previous: bool,
    replace: bool,
    all: bool,
    changed: bool,
    close: bool,
}

impl Search {
    pub fn begin(
        &mut self,
        replace: bool,
        selected: Option<&str>,
        cursor: usize,
        ctx: &egui::Context,
    ) {
        self.open = true;
        self.replace = replace;
        self.focus = true;
        self.anchor = cursor;
        if let Some(selected) =
            selected.filter(|text| !text.is_empty() && !text.contains(['\n', '\r']))
        {
            self.query = selected.into();
        }
        self.stamp = None;
        ctx.memory_mut(|memory| memory.request_focus(egui::Id::new("find-query")));
    }
    pub fn refresh(&mut self, doc: &Document) -> bool {
        let stamp = (
            doc.id,
            doc.revision(),
            self.query.clone(),
            self.case_sensitive,
            self.regex,
        );
        if self.stamp.as_ref() == Some(&stamp) {
            return false;
        }
        let anchor = if self
            .stamp
            .as_ref()
            .is_some_and(|old| old.0 == stamp.0 && old.2 == stamp.2)
        {
            self.current().map_or(self.anchor, |hit| hit.chars.start)
        } else {
            self.anchor
        };
        self.stamp = Some(stamp);
        self.matches.clear();
        self.active = None;
        self.compiled = None;
        self.error = None;
        if self.query.is_empty() {
            return true;
        }
        let pattern = if self.regex {
            self.query.clone()
        } else {
            regex::escape(&self.query)
        };
        match RegexBuilder::new(&pattern)
            .case_insensitive(!self.case_sensitive)
            .multi_line(true)
            .size_limit(1024 * 1024)
            .build()
        {
            Ok(regex) => {
                let mut counted = 0;
                let mut characters = 0;
                for hit in regex.find_iter(doc.text()) {
                    characters += doc.text()[counted..hit.start()].chars().count();
                    let length = hit.as_str().chars().count();
                    self.matches.push(Hit {
                        bytes: hit.range(),
                        chars: characters..characters + length,
                    });
                    counted = hit.end();
                    characters += length;
                }
                self.active = if self.matches.is_empty() {
                    None
                } else {
                    Some(
                        self.matches
                            .iter()
                            .position(|hit| hit.chars.start >= anchor)
                            .unwrap_or(0),
                    )
                };
                self.compiled = Some(regex);
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        true
    }
    pub fn current(&self) -> Option<&Hit> {
        self.active.and_then(|index| self.matches.get(index))
    }
    pub fn step(&mut self, previous: bool) {
        if !self.matches.is_empty() {
            let count = self.matches.len();
            self.active =
                Some((self.active.unwrap_or(0) + if previous { count - 1 } else { 1 }) % count);
        }
    }
    pub fn replace_matches(&mut self, doc: &mut Document, all: bool) -> Result<usize, String> {
        self.refresh(doc);
        let Some(regex) = self.compiled.as_ref() else {
            return Ok(0);
        };
        let Some(current) = self.current() else {
            return Ok(0);
        };
        let mut output = String::new();
        let mut offset = 0;
        let mut count = 0;
        let mut next_anchor = current.chars.start;
        for captures in regex.captures_iter(doc.text()) {
            let hit = captures.get(0).unwrap();
            if !all && hit.range() != current.bytes {
                continue;
            }
            let mut replacement = String::new();
            if self.regex {
                captures.expand(&self.replacement, &mut replacement);
            } else {
                replacement.clone_from(&self.replacement);
            }
            if output.len() + hit.start() - offset + replacement.len() + doc.len_bytes() - hit.end()
                > 8 * 1024 * 1024
            {
                return Err("Replacement output would exceed 8 MiB.".into());
            }
            output.push_str(&doc.text()[offset..hit.start()]);
            output.push_str(&replacement);
            offset = hit.end();
            count += 1;
            next_anchor += replacement.chars().count() + usize::from(hit.is_empty());
            if !all {
                break;
            }
        }
        output.push_str(&doc.text()[offset..]);
        self.anchor = if all { 0 } else { next_anchor };
        doc.replace(0..doc.len_chars(), &output);
        self.stamp = None;
        self.refresh(doc);
        Ok(count)
    }
    /// Paint behind TextEdit's glyphs; all indices remain source character indices,
    /// including wrapped lines and the spacing reserved for inline color squares.
    pub fn highlights(
        &self,
        galley: &egui::Galley,
        origin: Pos2,
        clip: Rect,
        c: &Colors,
    ) -> egui::Shape {
        let mut shapes = Vec::new();
        let mut offset = 0;
        for row in &galley.rows {
            let start = offset;
            let end = start + row.glyphs.len();
            offset = end + usize::from(row.ends_with_newline);
            if row.max_y() + origin.y < clip.top() {
                continue;
            }
            if row.min_y() + origin.y > clip.bottom() {
                break;
            }
            let first = self.matches.partition_point(|hit| hit.chars.end < start);
            for (index, hit) in self
                .matches
                .iter()
                .enumerate()
                .skip(first)
                .take_while(|(_, hit)| hit.chars.start <= end)
            {
                let from = hit.chars.start.max(start) - start;
                let to = hit.chars.end.min(end) - start;
                if from > to || (from == to && !hit.chars.is_empty()) {
                    continue;
                }
                let x = |column: usize| {
                    row.glyphs
                        .get(column)
                        .map_or(row.size.x, |glyph| glyph.pos.x)
                };
                let rect = Rect::from_min_max(
                    origin + row.pos.to_vec2() + vec2(x(from), 0.0),
                    origin + row.pos.to_vec2() + vec2(x(to).max(x(from) + 2.0), row.size.y),
                );
                if !rect.intersects(clip) {
                    continue;
                }
                shapes.push(egui::Shape::rect_filled(rect, 1, c.selection));
                if self.active == Some(index) {
                    shapes.push(egui::Shape::rect_stroke(
                        rect,
                        1,
                        Stroke::new(1.0, c.accent),
                        egui::StrokeKind::Inside,
                    ));
                }
            }
        }
        egui::Shape::Vec(shapes)
    }
    fn panel(&mut self, ctx: &egui::Context, c: &Colors) -> Intent {
        let query_focus = ctx.memory(|memory| memory.has_focus(egui::Id::new("find-query")));
        let replace_focus = ctx.memory(|memory| memory.has_focus(egui::Id::new("replace-text")));
        let previous = ctx.input_mut(|input| {
            input.consume_key(Modifiers::SHIFT, Key::F3)
                || (query_focus && input.consume_key(Modifiers::SHIFT, Key::Enter))
        });
        let all = replace_focus
            && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Enter));
        let next = ctx.input_mut(|input| {
            input.consume_key(Modifiers::NONE, Key::F3)
                || (query_focus && input.consume_key(Modifiers::NONE, Key::Enter))
        });
        let replace = replace_focus
            && !all
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        let mut intent = Intent {
            previous,
            next,
            replace,
            all,
            ..Default::default()
        };
        let editor = self.editor_rect.unwrap_or(ctx.content_rect());
        let width = (editor.width() - 24.0)
            .clamp(240.0, 540.0)
            .min(ctx.content_rect().width() - 16.0);
        let compact = width < 400.0;
        let left = (editor.right() - width - 12.0).max(8.0);
        egui::Area::new(egui::Id::new("jotta-find"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(left, editor.top() + 8.0))
            .sense(Sense::hover())
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(c.surface)
                    .stroke(Stroke::new(1.0, c.line))
                    .corner_radius(4)
                    .inner_margin(0)
                    .show(ui, |ui| {
                        if ui.is_sizing_pass() {
                            ctx.input_mut(|input| {
                                input.events.retain(|event| {
                                    if matches!(
                                        event,
                                        egui::Event::Text(_)
                                            | egui::Event::Paste(_)
                                            | egui::Event::Ime(_)
                                    ) {
                                        self.deferred_input.push(event.clone());
                                        false
                                    } else {
                                        true
                                    }
                                })
                            });
                            ctx.request_discard(
                                "Measure the search widget before handling text input",
                            );
                        } else if !self.deferred_input.is_empty() {
                            ctx.input_mut(|input| {
                                input
                                    .events
                                    .splice(0..0, std::mem::take(&mut self.deferred_input))
                                    .for_each(drop)
                            });
                        }
                        ui.set_width(width);
                        let (row, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
                        if icon_button(
                            ui,
                            Rect::from_min_size(row.min + vec2(3.0, 5.0), vec2(22.0, 28.0)),
                            if self.replace {
                                "arrow-down"
                            } else {
                                "arrow-right"
                            },
                            "Toggle Replace",
                            c,
                            true,
                        )
                        .clicked()
                        {
                            self.replace = !self.replace;
                        }
                        let field = Rect::from_min_max(
                            row.min + vec2(28.0, 5.0),
                            row.max - vec2(if compact { 36.0 } else { 224.0 }, 5.0),
                        );
                        ui.painter().rect_filled(field, 3, c.input);
                        ui.painter().rect_stroke(
                            field,
                            3,
                            Stroke::new(
                                1.0,
                                if self.error.is_some() {
                                    c.accent
                                } else {
                                    c.line
                                },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        if self.focus && !ui.is_sizing_pass() {
                            ctx.memory_mut(|memory| {
                                memory.request_focus(egui::Id::new("find-query"))
                            });
                            let mut state =
                                egui::TextEdit::load_state(ctx, egui::Id::new("find-query"))
                                    .unwrap_or_default();
                            state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0),
                                    egui::text::CCursor::new(self.query.chars().count()),
                                )));
                            state.store(ctx, egui::Id::new("find-query"));
                            self.focus = false;
                        }
                        let inner = field.shrink2(vec2(7.0, 4.0));
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                        intent.changed |= child
                            .add_sized(
                                inner.size(),
                                egui::TextEdit::singleline(&mut self.query)
                                    .id(egui::Id::new("find-query"))
                                    .font(FontId::proportional(14.0))
                                    .frame(false)
                                    .hint_text("Find"),
                            )
                            .changed();
                        let toolbar = if compact {
                            if icon_button(
                                ui,
                                Rect::from_min_size(
                                    row.right_top() + vec2(-32.0, 5.0),
                                    vec2(26.0, 28.0),
                                ),
                                "close",
                                "Close search",
                                c,
                                true,
                            )
                            .clicked()
                            {
                                intent.close = true;
                            }
                            ui.allocate_exact_size(vec2(width, 32.0), Sense::hover()).0
                        } else {
                            row
                        };
                        let x = if compact {
                            toolbar.left() + 8.0
                        } else {
                            toolbar.right() - 216.0
                        };
                        let y = toolbar.top() + if compact { 2.0 } else { 5.0 };
                        let option = |ui: &mut Ui, x, label, selected, tooltip| {
                            let rect = Rect::from_min_size(pos2(x, y), vec2(26.0, 28.0));
                            let response = ui
                                .interact(
                                    rect,
                                    egui::Id::new(("search-option", label)),
                                    Sense::click(),
                                )
                                .on_hover_text(tooltip);
                            if selected || response.hovered() {
                                ui.painter().rect_filled(rect.shrink(1.0), 3, c.hover);
                            }
                            ui.painter().text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(13.0),
                                if selected { c.accent } else { c.text },
                            );
                            response.clicked()
                        };
                        if option(ui, x, "Aa", self.case_sensitive, "Match case") {
                            self.case_sensitive = !self.case_sensitive;
                            intent.changed = true;
                        }
                        if option(ui, x + 30.0, ".*", self.regex, "Regular expression") {
                            self.regex = !self.regex;
                            intent.changed = true;
                        }
                        let count = if self.error.is_some() {
                            "Invalid regex".into()
                        } else if self.query.is_empty() {
                            "".into()
                        } else if self.matches.is_empty() {
                            "No results".into()
                        } else {
                            format!(
                                "{} of {}",
                                self.active.map_or(0, |index| index + 1),
                                self.matches.len()
                            )
                        };
                        let counter = Rect::from_min_size(pos2(x + 60.0, y), vec2(64.0, 28.0));
                        clipped_text(
                            ui,
                            counter,
                            &count,
                            FontId::proportional(12.0),
                            if self.error.is_some() {
                                c.accent
                            } else {
                                c.dim
                            },
                        );
                        ui.interact(counter, egui::Id::new("search-count"), Sense::hover())
                            .on_hover_text(self.error.as_deref().unwrap_or(&count));
                        let enabled = !self.matches.is_empty();
                        let nav = |ui: &mut Ui, x, previous| {
                            let rect = Rect::from_min_size(pos2(x, y), vec2(26.0, 28.0));
                            let label = if previous {
                                "Previous match (Shift+Enter)"
                            } else {
                                "Next match (Enter)"
                            };
                            let response = ui
                                .interact(rect, egui::Id::new(label), Sense::click())
                                .on_hover_text(label);
                            if response.hovered() {
                                ui.painter().rect_filled(rect, 3, c.hover);
                            }
                            let middle = rect.center();
                            let sign = if previous { -1.0 } else { 1.0 };
                            let points = [
                                middle + vec2(-4.0, -2.0 * sign),
                                middle + vec2(0.0, 2.0 * sign),
                                middle + vec2(4.0, -2.0 * sign),
                            ];
                            ui.painter().add(egui::Shape::line(
                                points.to_vec(),
                                Stroke::new(1.5, if enabled { c.text } else { c.faint }),
                            ));
                            enabled && response.clicked()
                        };
                        intent.previous |= nav(ui, x + 128.0, true);
                        intent.next |= nav(ui, x + 158.0, false);
                        if !compact
                            && icon_button(
                                ui,
                                Rect::from_min_size(pos2(x + 188.0, y), vec2(26.0, 28.0)),
                                "close",
                                "Close search",
                                c,
                                true,
                            )
                            .clicked()
                        {
                            intent.close = true;
                        }
                        if self.replace {
                            let (row, _) =
                                ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
                            let field = Rect::from_min_max(
                                row.min + vec2(28.0, 5.0),
                                row.max - vec2(if compact { 10.0 } else { 164.0 }, 5.0),
                            );
                            ui.painter().rect_filled(field, 3, c.input);
                            ui.painter().rect_stroke(
                                field,
                                3,
                                Stroke::new(1.0, c.line),
                                egui::StrokeKind::Inside,
                            );
                            let inner = field.shrink2(vec2(7.0, 4.0));
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                            child.add_sized(
                                inner.size(),
                                egui::TextEdit::singleline(&mut self.replacement)
                                    .id(egui::Id::new("replace-text"))
                                    .font(FontId::proportional(14.0))
                                    .frame(false)
                                    .hint_text("Replace"),
                            );
                            let buttons = if compact {
                                ui.allocate_exact_size(vec2(width, 34.0), Sense::hover()).0
                            } else {
                                row
                            };
                            let button = |ui: &mut Ui, left, width, label| {
                                let rect = Rect::from_min_size(
                                    pos2(left, buttons.top() + 5.0),
                                    vec2(width, 28.0),
                                );
                                let response = ui.interact(
                                    rect,
                                    egui::Id::new(("search-replace", label)),
                                    Sense::click(),
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    3,
                                    if response.hovered() {
                                        c.hover
                                    } else {
                                        c.raised
                                    },
                                );
                                ui.painter().text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    label,
                                    FontId::proportional(12.0),
                                    if enabled { c.text } else { c.faint },
                                );
                                enabled && response.clicked()
                            };
                            intent.replace |= button(ui, buttons.right() - 154.0, 70.0, "Replace");
                            intent.all |= button(ui, buttons.right() - 78.0, 72.0, "Replace All");
                        }
                    });
            });
        intent
    }
}

impl Workbench {
    pub(super) fn select_search_match(&mut self, app: &EditorApp, ctx: &egui::Context) {
        if let Some(doc) = app.workspace.active()
            && let Some(hit) = self.search.current()
        {
            set_selection(ctx, doc.id, hit.chars.start, hit.chars.end);
            self.cursor = hit.chars.end;
            self.selection = Some((hit.chars.start, hit.chars.end));
            self.search.reveal = true;
        }
    }
    pub(super) fn search_panel(&mut self, ctx: &egui::Context, app: &mut EditorApp, c: &Colors) {
        if !self.search.open {
            return;
        }
        if self.search.focus {
            if let Some(doc) = app.workspace.active() {
                self.search.refresh(doc);
            }
            self.select_search_match(app, ctx);
        }
        let intent = self.search.panel(ctx, c);
        if intent.changed {
            if let Some(doc) = app.workspace.active() {
                self.search.refresh(doc);
            }
            self.select_search_match(app, ctx);
            ctx.request_repaint();
        }
        if intent.next || intent.previous {
            self.search.step(intent.previous);
            self.select_search_match(app, ctx);
        }
        if (intent.replace || intent.all)
            && let Some(doc) = app.workspace.active_mut()
        {
            app.status = match self.search.replace_matches(doc, intent.all) {
                Ok(count) => format!("Replaced {count} instance(s)."),
                Err(error) => error,
            };
            self.select_search_match(app, ctx);
            if self.search.current().is_none()
                && let Some(doc) = app.workspace.active()
            {
                let cursor = self.search.anchor.min(doc.len_chars());
                set_selection(ctx, doc.id, cursor, cursor);
                self.cursor = cursor;
                self.selection = Some((cursor, cursor));
            }
        }
        if intent.close {
            self.search.open = false;
            app.focus();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_widget_stays_open_without_stealing_edits_or_newlines() {
        let mut workspace = Workspace::default();
        workspace.open(
            "sample.js".into(),
            Some("sample.js".into()),
            "café foo café",
        );
        let mut app = EditorApp::from_workspace(workspace);
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        }
        app.workbench.search.query = "café".into();
        app.workbench.search.begin(false, None, 0, &ctx);
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        }
        let doc = app.workspace.active().unwrap();
        set_selection(&ctx, doc.id, doc.len_chars(), doc.len_chars());
        app.focus();
        let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        for event in [
            egui::Event::Text("!".into()),
            egui::Event::Text("?".into()),
            egui::Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ] {
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![event],
                    ..Default::default()
                },
                |ctx| app.update_ui(ctx),
            );
        }
        assert!(app.workbench.search.open);
        assert_eq!(app.workspace.active().unwrap().text(), "café foo café!?\n");
        assert_eq!(app.workbench.search.matches.len(), 2);
    }
    #[test]
    fn opening_find_and_typing_in_one_frame_targets_the_query() {
        let mut workspace = Workspace::default();
        workspace.open("sample.js".into(), Some("sample.js".into()), "café café");
        let mut app = EditorApp::from_workspace(workspace);
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        }
        let modifiers = Modifiers::CTRL | Modifiers::COMMAND;
        let _ = ctx.run(
            egui::RawInput {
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
                modifiers,
                ..Default::default()
            },
            |ctx| app.update_ui(ctx),
        );
        assert_eq!(app.workbench.search.query, "café");
        assert_eq!(app.workspace.active().unwrap().text(), "café café");
        app.workspace.active_mut().unwrap().replace(0..0, "new ");
        let _ = ctx.run(
            egui::RawInput {
                events: vec![
                    egui::Event::Key {
                        key: Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    },
                    egui::Event::Key {
                        key: Key::Z,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    },
                ],
                modifiers,
                ..Default::default()
            },
            |ctx| app.update_ui(ctx),
        );
        assert!(!app.workbench.search.open);
        assert_eq!(app.workspace.active().unwrap().text(), "café café");
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| app.update_ui(ctx));
        }
        let id = egui::Id::new(("document", app.workspace.active().unwrap().id));
        assert!(
            ctx.memory(|memory| memory.has_focus(id)),
            "closing Find must return typing focus to the editor"
        );
    }
    #[test]
    fn unicode_matches_navigation_case_and_invalid_regex_are_safe() {
        let doc = Document::new(1, "sample.txt".into(), None, "🦀 café CAFÉ café");
        let mut search = Search {
            query: "café".into(),
            ..Default::default()
        };
        search.refresh(&doc);
        assert_eq!(search.matches.len(), 3);
        assert_eq!(search.matches[0].chars, 2..6);
        assert_eq!(&doc.text()[search.matches[1].bytes.clone()], "CAFÉ");
        search.step(true);
        assert_eq!(search.active, Some(2));
        search.step(false);
        assert_eq!(search.active, Some(0));
        search.case_sensitive = true;
        search.refresh(&doc);
        assert_eq!(search.matches.len(), 2);
        search.regex = true;
        search.query = "[".into();
        search.refresh(&doc);
        assert!(search.error.is_some());
        assert!(search.matches.is_empty());
    }
    #[test]
    fn replacements_use_matches_and_form_one_undo_step() {
        let mut doc = Document::new(1, "sample.txt".into(), None, "🦀 café CAFÉ café");
        let original = doc.text().to_owned();
        let mut search = Search {
            query: "café".into(),
            replacement: "$1 tea".into(),
            ..Default::default()
        };
        assert_eq!(search.replace_matches(&mut doc, true).unwrap(), 3);
        assert_eq!(doc.text(), "🦀 $1 tea $1 tea $1 tea");
        doc.undo();
        assert_eq!(doc.text(), original);
        search.regex = true;
        search.query = "(?P<word>café)".into();
        search.replacement = "${word}!".into();
        assert_eq!(search.replace_matches(&mut doc, false).unwrap(), 1);
        assert_eq!(doc.text(), "🦀 café! CAFÉ café");
        assert_eq!(search.current().unwrap().chars.start, 8);
        doc.undo();
        search.query = "^".into();
        search.replacement = "start ".into();
        assert_eq!(search.replace_matches(&mut doc, true).unwrap(), 1);
        assert_eq!(doc.text(), "start 🦀 café CAFÉ café");
        doc.undo();
        search.query = "missing".into();
        assert_eq!(search.replace_matches(&mut doc, false).unwrap(), 0);
        assert_eq!(doc.text(), original);
    }
}
