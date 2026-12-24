//! Document model and text/byte conversion helpers.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

use crate::encoding::{Encoding, LineEnding};
use crate::highlight::StyledSpan;
use crate::language::{detect_language, Language};
use crate::theme::ThemeId;

pub fn hash_text(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// 1-based line and 1-based column (in characters) for a character index.
pub fn line_col_at_char(text: &str, char_idx: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (i, ch) in text.chars().enumerate() {
        if i >= char_idx {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Byte offset for a character index (clamped to the end of the string).
pub fn byte_at_char(text: &str, char_idx: usize) -> usize {
    text.char_indices().nth(char_idx).map(|(b, _)| b).unwrap_or(text.len())
}

/// Character index for a byte offset (clamped and rounded down to a char boundary).
pub fn char_at_byte(text: &str, byte_idx: usize) -> usize {
    let mut byte = byte_idx.min(text.len());
    while byte > 0 && !text.is_char_boundary(byte) {
        byte -= 1;
    }
    text[..byte].chars().count()
}

pub fn line_count(text: &str) -> usize {
    text.bytes().filter(|&b| b == b'\n').count() + 1
}

/// Character index where the 0-based line starts (i.e. just after its preceding newline).
pub fn line_start_char(text: &str, line0: usize) -> usize {
    if line0 == 0 {
        return 0;
    }
    let mut seen = 0usize;
    for (i, ch) in text.chars().enumerate() {
        if ch == '\n' {
            seen += 1;
            if seen == line0 {
                return i + 1;
            }
        }
    }
    text.chars().count()
}

/// Character range of a 0-based logical line, excluding the trailing newline.
pub fn line_char_range(text: &str, line0: usize) -> std::ops::Range<usize> {
    let start = line_start_char(text, line0);
    let total = text.chars().count();
    let mut end = start;
    for (i, ch) in text.chars().enumerate().skip(start) {
        if ch == '\n' {
            end = i;
            return start..end;
        }
        end = i + 1;
    }
    start..end.min(total)
}

/// 0-based line for a character index.
pub fn line_at_char(text: &str, char_idx: usize) -> usize {
    text.chars().take(char_idx).filter(|&c| c == '\n').count()
}

/// Character index for a 1-based line and 1-based column.
pub fn char_at_line_col(text: &str, line1: usize, col1: usize) -> usize {
    let line0 = line1.saturating_sub(1);
    let start = line_start_char(text, line0);
    let range = line_char_range(text, line0);
    start + (col1.saturating_sub(1)).min(range.end.saturating_sub(range.start))
}

/// Byte offset where the 0-based line starts.
pub fn line_start_byte(text: &str, line0: usize) -> usize {
    if line0 == 0 {
        return 0;
    }
    let mut seen = 0usize;
    for (b, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            seen += 1;
            if seen == line0 {
                return b + 1;
            }
        }
    }
    text.len()
}

/// Byte range of a 0-based line excluding the trailing newline.
pub fn line_byte_range(text: &str, line0: usize) -> std::ops::Range<usize> {
    let start = line_start_byte(text, line0);
    let end = text[start..].find('\n').map(|i| start + i).unwrap_or(text.len());
    start..end
}

/// Leading indentation of a language (spaces or tab).
pub fn indent_label(lang: &Language) -> &'static str {
    match lang.id {
        "javascript" | "typescript" | "json" | "yaml" | "html" | "css" | "xml" | "markdown" | "ruby" | "lua" => "空格: 2",
        "makefile" | "go" => "制表符",
        _ => "空格: 4",
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PendingSelection {
    /// Character indices into the document.
    pub primary: usize,
    pub secondary: usize,
    /// Center the primary cursor in the viewport.
    pub scroll: bool,
    /// Ask the editor to take keyboard focus.
    pub focus: bool,
}

impl PendingSelection {
    pub fn caret(pos: usize, scroll: bool, focus: bool) -> Self {
        Self { primary: pos, secondary: pos, scroll, focus }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CursorInfo {
    pub line: usize,
    pub col: usize,
    pub cursor_char: usize,
    pub sel_start_char: usize,
    pub sel_end_char: usize,
    pub selected_chars: usize,
}

impl Default for CursorInfo {
    fn default() -> Self {
        Self { line: 1, col: 1, cursor_char: 0, sel_start_char: 0, sel_end_char: 0, selected_chars: 0 }
    }
}

impl CursorInfo {
    pub fn has_selection(&self) -> bool {
        self.sel_end_char > self.sel_start_char
    }

    pub fn byte_range(&self, text: &str) -> std::ops::Range<usize> {
        byte_at_char(text, self.sel_start_char)..byte_at_char(text, self.sel_end_char)
    }
}

pub struct Document {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    /// Normalized text: always uses `\n`, encoding/line endings are applied on save.
    pub text: String,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
    pub language: &'static Language,

    pub revision: u64,
    pub last_hash: u64,
    pub saved_hash: u64,
    pub saved_encoding: Encoding,
    pub saved_ending: LineEnding,

    pub highlight: Vec<Vec<StyledSpan>>,
    pub hl_revision: u64,
    pub hl_theme: Option<ThemeId>,
    pub hl_lang: &'static str,

    pub cursor: CursorInfo,
    pub pending_selection: Option<PendingSelection>,
    pub pending_scroll: Option<usize>,
}

impl Document {
    pub fn new_untitled(id: u64, title: String, ending: LineEnding) -> Self {
        let hash = hash_text("");
        Self {
            id,
            path: None,
            title,
            text: String::new(),
            encoding: Encoding::Utf8,
            line_ending: ending,
            language: crate::language::plain(),
            revision: 1,
            last_hash: hash,
            saved_hash: hash,
            saved_encoding: Encoding::Utf8,
            saved_ending: ending,
            highlight: Vec::new(),
            hl_revision: 0,
            hl_theme: None,
            hl_lang: "",
            cursor: CursorInfo::default(),
            pending_selection: None,
            pending_scroll: None,
        }
    }

    pub fn open(id: u64, path: &Path) -> io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let (decoded, encoding) = Encoding::detect_and_decode(&bytes);
        let (text, line_ending) = LineEnding::detect_and_normalize(&decoded);
        let language = detect_language(Some(path), &text);
        let hash = hash_text(&text);
        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        Ok(Self {
            id,
            path: Some(path.to_path_buf()),
            title,
            text,
            encoding,
            line_ending,
            language,
            revision: 1,
            last_hash: hash,
            saved_hash: hash,
            saved_encoding: encoding,
            saved_ending: line_ending,
            highlight: Vec::new(),
            hl_revision: 0,
            hl_theme: None,
            hl_lang: "",
            cursor: CursorInfo::default(),
            pending_selection: None,
            pending_scroll: None,
        })
    }

    pub fn is_dirty_with(&self, hash: u64) -> bool {
        hash != self.saved_hash || self.line_ending != self.saved_ending || self.encoding != self.saved_encoding
    }

    pub fn is_dirty(&self) -> bool {
        self.is_dirty_with(self.last_hash)
    }

    /// Re-hash the buffer and bump the revision if it changed. Returns true on change.
    pub fn sync_revision(&mut self) -> bool {
        let hash = hash_text(&self.text);
        if hash != self.last_hash {
            self.last_hash = hash;
            self.revision = self.revision.wrapping_add(1);
            true
        } else {
            false
        }
    }

    /// Mark a programmatic change (call after mutating `text` outside of TextEdit).
    pub fn touch(&mut self) {
        self.last_hash = hash_text(&self.text);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn mark_saved(&mut self) {
        self.last_hash = hash_text(&self.text);
        self.saved_hash = self.last_hash;
        self.saved_encoding = self.encoding;
        self.saved_ending = self.line_ending;
    }

    pub fn refresh_highlight(&mut self, engine: &crate::highlight::SyntaxEngine, theme: ThemeId, force: bool) {
        let needs = force
            || self.hl_revision != self.revision
            || self.hl_theme != Some(theme)
            || self.hl_lang != self.language.id;
        if !needs {
            return;
        }
        let too_large = self.text.len() > 1_500_000;
        if self.language.id == "plain" || too_large {
            self.highlight.clear();
        } else {
            self.highlight = engine.highlight_all(&self.text, self.language, theme);
        }
        self.hl_revision = self.revision;
        self.hl_theme = Some(theme);
        self.hl_lang = self.language.id;
    }

    pub fn line_count(&self) -> usize {
        line_count(&self.text)
    }

    pub fn char_count(&self) -> usize {
        self.text.chars().count()
    }

    /// Save atomically (temp file + rename) to the document's path.
    pub fn save(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "document has no path"));
        };
        let bytes = self.encoding.encode(&self.text, self.line_ending);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "untitled".to_owned());
        let tmp = path.with_file_name(format!(".{file_name}.rntmp.{}", std::process::id()));
        std::fs::write(&tmp, &bytes)?;
        if let Ok(meta) = std::fs::metadata(&path) {
            let _ = std::fs::set_permissions(&tmp, meta.permissions());
        }
        match std::fs::rename(&tmp, &path) {
            Ok(()) => {}
            Err(_) => {
                // Windows cannot rename over an existing file.
                let _ = std::fs::remove_file(&path);
                if let Err(err) = std::fs::rename(&tmp, &path) {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(err);
                }
            }
        }
        self.mark_saved();
        Ok(())
    }

    pub fn set_path(&mut self, path: PathBuf) {
        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        self.path = Some(path);
        self.title = title;
        self.language = detect_language(self.path.as_deref(), &self.text);
        self.hl_revision = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_helpers() {
        let text = "abc\ndef\n\nxyz";
        assert_eq!(line_count(text), 4);
        assert_eq!(line_col_at_char(text, 0), (1, 1));
        assert_eq!(line_col_at_char(text, 4), (2, 1));
        assert_eq!(line_col_at_char(text, 8), (3, 1));
        assert_eq!(line_char_range(text, 0), 0..3);
        assert_eq!(line_char_range(text, 1), 4..7);
        assert_eq!(line_char_range(text, 2), 8..8);
        assert_eq!(line_char_range(text, 3), 9..12);
        assert_eq!(char_at_line_col(text, 2, 3), 6);
        assert_eq!(line_byte_range(text, 2), 8..8);
    }

    #[test]
    fn unicode_offsets() {
        let text = "你好\n世界";
        assert_eq!(line_col_at_char(text, 3), (2, 1));
        assert_eq!(char_at_byte(text, byte_at_char(text, 3)), 3);
        assert_eq!(line_byte_range(text, 1), 7..13);
    }
}
