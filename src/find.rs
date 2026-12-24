//! Find & replace state and matching logic.

use regex::{Regex, RegexBuilder};

pub const MAX_HIGHLIGHT_MATCHES: usize = 20_000;

#[derive(Clone, Debug, Default)]
pub struct FindState {
    pub open: bool,
    pub replace_mode: bool,
    pub query: String,
    pub replacement: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,

    /// Byte ranges of matches in the current document (capped for highlighting).
    pub matches: Vec<(usize, usize)>,
    pub truncated: bool,
    pub current: Option<usize>,
    pub error: Option<String>,

    /// Match list needs to be recomputed.
    pub dirty: bool,
    /// Recompute should jump to the first match after the cursor.
    pub auto_jump: bool,
    /// The widget that should grab keyboard focus.
    pub focus_query: bool,
    pub focus_replace: bool,
    /// Document/revision the current match list belongs to.
    pub doc_id: Option<u64>,
    pub doc_rev: u64,
}

impl FindState {
    pub fn open(&mut self, replace: bool, selected: Option<&str>) {
        self.open = true;
        self.replace_mode = replace;
        if let Some(sel) = selected {
            let sel = sel.trim_matches(|c| c == '\n' || c == '\r');
            if !sel.is_empty() && !sel.contains('\n') && sel.chars().count() <= 200 {
                self.query = sel.to_owned();
                self.auto_jump = true;
            }
        }
        self.dirty = true;
        self.focus_query = true;
        if replace {
            self.focus_replace = false;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.replace_mode = false;
        self.matches.clear();
        self.truncated = false;
        self.current = None;
        self.error = None;
        self.dirty = false;
        self.doc_id = None;
    }

    pub fn mark_dirty(&mut self, auto_jump: bool) {
        self.dirty = true;
        if auto_jump {
            self.auto_jump = true;
        }
    }

    pub fn compile(&self) -> Result<Option<Regex>, regex::Error> {
        if self.query.is_empty() {
            return Ok(None);
        }
        let mut pattern = if self.use_regex {
            self.query.clone()
        } else {
            regex::escape(&self.query)
        };
        if self.whole_word {
            pattern = format!(r"\b(?:{pattern})\b");
        }
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.match_case)
            .multi_line(true)
            .build()
            .map(Some)
    }

    pub fn all_matches(&self, text: &str) -> Result<Vec<(usize, usize)>, regex::Error> {
        let Some(re) = self.compile()? else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for m in re.find_iter(text) {
            if m.end() > m.start() {
                out.push((m.start(), m.end()));
            }
        }
        Ok(out)
    }

    /// Recompute matches. Returns the byte range that should be selected, if auto-jump applies.
    /// `cursor_byte` is the current cursor position in the document.
    pub fn recompute(&mut self, text: &str, cursor_byte: usize) -> Option<(usize, usize)> {
        self.dirty = false;
        let auto_jump = self.auto_jump;
        self.auto_jump = false;

        let all = match self.all_matches(text) {
            Ok(m) => {
                self.error = None;
                m
            }
            Err(err) => {
                self.error = Some(clean_regex_error(&err.to_string()));
                self.matches.clear();
                self.truncated = false;
                self.current = None;
                return None;
            }
        };

        self.truncated = all.len() > MAX_HIGHLIGHT_MATCHES;
        self.matches = all.into_iter().take(MAX_HIGHLIGHT_MATCHES).collect();

        if self.matches.is_empty() {
            self.current = None;
            return None;
        }

        if auto_jump {
            // Prefer the match under or ending at the cursor (e.g. prefilled from a selection),
            // otherwise the first match after it. Wrap around when nothing follows.
            let next = self
                .matches
                .iter()
                .position(|(_, end)| *end >= cursor_byte)
                .unwrap_or(0);
            self.current = Some(next);
            return self.matches.get(next).copied();
        }

        // Keep the current match across edits, clamping if necessary.
        self.current = self.current.map(|i| i.min(self.matches.len() - 1));
        None
    }

    /// Advance to the next/previous match with wrap-around. Returns the selected byte range.
    pub fn step(&mut self, forward: bool, cursor_byte: usize) -> Option<(usize, usize)> {
        if self.matches.is_empty() {
            return None;
        }
        let next = match (self.current, forward) {
            (Some(cur), true) => {
                if cur + 1 < self.matches.len() {
                    cur + 1
                } else {
                    0
                }
            }
            (Some(cur), false) => {
                if cur == 0 {
                    self.matches.len() - 1
                } else {
                    cur - 1
                }
            }
            (None, true) => self
                .matches
                .iter()
                .position(|(_, end)| *end >= cursor_byte)
                .unwrap_or(0),
            (None, false) => self
                .matches
                .iter()
                .rposition(|(start, _)| *start < cursor_byte)
                .unwrap_or(self.matches.len() - 1),
        };
        self.current = Some(next);
        self.matches.get(next).copied()
    }

