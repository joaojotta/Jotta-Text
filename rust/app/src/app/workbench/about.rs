//! The original branded About card, with this build's engine and platform details.
use super::*;

pub(super) struct About {
    copied: bool,
    selected: usize,
}

impl Default for About {
    fn default() -> Self {
        Self {
            copied: false,
            selected: 1,
        }
    }
}

fn platform() -> String {
    let os = match std::env::consts::OS {
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        "unknown" => "Web",
        other => other,
    };
    format!("{os} · {}", std::env::consts::ARCH)
}

fn details() -> String {
    format!(
        "Jotta Text v{}\nA focused editor for code, Markdown and web projects.\nBuilt with Rust · egui 0.33.3\n{}\nInterface inspired by Jotta Edit.\nTypography: Rubik and JetBrains Mono.",
        env!("CARGO_PKG_VERSION"),
        platform()
    )
}

impl About {
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        prefs: &Preferences,
        c: &Colors,
        logo: Option<&egui::TextureHandle>,
    ) -> bool {
        let mut close = false;
        let mut activate = None;
        if ctx.input_mut(|input| {
            input.consume_key(Modifiers::NONE, Key::Tab)
                || input.consume_key(Modifiers::SHIFT, Key::Tab)
                || input.consume_key(Modifiers::NONE, Key::ArrowLeft)
                || input.consume_key(Modifiers::NONE, Key::ArrowRight)
        }) {
            self.selected = 1 - self.selected;
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter)) {
            activate = Some(self.selected);
        }
        let size = vec2(
            (ctx.content_rect().width() - 24.0).clamp(1.0, 520.0),
            (ctx.content_rect().height() - 24.0).clamp(1.0, 590.0),
        );
        egui::Modal::new(egui::Id::new("about"))
            .backdrop_color(Color32::from_black_alpha(145))
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                ui.set_min_size(size);
                let panel = Rect::from_min_size(ui.max_rect().min, size);
                let painter = ui.painter();
                painter.rect_filled(
                    Rect::from_min_size(panel.min + vec2(-6.0, 8.0), size + vec2(12.0, 8.0)),
                    16,
                    Color32::from_black_alpha(55),
                );
                painter.rect_filled(panel.expand(1.0), 13, c.line);
                painter.rect_filled(panel, 12, c.surface);
                let body = Rect::from_min_size(
                    panel.min + vec2(24.0, 36.0),
                    vec2((size.x - 48.0).max(1.0), (size.y - 112.0).max(1.0)),
                );
                let line = (prefs.ui_size * prefs.ui_font_scale).floor() + 8.0;
                let small_size = prefs.ui_size * 12.0 / 14.0;
                let small = (small_size * prefs.ui_font_scale).round() + 6.0;
                let heading_size = (prefs.ui_size * 1.6).max(28.0);
                let heading = (heading_size * prefs.ui_font_scale).round() + 8.0;
                let height =
                    112.0 + heading + small + 28.0 + line * 2.0 + 32.0 + small * 4.0 + 12.0;
                let mut content = ui.new_child(egui::UiBuilder::new().max_rect(body));
                content.set_clip_rect(body.expand2(vec2(12.0, 0.0)));
                egui::ScrollArea::vertical()
                    .id_salt("about-content")
                    .auto_shrink([false, false])
                    .show(&mut content, |ui| {
                        ui.set_min_size(vec2(body.width(), height));
                        let origin = ui.max_rect().min;
                        let center = origin.x + body.width() / 2.0;
                        let painter = ui.painter().with_clip_rect(body);
                        let tile =
                            Rect::from_min_size(pos2(center - 48.0, origin.y), vec2(96.0, 96.0));
                        painter.rect_filled(tile, 22, c.raised);
                        if let Some(logo) = logo {
                            painter.image(
                                logo.id(),
                                Rect::from_min_size(tile.min + vec2(12.0, 12.0), vec2(72.0, 72.0)),
                                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        let mut y = origin.y + 112.0;
                        let mut text = |label: &str, font: FontId, height: f32, color: Color32| {
                            painter.text(
                                pos2(center, y + height / 2.0),
                                Align2::CENTER_CENTER,
                                label,
                                font,
                                color,
                            );
                            y += height;
                        };
                        text(
                            "Jotta Text",
                            FontId::new(
                                heading_size,
                                egui::FontFamily::Name("rubik-semibold".into()),
                            ),
                            heading,
                            c.text,
                        );
                        let badge = format!("Version {}", env!("CARGO_PKG_VERSION"));
                        let badge_width = painter
                            .layout_no_wrap(badge.clone(), FontId::proportional(small_size), c.text)
                            .size()
                            .x
                            + 28.0;
                        let badge_rect = Rect::from_center_size(
                            pos2(center, y + 4.0 + (small + 8.0) / 2.0),
                            vec2(badge_width, small + 8.0),
                        );
                        painter.rect_filled(badge_rect, ((small + 8.0) / 2.0) as u8, c.accent);
                        painter.text(
                            badge_rect.center(),
                            Align2::CENTER_CENTER,
                            badge,
                            FontId::proportional(small_size),
                            theme::color("#1b1b1b"),
                        );
                        y += small + 28.0;
                        for label in ["A focused editor for code,", "Markdown and web projects."] {
                            painter.text(
                                pos2(center, y + line / 2.0),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(prefs.ui_size),
                                c.text,
                            );
                            y += line;
                        }
                        y += 16.0;
                        painter.rect_filled(
                            Rect::from_min_size(
                                pos2(origin.x + 20.0, y),
                                vec2((body.width() - 40.0).max(1.0), 1.0),
                            ),
                            0,
                            c.line,
                        );
                        y += 16.0;
                        for label in ["Built with Rust · egui 0.33.3".to_owned(), platform()] {
                            painter.text(
                                pos2(center, y + small / 2.0),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(small_size),
                                c.dim,
                            );
                            y += small;
                        }
                        y += 12.0;
                        for label in [
                            "Interface inspired by Jotta Edit",
                            "Rubik UI · JetBrains Mono editor",
                        ] {
                            painter.text(
                                pos2(center, y + small / 2.0),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(small_size),
                                c.dim,
                            );
                            y += small;
                        }
                    });
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        panel.min + vec2(24.0, size.y - 62.0),
                        vec2((size.x - 48.0).max(1.0), 1.0),
                    ),
                    0,
                    c.line,
                );
                let copy_width = 140.0_f32.min(size.x * 0.45);
                let close_width = 88.0_f32.min(size.x * 0.3);
                let buttons = [
                    (
                        24.0,
                        copy_width,
                        if self.copied {
                            "Copied!"
                        } else {
                            "Copy Details"
                        },
                    ),
                    (size.x - 24.0 - close_width, close_width, "Close"),
                ];
                for (index, (x, width, label)) in buttons.into_iter().enumerate() {
                    let rect =
                        Rect::from_min_size(panel.min + vec2(x, size.y - 48.0), vec2(width, 32.0));
                    let response =
                        ui.interact(rect, egui::Id::new(("about-button", index)), Sense::click());
                    if response.hovered() {
                        self.selected = index;
                    }
                    if self.selected == index {
                        ui.painter().rect_filled(rect.expand(2.0), 8, c.accent);
                    }
                    ui.painter()
                        .rect_filled(rect, 6, if index == 1 { c.accent } else { c.raised });
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(prefs.ui_size),
                        if index == 1 {
                            theme::color("#1b1b1b")
                        } else {
                            c.text
                        },
                    );
                    if response.clicked() {
                        activate = Some(index);
                    }
                }
            });
        match activate {
            Some(0) => {
                ctx.copy_text(details());
                self.copied = true;
            }
            Some(1) => close = true,
            _ => {}
        }
        close
    }
}
