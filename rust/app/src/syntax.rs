//! Lightweight lexical layout using the original editor's syntax colors.
use crate::theme::{Colors, Preferences};
use eframe::egui::{self, FontId, TextFormat};

pub fn layout(
    text: &str,
    language: &str,
    prefs: &Preferences,
    colors: &Colors,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut push = |text: &str, kind: &str| {
        job.append(
            text,
            0.0,
            TextFormat {
                font_id: FontId::monospace(prefs.code_size),
                color: colors.token(kind),
                line_height: Some(prefs.line_pixels()),
                ..Default::default()
            },
        )
    };
    if language == "Plain Text" {
        push(text, "foreground");
        return job;
    }
    let mut offset = 0;
    while offset < text.len() {
        let remaining = &text[offset..];
        let ch = remaining.chars().next().unwrap();
        let mut end = offset + ch.len_utf8();
        let kind;
        if remaining.starts_with("//")
            || (matches!(language, "Python" | "TOML" | "YAML") && ch == '#')
            || (language == "Lua" && remaining.starts_with("--"))
        {
            end = offset + remaining.find('\n').unwrap_or(remaining.len());
            kind = "comment";
        } else if remaining.starts_with("/*") || remaining.starts_with("<!--") {
            let close = if remaining.starts_with("<!--") {
                "-->"
            } else {
                "*/"
            };
            end = offset
                + remaining
                    .find(close)
                    .map_or(remaining.len(), |i| i + close.len());
            kind = "comment";
        } else if matches!(ch, '"' | '\'' | '`') {
            let mut escaped = false;
            for (i, c) in remaining.char_indices().skip(1) {
                end = offset + i + c.len_utf8();
                if c == ch && !escaped {
                    break;
                }
                escaped = c == '\\' && !escaped;
            }
            kind = "string";
        } else if ch.is_ascii_digit() {
            end = offset
                + remaining
                    .find(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '.' | '_'))
                    .unwrap_or(remaining.len());
            kind = "number";
        } else if ch.is_alphabetic() || ch == '_' || ch == '$' {
            end = offset
                + remaining
                    .find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$' | '-'))
                    .unwrap_or(remaining.len());
            let word = &text[offset..end];
            let keywords = [
                "const",
                "let",
                "var",
                "function",
                "return",
                "if",
                "else",
                "for",
                "while",
                "in",
                "of",
                "import",
                "from",
                "export",
                "default",
                "class",
                "new",
                "async",
                "await",
                "throw",
                "try",
                "catch",
                "true",
                "false",
                "null",
                "undefined",
                "fn",
                "pub",
                "use",
                "mod",
                "impl",
                "struct",
                "enum",
                "match",
                "mut",
                "self",
                "as",
                "move",
                "loop",
                "break",
                "continue",
                "def",
                "with",
                "pass",
                "and",
                "or",
                "not",
                "None",
                "True",
                "False",
                "local",
                "then",
                "end",
                "do",
                "nil",
            ];
            kind = if keywords.contains(&word) {
                "keyword"
            } else if [
                "String", "str", "usize", "i32", "u64", "bool", "Self", "Vec", "Option", "Result",
                "int", "float", "char", "void",
            ]
            .contains(&word)
            {
                "type"
            } else if text[end..].trim_start().starts_with('(') {
                "function"
            } else if language == "HTML" && text[..offset].ends_with('<') {
                "tag"
            } else if language == "JSON" {
                "foreground"
            } else {
                "variable"
            };
        } else {
            kind = "operator";
        }
        push(&text[offset..end], kind);
        offset = end;
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_layout_is_lossless_and_uses_reference_colors() {
        let prefs = Preferences::default();
        let colors = Colors::new(&prefs);
        let text = "// Olá 🦀\nconst value = \"日本語\";";
        let job = layout(text, "JavaScript", &prefs, &colors);
        assert_eq!(job.text, text);
        assert_eq!(job.sections[0].format.color, colors.token("comment"));
        assert!(
            job.sections
                .iter()
                .any(|section| section.format.color == colors.token("keyword"))
        );
        assert_eq!(prefs.line_pixels(), 27.0);
    }
}
