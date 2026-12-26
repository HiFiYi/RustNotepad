//! Application state, file operations and the command dispatcher.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Context, Id, Rect, ViewportCommand,
};
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;

use crate::document::*;
use crate::encoding::{Encoding, LineEnding};
use crate::find::{FindState, StepOutcome};
use crate::goto;
use crate::highlight::SyntaxEngine;
use crate::language::{self, Language};
use crate::search::FindInFilesState;
use crate::settings::{data_dir, Settings, Session, SessionTab};
use crate::theme::{self, ThemeId};

pub const APP_NAME: &str = "RustNotepad";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_FONT_SIZE: f32 = 14.0;

pub const DEMO_MAIN: &str = include_str!("../demo/main.rs");
pub const DEMO_CONFIG: &str = include_str!("../demo/config.toml");
pub const DEMO_README: &str = include_str!("../demo/README.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    File,
    Edit,
    Search,
    View,
    Encoding,
    Language,
    Help,
}

impl MenuKind {
    pub const ALL: [MenuKind; 7] = [
        MenuKind::File,
        MenuKind::Edit,
        MenuKind::Search,
        MenuKind::View,
        MenuKind::Encoding,
        MenuKind::Language,
        MenuKind::Help,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MenuKind::File => "文件",
            MenuKind::Edit => "编辑",
            MenuKind::Search => "搜索",
            MenuKind::View => "视图",
            MenuKind::Encoding => "编码",
            MenuKind::Language => "语言",
            MenuKind::Help => "帮助",
        }
    }
}

#[derive(Clone, Debug)]
pub struct OpenMenu {
    pub kind: MenuKind,
    pub anchor: Rect,
    /// Open the popup above the anchor (used by status bar items).
    pub above: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub born: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Modal {
    None,
    ConfirmClose { exit: bool, doc_ids: Vec<u64> },
    GoToLine { input: String, error: Option<String>, focus: bool },
    FindInFiles,
    About,
    Shortcuts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarTab {
    Explorer,
    OpenDocs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    NewFile,
    OpenFile,
    OpenFolder,
    OpenRecent(String),
    OpenDemo,
    Save,
    SaveAs,
    SaveAll,
    CloseTab,
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    DuplicateLine,
    DeleteLine,
    ToggleComment,
    Find,
    Replace,
    FindNext,
    FindPrev,
    CloseFind,
    FindInFiles,
    GoToLine,
    ToggleSidebar,
    ToggleToolbar,
    ToggleBreadcrumb,
    ToggleWordWrap,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    SetTheme(ThemeId),
    SetEncoding(Encoding),
    SetLineEnding(LineEnding),
    SetLanguage(String),
    ClearRecent,
    ShowShortcuts,
    ShowAbout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotMode {
    Default,
    Find,
    Replace,
    Light,
    SolarizedDark,
    SolarizedLight,
    MenuFile,
    MenuEdit,
    MenuView,
    MenuEncoding,
    MenuLanguage,
    MenuHelp,
    Goto,
    About,
    Shortcuts,
    Unsaved,
    Wrap,
    Toast,
    OpenDocs,
    Select,
    Demo,
    Scroll,
    End,
    StatusEncoding,
    New,
    FindFiles,
}

impl ShotMode {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "default" | "editor" => ShotMode::Default,
            "find" => ShotMode::Find,
            "replace" => ShotMode::Replace,
            "light" | "paper" => ShotMode::Light,
            "solarized" | "solarized-dark" => ShotMode::SolarizedDark,
            "solarized-light" => ShotMode::SolarizedLight,
            "menu-file" => ShotMode::MenuFile,
            "menu-edit" => ShotMode::MenuEdit,
            "menu-view" => ShotMode::MenuView,
            "menu-encoding" => ShotMode::MenuEncoding,
            "menu-language" => ShotMode::MenuLanguage,
            "menu-help" => ShotMode::MenuHelp,
            "goto" => ShotMode::Goto,
            "about" => ShotMode::About,
            "shortcuts" => ShotMode::Shortcuts,
            "unsaved" => ShotMode::Unsaved,
            "wrap" => ShotMode::Wrap,
            "toast" => ShotMode::Toast,
            "open-docs" => ShotMode::OpenDocs,
            "select" => ShotMode::Select,
            "demo" => ShotMode::Demo,
            "scroll" => ShotMode::Scroll,
            "end" => ShotMode::End,
            "status-encoding" => ShotMode::StatusEncoding,
            "new" => ShotMode::New,
            "find-files" => ShotMode::FindFiles,
            _ => return None,
        })
    }
}

pub struct ShotState {
    pub path: PathBuf,
    pub mode: ShotMode,
    pub frame: u32,
    pub applied: bool,
}

#[derive(Clone, Debug, Default)]
pub struct StartupOptions {
    pub paths: Vec<PathBuf>,
    pub theme: Option<ThemeId>,
    pub font_size: Option<f32>,
    pub config_dir: Option<PathBuf>,
    pub no_restore: bool,
    pub shot: Option<(PathBuf, ShotMode)>,
}

#[derive(Clone, Debug)]
pub struct FileNode {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub children: Option<Vec<FileNode>>,
    pub error: Option<String>,
}

impl FileNode {
    fn load(path: PathBuf, expanded: &HashSet<PathBuf>, depth: usize) -> Self {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let is_dir = std::fs::metadata(&path).map(|m| m.is_dir()).unwrap_or(false);
        let mut node = FileNode { path, name, is_dir, children: None, error: None };
        if is_dir && depth < 10 && expanded.contains(&node.path) {
            node.load_children(expanded, depth);
        }
        node
    }

    fn load_children(&mut self, expanded: &HashSet<PathBuf>, depth: usize) {
        match std::fs::read_dir(&self.path) {
            Ok(rd) => {
                let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
                entries.retain(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        return false;
                    }
                    let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    if is_dir {
                        !matches!(name.as_str(), "node_modules" | "target" | "__pycache__" | "dist" | "build")
                    } else {
                        true
                    }
                });
                entries.sort_by(|a, b| {
                    let a_dir = a.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    let b_dir = b.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    b_dir
                        .cmp(&a_dir)
                        .then_with(|| a.file_name().to_string_lossy().to_lowercase().cmp(&b.file_name().to_string_lossy().to_lowercase()))
                });
                self.children = Some(
                    entries
                        .into_iter()
                        .map(|e| FileNode::load(e.path(), expanded, depth + 1))
                        .collect(),
                );
            }
            Err(err) => {
                self.error = Some(err.to_string());
                self.children = Some(Vec::new());
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Workspace {
    pub root: Option<PathBuf>,
    pub tree: Vec<FileNode>,
    pub expanded: HashSet<String>,
}

impl Workspace {
    pub fn open(root: PathBuf, expanded_paths: &[String]) -> Self {
        let expanded: HashSet<PathBuf> = expanded_paths.iter().map(PathBuf::from).collect();
        let entries = read_root_children(&root, &expanded);
        let mut expanded_strings = expanded_paths.iter().cloned().collect::<HashSet<_>>();
        // Drop expansion entries for paths that no longer exist.
        expanded_strings.retain(|p| Path::new(p).exists());
        Self { root: Some(root), tree: entries, expanded: expanded_strings }
    }

    pub fn refresh(&mut self) {
        if let Some(root) = self.root.clone() {
            let expanded: HashSet<PathBuf> = self.expanded.iter().map(PathBuf::from).collect();
            self.tree = read_root_children(&root, &expanded);
        }
    }

    pub fn toggle(&mut self, path: &Path) {
        let key = path.to_string_lossy().into_owned();
        let was = self.expanded.contains(&key);
        if was {
            self.expanded.remove(&key);
            let expanded: HashSet<PathBuf> = self.expanded.iter().map(PathBuf::from).collect();
            if let Some(node) = find_node_mut(&mut self.tree, path) {
                node.children = None;
                let _ = expanded;
            }
        } else {
            self.expanded.insert(key);
            let expanded: HashSet<PathBuf> = self.expanded.iter().map(PathBuf::from).collect();
            expand_node(&mut self.tree, path, &expanded, 0);
        }
    }

    pub fn root_name(&self) -> String {
        self.root
            .as_ref()
            .and_then(|r| r.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "工作区".to_owned())
    }
}

fn read_root_children(root: &Path, expanded: &HashSet<PathBuf>) -> Vec<FileNode> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
        entries.retain(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return false;
            }
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                !matches!(name.as_str(), "node_modules" | "target" | "__pycache__" | "dist" | "build")
            } else {
                true
            }
        });
        entries.sort_by(|a, b| {
            let a_dir = a.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let b_dir = b.file_type().map(|t| t.is_dir()).unwrap_or(false);
            b_dir
                .cmp(&a_dir)
                .then_with(|| a.file_name().to_string_lossy().to_lowercase().cmp(&b.file_name().to_string_lossy().to_lowercase()))
        });
        for entry in entries {
            out.push(FileNode::load(entry.path(), expanded, 0));
        }
    }
    out
}

