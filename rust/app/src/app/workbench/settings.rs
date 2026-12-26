use super::*;

impl Workbench {
    pub(super) fn settings(&mut self, ctx: &egui::Context, app: &mut EditorApp, c: &Colors) {
        let Some(mut draft) = self.settings.take() else {
            return;
        };
        let mut close = false;
        let mut apply = false;
        let bounds = ctx.content_rect().shrink(12.0);
        let initial =
            Rect::from_center_size(bounds.center(), bounds.size().min(vec2(960.0, 780.0)));
        let mut window = fit_window(self.settings_rect.unwrap_or(initial), bounds);
        let size = window.size();
        egui::Modal::new(egui::Id::new("settings")).backdrop_color(Color32::from_black_alpha(110))
            .area(egui::Area::new(egui::Id::new("settings")).kind(egui::UiKind::Modal).order(egui::Order::Foreground).fixed_pos(window.min).movable(false).constrain(false))
            .frame(egui::Frame::NONE).show(ctx,|ui|{
            ui.set_min_size(size);let panel=Rect::from_min_size(ui.max_rect().min,size);
            ui.painter().rect_filled(panel.expand(1.0),9,c.line);ui.painter().rect_filled(panel,8,c.surface);
            let bold=FontId::new(14.0,egui::FontFamily::Name("rubik-semibold".into()));
            ui.painter().text(panel.min+vec2(20.0,22.0),Align2::LEFT_CENTER,"Preferences",bold.clone(),c.text);
            ui.painter().text(panel.min+vec2(20.0,45.0),Align2::LEFT_CENTER,"Editor and window settings",FontId::proportional(12.0),c.dim);
            let close_button=Rect::from_min_size(panel.min+vec2(size.x-38.0,12.0),vec2(26.0,28.0));
            if icon_button(ui,close_button,"close","Close preferences",c,true).clicked(){close=true;}
            let mut x=18.0;let mut y=64.0;
            for (index,name) in ["Editor","Themes","Theme Editor","Explorer","Language Servers","Shortcuts","General"].into_iter().enumerate(){
                let width=ui.painter().layout_no_wrap(name.into(),FontId::proportional(14.0),c.text).size().x+24.0;
                if x+width>size.x-18.0&&x>18.0{x=18.0;y+=36.0;}
                let rect=Rect::from_min_size(panel.min+vec2(x,y),vec2(width-3.0,32.0));
                if button(ui,rect,name,c,index==self.settings_tab,true){self.settings_tab=index;}
                x+=width;
            }
            let body=Rect::from_min_size(panel.min+vec2(18.0,y+44.0),vec2(size.x-42.0,(size.y-y-104.0).max(1.0)));
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(body.min,body.max+vec2(16.0,0.0))),|ui|{
                ui.style_mut().spacing.scroll.dormant_handle_opacity=1.0;
                ui.style_mut().spacing.scroll.floating_width=7.0;
                egui::ScrollArea::vertical().id_salt(("settings-body",self.settings_tab)).auto_shrink([false,false]).show(ui,|ui|{
                    ui.set_max_width(body.width());ui.add_space(4.0);
                    match self.settings_tab {
                        0=>{
                            heading(ui,"Fonts and typography",c);
                            let code_options=self.fonts.options(true,&draft.code_font);select(ui,"Code editor font",&mut draft.code_font,&code_options,c);
                            number(ui,"Code font size",&mut draft.code_size,8.0..=72.0,1.0,c);
                            let ui_options=self.fonts.options(false,&draft.ui_font);select(ui,"Interface font",&mut draft.ui_font,&ui_options,c);
                            number(ui,"Interface font size",&mut draft.ui_size,8.0..=32.0,1.0,c);
                            let (sample,_)=ui.allocate_exact_size(vec2(body.width(),110.0),Sense::hover());
                            ui.painter().rect_filled(Rect::from_min_max(sample.min+vec2(0.0,52.0),sample.max),0,c.background);
                            ui.painter().text(sample.min+vec2(12.0,10.0),Align2::LEFT_TOP,"Interface font — Aa Bb 0123",FontId::new(draft.ui_size,egui::FontFamily::Name("font-preview-ui".into())),c.text);
                            ui.painter().text(sample.min+vec2(12.0,58.0),Align2::LEFT_TOP,"const greeting = \"Hello\";",FontId::new(draft.code_size,egui::FontFamily::Name("font-preview-code".into())),c.text);
                            if self.fonts.loading {ui.painter().text(sample.right_top()-vec2(10.0,-10.0),Align2::RIGHT_TOP,"Loading system fonts…",FontId::proportional(12.0),c.dim);}
                            ui.add_space(14.0);heading(ui,"Editing",c);
                            let mut indent=usize::from(draft.hard_tabs);let indent_top=ui.next_widget_position();select(ui,"Indentation",&mut indent,&[(0,"Spaces".into()),(1,"Tabs".into())],c);draft.hard_tabs=indent==1;
                            ui.painter().text(indent_top+vec2(0.0,36.0),Align2::LEFT_CENTER,"Applies to open and new documents.",FontId::proportional(12.0),c.dim);ui.add_space(16.0);
                            let mut count=draft.indent_size as f32;number(ui,"Indent / tab width",&mut count,1.0..=8.0,1.0,c);draft.indent_size=count as usize;
                            number(ui,"Line spacing",&mut draft.line_height,1.0..=2.2,0.05,c);
                            let mut limit=draft.line_limit as f32;number_control(ui,"Preferred line width",&mut limit,0.0..=240.0,1.0,c,true);draft.line_limit=limit as usize;draft.show_column_guide=draft.line_limit>0;
                            toggle(ui,"Word wrap",&mut draft.word_wrap,c,true);toggle(ui,"Document minimap",&mut draft.minimap,c,true);
                            toggle(ui,"Highlight current line",&mut draft.highlight_line,c,true);toggle(ui,"Blink cursor",&mut draft.cursor_blink,c,true);
                            toggle(ui,"Scroll past end",&mut draft.scroll_past_end,c,true);toggle(ui,"Inline color squares",&mut draft.color_swatches,c,true);
                        },
                        1=>{
                            heading(ui,"Color schemes",c);
                            let mut mode=usize::from(draft.light);select(ui,"Interface mode",&mut mode,&[(0,"Dark".into()),(1,"Light".into())],c);draft.light=mode==1;
                            let mut palettes=theme::assets().palettes.iter().map(|(key,value)|(key.clone(),value["label"].as_str().unwrap_or(key).to_owned())).collect::<Vec<_>>();
                            palettes.sort_by(|a,b|a.1.cmp(&b.1));
                            let mut options=vec![("auto".to_owned(),"Follow interface (Jotta)".to_owned())];options.extend(palettes.clone());
                            select(ui,"Editor color scheme",&mut draft.syntax_theme,&options,c);
                            options[0].1="Follow editor theme".into();select(ui,"UI color scheme",&mut draft.ui_theme,&options,c);
                            let mut icons=0;select(ui,"Explorer icon palette",&mut icons,&[(0,"Follow editor theme".into())],c);
                            let preview_colors=Colors::new(&draft);
                            let (sample,_)=ui.allocate_exact_size(vec2(body.width(),120.0),Sense::hover());ui.painter().rect_filled(sample,0,preview_colors.background);
                            let job=syntax::layout("const greeting = \"Hello\";\n// Theme preview\nprint(greeting, 42);","JavaScript",&draft,&preview_colors);
                            let galley=ui.fonts_mut(|fonts|fonts.layout_job(job));ui.painter().with_clip_rect(sample).galley(sample.min+vec2(12.0,14.0),galley,preview_colors.text);
                            ui.add_space(12.0);note(ui,"Editor and UI color schemes can be selected independently.",c);
                            note(ui,"Theme Editor lets you customize the selected theme.",c);
                        },
                        2=>theme_editor(ui,&mut draft,c),
                        3=>{heading(ui,"Files and folders",c);toggle(ui,"Show explorer",&mut draft.explorer_visible,c,true);number(ui,"Explorer width",&mut draft.explorer_width,140.0..=600.0,10.0,c);
                            toggle(ui,"Show hidden files",&mut draft.show_hidden,c,true);let mut icons=0;select(ui,"Explorer icon palette",&mut icons,&[(0,"Follow editor theme".into())],c);
                            note(ui,"Open a folder from the File menu to browse its files.",c);},
                        4=>{heading(ui,"Language tools",c);note(ui,"Ctrl+Space shows suggestions. Tab expands Emmet.",c);note(ui,"Language-server diagnostics and hover are pending.",c);
                            toggle(ui,"Show diagnostics",&mut draft.diagnostics,c,true);toggle(ui,"Show hover information",&mut draft.hover,c,true);
                            let mut completion=draft.completion_chars as f32;number(ui,"Completion trigger length",&mut completion,1.0..=8.0,1.0,c);draft.completion_chars=completion as usize;},
                        5=>{heading(ui,"Keyboard shortcuts",c);for index in [0,1,3]{for item in menu(index){if !item.key.is_empty(){let right=row(ui,item.text,34.0,c);ui.painter().text(right.left_center(),Align2::LEFT_CENTER,item.key,FontId::proportional(12.0),c.dim);}}}},
                        _=>{heading(ui,"Interface",c);let mut language=0;select(ui,"UI language",&mut language,&[(0,"English".into())],c);
                            heading(ui,"Session",c);toggle(ui,"Restore folders",&mut draft.restore_folders,c,true);
                            heading(ui,"GitHub",c);toggle(ui,"GitHub trial",&mut draft.github_trial,c,true);note(ui,"GitHub integration is still being migrated.",c);note(ui,"Your choice here is saved.",c);},
                    }
                });
            });
            ui.painter().rect_filled(Rect::from_min_size(pos2(panel.left(),panel.bottom()-56.0),vec2(size.x,1.0)),0,c.line);
            if button(ui,Rect::from_min_size(panel.min+vec2(18.0,size.y-42.0),vec2(160.0,30.0)),"Reset section",c,false,true){
                let defaults=Preferences::default();match self.settings_tab {
                    1=>{draft.light=false;draft.syntax_theme="auto".into();draft.ui_theme="auto".into();},2=>draft.color_overrides.clear(),
                    3=>{draft.explorer_visible=true;draft.explorer_width=240.0;draft.show_hidden=false;},
                    4=>{draft.diagnostics=defaults.diagnostics;draft.hover=defaults.hover;draft.completion_chars=defaults.completion_chars;},
                    6=>{draft.restore_folders=defaults.restore_folders;draft.github_trial=defaults.github_trial;},
                    0=>{draft.ui_font=None;draft.code_font=None;draft.ui_font_scale=defaults.ui_font_scale;draft.code_font_scale=defaults.code_font_scale;draft.ui_size=defaults.ui_size;draft.code_size=defaults.code_size;draft.line_height=defaults.line_height;draft.word_wrap=false;draft.minimap=true;draft.highlight_line=true;draft.cursor_blink=true;draft.show_column_guide=true;draft.scroll_past_end=true;draft.color_swatches=true;draft.indent_size=defaults.indent_size;draft.hard_tabs=defaults.hard_tabs;draft.line_limit=defaults.line_limit;},
                    _=>{}
                }
            }
            if button(ui,Rect::from_min_size(panel.min+vec2(size.x-208.0,size.y-42.0),vec2(88.0,30.0)),"Cancel",c,false,true){close=true;}
            let changed=draft!=self.prefs;
            if button(ui,Rect::from_min_size(panel.min+vec2(size.x-108.0,size.y-42.0),vec2(90.0,30.0)),"Apply",c,changed,changed){apply=true;}
            window=interact_window(ui,panel,bounds,c);
        });
        self.settings_rect = Some(window);
        if apply {
            self.prefs = draft.clone();
            app.status = "Settings applied.".into();
        }
        if !close {
            self.settings = Some(draft);
        } else {
            app.focus();
        }
    }
}