    pub fn current_range(&self) -> Option<(usize, usize)> {
        self.current.and_then(|i| self.matches.get(i).copied())
    }

    /// Replacement text for a single match slice (supports `$1` captures in regex mode).
    pub fn replacement_for(&self, matched: &str) -> String {
        if self.use_regex {
            if let Ok(Some(re)) = self.compile() {
                if re.find(matched).is_some() {
                    return re.replace(matched, self.replacement.as_str()).into_owned();
                }
            }
        }
        self.replacement.clone()
    }

    /// Replace every match in `text`. Returns the new text and replacement count.
    pub fn replace_all_in(&self, text: &str) -> Result<(String, usize), regex::Error> {
        let Some(re) = self.compile()? else {
            return Ok((text.to_owned(), 0));
        };
        if self.use_regex {
            let count = re.find_iter(text).filter(|m| m.end() > m.start()).count();
            let replaced = re.replace_all(text, self.replacement.as_str()).into_owned();
            Ok((replaced, count))
        } else {
            let ranges: Vec<(usize, usize)> = re
                .find_iter(text)
                .filter(|m| m.end() > m.start())
                .map(|m| (m.start(), m.end()))
                .collect();
            if ranges.is_empty() {
                return Ok((text.to_owned(), 0));
            }
            let mut out = String::with_capacity(text.len());
            let mut cursor = 0usize;
            for (start, end) in &ranges {
                out.push_str(&text[cursor..*start]);
                out.push_str(&self.replacement);
                cursor = *end;
            }
            out.push_str(&text[cursor..]);
            Ok((out, ranges.len()))
        }
    }

    pub fn count_label(&self) -> String {
        if let Some(err) = &self.error {
            let _ = err;
            return "正则错误".to_owned();
        }
        if self.query.is_empty() {
            return String::new();
        }
        if let Some(i) = self.current {
            let more = if self.truncated { "+" } else { "" };
            format!("{} / {}{}", i + 1, self.matches.len(), more)
        } else if self.matches.is_empty() {
            "无结果".to_owned()
        } else {
            let more = if self.truncated { "+" } else { "" };
            format!("{}{} 个结果", self.matches.len(), more)
        }
    }
}

fn clean_regex_error(raw: &str) -> String {
    // regex errors are multi-line; take the most informative first line without the huge span dump.
    let first = raw.lines().next().unwrap_or("正则表达式无效");
    first.trim_start_matches("regex parse error:\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_search_and_replace() {
        let mut f = FindState::default();
        f.query = "foo".into();
        f.match_case = true;
        f.mark_dirty(true);
        let sel = f.recompute("foo Foo foo", 0);
        assert_eq!(f.matches, vec![(0, 3), (8, 11)]);
        assert_eq!(sel, Some((0, 3)));
        assert_eq!(f.step(true, 3), Some((8, 11)));
        assert_eq!(f.step(true, 11), Some((0, 3)));
        assert_eq!(f.step(false, 0), Some((8, 11)));
        f.replacement = "bar".into();
        let (out, count) = f.replace_all_in("foo Foo foo").unwrap();
        assert_eq!((out.as_str(), count), ("bar Foo bar", 2));
    }

    #[test]
    fn regex_with_captures() {
        let mut f = FindState::default();
        f.query = r"(\w+)=(\d+)".into();
        f.use_regex = true;
        f.replacement = "$2=$1".into();
        let (out, count) = f.replace_all_in("a=1 b=22 c=333").unwrap();
        assert_eq!(out, "1=a 22=b 333=c");
        assert_eq!(count, 3);
    }

    #[test]
    fn invalid_regex_reports_error() {
        let mut f = FindState::default();
        f.query = "(".into();
        f.use_regex = true;
        f.dirty = true;
        assert_eq!(f.recompute("abc", 0), None);
        assert!(f.error.is_some());
    }

    #[test]
    fn whole_word_matching() {
        let mut f = FindState::default();
        f.query = "cat".into();
        f.whole_word = true;
        f.dirty = true;
        f.recompute("cat catalog cat.", 0);
        assert_eq!(f.matches, vec![(0, 3), (12, 15)]);
    }
}
