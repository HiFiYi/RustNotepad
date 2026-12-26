//! Workspace "find in files": recursive search, file filtering and background state.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use regex::Regex;

use crate::encoding::{Encoding, LineEnding};
use crate::find::{clean_regex_error, MatchOptions};

pub const MAX_RESULTS: usize = 800;
pub const MAX_FILES: usize = 4_000;
pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 14;
const NOISE_DIRS: &[&str] = &["node_modules", "target", "__pycache__", "dist", "build", ".git"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMatch {
    pub path: PathBuf,
    /// 1-based line number.
    pub line: usize,
    /// 0-based character column of the match in the original line.
    pub col: usize,
    /// Trimmed line preview.
    pub preview: String,
    /// Character offset of the match inside `preview`.
    pub preview_match: usize,
    /// Match length in characters (for highlighting).
    pub preview_len: usize,
    /// Match length in characters in the original line (for selecting on jump).
    pub len: usize,
}

#[derive(Clone, Debug, Default)]
pub struct SearchOutcome {
    pub results: Vec<FileMatch>,
    pub files_scanned: usize,
    pub files_matched: usize,
    pub skipped_large: usize,
    pub truncated: bool,
    pub error: Option<String>,
}

/// Case-insensitive glob match supporting `*` and `?`.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().flat_map(|c| c.to_lowercase()).collect();
    let t: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn parse_filters(filter: &str) -> Vec<String> {
    filter
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let lower = s.to_lowercase();
            if lower.contains('*') || lower.contains('?') {
                lower
            } else if let Some(ext) = lower.strip_prefix('.') {
                format!("*.{ext}")
            } else if !lower.contains('.') {
                format!("*.{lower}")
            } else {
                lower
            }
        })
        .collect()
}

fn file_allowed(name: &str, filters: &[String]) -> bool {
    filters.is_empty() || filters.iter().any(|p| glob_match(p, name))
}

fn collect_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            if NOISE_DIRS.contains(&name.as_str()) {
                continue;
            }
            collect_files(&entry.path(), depth + 1, out);
        } else if ft.is_file() {
            out.push(entry.path());
        }
    }
}

fn decode_file(bytes: &[u8]) -> Option<String> {
    // Quick binary heuristic: NUL bytes in the first block are never ordinary text.
    if bytes.iter().take(8192).any(|&b| b == 0) {
        return None;
    }
    let (decoded, _) = Encoding::detect_and_decode(bytes);
    let (normalized, _) = LineEnding::detect_and_normalize(&decoded);
    Some(normalized)
}

fn search_file(re: &Regex, path: &Path, text: &str, results: &mut Vec<FileMatch>) -> bool {
    // Returns true when the result cap was hit.
    for (idx, line) in text.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        for m in re.find_iter(line) {
            if m.end() <= m.start() {
                continue;
            }
            if results.len() >= MAX_RESULTS {
                return true;
            }
            let col = line[..m.start()].chars().count();
            let leading = line.chars().take_while(|c| c.is_whitespace()).count();
            let preview = line.trim().to_owned();
            let preview_match = col.saturating_sub(leading).min(preview.chars().count());
            let match_chars = line[m.start()..m.end()].chars().count().max(1);
            results.push(FileMatch {
                path: path.to_path_buf(),
                line: idx + 1,
                col,
                preview,
                preview_match,
                preview_len: match_chars,
                len: match_chars,
            });
        }
    }
    false
}