fn fit_window(rect: Rect, bounds: Rect) -> Rect {
    let minimum = vec2(420.0, 360.0).min(bounds.size());
    let size = rect.size().max(minimum).min(bounds.size());
    let position = pos2(
        rect.left().clamp(bounds.left(), bounds.right() - size.x),
        rect.top().clamp(bounds.top(), bounds.bottom() - size.y),
    );
    Rect::from_min_size(position, size)
}

fn interact_window(ui: &Ui, panel: Rect, bounds: Rect, c: &Colors) -> Rect {
    let mut next = panel;
    let title = Rect::from_min_size(
        panel.min + vec2(10.0, 6.0),
        vec2(panel.width() - 65.0, 48.0),
    );
    let drag = ui
        .interact(title, egui::Id::new("settings-title-drag"), Sense::drag())
        .on_hover_cursor(egui::CursorIcon::Grab);
    if drag.dragged() {
        next = next.translate(drag.drag_delta());
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    let minimum = vec2(420.0, 360.0).min(bounds.size());
    let edge = 6.0;
    let corner = 12.0;
    for (index, left, right, top, bottom) in [
        (0, true, false, true, false),
        (1, false, true, true, false),
        (2, true, false, false, true),
        (3, false, true, false, true),
        (4, true, false, false, false),
        (5, false, true, false, false),
        (6, false, false, true, false),
        (7, false, false, false, true),
    ] {
        let hit = if (left || right) && (top || bottom) {
            Rect::from_min_size(
                pos2(
                    if left {
                        panel.left()
                    } else {
                        panel.right() - corner
                    },
                    if top {
                        panel.top()
                    } else {
                        panel.bottom() - corner
                    },
                ),
                vec2(corner, corner),
            )
        } else if left || right {
            Rect::from_min_size(
                pos2(
                    if left {
                        panel.left()
                    } else {
                        panel.right() - edge
                    },
                    panel.top() + corner,
                ),
                vec2(edge, panel.height() - 2.0 * corner),
            )
        } else {
            Rect::from_min_size(
                pos2(
                    panel.left() + corner,
                    if top {
                        panel.top()
                    } else {
                        panel.bottom() - edge
                    },
                ),
                vec2(panel.width() - 2.0 * corner, edge),
            )
        };
        let cursor = if (left && top) || (right && bottom) {
            egui::CursorIcon::ResizeNwSe
        } else if (left && bottom) || (right && top) {
            egui::CursorIcon::ResizeNeSw
        } else if left || right {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::ResizeVertical
        };
        let response = ui
            .interact(
                hit,
                egui::Id::new(("settings-resize", index)),
                Sense::drag(),
            )
            .on_hover_cursor(cursor);
        if response.dragged() {
            let delta = response.drag_delta();
            if left {
                next.min.x = (next.left() + delta.x).clamp(bounds.left(), next.right() - minimum.x);
            }
            if right {
                next.max.x =
                    (next.right() + delta.x).clamp(next.left() + minimum.x, bounds.right());
            }
            if top {
                next.min.y = (next.top() + delta.y).clamp(bounds.top(), next.bottom() - minimum.y);
            }
            if bottom {
                next.max.y =
                    (next.bottom() + delta.y).clamp(next.top() + minimum.y, bounds.bottom());
            }
        }
    }
    for offset in [5.0, 9.0, 13.0] {
        ui.painter().line_segment(
            [panel.max - vec2(offset, 4.0), panel.max - vec2(4.0, offset)],
            Stroke::new(1.0, c.dim),
        );
    }
    if next != panel {
        ui.ctx().request_repaint();
    }
    fit_window(next, bounds)
}

fn theme_editor(ui: &mut Ui, draft: &mut Preferences, c: &Colors) {
    heading(ui, "Theme Editor", c);
    note(
        ui,
        "Choose colors below, then select Apply to save your changes.",
        c,
    );
    let colors = Colors::new(draft);
    let editor_name = theme::assets().palettes[draft.palette()]["label"]
        .as_str()
        .unwrap_or("Jotta");
    heading(ui, &format!("Editor · {editor_name}"), c);
    color_cards(
        ui,
        draft,
        c,
        false,
        &[
            ("Background", "background", colors.background),
            ("Text", "foreground", colors.token("foreground")),
            ("Keywords", "keyword", colors.token("keyword")),
            ("Strings", "string", colors.token("string")),
            ("Comments", "comment", colors.token("comment")),
            ("Numbers", "number", colors.token("number")),
            ("Functions", "function", colors.token("function")),
            ("Types", "type", colors.token("type")),
            ("Variables", "variable", colors.token("variable")),
            ("Operators", "operator", colors.token("operator")),
        ],
    );
    ui.add_space(16.0);
    let ui_name = theme::assets().interfaces[draft.interface()]["label"]
        .as_str()
        .unwrap_or("Jotta");
    heading(ui, &format!("Interface · {ui_name}"), c);
    color_cards(
        ui,
        draft,
        c,
        true,
        &[
            ("Surface", "surface", colors.surface),
            ("Sidebar", "sidebar", colors.sidebar),
            ("Text", "ink", colors.text),
            ("Muted text", "muted", colors.dim),
            ("Borders", "line", colors.line),
            ("Accent", "accent", colors.accent),
            ("Input background", "surface-alt", colors.input),
            ("Menu bar", "title", colors.title),
        ],
    );
}

fn color_cards(
    ui: &mut Ui,
    draft: &mut Preferences,
    c: &Colors,
    interface: bool,
    fields: &[(&str, &str, Color32)],
) {
    let columns = if ui.available_width() >= 680.0 { 2 } else { 1 };
    let gap = 12.0;
    let width = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
    for group in fields.chunks(columns) {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
        for (index, (label, field, color)) in group.iter().enumerate() {
            let card = Rect::from_min_size(
                row.min + vec2(index as f32 * (width + gap), 0.0),
                vec2(width, 60.0),
            );
            ui.painter().rect_filled(card, 6, c.input);
            let key = if interface {
                format!("{}:ui.{field}", draft.interface())
            } else {
                format!("{}:{field}", draft.palette())
            };
            let control_x = card.right() - 182.0;
            clipped_text(
                ui,
                Rect::from_min_max(
                    card.min + vec2(12.0, 0.0),
                    pos2(control_x - 8.0, card.bottom()),
                ),
                label,
                FontId::proportional(14.0),
                c.text,
            );
            let mut rgb = [color.r(), color.g(), color.b()];
            let mut swatch =
                ui.new_child(egui::UiBuilder::new().id_salt((&key, "swatch")).max_rect(
                    Rect::from_min_size(pos2(control_x, card.top() + 15.0), vec2(30.0, 30.0)),
                ));
            swatch.spacing_mut().interact_size = vec2(30.0, 30.0);
            if swatch.color_edit_button_srgb(&mut rgb).changed() {
                draft.color_overrides.insert(key.clone(), rgb);
            }
            let id = egui::Id::new(("theme-hex", &key));
            let mut text = ui
                .data_mut(|data| data.get_temp::<String>(id))
                .unwrap_or_default();
            if !ui.memory(|memory| memory.has_focus(id)) {
                text = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
            }
            let input =
                Rect::from_min_size(pos2(control_x + 38.0, card.top() + 15.0), vec2(104.0, 30.0));
            let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(input));
            let response = field_ui.add_sized(
                input.size(),
                egui::TextEdit::singleline(&mut text)
                    .id(id)
                    .font(FontId::monospace(13.0))
                    .margin(vec2(8.0, 6.0)),
            );
            if response.changed()
                && let Some(hex) = text.trim().strip_prefix('#')
                && hex.len() == 6
                && let Ok(value) = u32::from_str_radix(hex, 16)
            {
                draft.color_overrides.insert(
                    key.clone(),
                    [(value >> 16) as u8, (value >> 8) as u8, value as u8],
                );
            }
            ui.data_mut(|data| data.insert_temp(id, text));
            let reset = Rect::from_min_size(
                pos2(card.right() - 32.0, card.top() + 18.0),
                vec2(24.0, 24.0),
            );
            if icon_button(ui, reset, "refresh", "Reset this color", c, true).clicked() {
                draft.color_overrides.remove(&key);
            }
        }
        ui.add_space(gap);
    }
}

