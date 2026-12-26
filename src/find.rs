//! Find & replace state and matching logic.

use regex::{Captures, Regex, RegexBuilder};

pub const MAX_HIGHLIGHT_MATCHES: usize = 20_000;
pub const MAX_HISTORY: usize = 20;

/// The matching options shared by the find bar and "find in files".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchOptions {
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,
    /// Decode `\n`, `\t`, `\r`, `\0`, `\\`, `\xHH` and `\uXXXX` / `\u{...}` in query and replacement.
    pub escape_mode: bool,
}

impl MatchOptions {
    pub fn compile(&self, query: &str) -> Result<Option<Regex>, regex::Error> {
        if query.is_empty() {
            return Ok(None);
        }
        let mut pattern = if self.use_regex {
            query.to_owned()
        } else if self.escape_mode {
            regex::escape(&decode_escapes(query))
        } else {
            regex::escape(query)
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
}

/// Result of stepping through matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepOutcome {
    /// Moved to an adjacent match without wrapping around.
    Moved,
    /// Wrapped from one end of the document to the other.
    Wrapped,
    /// No match in that direction and wrap-around is disabled.
    Blocked,
}

/// Decode backslash escapes used by the "extended" search mode.
/// Unknown sequences are kept verbatim so ordinary text like `C:\temp` is not mangled.
pub fn decode_escapes(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let hex_value = |c: char| -> Option<u32> { c.to_digit(16) };
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        if i + 1 >= chars.len() {
            out.push('\\');
            break;
        }
        match chars[i + 1] {
            'n' => {
                out.push('\n');
                i += 2;
            }
            'r' => {
                out.push('\r');
                i += 2;
            }
            't' => {
                out.push('\t');
                i += 2;
            }
            '0' => {
                out.push('\0');
                i += 2;
            }
            '\\' => {
                out.push('\\');
                i += 2;
            }
            'x' => {
                if i + 3 < chars.len() {
                    if let (Some(a), Some(b)) = (hex_value(chars[i + 2]), hex_value(chars[i + 3])) {
                        if let Some(ch) = char::from_u32(a * 16 + b) {
                            out.push(ch);
                            i += 4;
                            continue;
                        }
                    }
                }
                out.push('\\');
                i += 1;
            }
            'u' => {
                if i + 2 < chars.len() && chars[i + 2] == '{' {
                    let mut j = i + 3;
                    let mut value = 0u32;
                    let mut digits = 0usize;
                    while j < chars.len() && chars[j] != '}' {
                        match hex_value(chars[j]) {
                            Some(v) if digits < 6 => {
                                value = value * 16 + v;
                                digits += 1;
                                j += 1;
                            }
                            _ => break,
                        }
                    }
                    if digits > 0 && j < chars.len() && chars[j] == '}' {
                        if let Some(ch) = char::from_u32(value) {
                            out.push(ch);
                            i = j + 1;
                            continue;
                        }
                    }
                } else if i + 5 < chars.len() {
                    let mut value = 0u32;
                    let mut ok = true;
                    for k in 0..4 {
                        match hex_value(chars[i + 2 + k]) {
                            Some(v) => value = value * 16 + v,
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        if let Some(ch) = char::from_u32(value) {
                            out.push(ch);
                            i += 6;
                            continue;
                        }
                    }
                }
                out.push('\\');
                i += 1;
            }
            _ => {
                // Keep unknown escapes untouched.
                out.push('\\');
                i += 1;
            }
        }
    }
    out
}

/// Apply "preserve case": lowercase replacement for all-lowercase matches,
/// uppercase for ALL-UPPERCASE matches, and capitalize the first letter for
/// Title-case matches. Mixed-case matches leave the replacement as authored.
pub fn apply_preserve_case(matched: &str, replacement: &str) -> String {
    let letters: Vec<char> = matched.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.is_empty() || replacement.is_empty() {
        return replacement.to_owned();
    }
    let all_upper = letters.iter().all(|c| c.is_uppercase());
    let all_lower = letters.iter().all(|c| c.is_lowercase());
    if all_upper {
        return replacement.to_uppercase();
    }
    if all_lower {
        return replacement.to_lowercase();
    }
    let title = letters[0].is_uppercase()
        && letters.iter().skip(1).all(|c| c.is_lowercase());
    if title {
        // Capitalize the first alphabetic character of the replacement only.
        let mut done = false;
        let mut out = String::with_capacity(replacement.len());
        for ch in replacement.chars() {
            if !done && ch.is_alphabetic() {
                out.extend(ch.to_uppercase());
                done = true;
            } else {
                out.push(ch);
            }
        }
        return out;
    }
    replacement.to_owned()
}

fn floor_boundary(text: &str, mut byte: usize) -> usize {
    byte = byte.min(text.len());
    while byte > 0 && !text.is_char_boundary(byte) {
        byte -= 1;
    }
    byte
}

#[derive(Clone, Debug)]
pub struct FindState {
    pub open: bool,
    pub replace_mode: bool,
    pub query: String,
    pub replacement: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,
    pub escape_mode: bool,