fn find_node_mut<'a>(nodes: &'a mut [FileNode], path: &Path) -> Option<&'a mut FileNode> {
    for node in nodes {
        if node.path == path {
            return Some(node);
        }
        if let Some(children) = node.children.as_mut() {
            if let Some(found) = find_node_mut(children, path) {
                return Some(found);
            }
        }
    }
    None
}

fn expand_node(nodes: &mut [FileNode], target: &Path, expanded: &HashSet<PathBuf>, depth: usize) -> bool {
    for node in nodes {
        if node.path == target {
            if node.is_dir && node.children.is_none() {
                node.load_children(expanded, depth);
            }
            return true;
        }
        if let Some(children) = node.children.as_mut() {
            if expand_node(children, target, expanded, depth + 1) {
                return true;
            }
        }
    }
    false
}

pub fn editor_id(doc_id: u64) -> Id {
    Id::unique(("rustnotepad_editor", doc_id))
}

pub fn clamp_ccursor_range(range: &mut CCursorRange, total: usize) {
    range.primary.index.0 = range.primary.index.0.min(total);
    range.secondary.index.0 = range.secondary.index.0.min(total);
}

pub fn cursor_info(text: &str, primary: usize, secondary: usize) -> CursorInfo {
    let total = text.chars().count();
    let p = primary.min(total);
    let s = secondary.min(total);
    let start = p.min(s);
    let end = p.max(s);
    let (line, col) = line_col_at_char(text, p);
    CursorInfo {
        line,
        col,
        cursor_char: p,
        sel_start_char: start,
        sel_end_char: end,
        selected_chars: end - start,
    }
}

/// Make sure the TextEdit undo stack remembers the current buffer before a programmatic edit.
pub fn push_undo_snapshot(ctx: &Context, doc: &Document) {
    let id = editor_id(doc.id);
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let total = doc.text.chars().count();
    let mut range = state
        .cursor
        .char_range()
        .unwrap_or_else(|| CCursorRange::one(CCursor::new(doc.cursor.cursor_char.min(total))));
    clamp_ccursor_range(&mut range, total);
    let mut undoer = state.undoer();
    undoer.add_undo(&(range, doc.text.clone()));
    state.set_undoer(undoer);
    state.store(ctx, id);
}