/// Search a folder synchronously. This is pure filesystem work and can run on any thread.
pub fn search_folder(root: &Path, query: &str, opts: MatchOptions, filter: &str) -> SearchOutcome {
    let mut outcome = SearchOutcome::default();
    if query.is_empty() {
        outcome.error = Some("请输入要查找的内容".to_owned());
        return outcome;
    }
    if !root.is_dir() {
        outcome.error = Some("查找文件夹不存在或不可访问".to_owned());
        return outcome;
    }
    let re = match opts.compile(query) {
        Ok(Some(re)) => re,
        Ok(None) => return outcome,
        Err(err) => {
            outcome.error = Some(clean_regex_error(&err.to_string()));
            return outcome;
        }
    };
    let filters = parse_filters(filter);
    let mut files = Vec::new();
    collect_files(root, 0, &mut files);

    let mut matched_files: Vec<PathBuf> = Vec::new();
    'outer: for path in files {
        if outcome.files_scanned >= MAX_FILES {
            outcome.truncated = true;
            break;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !file_allowed(&name, &filters) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if meta.len() > MAX_FILE_BYTES {
            outcome.skipped_large += 1;
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        if bytes.iter().take(8192).any(|&b| b == 0) {
            continue;
        }
        let Some(text) = decode_file(&bytes) else { continue };
        outcome.files_scanned += 1;
        let before = outcome.results.len();
        if search_file(&re, &path, &text, &mut outcome.results) {
            outcome.truncated = true;
            if outcome.results.len() > before {
                matched_files.push(path);
            }
            break 'outer;
        }
        if outcome.results.len() > before {
            matched_files.push(path);
        }
    }
    outcome.files_matched = matched_files.len();
    outcome
}

/// State for the "find in files" modal, including its background worker.
pub struct FindInFilesState {
    pub folder: Option<PathBuf>,
    pub filter: String,
    pub query: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,
    pub escape_mode: bool,

    pub results: Vec<FileMatch>,
    pub files_scanned: usize,
    pub files_matched: usize,
    pub skipped_large: usize,
    pub truncated: bool,
    pub error: Option<String>,
    pub has_searched: bool,
    pub running: bool,
    pub focus_query: bool,
    pub focus_filter: bool,
    pub generation: u64,
    rx: Option<Receiver<(u64, SearchOutcome)>>,
}

impl Default for FindInFilesState {
    fn default() -> Self {
        Self {
            folder: None,
            filter: String::new(),
            query: String::new(),
            match_case: false,
            whole_word: false,
            use_regex: false,
            escape_mode: false,
            results: Vec::new(),
            files_scanned: 0,
            files_matched: 0,
            skipped_large: 0,
            truncated: false,
            error: None,
            has_searched: false,
            running: false,
            focus_query: false,
            focus_filter: false,
            generation: 0,
            rx: None,
        }
    }
}

impl FindInFilesState {
    pub fn options(&self) -> MatchOptions {
        MatchOptions {
            match_case: self.match_case,
            whole_word: self.whole_word,
            use_regex: self.use_regex,
            escape_mode: self.escape_mode,
        }
    }

    /// Start (or restart) a background search. Returns true if a job was launched.
    pub fn start(&mut self, ctx: &eframe::egui::Context) -> bool {
        self.error = None;
        if self.query.is_empty() {
            self.error = Some("请输入要查找的内容".to_owned());
            self.focus_query = true;
            return false;
        }
        let Some(root) = self.folder.clone().filter(|p| p.is_dir()) else {
            self.error = Some("请先选择一个有效的文件夹".to_owned());
            return false;
        };
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let query = self.query.clone();
        let filter = self.filter.clone();
        let opts = self.options();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.running = true;
        self.has_searched = true;
        self.results.clear();
        self.files_scanned = 0;
        self.files_matched = 0;
        self.skipped_large = 0;
        self.truncated = false;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let outcome = search_folder(&root, &query, opts, &filter);
            let _ = tx.send((generation, outcome));
            ctx.request_repaint();
        });
        true
    }

    /// Poll for completion; call once per frame.
    pub fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        match rx.try_recv() {
            Ok((generation, outcome)) => {
                if generation != self.generation {
                    return;
                }
                self.rx = None;
                self.running = false;
                self.results = outcome.results;
                self.files_scanned = outcome.files_scanned;
                self.files_matched = outcome.files_matched;
                self.skipped_large = outcome.skipped_large;
                self.truncated = outcome.truncated;
                self.error = outcome.error;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.rx = None;
                self.running = false;
                if self.error.is_none() {
                    self.error = Some("搜索意外中断".to_owned());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rustnotepad-search-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, bytes: &[u8]) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn glob_matching() {
        assert!(glob_match("*.rs", "Main.rs"));
        assert!(glob_match("*.rs", "main.rs"));
        assert!(!glob_match("*.rs", "main.py"));
        assert!(glob_match("make?ile", "Makefile"));
        assert!(glob_match("*", "anything"));
        assert!(glob_match("src/*.txt", "src/notes.txt"));
        assert!(!glob_match("*.toml", "notes.txt"));
    }

    #[test]
    fn filter_normalization() {
        assert_eq!(parse_filters("rs, *.toml; md"), vec!["*.rs", "*.toml", "*.md"]);
        assert_eq!(parse_filters("*test*, .cfg"), vec!["*test*", "*.cfg"]);
        assert_eq!(parse_filters(""), Vec::<String>::new());
    }

    #[test]
    fn searches_filtered_text_files_and_reports_positions() {
        let root = temp_dir("basic");
        write(&root.join("a.rs"), b"fn main() {\n    let rust = 1; // Rust\n}\n");
        write(&root.join("b.toml"), b"name = \"rust\"\nversion = \"0.1\"\n");
        write(&root.join("notes.md"), b"no hit here\n");
        write(&root.join("node_modules/x.js"), b"rust should be skipped\n");
        write(&root.join(".hidden/secret.rs"), b"rust hidden\n");
        write(&root.join("bin.dat"), b"\x00\x01rust\x02");

        let opts = MatchOptions::default();
        let out = search_folder(&root, "rust", opts, "");
        assert!(out.error.is_none());
        assert_eq!(out.files_matched, 2);
        assert_eq!(out.results.len(), 3); // case-insensitive: "rust" + "Rust" in a.rs, "rust" in b.toml
        // Sorted traversal: a.rs then b.toml.
        let first = &out.results[0];
        assert!(first.path.ends_with("a.rs"), "unexpected path: {:?}", first.path);
        assert_eq!((first.line, first.col), (2, 8));
        assert_eq!(first.preview, "let rust = 1; // Rust");
        assert_eq!(first.preview_match, 4);
        assert_eq!(first.preview_len, 4);
        assert!(!out.results.iter().any(|m| m.preview.contains("skipped") || m.preview.contains("hidden")));

        // Case-sensitive.
        let mut cs = opts;
        cs.match_case = true;
        let out = search_folder(&root, "rust", cs, "");
        assert_eq!(out.results.len(), 2); // lowercase in a.rs + b.toml; "Rust" excluded
        let out = search_folder(&root, "Rust", cs, "");
        assert_eq!(out.results.len(), 1);
        assert_eq!(out.results[0].line, 2);

        // Filter limits files.
        let out = search_folder(&root, "rust", opts, "*.toml");
        assert_eq!(out.files_matched, 1);
        assert!(out.results.iter().all(|m| m.path.ends_with("b.toml")));

        // Regex + escape modes.
        let mut re = opts;
        re.use_regex = true;
        let out = search_folder(&root, r#"name\s*=\s*"(\w+)""#, re, "toml");
        assert_eq!(out.results.len(), 1);
        let mut esc = opts;
        esc.escape_mode = true;
        let out = search_folder(&root, r#"name = "rust"\nversion"#, esc, "*.toml");
        // Multi-line patterns are not matched line-by-line, but escape decoding itself is covered in find tests.
        assert!(out.results.is_empty());
        let out = search_folder(&root, r#"name = "rust""#, esc, "*.toml");
        assert_eq!(out.results.len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn validation_and_errors() {
        let root = temp_dir("errors");
        let out = search_folder(&root, "", MatchOptions::default(), "");
        assert!(out.error.as_deref().unwrap().contains("请输入"));
        let out = search_folder(&root.join("missing"), "x", MatchOptions::default(), "");
        assert!(out.error.as_deref().unwrap().contains("不存在"));
        let mut re = MatchOptions::default();
        re.use_regex = true;
        let out = search_folder(&root, "(", re, "");
        assert!(out.error.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }
}
