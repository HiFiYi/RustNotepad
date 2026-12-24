//! Syntax highlighting on top of syntect, compiled into egui layout jobs.

use std::collections::HashMap;
use std::ops::Range;

use eframe::egui::text::{ByteIndex, LayoutJob, TextFormat};
use eframe::egui::{Color32, FontId};
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Theme as SynTheme, ThemeSet};
use syntect::parsing::SyntaxSet;

use crate::language::Language;
use crate::theme::ThemeId;

#[derive(Clone, Debug)]
pub struct StyledSpan {
    /// Byte range relative to the start of the line.
    pub start: usize,
    pub end: usize,
    pub fg: Color32,
    pub italic: bool,
}

pub struct SyntaxEngine {
    pub syntax_set: SyntaxSet,
    themes: HashMap<ThemeId, SynTheme>,
}

impl SyntaxEngine {
    pub fn new() -> Self {
        let syntax_set = SyntaxSet::load_defaults_newlines();
        let theme_set = ThemeSet::load_defaults();
        let themes = ThemeId::ALL
            .into_iter()
            .map(|id| (id, id.syntect_theme(&theme_set)))
            .collect();
        Self { syntax_set, themes }
    }

    pub fn theme(&self, id: ThemeId) -> &SynTheme {
        self.themes.get(&id).expect("theme is preloaded")
    }

    /// Highlight the whole document. Returns one span list per logical line (`text.split('\n')`).
    pub fn highlight_all(&self, text: &str, lang: &Language, theme_id: ThemeId) -> Vec<Vec<StyledSpan>> {
        let syntax = self
            .syntax_set
            .find_syntax_by_token(lang.syntax)
            .or_else(|| self.syntax_set.find_syntax_by_name(lang.syntax))
            .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text());
        let theme = self.theme(theme_id);
        let mut highlighter = HighlightLines::new(syntax, theme);
        let mut lines = Vec::with_capacity(text.len() / 32 + 4);

        for raw_line in text.split('\n') {
            let mut spans = Vec::new();
            if !raw_line.is_empty() {
                let with_newline = format!("{raw_line}\n");
                let regions = highlighter.highlight_line(&with_newline, &self.syntax_set).unwrap_or_default();
                let mut cursor = 0usize;
                for (style, piece) in regions {
                    let len = piece.len();
                    let start = cursor.min(raw_line.len());
                    let end = (cursor + len).min(raw_line.len());
                    if end > start {
                        let fg = style.foreground;
                        spans.push(StyledSpan {
                            start,
                            end,
                            fg: Color32::from_rgb(fg.r, fg.g, fg.b),
                            italic: style.font_style.contains(FontStyle::ITALIC),
                        });
                    }
                    cursor += len;
                }
            }
            lines.push(spans);
        }
        lines
    }
}

/// Paint a background over a byte range in an already-built layout job, splitting
/// sections at range boundaries. Later overlays win over earlier ones.
pub fn overlay_background(job: &mut LayoutJob, range: Range<usize>, bg: Color32) {
    if range.start >= range.end || job.sections.is_empty() {
        return;
    }
    let mut out = Vec::with_capacity(job.sections.len() + 4);
    for section in job.sections.drain(..) {
        let s = section.byte_range.start.0;
        let e = section.byte_range.end.0;
        if e <= range.start || s >= range.end || s == e {
            out.push(section);
            continue;
        }
        if s < range.start {
            let mut before = section.clone();
            before.byte_range = ByteIndex(s)..ByteIndex(range.start);
            out.push(before);
        }
        let mid_start = s.max(range.start);
        let mid_end = e.min(range.end);
        let mut mid = section.clone();
        mid.byte_range = ByteIndex(mid_start)..ByteIndex(mid_end);
        mid.format.background = bg;
        mid.format.expand_bg = 0.0;
        mid.format.background_margin = Default::default();
        out.push(mid);
        if e > range.end {
            let mut after = section;
            after.byte_range = ByteIndex(range.end)..ByteIndex(e);
            out.push(after);
        }
    }
    job.sections = out;
}

/// Build the full layout job for the editor text.
pub fn build_job(
    text: &str,
    spans: &[Vec<StyledSpan>],
    font_id: FontId,
    line_height: f32,
    fg: Color32,
    bg: Color32,
    wrap_width: f32,
    overlays: &[(Range<usize>, Color32)],
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.keep_trailing_whitespace = true;

    let base = TextFormat {
        font_id: font_id.clone(),
        color: fg,
        background: bg,
        line_height: Some(line_height),
        ..Default::default()
    };

    if text.is_empty() {
        // A zero-length section still carries font metrics, so the empty editor keeps a full-height
        // caret / active line instead of collapsing to zero height.
        job.append("", 0.0, base.clone());
    } else {
        let mut line_idx = 0usize;
        let mut pos = 0usize;
        loop {
            let line_end = text[pos..].find('\n').map(|i| pos + i).unwrap_or(text.len());
            let line = &text[pos..line_end];
            if !line.is_empty() {
                let mut cursor = 0usize;
                if let Some(line_spans) = spans.get(line_idx) {
                    if !line_spans.is_empty() {
                        for span in line_spans {
                            let s = span.start.min(line.len()).max(cursor);
                            let e = span.end.min(line.len()).max(s);
                            if s > cursor {
                                job.append(&line[cursor..s], 0.0, base.clone());
                            }
                            if e > s {
                                let format = TextFormat {
                                    font_id: font_id.clone(),
                                    color: span.fg,
                                    background: bg,
                                    line_height: Some(line_height),
                                    italics: span.italic,
                                    ..Default::default()
                                };
                                job.append(&line[s..e], 0.0, format);
                            }
                            cursor = e;
                        }
                    }
                }
                if cursor < line.len() {
                    job.append(&line[cursor..], 0.0, base.clone());
                }
            }
            if line_end >= text.len() {
                break;
            }
            job.append("\n", 0.0, base.clone());
            pos = line_end + 1;
            line_idx += 1;
        }
    }

    for (range, color) in overlays {
        overlay_background(&mut job, range.clone(), *color);
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::LANGUAGES;

    #[test]
    fn all_catalog_languages_resolve() {
        let engine = SyntaxEngine::new();
        let mut missing = Vec::new();
        for lang in LANGUAGES {
            if lang.id == "plain" {
                continue;
            }
            let found = engine
                .syntax_set
                .find_syntax_by_token(lang.syntax)
                .or_else(|| engine.syntax_set.find_syntax_by_name(lang.syntax));
            if found.is_none() {
                missing.push(lang.syntax);
            }
        }
        assert!(missing.is_empty(), "missing syntect syntaxes: {missing:?}");
    }

    #[test]
    fn rust_highlight_covers_every_byte() {
        let engine = SyntaxEngine::new();
        let lang = crate::language::find_by_id("rust");
        let text = "fn main() {\n    println!(\"hi\");\n}\n";
        let lines = engine.highlight_all(text, lang, ThemeId::Ocean);
        assert_eq!(lines.len(), 4);
        for (idx, line) in text.split('\n').enumerate() {
            let mut cursor = 0;
            for span in &lines[idx] {
                assert_eq!(span.start, cursor, "gap in line {idx}");
                cursor = span.end;
            }
            assert_eq!(cursor, line.len(), "line {idx} not fully covered");
        }
    }
}
