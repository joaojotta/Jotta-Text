//! Inline CSS color decorations, with source offsets kept separate from text.
use crate::theme::Preferences;
use eframe::egui::{self, Color32};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Debug)]
pub struct Swatch {
    pub bytes: Range<usize>,
    pub character: usize,
    pub color: Color32,
}

pub fn supported(language: &str) -> bool {
    matches!(
        language,
        "CSS" | "HTML" | "JavaScript" | "TypeScript" | "JSON" | "PHP" | "Vue" | "Svelte"
    )
}

pub fn gap(prefs: &Preferences) -> f32 {
    (prefs.code_size * prefs.code_font_scale * 0.8).floor() + 6.0
}

pub fn find(text: &str) -> Vec<Swatch> {
    let bytes = text.as_bytes();
    let mut result = Vec::new();
    let mut offset = 0;
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 128;
    let mut counted = 0;
    let mut characters = 0;
    while offset < bytes.len() {
        let start = offset;
        let end = if bytes[offset] == b'#' {
            let mut end = offset + 1;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            Some(end)
        } else if bytes[offset].is_ascii_alphabetic() && (offset == 0 || !word(bytes[offset - 1])) {
            let mut name_end = offset;
            while name_end < bytes.len() && bytes[name_end].is_ascii_alphabetic() {
                name_end += 1;
            }
            if bytes.get(name_end) == Some(&b'(')
                && matches!(
                    text[offset..name_end].to_ascii_lowercase().as_str(),
                    "rgb" | "rgba" | "hsl" | "hsla"
                )
            {
                text[name_end..]
                    .find(')')
                    .filter(|end| *end <= 101)
                    .map(|end| name_end + end + 1)
            } else {
                offset = name_end;
                None
            }
        } else {
            None
        };
        if let Some(end) = end {
            if bytes.get(end).is_none_or(|byte| !word(*byte))
                && let Some(color) = parse(&text[start..end])
            {
                characters += text[counted..start].chars().count();
                counted = start;
                result.push(Swatch {
                    bytes: start..end,
                    character: characters,
                    color,
                });
            }
            offset = end;
        } else if offset == start {
            offset += 1;
        }
    }
    result
}

pub fn parse(value: &str) -> Option<Color32> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        if !matches!(hex.len(), 3 | 4 | 6 | 8) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return None;
        }
        let hex = if hex.len() <= 4 {
            hex.chars().flat_map(|ch| [ch, ch]).collect::<String>()
        } else {
            hex.into()
        };
        let number = u32::from_str_radix(&hex, 16).ok()?;
        return Some(if hex.len() == 8 {
            Color32::from_rgba_unmultiplied(
                (number >> 24) as u8,
                (number >> 16) as u8,
                (number >> 8) as u8,
                number as u8,
            )
        } else {
            Color32::from_rgb((number >> 16) as u8, (number >> 8) as u8, number as u8)
        });
    }
    let (name, args) = value.strip_suffix(')')?.split_once('(')?;
    let name = name.to_ascii_lowercase();
    if !matches!(name.as_str(), "rgb" | "rgba" | "hsl" | "hsla") || args.contains(['\n', '\r']) {
        return None;
    }
    let parts = if args.contains(',') {
        if args.contains('/') {
            return None;
        }
        args.split(',').map(str::trim).collect::<Vec<_>>()
    } else {
        let (channels, alpha) = args
            .split_once('/')
            .map_or((args, None), |(a, b)| (a, Some(b.trim())));
        let mut parts = channels.split_whitespace().collect::<Vec<_>>();
        if parts.len() != 3 {
            return None;
        }
        if let Some(alpha) = alpha {
            parts.push(alpha);
        }
        parts
    };
    if !matches!(parts.len(), 3 | 4) {
        return None;
    }
    let alpha = if let Some(alpha) = parts.get(3) {
        component(alpha, 1.0)?
    } else {
        1.0
    };
    let channels = if name.starts_with("rgb") {
        [
            component(parts[0], 255.0)?,
            component(parts[1], 255.0)?,
            component(parts[2], 255.0)?,
        ]
    } else {
        let hue = parts[0]
            .strip_suffix("deg")
            .unwrap_or(parts[0])
            .parse::<f32>()
            .ok()?;
        if !hue.is_finite() {
            return None;
        }
        let saturation = component_percent(parts[1])?;
        let lightness = component_percent(parts[2])?;
        let hue = hue.rem_euclid(360.0) / 60.0;
        let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
        let x = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
        let m = lightness - chroma / 2.0;
        let rgb = match hue as u32 {
            0 => [chroma, x, 0.0],
            1 => [x, chroma, 0.0],
            2 => [0.0, chroma, x],
            3 => [0.0, x, chroma],
            4 => [x, 0.0, chroma],
            _ => [chroma, 0.0, x],
        };
        rgb.map(|channel| (channel + m) * 255.0)
    };
    Some(Color32::from_rgba_unmultiplied(
        channels[0].round() as u8,
        channels[1].round() as u8,
        channels[2].round() as u8,
        (alpha * 255.0).round() as u8,
    ))
}

fn component(value: &str, maximum: f32) -> Option<f32> {
    let (number, limit) = value
        .strip_suffix('%')
        .map_or((value, maximum), |number| (number, 100.0));
    let number = number.parse::<f32>().ok()?;
    (number.is_finite() && (0.0..=limit).contains(&number)).then_some(number / limit * maximum)
}
fn component_percent(value: &str) -> Option<f32> {
    component(value.strip_suffix('%')?, 100.0).map(|number| number / 100.0)
}