fn button(ui: &Ui, rect: Rect, label: &str, c: &Colors, selected: bool, enabled: bool) -> bool {
    let response = ui.interact(
        rect,
        egui::Id::new(("settings-button", label)),
        Sense::click(),
    );
    ui.painter()
        .rect_filled(rect, 6, if selected { c.accent } else { c.hover });
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label.split("##").next().unwrap_or(label),
        FontId::proportional(14.0),
        if !enabled {
            c.dim
        } else if selected {
            theme::color("#1b1b1b")
        } else {
            c.text
        },
    );
    response.clicked() && enabled
}
fn heading(ui: &mut Ui, label: &str, c: &Colors) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    ui.painter().text(
        rect.min + vec2(0.0, 15.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(14.0, egui::FontFamily::Name("rubik-semibold".into())),
        c.text,
    );
}
fn note(ui: &mut Ui, label: &str, c: &Colors) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    ui.painter().text(
        rect.min + vec2(0.0, 14.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        c.dim,
    );
}
fn row(ui: &mut Ui, label: &str, height: f32, c: &Colors) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().text(
        rect.min + vec2(0.0, 12.5),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        c.text,
    );
    Rect::from_min_size(
        rect.min + vec2(rect.width() * 0.49, 0.0),
        vec2(rect.width() * 0.51, 32.0),
    )
}
fn number(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    c: &Colors,
) {
    number_control(ui, label, value, range, step, c, false);
}

