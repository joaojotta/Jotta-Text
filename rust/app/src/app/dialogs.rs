use crate::theme::{self, Colors};
use eframe::egui::{self, Align2, Color32, FontId, Key, Modifiers, Rect, Sense, Stroke, vec2};

/// Branded warnings share the workbench palette. Enter/Escape always choose
/// the first, non-destructive action; discarding changes requires a click.
pub(super) fn warning(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    message: &str,
    actions: &[(&str, bool)],
    c: &Colors,
) -> Option<usize> {
    let mut selected = None;
    if ctx.input_mut(|input| {
        input.consume_key(Modifiers::NONE, Key::Escape)
            || input.consume_key(Modifiers::NONE, Key::Enter)
    }) {
        selected = Some(0);
    }
    let width = (ctx.content_rect().width() - 48.0).clamp(240.0, 480.0);
    egui::Modal::new(egui::Id::new(id))
        .backdrop_color(Color32::from_black_alpha(145))
        .frame(
            egui::Frame::NONE
                .fill(c.surface)
                .stroke(Stroke::new(1.0, c.line))
                .corner_radius(10)
                .inner_margin(24),
        )
        .show(ctx, |ui| {
            ui.set_width(width - 48.0);
            let (icon, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            ui.painter().rect_filled(icon, 8, c.raised);
            ui.painter().text(
                icon.center(),
                Align2::CENTER_CENTER,
                "!",
                FontId::new(24.0, egui::FontFamily::Name("rubik-semibold".into())),
                c.accent,
            );
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(title)
                    .font(FontId::new(
                        18.0,
                        egui::FontFamily::Name("rubik-semibold".into()),
                    ))
                    .color(c.text),
            );
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(message)
                    .font(FontId::proportional(14.0))
                    .color(c.dim),
            );
            ui.add_space(24.0);
            let mut next = ui.next_widget_position();
            let left = next.x;
            let right = left + width - 48.0;
            for (index, (label, enabled)) in actions.iter().enumerate() {
                let font = FontId::proportional(14.0);
                let size = vec2(
                    ui.painter()
                        .layout_no_wrap((*label).into(), font.clone(), c.text)
                        .size()
                        .x
                        + 28.0,
                    34.0,
                );
                if next.x + size.x > right && next.x > left {
                    next.x = left;
                    next.y += 44.0;
                }
                let rect = Rect::from_min_size(next, size);
                let response =
                    ui.interact(rect, egui::Id::new((id, "action", index)), Sense::click());
                let primary = index == 0;
                ui.painter().rect_filled(
                    rect,
                    6,
                    if primary {
                        c.accent
                    } else if response.hovered() {
                        c.hover
                    } else {
                        c.raised
                    },
                );
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    font,
                    if !enabled {
                        c.dim
                    } else if primary {
                        theme::color("#1b1b1b")
                    } else {
                        c.text
                    },
                );
                if response.clicked() && *enabled {
                    selected = Some(index);
                }
                next.x += size.x + 10.0;
                ui.expand_to_include_rect(rect);
            }
        });
    selected
}