    /// Restrict search/replace to `scope` (byte snapshot of a selection).
    pub in_selection: bool,
    pub scope: Option<(usize, usize)>,
    pub preserve_case: bool,
    /// Continue from the other end when no more matches remain.
    pub wrap_around: bool,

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
    /// Focus state carried between frames so Up/Down can cycle history.
    pub query_focused: bool,
    /// Document/revision the current match list belongs to.
    pub doc_id: Option<u64>,
    pub doc_rev: u64,

    /// Recent committed queries, newest first.
    pub history: Vec<String>,
    pub history_pos: Option<usize>,
    pub(crate) history_draft: Option<String>,
}

impl Default for FindState {
    fn default() -> Self {
        Self {
            open: false,
            replace_mode: false,
            query: String::new(),
            replacement: String::new(),
            match_case: false,
            whole_word: false,
            use_regex: false,
            escape_mode: false,
            in_selection: false,
            scope: None,
            preserve_case: false,
            wrap_around: true,
            matches: Vec::new(),
            truncated: false,
            current: None,
            error: None,
            dirty: false,
            auto_jump: false,
            focus_query: false,
            focus_replace: false,
            query_focused: false,
            doc_id: None,
            doc_rev: 0,
            history: Vec::new(),
            history_pos: None,
            history_draft: None,
        }
    }
}

impl FindState {
    pub fn open(&mut self, replace: bool, selected: Option<&str>) {
        self.open = true;
        self.replace_mode = replace;
        self.in_selection = false;
        self.scope = None;
        self.history_pos = None;
        self.history_draft = None;
        if let Some(sel) = selected {
            let sel = sel.trim_matches(|c| c == '\n' || c == '\r');
            if !sel.is_empty() && !sel.contains('\n') && sel.chars().count() <= 200 {
                self.query = sel.to_owned();
                self.auto_jump = true;
                self.history_pos = None;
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
        self.in_selection = false;
        self.scope = None;
        self.doc_id = None;
        self.query_focused = false;
        self.history_pos = None;
        self.history_draft = None;
    }

    pub fn mark_dirty(&mut self, auto_jump: bool) {
        self.dirty = true;
        if auto_jump {
            self.auto_jump = true;
        }
    }

    pub fn options(&self) -> MatchOptions {
        MatchOptions {
            match_case: self.match_case,
            whole_word: self.whole_word,
            use_regex: self.use_regex,
            escape_mode: self.escape_mode,
        }
    }

    pub fn compile(&self) -> Result<Option<Regex>, regex::Error> {
        self.options().compile(&self.query)
    }

    fn resolved_scope(&self, text: &str) -> Option<(usize, usize)> {
        let (s, e) = self.scope?;
        let s = floor_boundary(text, s);
        let e = floor_boundary(text, e);
        if e > s {
            Some((s, e))
        } else {
            None
        }
    }

    fn match_span<'a>(&self, text: &'a str) -> (usize, &'a str, bool) {
        // Returns (base byte offset, slice to search, whether the scope is empty).
        if self.in_selection {
            if self.scope.is_some() {
                return match self.resolved_scope(text) {
                    Some((s, e)) => (s, &text[s..e], false),
                    None => (0, "", true),
                };
            }
        }
        (0, text, false)
    }

    pub fn all_matches(&self, text: &str) -> Result<Vec<(usize, usize)>, regex::Error> {
        let Some(re) = self.compile()? else {
            return Ok(Vec::new());
        };
        let (base, segment, empty_scope) = self.match_span(text);
        if empty_scope {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for m in re.find_iter(segment) {
            if m.end() > m.start() {
                out.push((base + m.start(), base + m.end()));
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

    /// Advance to the next/previous match with explicit wrap control.
    pub fn step_with(&mut self, forward: bool, cursor_byte: usize, wrap: bool) -> (Option<(usize, usize)>, StepOutcome) {
        if self.matches.is_empty() {
            return (None, StepOutcome::Blocked);
        }
        let len = self.matches.len();
        let next = match (self.current, forward) {
            (Some(cur), true) => {
                if cur + 1 < len {
                    Some((cur + 1, StepOutcome::Moved))
                } else if wrap {
                    Some((0, StepOutcome::Wrapped))
                } else {
                    None
                }
            }
            (Some(cur), false) => {
                if cur > 0 {
                    Some((cur - 1, StepOutcome::Moved))
                } else if wrap {
                    Some((len - 1, StepOutcome::Wrapped))
                } else {
                    None
                }
            }
            (None, true) => match self.matches.iter().position(|(_, end)| *end >= cursor_byte) {
                Some(i) => Some((i, StepOutcome::Moved)),
                None if wrap => Some((0, StepOutcome::Wrapped)),
                None => None,
            },
            (None, false) => match self.matches.iter().rposition(|(start, _)| *start < cursor_byte) {
                Some(i) => Some((i, StepOutcome::Moved)),
                None if wrap => Some((len - 1, StepOutcome::Wrapped)),
                None => None,
            },
        };
        match next {
            Some((idx, outcome)) => {
                self.current = Some(idx);
                (self.matches.get(idx).copied(), outcome)
            }
            None => (None, StepOutcome::Blocked),
        }
    }

    /// Advance to the next/previous match using the current wrap preference.
    pub fn step(&mut self, forward: bool, cursor_byte: usize) -> Option<(usize, usize)> {
        self.step_with(forward, cursor_byte, self.wrap_around).0
    }

    pub fn current_range(&self) -> Option<(usize, usize)> {
        self.current.and_then(|i| self.matches.get(i).copied())
    }

    fn expand_replacement(&self, caps: &Captures<'_>, matched: &str) -> String {
        let base = if self.use_regex {
            let mut dst = String::new();
            caps.expand(self.replacement.as_str(), &mut dst);
            dst
        } else if self.escape_mode {
            decode_escapes(&self.replacement)
        } else {
            self.replacement.clone()
        };
        if self.preserve_case {
            apply_preserve_case(matched, &base)
        } else {
            base
        }
    }

    /// Replacement text for a single match slice (supports `$1` captures in regex mode,
    /// escape sequences in extended mode, and optional case preservation).
    pub fn replacement_for(&self, matched: &str) -> String {
        if self.use_regex {
            if let Ok(Some(re)) = self.compile() {
                if let Some(caps) = re.captures(matched) {
                    return self.expand_replacement(&caps, matched);
                }
            }
        }
        let base = if self.escape_mode {
            decode_escapes(&self.replacement)
        } else {
            self.replacement.clone()
        };
        if self.preserve_case {
            apply_preserve_case(matched, &base)
        } else {
            base
        }
    }

    /// Replace every match in `text` (or inside the selection scope). Returns the new text and count.
    pub fn replace_all_in(&self, text: &str) -> Result<(String, usize), regex::Error> {
        let Some(re) = self.compile()? else {
            return Ok((text.to_owned(), 0));
        };
        let (base, end) = if self.in_selection && self.scope.is_some() {
            match self.resolved_scope(text) {
                Some((s, e)) => (s, e),
                None => return Ok((text.to_owned(), 0)),
            }
        } else {
            (0, text.len())
        };
        let segment = &text[base..end];
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..base]);
        let mut cursor = 0usize;
        let mut count = 0usize;
        for caps in re.captures_iter(segment) {
            let Some(m) = caps.get(0) else { continue };
            if m.end() <= m.start() {
                continue;
            }
            out.push_str(&segment[cursor..m.start()]);
            out.push_str(&self.expand_replacement(&caps, m.as_str()));
            cursor = m.end();
            count += 1;
        }
        if count == 0 {
            return Ok((text.to_owned(), 0));
        }
        out.push_str(&segment[cursor..]);
        out.push_str(&text[end..]);
        Ok((out, count))
    }

    // ---------------------------------------------------------------- history

    /// Remember a committed query (newest first, deduplicated, capped).
    pub fn push_history(&mut self, query: &str) {
        if query.is_empty() {
            return;
        }
        self.history.retain(|q| q != query);
        self.history.insert(0, query.to_owned());
        self.history.truncate(MAX_HISTORY);
        self.history_pos = None;
        self.history_draft = None;
    }

    /// Move through query history. `older = true` on ArrowUp, `false` on ArrowDown.
    /// Returns true when the query was replaced.
    pub fn history_step(&mut self, older: bool) -> bool {
        if self.history.is_empty() {
            return false;
        }
        match (self.history_pos, older) {
            (None, true) => {
                self.history_draft = Some(self.query.clone());
                self.history_pos = Some(0);
                self.query = self.history[0].clone();
                true
            }
            (None, false) => false,
            (Some(i), true) => {
                let next = (i + 1).min(self.history.len() - 1);
                if next == i {
                    return false;
                }
                self.history_pos = Some(next);
                self.query = self.history[next].clone();
                true
            }
            (Some(i), false) => {
                if i == 0 {
                    self.history_pos = None;
                    self.query = self.history_draft.take().unwrap_or_default();
                } else {
                    self.history_pos = Some(i - 1);
                    self.query = self.history[i - 1].clone();
                }
                true
            }
        }
    }

    /// User edited the query manually: leave history browsing without restoring the draft.
    pub fn reset_history_nav(&mut self) {
        self.history_pos = None;
        self.history_draft = None;
    }

    pub fn count_label(&self) -> String {
        if self.error.is_some() {
            return "正则错误".to_owned();
        }
        if self.query.is_empty() {
            return String::new();
        }
        let scope_mark = if self.in_selection { "（选区）" } else { "" };
        if let Some(i) = self.current {
            let more = if self.truncated { "+" } else { "" };
            format!("{} / {}{}{}", i + 1, self.matches.len(), more, scope_mark)
        } else if self.matches.is_empty() {
            "无结果".to_owned()
        } else {
            let more = if self.truncated { "+" } else { "" };
            format!("{}{}{}", self.matches.len(), more, scope_mark)
        }
    }
}

pub(crate) fn clean_regex_error(raw: &str) -> String {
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

    #[test]
    fn extended_escapes_in_query_and_replacement() {
        let mut f = FindState::default();
        f.escape_mode = true;
        f.query = r"foo\nbar".into();
        f.dirty = true;
        f.recompute("foo\nbar foo\nbaz", 0);
        assert_eq!(f.matches, vec![(0, 7)]);
        f.replacement = r"[tab\there]".into();
        let (out, n) = f.replace_all_in("foo\nbar!").unwrap();
        assert_eq!(out, "[tab\there]!");
        assert_eq!(n, 1);
        // Unknown escapes stay literal; hex / unicode escapes decode.
        assert_eq!(decode_escapes(r"a\x41\u4e2d\u{1F600}\q\\"), "aA中😀\\q\\");
    }

    #[test]
    fn preserve_case_variants() {
        let mut f = FindState::default();
        f.query = "cat".into();
        f.replacement = "kitten".into();
        f.preserve_case = true;
        let (out, _) = f.replace_all_in("cat CAT Cat cAt").unwrap();
        assert_eq!(out, "kitten KITTEN Kitten kitten");
        // Regex captures + preserve case (the expanded replacement adopts the match's case).
        let mut r = FindState::default();
        r.query = r"(\w+) (\w+)".into();
        r.use_regex = true;
        r.replacement = "pair: $2-$1".into();
        r.preserve_case = true;
        let (out, _) = r.replace_all_in("HELLO WORLD").unwrap();
        assert_eq!(out, "PAIR: WORLD-HELLO");
    }

    #[test]
    fn selection_scope_limits_matches_and_replacements() {
        let text = "foo one foo\nfoo two foo\n";
        let scope_start = text.find("one").unwrap() - 4; // second "foo" on line 1? compute explicitly
        let _ = scope_start;
        // Scope covers "one foo\nfoo two" (between the outer matches).
        let s = text.find("one").unwrap();
        let e = text.find("two").unwrap() + 3;
        let mut f = FindState::default();
        f.query = "foo".into();
        f.in_selection = true;
        f.scope = Some((s, e));
        f.mark_dirty(true);
        f.recompute(text, 0);
        assert_eq!(f.matches, vec![(8, 11), (12, 15)]);
        f.replacement = "x".into();
        let (out, count) = f.replace_all_in(text).unwrap();
        assert_eq!(count, 2);
        assert_eq!(out, "foo one x\nx two foo\n");
        // Invalidated scope yields no matches.
        f.scope = Some((s, s));
        f.recompute(text, 0);
        assert!(f.matches.is_empty());
    }

    #[test]
    fn wrap_control_and_outcomes() {
        let mut f = FindState::default();
        f.query = "a".into();
        f.whole_word = true;
        f.mark_dirty(true);
        f.recompute("a a a", 0);
        assert_eq!(f.current, Some(0));
        f.wrap_around = false;
        assert_eq!(f.step_with(true, 1, false), (Some((2, 3)), StepOutcome::Moved));
        assert_eq!(f.step_with(true, 3, false), (Some((4, 5)), StepOutcome::Moved));
        assert_eq!(f.step_with(true, 5, false), (None, StepOutcome::Blocked));
        assert_eq!(f.current, Some(2));
        assert_eq!(f.step_with(false, 0, false), (Some((2, 3)), StepOutcome::Moved));
        assert_eq!(f.step_with(false, 0, false), (Some((0, 1)), StepOutcome::Moved));
        assert_eq!(f.step_with(false, 0, false), (None, StepOutcome::Blocked));
        assert_eq!(f.current, Some(0));
        assert_eq!(f.step_with(false, 0, true), (Some((4, 5)), StepOutcome::Wrapped));
        assert_eq!(f.step_with(true, 0, true), (Some((0, 1)), StepOutcome::Wrapped));
        // First search with wrap disabled and no match after cursor is blocked.
        let mut g = FindState::default();
        g.query = "z".into();
        g.in_selection = false;
        g.mark_dirty(true);
        g.matches = vec![(0, 1)];
        g.current = None;
        assert_eq!(g.step_with(true, 5, false).1, StepOutcome::Blocked);
        assert_eq!(g.step_with(true, 5, true), (Some((0, 1)), StepOutcome::Wrapped));
    }

    #[test]
    fn history_cycles_with_draft() {
        let mut f = FindState::default();
        f.query = "draft".into();
        assert!(!f.history_step(true));
        f.push_history("one");
        f.push_history("two");
        f.push_history("one"); // dedupe moves to front
        assert_eq!(f.history, vec!["one".to_owned(), "two".to_owned()]);
        f.query = "draft".into();
        assert!(f.history_step(true));
        assert_eq!(f.query, "one");
        assert!(f.history_step(true));
        assert_eq!(f.query, "two");
        assert!(!f.history_step(true));
        assert!(f.history_step(false));
        assert_eq!(f.query, "one");
        assert!(f.history_step(false));
        assert_eq!(f.query, "draft");
        assert!(!f.history_step(false));
    }
}