/// Reserve space in layout sections, without inserting placeholder characters.
pub fn reserve(job: &mut egui::text::LayoutJob, hits: &[Swatch], gap: f32) {
    if hits.is_empty() {
        return;
    }
    let original = std::mem::take(&mut job.sections);
    let mut hit = 0;
    for section in original {
        let mut start = section.byte_range.start;
        let end = section.byte_range.end;
        while hit < hits.len() && hits[hit].bytes.start < start {
            hit += 1;
        }
        while start < end {
            let is_hit = hit < hits.len() && hits[hit].bytes.start == start;
            if is_hit {
                hit += 1;
            }
            let finish = if hit < hits.len() {
                end.min(hits[hit].bytes.start)
            } else {
                end
            };
            job.sections.push(egui::text::LayoutSection {
                leading_space: if is_hit {
                    gap
                } else if start == section.byte_range.start {
                    section.leading_space
                } else {
                    0.0
                },
                byte_range: start..finish,
                format: section.format.clone(),
            });
            start = finish;
        }
    }
}

/// Egui drops leading space when a token starts a wrapped row. Restore it in
/// glyphs and meshes together so hit-testing, selection and paint stay aligned.
pub fn wrapped_spacing(
    mut galley: Arc<egui::Galley>,
    hits: &[Swatch],
    gap: f32,
) -> Arc<egui::Galley> {
    if hits.is_empty() {
        return galley;
    }
    let mut character = 0;
    let mut shift = Vec::new();
    for (index, row) in galley.rows.iter().enumerate() {
        if row
            .glyphs
            .first()
            .is_some_and(|glyph| glyph.pos.x < gap - 0.5)
            && hits
                .binary_search_by_key(&character, |hit| hit.character)
                .is_ok()
        {
            shift.push(index);
        }
        character += row.glyphs.len() + usize::from(row.ends_with_newline);
    }
    if shift.is_empty() {
        return galley;
    }
    let output = Arc::make_mut(&mut galley);
    for index in shift {
        let row = Arc::make_mut(&mut output.rows[index].row);
        for glyph in &mut row.glyphs {
            glyph.pos.x += gap;
        }
        for vertex in &mut row.visuals.mesh.vertices {
            vertex.pos.x += gap;
        }
        row.visuals.mesh_bounds = row.visuals.mesh_bounds.translate(egui::vec2(gap, 0.0));
        row.size.x += gap;
        output.rect.max.x = output.rect.max.x.max(row.size.x);
    }
    output.mesh_bounds = egui::Rect::NOTHING;
    for row in &output.rows {
        output.mesh_bounds |= row.visuals.mesh_bounds.translate(row.pos.to_vec2());
    }
    galley
}

/// Walk rows once and return only visible decorations. Looking up every color
/// with `pos_from_cursor` would repeatedly scan all preceding wrapped rows.
pub fn visible<'a>(
    galley: &egui::Galley,
    hits: &'a [Swatch],
    origin: egui::Pos2,
    clip: egui::Rect,
) -> Vec<(&'a Swatch, egui::Rect)> {
    let mut result = Vec::new();
    let mut character = 0;
    for row in &galley.rows {
        let next = character + row.glyphs.len();
        if origin.y + row.min_y() > clip.bottom() {
            break;
        }
        if origin.y + row.max_y() >= clip.top() {
            let first = hits.partition_point(|hit| hit.character < character);
            for hit in hits[first..].iter().take_while(|hit| hit.character < next) {
                let glyph = &row.glyphs[hit.character - character];
                result.push((
                    hit,
                    egui::Rect::from_min_max(
                        origin + egui::vec2(glyph.pos.x, row.min_y()),
                        origin + egui::vec2(glyph.pos.x, row.max_y()),
                    ),
                ));
            }
        }
        character = next + usize::from(row.ends_with_newline);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn css_colors_preserve_unicode_offsets_and_reject_invalid_values() {
        let text = "é 🦀 #f08 #1234 rgb(100% 0% 50% / 25%) hsl(120deg, 100%, 50%) #12345 #ff00ffx rgba(1,2,3,2)";
        let hits = find(text);
        assert_eq!(hits.len(), 4);
        assert_eq!(hits[0].color, Color32::from_rgb(255, 0, 136));
        for hit in &hits {
            assert_eq!(text[..hit.bytes.start].chars().count(), hit.character);
            assert!(parse(&text[hit.bytes.clone()]).is_some());
        }
        assert_eq!(hits[3].color, Color32::GREEN);
        assert_eq!(parse("rgb(100% 0% 0%)"), Some(Color32::RED));
        assert!(parse("rgb(NaN, 0, 0)").is_none());
        assert!(parse("hsl(inf, 50%, 50%)").is_none());
    }

    #[test]
    fn wrapped_decorations_keep_source_and_cursor_hit_testing_intact() {
        let prefs = Preferences::default();
        let text = "é long wrapped declaration #f017ac and rgb(255,0,0)\n#abc";
        let hits = find(text);
        let spacing = gap(&prefs);
        let mut job =
            crate::syntax::layout(text, "CSS", &prefs, &crate::theme::Colors::new(&prefs));
        reserve(&mut job, &hits, spacing);
        job.wrap.max_width = 90.0;
        assert_eq!(job.text, text);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let galley = wrapped_spacing(
                ctx.fonts_mut(|fonts| fonts.layout_job(job.clone())),
                &hits,
                spacing,
            );
            assert!(galley.rows.len() > 2);
            for hit in &hits {
                let position = galley.pos_from_cursor(egui::text::CCursor {
                    index: hit.character,
                    prefer_next_row: true,
                });
                assert!(
                    position.left() >= spacing - 0.5,
                    "Swatch must have room before its source value"
                );
                assert_eq!(
                    galley.cursor_from_pos(position.center().to_vec2()).index,
                    hit.character
                );
            }
        });
    }
}