pub struct App {
    pub(crate) cfg_dir: PathBuf,
    pub(crate) settings: Settings,
    pub(crate) theme: ThemeId,
    pub(crate) engine: SyntaxEngine,
    pub(crate) docs: Vec<Document>,
    pub(crate) active: Option<usize>,
    pub(crate) next_id: u64,
    pub(crate) next_untitled: u32,
    pub(crate) workspace: Workspace,
    pub(crate) sidebar_tab: SidebarTab,
    pub(crate) find: FindState,
    pub(crate) find_in_files: FindInFilesState,
    pub(crate) open_menu: Option<OpenMenu>,
    pub(crate) modal: Modal,
    pub(crate) toasts: Vec<Toast>,
    pub(crate) focus_editor: bool,
    pub(crate) allow_close: bool,
    pub(crate) last_title: String,
    pub(crate) menu_anchors: Vec<(MenuKind, Rect)>,
    pub(crate) now: f64,
    pub(crate) frame_count: u64,
    pub(crate) shot: Option<ShotState>,
    pub(crate) sidebar_scroll_to_active: bool,
    pub(crate) status_encoding_anchor: Option<Rect>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, options: StartupOptions) -> Self {
        Self::new_with_ctx(&cc.egui_ctx, options)
    }

    /// Construct the app against any egui context (used by tests and `App::new`).
    pub fn new_with_ctx(ctx: &Context, options: StartupOptions) -> Self {
        let cfg_dir = options.config_dir.clone().unwrap_or_else(data_dir);
        let _ = std::fs::create_dir_all(&cfg_dir);
        let mut settings = Settings::load(&cfg_dir);
        if let Some(t) = options.theme {
            settings.theme = t.id().to_owned();
        }
        if let Some(size) = options.font_size {
            settings.font_size = size;
        }
        settings.sanitize();
        let theme = settings.theme();
        theme::install_fonts(ctx);
        theme::apply_theme(ctx, theme, settings.font_size);
        let sidebar_tab = if settings.sidebar_tab == "open" { SidebarTab::OpenDocs } else { SidebarTab::Explorer };
        let engine = SyntaxEngine::new();
        let now = 0.0;
        let find_history = settings.find_history.clone();

        let mut app = App {
            cfg_dir,
            settings,
            theme,
            engine,
            docs: Vec::new(),
            active: None,
            next_id: 1,
            next_untitled: 1,
            workspace: Workspace::default(),
            sidebar_tab,
            find: FindState { history: find_history, ..Default::default() },
            find_in_files: FindInFilesState::default(),
            open_menu: None,
            modal: Modal::None,
            toasts: Vec::new(),
            focus_editor: false,
            allow_close: false,
            last_title: String::new(),
            menu_anchors: Vec::new(),
            now,
            frame_count: 0,
            shot: options.shot.map(|(path, mode)| ShotState { path, mode, frame: 0, applied: false }),
            sidebar_scroll_to_active: false,
            status_encoding_anchor: None,
        };

        if !options.paths.is_empty() {
            let mut first_file: Option<usize> = None;
            let mut opened_folder = false;
            let mut pending_files: Vec<PathBuf> = Vec::new();
            for path in &options.paths {
                if path.is_dir() {
                    if !opened_folder {
                        app.open_folder_internal(path, false);
                        opened_folder = true;
                    }
                } else {
                    pending_files.push(path.clone());
                }
            }
            for file in pending_files {
                if let Some(idx) = app.open_path_internal(&file, None, false, false) {
                    if first_file.is_none() {
                        first_file = Some(idx);
                    }
                }
            }
            if let Some(idx) = first_file {
                app.active = Some(idx);
                app.docs[idx].pending_selection = Some(PendingSelection { primary: 0, secondary: 0, scroll: false, focus: true });
                app.focus_editor = true;
            }
        } else if !options.no_restore && app.settings.restore_session {
            if let Some(session) = Session::load(&app.cfg_dir) {
                if let Some(ws) = &session.workspace {
                    let p = PathBuf::from(ws);
                    if p.is_dir() {
                        app.open_folder_internal(&p, false);
                    }
                }
                let mut file_indices: Vec<usize> = Vec::new();
                for tab in &session.tabs {
                    let p = PathBuf::from(&tab.path);
                    if p.is_file() {
                        if let Some(idx) = app.open_path_internal(&p, Some((tab.line.max(1), tab.col.max(1))), false, false) {
                            file_indices.push(idx);
                        }
                    }
                }
                if !file_indices.is_empty() {
                    let chosen = session.active.min(file_indices.len() - 1);
                    let idx = file_indices[chosen];
                    app.active = Some(idx);
                    if let Some(sel) = app.docs[idx].pending_selection.as_mut() {
                        sel.focus = true;
                    }
                    let caret = app.docs[idx].char_count().min(char_at_line_col(&app.docs[idx].text, session.tabs.get(chosen).map(|t| t.line).unwrap_or(1), session.tabs.get(chosen).map(|t| t.col).unwrap_or(1)));
                    app.docs[idx].pending_selection = Some(PendingSelection { primary: caret, secondary: caret, scroll: true, focus: true });
                    app.focus_editor = true;
                }
            }
        }

        app.update_title(ctx);
        app
    }

    // ---------------------------------------------------------------- helpers

    pub(crate) fn pal(&self) -> theme::Palette {
        self.theme.palette()
    }

    pub(crate) fn active_doc(&self) -> Option<&Document> {
        self.active.and_then(|i| self.docs.get(i))
    }

    pub(crate) fn active_doc_mut(&mut self) -> Option<&mut Document> {
        self.active.and_then(|i| self.docs.get_mut(i))
    }

    pub(crate) fn toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toasts.push(Toast { message: message.into(), kind, born: self.now });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    pub(crate) fn update_title(&mut self, ctx: &Context) {
        let title = match self.active_doc() {
            Some(doc) => format!(
                "{}{} - {}",
                doc.title,
                if doc.is_dirty() { " ●" } else { "" },
                APP_NAME
            ),
            None => APP_NAME.to_owned(),
        };
        if title != self.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }

    pub(crate) fn set_theme(&mut self, ctx: &Context, theme: ThemeId) {
        self.theme = theme;
        self.settings.theme = theme.id().to_owned();
        theme::apply_theme(ctx, self.theme, self.settings.font_size);
    }

    pub(crate) fn apply_font_size(&mut self, ctx: &Context) {
        self.settings.font_size = self.settings.font_size.clamp(10.0, 28.0);
        theme::apply_theme(ctx, self.theme, self.settings.font_size);
        if let Some(idx) = self.active {
            let caret = self.docs[idx].cursor.cursor_char;
            self.docs[idx].pending_scroll = Some(caret);
        }
    }

    pub(crate) fn set_selection_chars(&mut self, primary: usize, secondary: usize, focus: bool, scroll: bool) {
        let Some(idx) = self.active else { return };
        let total = self.docs[idx].char_count();
        let p = primary.min(total);
        let s = secondary.min(total);
        self.docs[idx].pending_selection = Some(PendingSelection { primary: p, secondary: s, scroll, focus });
        if focus {
            self.focus_editor = true;
        }
    }

    pub(crate) fn set_selection_bytes(&mut self, start_byte: usize, end_byte: usize, focus: bool, scroll: bool) {
        let Some(idx) = self.active else { return };
        let (p, s) = {
            let text = &self.docs[idx].text;
            (char_at_byte(text, end_byte), char_at_byte(text, start_byte))
        };
        self.set_selection_chars(p, s, focus, scroll);
    }

    // --------------------------------------------------------------- file ops

    pub(crate) fn open_path_internal(&mut self, path: &Path, position: Option<(usize, usize)>, focus: bool, notify: bool) -> Option<usize> {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if let Some(idx) = self.docs.iter().position(|d| d.path.as_deref() == Some(canonical.as_path())) {
            if let Some((line, col)) = position {
                let caret = char_at_line_col(&self.docs[idx].text, line.max(1), col.max(1));
                self.docs[idx].pending_selection = Some(PendingSelection::caret(caret, true, true));
            }
            if focus {
                self.activate_doc(idx, true);
            }
            return Some(idx);
        }
        match Document::open(self.next_id, &canonical) {
            Ok(mut doc) => {
                let caret = if let Some((line, col)) = position {
                    char_at_line_col(&doc.text, line.max(1), col.max(1))
                } else {
                    0
                };
                doc.pending_selection = Some(PendingSelection { primary: caret, secondary: caret, scroll: position.is_some(), focus });
                if position.is_some() {
                    doc.pending_scroll = Some(caret);
                }
                self.next_id += 1;
                let idx = self.docs.len();
                self.docs.push(doc);
                self.settings.add_recent(&canonical);
                if focus {
                    self.active = Some(idx);
                    self.focus_editor = true;
                    if self.find.open {
                        self.find.mark_dirty(true);
                    }
                } else if self.active.is_none() {
                    self.active = Some(idx);
                }
                if notify {
                    let name = self.docs[idx].title.clone();
                    self.toast(format!("已打开 {name}"), ToastKind::Info);
                }
                Some(idx)
            }
            Err(err) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string_lossy().into_owned());
                self.toast(format!("无法打开 {name}：{}", friendly_io_error(&err)), ToastKind::Error);
                None
            }
        }
    }

    pub(crate) fn new_file(&mut self) {
        let title = format!("未命名 {}", self.next_untitled);
        self.next_untitled += 1;
        let doc = Document::new_untitled(self.next_id, title, self.settings.default_line_ending);
        self.next_id += 1;
        self.docs.push(doc);
        let idx = self.docs.len() - 1;
        self.docs[idx].pending_selection = Some(PendingSelection::caret(0, false, true));
        self.active = Some(idx);
        self.focus_editor = true;
        self.open_menu = None;
        self.modal = Modal::None;
        if self.find.open {
            self.find.mark_dirty(true);
        }
    }

    pub(crate) fn activate_doc(&mut self, idx: usize, focus_editor: bool) {
        if idx >= self.docs.len() {
            return;
        }
        let changed = self.active != Some(idx);
        self.active = Some(idx);
        if changed && self.find.open {
            self.find.mark_dirty(true);
        }
        if changed {
            self.sidebar_scroll_to_active = true;
        }
        if focus_editor {
            self.focus_editor = true;
        }
    }

    pub(crate) fn remove_doc(&mut self, doc_id: u64) {
        let Some(idx) = self.docs.iter().position(|d| d.id == doc_id) else { return };
        self.docs.remove(idx);
        match self.active {
            Some(active) => {
                if self.docs.is_empty() {
                    self.active = None;
                } else if active > idx {
                    self.active = Some(active - 1);
                } else if active == idx {
                    self.active = Some(idx.min(self.docs.len() - 1));
                }
            }
            None => {}
        }
        if self.docs.is_empty() {
            self.find.close();
        } else if self.find.open {
            self.find.mark_dirty(true);
        }
    }

    pub(crate) fn request_close_tab(&mut self, doc_id: u64, ctx: &Context) {
        let Some(idx) = self.docs.iter().position(|d| d.id == doc_id) else { return };
        let _ = ctx;
        if self.docs[idx].is_dirty() {
            self.open_menu = None;
            self.modal = Modal::ConfirmClose { exit: false, doc_ids: vec![doc_id] };
        } else {
            self.remove_doc(doc_id);
            self.focus_editor = true;
        }
    }

    pub(crate) fn request_exit(&mut self, ctx: &Context) {
        let dirty: Vec<u64> = self.docs.iter().filter(|d| d.is_dirty()).map(|d| d.id).collect();
        if dirty.is_empty() {
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            self.modal = Modal::ConfirmClose { exit: true, doc_ids: dirty };
        }
    }

    pub(crate) fn handle_close_request(&mut self, ctx: &Context) {
        let close = ctx.input(|i| i.viewport().close_requested());
        if !close || self.allow_close {
            return;
        }
        for doc in &mut self.docs {
            doc.sync_revision();
        }
        let dirty: Vec<u64> = self.docs.iter().filter(|d| d.is_dirty()).map(|d| d.id).collect();
        if dirty.is_empty() {
            self.allow_close = true;
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        self.modal = Modal::ConfirmClose { exit: true, doc_ids: dirty };
    }

    pub(crate) fn save_active(&mut self, ctx: &Context) {
        if let Some(idx) = self.active {
            self.save_index(ctx, idx, true);
        }
    }

    pub(crate) fn save_active_as(&mut self, ctx: &Context) {
        if let Some(idx) = self.active {
            self.save_index_as(ctx, idx);
        }
    }

    pub(crate) fn save_all(&mut self, ctx: &Context, notify: bool) -> bool {
        for doc in &mut self.docs {
            doc.sync_revision();
        }
        let ids: Vec<u64> = self.docs.iter().filter(|d| d.is_dirty()).map(|d| d.id).collect();
        if ids.is_empty() {
            if notify {
                self.toast("所有文件均已保存", ToastKind::Info);
            }
            return true;
        }
        let mut all_ok = true;
        let mut saved_any = false;
        for id in ids {
            let Some(idx) = self.docs.iter().position(|d| d.id == id) else { continue };
            if !self.docs[idx].is_dirty() {
                continue;
            }
            if self.save_index(ctx, idx, false) {
                saved_any = true;
            } else {
                all_ok = false;
                break;
            }
        }
        if notify {
            if all_ok && saved_any {
                self.toast("全部更改已保存", ToastKind::Success);
            } else if !all_ok {
                self.toast("有文件未保存", ToastKind::Error);
            }
        }
        all_ok
    }

    pub(crate) fn save_index(&mut self, ctx: &Context, idx: usize, notify: bool) -> bool {
        if idx >= self.docs.len() {
            return false;
        }
        if self.docs[idx].path.is_none() {
            return self.save_index_as(ctx, idx);
        }
        self.docs[idx].sync_revision();
        let result = self.docs[idx].save();
        let path = self.docs[idx].path.clone().unwrap_or_default();
        let title = self.docs[idx].title.clone();
        match result {
            Ok(()) => {
                self.settings.add_recent(&path);
                if notify {
                    self.toast(format!("已保存 {title}"), ToastKind::Success);
                }
                true
            }
            Err(err) => {
                self.toast(format!("保存 {title} 失败：{}", friendly_io_error(&err)), ToastKind::Error);
                false
            }
        }
    }

    pub(crate) fn save_index_as(&mut self, ctx: &Context, idx: usize) -> bool {
        if idx >= self.docs.len() {
            return false;
        }
        let (old_path, title) = (self.docs[idx].path.clone(), self.docs[idx].title.clone());
        let default_name = match &old_path {
            Some(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| format!("{title}.txt")),
            None => format!("{title}.txt"),
        };
        let mut dialog = rfd::FileDialog::new().set_title("另存为").set_file_name(&default_name);
        let dir = old_path.as_ref().and_then(|p| p.parent().map(|p| p.to_path_buf())).or_else(|| self.workspace.root.clone()).or_else(dirs::document_dir);
        if let Some(dir) = dir {
            if dir.is_dir() {
                dialog = dialog.set_directory(dir);
            }
        }
        let Some(picked) = dialog.save_file() else { return false };
        let old_title = self.docs[idx].title.clone();
        let old_lang = self.docs[idx].language.id;
        self.docs[idx].set_path(picked.clone());
        self.docs[idx].sync_revision();
        let result = self.docs[idx].save();
        let new_title = self.docs[idx].title.clone();
        match result {
            Ok(()) => {
                if let Ok(canon) = std::fs::canonicalize(&picked) {
                    self.docs[idx].path = Some(canon.clone());
                    self.settings.add_recent(&canon);
                } else {
                    self.settings.add_recent(&picked);
                }
                if old_title != new_title || old_path.is_none() {
                    // language may have changed (or the file just got a name)
                }
                if old_lang != self.docs[idx].language.id {
                    self.docs[idx].hl_revision = 0;
                }
                self.workspace.refresh();
                self.toast(format!("已保存 {new_title}"), ToastKind::Success);
                let _ = ctx;
                true
            }
            Err(err) => {
                self.toast(format!("保存 {new_title} 失败：{}", friendly_io_error(&err)), ToastKind::Error);
                false
            }
        }
    }

    pub(crate) fn open_file_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("打开文件");
        let dir = self.workspace.root.clone().or_else(|| self.active_doc().and_then(|d| d.path.as_ref().and_then(|p| p.parent().map(|p| p.to_path_buf()))));
        if let Some(dir) = dir {
            if dir.is_dir() {
                dialog = dialog.set_directory(dir);
            }
        }
        if let Some(files) = dialog.pick_files() {
            let mut first: Option<usize> = None;
            for file in files {
                if file.is_dir() {
                    self.open_folder_internal(&file, true);
                    continue;
                }
                if let Some(idx) = self.open_path_internal(&file, None, false, false) {
                    if first.is_none() {
                        first = Some(idx);
                    }
                }
            }
            if let Some(idx) = first {
                self.active = Some(idx);
                self.docs[idx].pending_selection = Some(PendingSelection::caret(0, false, true));
                self.focus_editor = true;
                self.workspace.refresh();
            }
        }
    }

    pub(crate) fn open_folder_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("打开文件夹");
        if let Some(dir) = self.workspace.root.clone().or_else(dirs::document_dir) {
            if dir.is_dir() {
                dialog = dialog.set_directory(dir);
            }
        }
        if let Some(folder) = dialog.pick_folder() {
            self.open_folder_internal(&folder, true);
        }
    }

    pub(crate) fn open_folder_internal(&mut self, path: &Path, notify: bool) {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if !canonical.is_dir() {
            self.toast(format!("无法打开文件夹 {}", path.display()), ToastKind::Error);
            return;
        }
        if self.workspace.root.is_some() {
            self.settings.sidebar_expanded = self.workspace.expanded.iter().cloned().collect();
        }
        self.workspace = Workspace::open(canonical, &self.settings.sidebar_expanded);
        self.settings.show_sidebar = true;
        self.sidebar_tab = SidebarTab::Explorer;
        self.settings.sidebar_tab = "explorer".to_owned();
        if notify {
            let name = self.workspace.root_name();
            self.toast(format!("已打开文件夹 {name}"), ToastKind::Info);
        }
    }

    pub(crate) fn refresh_workspace(&mut self) {
        self.workspace.refresh();
    }

    pub(crate) fn ensure_demo_project(&mut self) -> PathBuf {
        let dir = self.cfg_dir.join("demo");
        let _ = std::fs::create_dir_all(&dir);
        let files: [(&str, &str); 3] = [
            ("main.rs", DEMO_MAIN),
            ("config.toml", DEMO_CONFIG),
            ("README.md", DEMO_README),
        ];
        for (name, content) in files {
            let path = dir.join(name);
            if !path.exists() {
                let _ = std::fs::write(&path, content);
            }
        }
        dir
    }

    pub(crate) fn open_demo(&mut self) {
        let dir = self.ensure_demo_project();
        self.open_folder_internal(&dir, false);
        let main_path = dir.join("main.rs");
        let main_idx = self.open_path_internal(&main_path, None, false, false);
        let config_idx = self.open_path_internal(&dir.join("config.toml"), None, false, false);
        let readme_idx = self.open_path_internal(&dir.join("README.md"), None, false, false);
        // Keep the demo order main.rs, config.toml, README.md regardless of open order.
        if let (Some(m), Some(c), Some(r)) = (main_idx, config_idx, readme_idx) {
            let ids = [self.docs[m].id, self.docs[c].id, self.docs[r].id];
            let mut ordered: Vec<Document> = Vec::with_capacity(self.docs.len());
            let mut taken: Vec<Option<Document>> = self.docs.drain(..).map(Some).collect();
            for id in ids {
                if let Some(pos) = taken.iter().position(|d| d.as_ref().map(|d| d.id) == Some(id)) {
                    if let Some(doc) = taken[pos].take() {
                        ordered.push(doc);
                    }
                }
            }
            for doc in taken.into_iter().flatten() {
                ordered.push(doc);
            }
            self.docs = ordered;
        }
        let main_canon = std::fs::canonicalize(&main_path).unwrap_or_else(|_| main_path.clone());
        if let Some(idx) = self.docs.iter().position(|d| d.path.as_deref() == Some(main_canon.as_path())) {
            self.active = Some(idx);
            // Put the caret on the search line so the demo opens at an interesting spot.
            let line = self.docs[idx]
                .text
                .lines()
                .position(|l| l.contains("let results"))
                .map(|i| i + 1)
                .unwrap_or(1);
            let text = &self.docs[idx].text;
            let range = line_char_range(text, line.saturating_sub(1));
            let start = range.start;
            let line_str = &text[byte_at_char(text, range.start)..byte_at_char(text, range.end)];
            let indent = line_str.chars().take_while(|c| *c == ' ' || *c == '\t').count();
            let caret = start + indent;
            self.docs[idx].pending_selection = Some(PendingSelection { primary: caret, secondary: caret, scroll: true, focus: true });
            self.docs[idx].pending_scroll = Some(caret);
            self.focus_editor = true;
            if self.find.open {
                self.find.mark_dirty(true);
            }
        }
        self.toast("已打开示例项目", ToastKind::Info);
    }

    pub(crate) fn handle_dropped_files(&mut self, ctx: &Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        let mut last_file: Option<usize> = None;
        let mut folder_opened = false;
        for file in dropped {
            let path = file.path().to_path_buf();
            if !path.exists() {
                continue;
            }
            if path.is_dir() {
                if !folder_opened {
                    self.open_folder_internal(&path, true);
                    folder_opened = true;
                }
            } else if let Some(idx) = self.open_path_internal(&path, None, false, false) {
                last_file = Some(idx);
            }
        }
        if let Some(idx) = last_file {
            self.active = Some(idx);
            self.docs[idx].pending_selection = Some(PendingSelection::caret(0, false, true));
            self.focus_editor = true;
            if self.find.open {
                self.find.mark_dirty(true);
            }
        }
    }

    // -------------------------------------------------------------------- find

    pub(crate) fn open_find(&mut self, replace: bool) {
        self.open_menu = None;
        if self.find.open {
            // Already open: switching between Find and Replace keeps the query,
            // options and selection scope, and simply focuses the query field.
            self.find.replace_mode = replace;
            self.find.focus_query = true;
            return;
        }
        let selected = self.active_doc().and_then(|doc| {
            if doc.cursor.has_selection() {
                let range = doc.cursor.byte_range(&doc.text);
                doc.text.get(range).map(|s| s.to_owned())
            } else {
                None
            }
        });
        self.find.open(replace, selected.as_deref());
        if !self.find.query.is_empty() {
            self.find.auto_jump = true;
        }
        self.find.focus_query = true;
    }

    pub(crate) fn close_find(&mut self) {
        self.find.close();
        self.focus_editor = true;
    }

    /// Recompute find matches against the active document and apply auto-jump selection.
    pub(crate) fn refresh_find_matches(&mut self) {
        if !self.find.open {
            return;
        }
        let Some(idx) = self.active else { return };
        let doc_id = self.docs[idx].id;
        let rev = self.docs[idx].revision;
        let switched = self.find.doc_id != Some(doc_id);
        if switched {
            self.find.doc_id = Some(doc_id);
            self.find.doc_rev = rev;
            self.find.in_selection = false;
            self.find.scope = None;
            self.find.mark_dirty(true);
        } else if self.find.doc_rev != rev {
            self.find.doc_rev = rev;
            // The document changed outside the find/replace machinery (typing, undo, ...):
            // byte ranges captured for a selection scope are no longer trustworthy.
            if self.find.in_selection {
                self.find.in_selection = false;
                self.find.scope = None;
            }
            self.find.mark_dirty(false);
        }
        if !self.find.dirty {
            return;
        }
        let text = self.docs[idx].text.clone();
        let cursor_byte = byte_at_char(&text, self.docs[idx].cursor.cursor_char);
        let selection = self.find.recompute(&text, cursor_byte);
        if let Some((s, e)) = selection {
            self.set_selection_bytes(s, e, false, true);
        }
    }

    /// Same as `refresh_find_matches` but operating on a borrowed FindState (used while the find bar is drawn).
    pub(crate) fn sync_find_local(&mut self, _ctx: &Context, f: &mut FindState) {
        if !f.open {
            return;
        }
        let Some(idx) = self.active else { return };
        let doc_id = self.docs[idx].id;
        let rev = self.docs[idx].revision;
        if f.doc_id != Some(doc_id) {
            f.doc_id = Some(doc_id);
            f.doc_rev = rev;
            f.in_selection = false;
            f.scope = None;
            f.mark_dirty(true);
        } else if f.doc_rev != rev {
            f.doc_rev = rev;
            if f.in_selection {
                f.in_selection = false;
                f.scope = None;
            }
            f.mark_dirty(false);
        }
        if !f.dirty {
            return;
        }
        let text = self.docs[idx].text.clone();
        let cursor_byte = byte_at_char(&text, self.docs[idx].cursor.cursor_char);
        let selection = f.recompute(&text, cursor_byte);
        if let Some((s, e)) = selection {
            self.set_selection_bytes(s, e, false, true);
        }
    }

    pub(crate) fn find_step(&mut self, forward: bool, keep_query_focus: bool) {
        if !self.find.open {
            self.find.open = true;
            self.find.focus_query = self.find.query.is_empty();
            self.find.dirty = true;
        }
        self.refresh_find_matches();
        self.open_menu = None;
        if self.find.query.is_empty() || self.find.error.is_some() {
            return;
        }
        if self.find.matches.is_empty() {
            self.toast("没有找到匹配项", ToastKind::Info);
            return;
        }
        let Some(idx) = self.active else { return };
        let cursor_byte = byte_at_char(&self.docs[idx].text, self.docs[idx].cursor.cursor_char);
        let query = self.find.query.clone();
        let (range, outcome) = self.find.step_with(forward, cursor_byte, self.find.wrap_around);
        match range {
            Some((s, e)) => {
                self.set_selection_bytes(s, e, false, true);
                self.find.push_history(&query);
            }
            None if outcome == StepOutcome::Blocked => {
                let msg = if forward { "已到达文件末尾，未找到更多匹配" } else { "已到达文件开头，未找到更多匹配" };
                self.toast(msg, ToastKind::Info);
            }
            None => {}
        }
        if keep_query_focus {
            self.find.focus_query = true;
        }
    }

    /// Toggle "only in selection" for the find bar, capturing the current selection.
    pub(crate) fn toggle_find_scope(&mut self, f: &mut FindState) {
        if f.in_selection {
            f.in_selection = false;
            f.scope = None;
            f.mark_dirty(false);
            return;
        }
        let Some(idx) = self.active else { return };
        let doc = &self.docs[idx];
        if !doc.cursor.has_selection() {
            self.toast("请先在编辑器中选中要查找的范围", ToastKind::Info);
            return;
        }
        let range = doc.cursor.byte_range(&doc.text);
        if range.start >= range.end {
            return;
        }
        f.in_selection = true;
        f.scope = Some((range.start, range.end));
        f.doc_id = Some(doc.id);
        f.doc_rev = doc.revision;
        f.auto_jump = false;
        f.mark_dirty(false);
    }

    pub(crate) fn replace_current_with(&mut self, ctx: &Context, f: &mut FindState) {
        let Some(idx) = self.active else { return };
        let Some((s, e)) = f.current_range() else { return };
        if s >= e || e > self.docs[idx].text.len() {
            return;
        }
        let query = f.query.clone();
        let replaced = f.replacement_for(&self.docs[idx].text[s..e]);
        let delta = replaced.len() as isize - (e - s) as isize;
        {
            let doc = &mut self.docs[idx];
            push_undo_snapshot(ctx, doc);
            doc.text.replace_range(s..e, &replaced);
            doc.touch();
            let new_char = char_at_byte(&doc.text, s + replaced.len());
            let info = cursor_info(&doc.text, new_char, new_char);
            doc.cursor = info;
            doc.pending_selection = Some(PendingSelection::caret(new_char, true, false));
        }
        if f.in_selection {
            shift_scope_end(f, delta, self.docs[idx].text.len());
        }
        self.store_editor_caret(ctx, idx, self.docs[idx].cursor.cursor_char);
        f.doc_id = Some(self.docs[idx].id);
        f.doc_rev = self.docs[idx].revision;
        f.dirty = true;
        f.auto_jump = true;
        f.push_history(&query);
        self.sync_find_local(ctx, f);
    }

    pub(crate) fn replace_all_with(&mut self, ctx: &Context, f: &mut FindState) {
        let Some(idx) = self.active else { return };
        if f.query.is_empty() || f.error.is_some() {
            return;
        }
        let query = f.query.clone();
        let old_len = self.docs[idx].text.len();
        let result = f.replace_all_in(&self.docs[idx].text);
        match result {
            Ok((new_text, count)) => {
                if count > 0 {
                    let new_len = new_text.len();
                    {
                        let doc = &mut self.docs[idx];
                        push_undo_snapshot(ctx, doc);
                        doc.text = new_text;
                        doc.touch();
                        let caret = doc.cursor.cursor_char.min(doc.text.chars().count());
                        let info = cursor_info(&doc.text, caret, caret);
                        doc.cursor = info;
                        doc.pending_selection = Some(PendingSelection::caret(caret, true, false));
                    }
                    if f.in_selection {
                        shift_scope_end(f, new_len as isize - old_len as isize, new_len);
                    }
                    self.store_editor_caret(ctx, idx, self.docs[idx].cursor.cursor_char);
                    f.doc_id = Some(self.docs[idx].id);
                    f.doc_rev = self.docs[idx].revision;
                    f.dirty = true;
                    f.auto_jump = false;
                    f.push_history(&query);
                    self.sync_find_local(ctx, f);
                    if !f.matches.is_empty() {
                        // Select the first remaining match for quick review.
                        f.current = Some(0);
                        if let Some((s, e)) = f.current_range() {
                            self.set_selection_bytes(s, e, false, true);
                        }
                    }
                    let scope_hint = if f.in_selection { "（选区）" } else { "" };
                    self.toast(format!("已替换 {count} 处{scope_hint}"), ToastKind::Success);
                } else {
                    self.toast("没有可替换的匹配项", ToastKind::Info);
                }
            }
            Err(err) => {
                f.error = Some(err.to_string().lines().next().unwrap_or("正则错误").to_owned());
                self.toast("替换失败：正则表达式无效", ToastKind::Error);
            }
        }
    }

    pub(crate) fn store_editor_caret(&mut self, ctx: &Context, idx: usize, char_idx: usize) {
        let doc = &self.docs[idx];
        let id = editor_id(doc.id);
        let mut state = TextEditState::load(ctx, id).unwrap_or_default();
        let total = doc.text.chars().count();
        let c = char_idx.min(total);
        state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(c))));
        state.store(ctx, id);
    }

    // ------------------------------------------------------------------- edits

    pub(crate) fn copy_selection(&mut self, ctx: &Context, cut: bool) {
        let Some(idx) = self.active else { return };
        let doc = &self.docs[idx];
        if !doc.cursor.has_selection() {
            return;
        }
        let range = doc.cursor.byte_range(&doc.text);
        let selected = doc.text.get(range.clone()).unwrap_or("").to_owned();
        if selected.is_empty() {
            return;
        }
        ctx.copy_text(selected.clone());
        if !cut {
            self.toast(format!("已复制 {} 个字符", selected.chars().count()), ToastKind::Info);
            return;
        }
        let start_char = doc.cursor.sel_start_char;
        let new_caret = {
            let doc = &mut self.docs[idx];
            push_undo_snapshot(ctx, doc);
            doc.text.replace_range(range, "");
            doc.touch();
            let caret = start_char.min(doc.text.chars().count());
            let info = cursor_info(&doc.text, caret, caret);
            doc.cursor = info;
            doc.pending_selection = Some(PendingSelection::caret(caret, true, true));
            caret
        };
        self.store_editor_caret(ctx, idx, new_caret);
        self.focus_editor = true;
        self.toast(format!("已剪切 {} 个字符", selected.chars().count()), ToastKind::Info);
    }

    pub(crate) fn paste_clipboard(&mut self, ctx: &Context) {
        let Some(idx) = self.active else { return };
        let text_opt = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok());
        let Some(raw) = text_opt else {
            self.toast("剪贴板中没有可粘贴的文本", ToastKind::Info);
            return;
        };
        let text = raw.replace("\r\n", "\n").replace('\r', "\n");
        if text.is_empty() {
            return;
        }
        let (range, caret) = {
            let doc = &mut self.docs[idx];
            let range = doc.cursor.byte_range(&doc.text);
            push_undo_snapshot(ctx, doc);
            doc.text.replace_range(range.clone(), &text);
            doc.touch();
            let caret = char_at_byte(&doc.text, range.start + text.len());
            let info = cursor_info(&doc.text, caret, caret);
            doc.cursor = info;
            doc.pending_selection = Some(PendingSelection::caret(caret, true, true));
            (range, caret)
        };
        let _ = range;
        self.store_editor_caret(ctx, idx, caret);
        self.focus_editor = true;
    }

    pub(crate) fn select_all(&mut self) {
        let Some(idx) = self.active else { return };
        let total = self.docs[idx].char_count();
        self.set_selection_chars(total, 0, true, false);
    }

    pub(crate) fn duplicate_line(&mut self, ctx: &Context) {
        let Some(idx) = self.active else { return };
        let new_caret;
        {
            let doc = &mut self.docs[idx];
            let line0 = doc.cursor.line.saturating_sub(1);
            let range = line_byte_range(&doc.text, line0);
            let line = doc.text[range.clone()].to_owned();
            let old_caret_byte = byte_at_char(&doc.text, doc.cursor.cursor_char);
            let offset = old_caret_byte.saturating_sub(range.start).min(range.end - range.start);
            push_undo_snapshot(ctx, doc);
            let insertion = format!("\n{line}");
            doc.text.insert_str(range.end, &insertion);
            doc.touch();
            let new_byte = range.end + 1 + offset;
            new_caret = char_at_byte(&doc.text, new_byte);
            let info = cursor_info(&doc.text, new_caret, new_caret);
            doc.cursor = info;
            doc.pending_selection = Some(PendingSelection::caret(new_caret, true, true));
        }
        self.store_editor_caret(ctx, idx, new_caret);
        self.focus_editor = true;
    }

    pub(crate) fn delete_line(&mut self, ctx: &Context) {
        let Some(idx) = self.active else { return };
        let new_caret;
        {
            let doc = &mut self.docs[idx];
            let line0 = doc.cursor.line.saturating_sub(1);
            let range = line_byte_range(&doc.text, line0);
            let (del_start, del_end) = if range.end < doc.text.len() && doc.text.as_bytes()[range.end] == b'\n' {
                (range.start, range.end + 1)
            } else if range.start > 0 {
                (range.start - 1, range.end)
            } else {
                (0, range.end)
            };
            push_undo_snapshot(ctx, doc);
            doc.text.replace_range(del_start..del_end, "");
            doc.touch();
            new_caret = char_at_byte(&doc.text, del_start.min(doc.text.len()));
            let info = cursor_info(&doc.text, new_caret, new_caret);
            doc.cursor = info;
            doc.pending_selection = Some(PendingSelection::caret(new_caret, true, true));
        }
        self.store_editor_caret(ctx, idx, new_caret);
        self.focus_editor = true;
    }

    pub(crate) fn toggle_comment(&mut self, ctx: &Context) {
        let Some(idx) = self.active else { return };
        let Some((token, add_space)) = comment_token(self.docs[idx].language.id) else {
            self.toast("当前语言不支持行注释", ToastKind::Info);
            return;
        };
        let (first_line, last_line) = {
            let doc = &self.docs[idx];
            let start = doc.cursor.sel_start_char;
            let end = doc.cursor.sel_end_char;
            let first = line_at_char(&doc.text, start);
            let mut last = line_at_char(&doc.text, end);
            if end > start && last > first && end == line_start_char(&doc.text, last) {
                last -= 1;
            }
            (first, last)
        };
        let region_start = line_byte_range(&self.docs[idx].text, first_line).start;
        let region_end = line_byte_range(&self.docs[idx].text, last_line).end;
        let region = self.docs[idx].text[region_start..region_end].to_owned();
        let lines: Vec<&str> = region.split('\n').collect();
        let non_empty: Vec<&str> = lines.iter().copied().filter(|l| !l.trim().is_empty()).collect();
        if non_empty.is_empty() {
            return;
        }
        let all_commented = non_empty.iter().all(|l| l.trim_start().starts_with(token));
        let new_region = if all_commented {
            lines
                .iter()
                .map(|line| {
                    let indent = line.len() - line.trim_start().len();
                    let rest = &line[indent..];
                    if rest.is_empty() {
                        (*line).to_owned()
                    } else if let Some(after) = rest.strip_prefix(token) {
                        let after = after.strip_prefix(' ').unwrap_or(after);
                        format!("{}{}", &line[..indent], after)
                    } else {
                        (*line).to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            let min_indent = non_empty
                .iter()
                .map(|l| l.chars().take_while(|c| *c == ' ' || *c == '\t').count())
                .min()
                .unwrap_or(0);
            lines
                .iter()
                .map(|line| {
                    if line.trim().is_empty() {
                        return (*line).to_owned();
                    }
                    let split_byte = byte_at_char(line, min_indent);
                    let insert = if add_space { format!("{token} ") } else { token.to_owned() };
                    format!("{}{}{}", &line[..split_byte], insert, &line[split_byte..])
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        if new_region == region {
            return;
        }
        let new_sel_start;
        let new_sel_end;
        {
            let doc = &mut self.docs[idx];
            push_undo_snapshot(ctx, doc);
            doc.text.replace_range(region_start..region_end, &new_region);
            doc.touch();
            new_sel_start = char_at_byte(&doc.text, region_start);
            new_sel_end = char_at_byte(&doc.text, region_start + new_region.len());
            let info = cursor_info(&doc.text, new_sel_end, new_sel_start);
            doc.cursor = info;
            doc.pending_selection = Some(PendingSelection { primary: new_sel_end, secondary: new_sel_start, scroll: true, focus: true });
        }
        self.store_editor_caret(ctx, idx, new_sel_end);
        self.focus_editor = true;
    }

    pub(crate) fn perform_undo_redo(&mut self, ctx: &Context, redo: bool) {
        let Some(idx) = self.active else { return };
        let mut changed = false;
        {
            let doc = &mut self.docs[idx];
            let id = editor_id(doc.id);
            let total = doc.text.chars().count();
            let mut state = TextEditState::load(ctx, id).unwrap_or_default();
            let mut range = state
                .cursor
                .char_range()
                .unwrap_or_else(|| CCursorRange::one(CCursor::new(doc.cursor.cursor_char.min(total))));
            clamp_ccursor_range(&mut range, total);
            let current = (range, doc.text.clone());
            let mut undoer = state.undoer();
            let result = if redo { undoer.redo(&current) } else { undoer.undo(&current) }.cloned();
            state.set_undoer(undoer);
            if let Some((mut new_range, new_text)) = result {
                let total_new = new_text.chars().count();
                clamp_ccursor_range(&mut new_range, total_new);
                let p = new_range.primary.index.0;
                let s = new_range.secondary.index.0;
                doc.text = new_text;
                doc.touch();
                state.cursor.set_char_range(Some(CCursorRange {
                    primary: CCursor::new(p),
                    secondary: CCursor::new(s),
                    h_pos: new_range.h_pos,
                }));
                state.store(ctx, id);
                doc.cursor = cursor_info(&doc.text, p, s);
                doc.pending_selection = Some(PendingSelection { primary: p, secondary: s, scroll: true, focus: true });
                changed = true;
            }
        }
        if changed {
            self.focus_editor = true;
            if self.find.open {
                self.find.mark_dirty(false);
            }
        }
    }

    // ------------------------------------------------------------------ goto

    pub(crate) fn submit_goto(&mut self, input: &str) {
        let Some(idx) = self.active else {
            self.modal = Modal::None;
            return;
        };
        let current_line0 = self.docs[idx].cursor.line.saturating_sub(1);
        let position = match goto::resolve(&self.docs[idx].text, current_line0, input) {
            Ok(pos) => pos,
            Err(message) => {
                self.modal = Modal::GoToLine {
                    input: input.to_owned(),
                    error: Some(message),
                    focus: true,
                };
                return;
            }
        };
        let caret = position.caret;
        self.modal = Modal::None;
        self.docs[idx].cursor = cursor_info(&self.docs[idx].text, caret, caret);
        self.docs[idx].pending_selection = Some(PendingSelection { primary: caret, secondary: caret, scroll: true, focus: true });
        self.docs[idx].pending_scroll = Some(caret);
        self.focus_editor = true;
    }

    // ------------------------------------------------------------ find in files

    pub(crate) fn open_find_in_files(&mut self, ctx: &Context) {
        self.open_menu = None;
        let selected = self.active_doc().and_then(|doc| {
            if doc.cursor.has_selection() {
                let range = doc.cursor.byte_range(&doc.text);
                doc.text.get(range).map(|s| s.to_owned())
            } else {
                None
            }
        });
        let default_folder = self
            .workspace
            .root
            .clone()
            .or_else(|| {
                self.active_doc()
                    .and_then(|d| d.path.as_ref().and_then(|p| p.parent().map(|p| p.to_path_buf())))
            })
            .or_else(|| std::env::current_dir().ok());
        let st = &mut self.find_in_files;
        if st.query.is_empty() {
            if let Some(sel) = selected {
                let sel = sel.trim_matches(|c| c == '\n' || c == '\r');
                if !sel.is_empty() && !sel.contains('\n') && sel.chars().count() <= 120 {
                    st.query = sel.to_owned();
                }
            }
        }
        if st.folder.as_ref().map(|p| !p.is_dir()).unwrap_or(true) {
            st.folder = default_folder;
        }
        st.error = None;
        st.focus_query = true;
        self.modal = Modal::FindInFiles;
        let _ = ctx;
    }

    pub(crate) fn open_find_in_files_result(&mut self, ctx: &Context, path: &Path, line: usize, col0: usize, len: usize) {
        self.modal = Modal::None;
        let line = line.max(1);
        if let Some(idx) = self.open_path_internal(path, Some((line, col0 + 1)), true, false) {
            let (caret, end) = {
                let doc = &self.docs[idx];
                let caret = char_at_line_col(&doc.text, line, col0 + 1);
                let end = (caret + len).min(doc.char_count());
                (caret, end)
            };
            self.docs[idx].pending_selection = Some(PendingSelection { primary: end, secondary: caret, scroll: true, focus: true });
            self.docs[idx].pending_scroll = Some(caret);
            self.docs[idx].cursor = cursor_info(&self.docs[idx].text, end, caret);
            self.active = Some(idx);
            self.focus_editor = true;
            if self.find.open {
                self.find.mark_dirty(true);
            }
        }
        let _ = ctx;
    }

    // ------------------------------------------------------------- modal acts

    pub(crate) fn confirm_save_and_close(&mut self, ctx: &Context, exit: bool, doc_ids: &[u64]) {
        let mut all_ok = true;
        for id in doc_ids {
            let Some(idx) = self.docs.iter().position(|d| d.id == *id) else { continue };
            if !self.docs[idx].is_dirty() {
                continue;
            }
            if !self.save_index(ctx, idx, false) {
                all_ok = false;
                break;
            }
        }
        if !all_ok {
            return;
        }
        self.modal = Modal::None;
        if exit {
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            for id in doc_ids {
                self.remove_doc(*id);
            }
            self.focus_editor = true;
        }
    }

    pub(crate) fn discard_and_close(&mut self, ctx: &Context, exit: bool, doc_ids: &[u64]) {
        self.modal = Modal::None;
        if exit {
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            for id in doc_ids {
                self.remove_doc(*id);
            }
            self.focus_editor = true;
        }
    }

    // --------------------------------------------------------------- commands

    pub(crate) fn execute(&mut self, cmd: Cmd, ctx: &Context) {
        self.open_menu = None;
        match cmd {
            Cmd::NewFile => self.new_file(),
            Cmd::OpenFile => self.open_file_dialog(),
            Cmd::OpenFolder => self.open_folder_dialog(),
            Cmd::OpenRecent(path) => {
                let p = PathBuf::from(&path);
                if p.is_dir() {
                    self.open_folder_internal(&p, true);
                } else if p.is_file() {
                    if let Some(idx) = self.open_path_internal(&p, None, true, false) {
                        self.active = Some(idx);
                        let caret = 0;
                        self.docs[idx].pending_selection = Some(PendingSelection::caret(caret, true, true));
                        self.focus_editor = true;
                    }
                } else {
                    self.settings.remove_recent(&path);
                    self.toast("文件不存在，已从最近列表中移除", ToastKind::Error);
                }
            }
            Cmd::OpenDemo => self.open_demo(),
            Cmd::Save => self.save_active(ctx),
            Cmd::SaveAs => self.save_active_as(ctx),
            Cmd::SaveAll => {
                self.save_all(ctx, true);
            }
            Cmd::CloseTab => {
                if let Some(doc) = self.active_doc() {
                    let id = doc.id;
                    self.request_close_tab(id, ctx);
                }
            }
            Cmd::Exit => self.request_exit(ctx),
            Cmd::Undo => self.perform_undo_redo(ctx, false),
            Cmd::Redo => self.perform_undo_redo(ctx, true),
            Cmd::Cut => self.copy_selection(ctx, true),
            Cmd::Copy => self.copy_selection(ctx, false),
            Cmd::Paste => self.paste_clipboard(ctx),
            Cmd::SelectAll => self.select_all(),
            Cmd::DuplicateLine => self.duplicate_line(ctx),
            Cmd::DeleteLine => self.delete_line(ctx),
            Cmd::ToggleComment => self.toggle_comment(ctx),
            Cmd::Find => self.open_find(false),
            Cmd::Replace => self.open_find(true),
            Cmd::FindNext => self.find_step(true, false),
            Cmd::FindPrev => self.find_step(false, false),
            Cmd::CloseFind => self.close_find(),
            Cmd::FindInFiles => self.open_find_in_files(ctx),
            Cmd::GoToLine => {
                if let Some(doc) = self.active_doc() {
                    let _ = doc;
                    self.modal = Modal::GoToLine { input: String::new(), error: None, focus: true };
                }
            }
            Cmd::ToggleSidebar => {
                self.settings.show_sidebar = !self.settings.show_sidebar;
            }
            Cmd::ToggleToolbar => {
                self.settings.show_toolbar = !self.settings.show_toolbar;
            }
            Cmd::ToggleBreadcrumb => {
                self.settings.show_breadcrumb = !self.settings.show_breadcrumb;
            }
            Cmd::ToggleWordWrap => {
                self.settings.word_wrap = !self.settings.word_wrap;
                if let Some(idx) = self.active {
                    let caret = self.docs[idx].cursor.cursor_char;
                    self.docs[idx].pending_scroll = Some(caret);
                }
                let msg = if self.settings.word_wrap { "已开启自动换行" } else { "已关闭自动换行" };
                self.toast(msg, ToastKind::Info);
            }
            Cmd::ZoomIn => {
                self.settings.font_size += 1.0;
                self.apply_font_size(ctx);
            }
            Cmd::ZoomOut => {
                self.settings.font_size -= 1.0;
                self.apply_font_size(ctx);
            }
            Cmd::ZoomReset => {
                self.settings.font_size = DEFAULT_FONT_SIZE;
                self.apply_font_size(ctx);
            }
            Cmd::SetTheme(theme) => {
                self.set_theme(ctx, theme);
                let msg = format!("主题已切换为「{}」", theme.name());
                self.toast(msg, ToastKind::Info);
            }
            Cmd::SetEncoding(enc) => {
                if let Some(doc) = self.active_doc_mut() {
                    if doc.encoding != enc {
                        doc.encoding = enc;
                        let msg = format!("编码已转换为 {}，保存后生效", enc.label());
                        self.toast(msg, ToastKind::Success);
                    }
                }
            }
            Cmd::SetLineEnding(le) => {
                if let Some(doc) = self.active_doc_mut() {
                    if doc.line_ending != le {
                        doc.line_ending = le;
                        let msg = format!("行尾符已转换为 {}", le.label());
                        self.toast(msg, ToastKind::Success);
                    }
                }
            }
            Cmd::SetLanguage(id) => {
                if let Some(idx) = self.active {
                    let new_lang: &'static Language = if id == "__auto__" {
                        language::detect_language(self.docs[idx].path.as_deref(), &self.docs[idx].text)
                    } else {
                        language::find_by_id(&id)
                    };
                    let doc = &mut self.docs[idx];
                    if doc.language.id != new_lang.id {
                        doc.language = new_lang;
                        doc.hl_lang = "";
                        doc.hl_revision = 0;
                        let name = new_lang.name;
                        self.toast(format!("语法高亮：{name}"), ToastKind::Info);
                    }
                }
            }
            Cmd::ClearRecent => {
                self.settings.recent.clear();
                self.toast("已清除最近打开记录", ToastKind::Info);
            }
            Cmd::ShowShortcuts => self.modal = Modal::Shortcuts,
            Cmd::ShowAbout => self.modal = Modal::About,
        }
    }

    // -------------------------------------------------------------- shortcuts

    pub(crate) fn handle_shortcuts(&mut self, ctx: &Context) {
        if self.modal != Modal::None {
            return;
        }
        use egui::{Key, Modifiers};
        let cmd = Modifiers::COMMAND;
        let shift = Modifiers::SHIFT;
        let alt = Modifiers::ALT;
        // Editor-only shortcuts (undo, duplicate line, ...) must not steal keys from the
        // find bar or the go-to-line input.
        let focused = ctx.memory(|m| m.focused());
        let editor_focused = match focused {
            Some(id) => self.active_doc().map(|d| editor_id(d.id) == id).unwrap_or(false),
            None => true,
        };
        let can_edit = self.active.is_some() && editor_focused;

        // Escape closes menus and the find bar.
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if self.open_menu.is_some() {
                self.open_menu = None;
                return;
            }
            if self.find.open {
                self.close_find();
                return;
            }
        }

        let mut chosen: Option<Cmd> = None;
        if ctx.input_mut(|i| i.consume_key(cmd | alt, Key::S)) {
            chosen = Some(Cmd::SaveAll);
        } else if ctx.input_mut(|i| i.consume_key(cmd | shift, Key::S)) {
            chosen = Some(Cmd::SaveAs);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::S)) {
            chosen = Some(Cmd::Save);
        } else if ctx.input_mut(|i| i.consume_key(cmd | shift, Key::O)) {
            chosen = Some(Cmd::OpenFolder);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::O)) {
            chosen = Some(Cmd::OpenFile);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::N)) {
            chosen = Some(Cmd::NewFile);
        } else if can_edit && ctx.input_mut(|i| i.consume_key(cmd | shift, Key::K)) {
            chosen = Some(Cmd::DeleteLine);
        } else if can_edit && ctx.input_mut(|i| i.consume_key(cmd, Key::D)) {
            chosen = Some(Cmd::DuplicateLine);
        } else if can_edit && ctx.input_mut(|i| i.consume_key(cmd, Key::Slash)) {
            chosen = Some(Cmd::ToggleComment);
        } else if ctx.input_mut(|i| i.consume_key(cmd | shift, Key::F)) {
            chosen = Some(Cmd::FindInFiles);
        } else if ctx.input_mut(|i| i.consume_key(cmd | alt, Key::F)) || ctx.input_mut(|i| i.consume_key(cmd, Key::H)) {
            if self.active.is_some() {
                chosen = Some(Cmd::Replace);
            }
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::F)) {
            if self.active.is_some() {
                chosen = Some(Cmd::Find);
            }
        } else if ctx.input_mut(|i| i.consume_key(cmd | shift, Key::G)) {
            chosen = Some(Cmd::FindPrev);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::G)) {
            chosen = Some(Cmd::FindNext);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::L)) {
            if self.active.is_some() {
                chosen = Some(Cmd::GoToLine);
            }
        } else if can_edit && ctx.input_mut(|i| i.consume_key(cmd | shift, Key::Z)) {
            chosen = Some(Cmd::Redo);
        } else if can_edit && ctx.input_mut(|i| i.consume_key(cmd, Key::Z)) {
            chosen = Some(Cmd::Undo);
        } else if can_edit && ctx.input_mut(|i| i.consume_key(cmd, Key::Y)) {
            chosen = Some(Cmd::Redo);
        } else if ctx.input_mut(|i| i.consume_key(cmd | shift, Key::Equals) || i.consume_key(cmd | shift, Key::Plus) || i.consume_key(cmd, Key::Plus)) {
            chosen = Some(Cmd::ZoomIn);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::Equals)) {
            chosen = Some(Cmd::ZoomIn);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::Minus)) {
            chosen = Some(Cmd::ZoomOut);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::Num0)) {
            chosen = Some(Cmd::ZoomReset);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::B)) {
            chosen = Some(Cmd::ToggleSidebar);
        } else if ctx.input_mut(|i| i.consume_key(cmd, Key::W)) {
            if self.active.is_some() {
                chosen = Some(Cmd::CloseTab);
            }
        }

        if let Some(cmd) = chosen {
            self.execute(cmd, ctx);
        }
    }

    // ------------------------------------------------------------ persistence

    pub fn build_session(&self) -> Session {
        let mut tabs = Vec::new();
        let mut active_saved = 0usize;
        for (idx, doc) in self.docs.iter().enumerate() {
            if let Some(path) = &doc.path {
                if Some(idx) == self.active {
                    active_saved = tabs.len();
                }
                tabs.push(SessionTab {
                    path: path.to_string_lossy().into_owned(),
                    line: doc.cursor.line.max(1),
                    col: doc.cursor.col.max(1),
                });
            }
        }
        if tabs.is_empty() {
            active_saved = 0;
        } else {
            active_saved = active_saved.min(tabs.len() - 1);
        }
        Session {
            workspace: self.workspace.root.as_ref().map(|p| p.to_string_lossy().into_owned()),
            tabs,
            active: active_saved,
        }
    }

    pub fn persist_all(&mut self) {
        self.settings.find_history = self.find.history.clone();
        self.settings.sidebar_expanded = self.workspace.expanded.iter().cloned().collect();
        self.settings.sidebar_tab = match self.sidebar_tab {
            SidebarTab::Explorer => "explorer".to_owned(),
            SidebarTab::OpenDocs => "open".to_owned(),
        };
        self.settings.sanitize();
        self.settings.save(&self.cfg_dir);
        if self.settings.restore_session {
            self.build_session().save(&self.cfg_dir);
        } else {
            let _ = std::fs::remove_file(self.cfg_dir.join("session.json"));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::ui::app_ui(self, ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_all();
    }
}

fn comment_token(lang_id: &str) -> Option<(&'static str, bool)> {
    Some(match lang_id {
        "rust" | "javascript" | "typescript" | "c" | "cpp" | "csharp" | "go" | "java" | "kotlin" | "swift" | "scala" | "php" => ("//", true),
        "python" | "ruby" | "shell" | "perl" | "yaml" | "toml" | "properties" | "dockerfile" | "r" => ("#", true),
        "sql" | "lua" | "haskell" => ("--", true),
        "lisp" => (";;", true),
        "latex" => ("%", true),
        "batch" => ("REM", true),
        "makefile" | "diff" | "plain" | "markdown" | "json" | "html" | "css" | "xml" => return None,
        _ => ("//", true),
    })
}

fn shift_scope_end(f: &mut FindState, delta: isize, text_len: usize) {
    if let Some((_, end)) = f.scope.as_mut() {
        *end = (*end as isize + delta).clamp(0, text_len as isize) as usize;
    }
}

pub fn friendly_io_error(err: &std::io::Error) -> String {
    match err.kind() {
        std::io::ErrorKind::NotFound => "文件或目录不存在".to_owned(),
        std::io::ErrorKind::PermissionDenied => "没有访问权限".to_owned(),
        std::io::ErrorKind::InvalidData => "文件内容编码无效".to_owned(),
        std::io::ErrorKind::StorageFull => "磁盘空间不足".to_owned(),
        _ => err.to_string(),
    }
}