fn number_control(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    c: &Colors,
    off: bool,
) {
    let rect = row(ui, label, 46.0, c);
    let button_width = if off { 26.0 } else { 30.0 };
    let input_width = if off { 60.0 } else { 100.0 };
    if button(
        ui,
        Rect::from_min_size(rect.min, vec2(button_width, 30.0)),
        &format!("−##{label}"),
        c,
        false,
        true,
    ) {
        *value = (*value - step).max(*range.start());
    }
    let input = Rect::from_min_size(
        rect.min + vec2(button_width + 4.0, 0.0),
        vec2(input_width, 30.0),
    );
    ui.painter().rect_filled(input.expand(1.0), 4, c.line);
    ui.painter().rect_filled(input, 3, c.input);
    let id = ui.make_persistent_id(("setting-number", label));
    let mut text = ui
        .data_mut(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    if !ui.memory(|memory| memory.has_focus(id)) {
        text = if off && *value == 0.0 {
            "Off".into()
        } else if step < 1.0 {
            format!("{value:.2}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .into()
        } else {
            format!("{value:.0}")
        };
    }
    let mut field = ui.new_child(egui::UiBuilder::new().max_rect(input));
    let response = field.add_sized(
        input.size(),
        egui::TextEdit::singleline(&mut text)
            .id(id)
            .frame(false)
            .font(FontId::proportional(14.0))
            .margin(vec2(7.0, 6.0)),
    );
    let parsed = if off && text.trim().eq_ignore_ascii_case("off") {
        Some(0.0)
    } else {
        text.parse::<f32>().ok()
    };
    if response.changed()
        && let Some(parsed) = parsed
        && parsed.is_finite()
        && range.contains(&parsed)
        && (step < 1.0 || parsed.fract() == 0.0)
    {
        *value = parsed;
    }
    ui.data_mut(|data| data.insert_temp(id, text));
    if off {
        response.on_hover_text("Enter 0 or Off to hide the preferred-column line.");
    }
    if button(
        ui,
        Rect::from_min_size(
            rect.min + vec2(button_width + input_width + 8.0, 0.0),
            vec2(button_width, 30.0),
        ),
        &format!("+##{label}"),
        c,
        false,
        true,
    ) {
        *value = (*value + step).min(*range.end());
    }
    if off
        && button(
            ui,
            Rect::from_min_size(
                rect.min + vec2(button_width * 2.0 + input_width + 20.0, 0.0),
                vec2(50.0, 30.0),
            ),
            "Off",
            c,
            *value == 0.0,
            true,
        )
    {
        *value = 0.0;
    }
}
fn toggle(ui: &mut Ui, label: &str, value: &mut bool, c: &Colors, enabled: bool) {
    let rect = row(ui, label, 46.0, c);
    let pill = Rect::from_min_size(rect.min + vec2(0.0, 3.0), vec2(44.0, 24.0));
    let response = ui.interact(rect, egui::Id::new(("toggle", label)), Sense::click());
    if response.clicked() && enabled {
        *value = !*value;
    }
    ui.painter()
        .rect_filled(pill, 12, if *value { c.accent } else { c.dim });
    ui.painter().rect_filled(
        pill.shrink(1.0),
        11,
        if *value { c.accent } else { c.input },
    );
    ui.painter().circle_filled(
        pill.min + vec2(if *value { 32.0 } else { 12.0 }, 12.0),
        9.0,
        if *value {
            theme::color("#1b1b1b")
        } else {
            c.text
        },
    );
    ui.painter().text(
        rect.min + vec2(54.0, 15.0),
        Align2::LEFT_CENTER,
        if *value { "On" } else { "Off" },
        FontId::proportional(14.0),
        c.text,
    );
    if !enabled {
        response.on_hover_text("Not available yet");
    }
}
fn select<T: PartialEq + Clone>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    options: &[(T, String)],
    c: &Colors,
) {
    let rect = row(ui, label, 46.0, c);
    let response = ui.interact(rect, egui::Id::new(("select", label)), Sense::click());
    ui.painter().rect_filled(rect.expand(1.0), 6, c.line);
    ui.painter().rect_filled(rect, 5, c.input);
    let text = options
        .iter()
        .find(|(key, _)| key == value)
        .map_or("", |(_, label)| label.as_str());
    clipped_text(
        ui,
        Rect::from_min_max(rect.min + vec2(10.0, 0.0), rect.max - vec2(38.0, 0.0)),
        text,
        FontId::proportional(14.0),
        c.text,
    );
    theme::icon(
        ui.painter(),
        "arrow-down",
        rect.right_center() - vec2(24.0, 6.0),
        12.0,
        c.dim,
    );
    egui::Popup::menu(&response)
        .width(rect.width())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let search_id = response.id.with("search");
            let mut query = ui
                .data_mut(|data| data.get_temp::<String>(search_id))
                .unwrap_or_default();
            if options.len() > 40 {
                ui.add(
                    egui::TextEdit::singleline(&mut query)
                        .id(search_id)
                        .hint_text("Search fonts…")
                        .desired_width(rect.width() - 12.0),
                );
            } else {
                query.clear();
            }
            ui.data_mut(|data| data.insert_temp(search_id, query.clone()));
            let query = query.to_lowercase();
            let filtered = options
                .iter()
                .filter(|(_, name)| query.is_empty() || name.to_lowercase().contains(&query))
                .collect::<Vec<_>>();
            egui::ScrollArea::vertical().max_height(260.0).show_rows(
                ui,
                30.0,
                filtered.len(),
                |ui, rows| {
                    for index in rows {
                        let (key, label) = filtered[index];
                        let (row, response) = ui.allocate_exact_size(
                            vec2((rect.width() - 12.0).max(1.0), 30.0),
                            Sense::click(),
                        );
                        if key == value || response.hovered() {
                            ui.painter().rect_filled(
                                row,
                                4,
                                if key == value { c.selection } else { c.hover },
                            );
                        }
                        if key == value {
                            theme::icon(
                                ui.painter(),
                                "check",
                                row.min + vec2(6.0, 8.0),
                                14.0,
                                c.accent,
                            );
                        }
                        clipped_text(
                            ui,
                            Rect::from_min_max(row.min + vec2(28.0, 0.0), row.max - vec2(6.0, 0.0)),
                            label,
                            FontId::proportional(14.0),
                            c.text,
                        );
                        if response.clicked() {
                            *value = key.clone();
                            ui.close();
                        }
                        response.on_hover_text(label);
                    }
                },
            );
        });
}
