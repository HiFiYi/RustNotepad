//! Persistent user settings and session data.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::encoding::LineEnding;
use crate::theme::ThemeId;

pub const MAX_RECENT: usize = 12;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub font_size: f32,
    pub word_wrap: bool,
    pub show_sidebar: bool,
    pub show_toolbar: bool,
    pub show_breadcrumb: bool,
    pub sidebar_width: f32,
    pub sidebar_tab: String,
    pub recent: Vec<String>,
    pub default_line_ending: LineEnding,
    pub restore_session: bool,
    pub sidebar_expanded: Vec<String>,
    /// Recent find queries (newest first), shared by the find bar.
    pub find_history: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeId::Ocean.id().to_owned(),
            font_size: 14.0,
            word_wrap: false,
            show_sidebar: false,
            show_toolbar: true,
            show_breadcrumb: true,
            sidebar_width: 252.0,
            sidebar_tab: "explorer".to_owned(),
            recent: Vec::new(),
            default_line_ending: if cfg!(windows) { LineEnding::CrLf } else { LineEnding::Lf },
            restore_session: true,
            sidebar_expanded: Vec::new(),
            find_history: Vec::new(),
        }
    }
}

impl Settings {
    pub fn sanitize(&mut self) {
        self.font_size = self.font_size.clamp(10.0, 28.0);
        self.sidebar_width = self.sidebar_width.clamp(190.0, 420.0);
        if ThemeId::ALL.iter().all(|t| t.id() != self.theme) {
            self.theme = ThemeId::Ocean.id().to_owned();
        }
        self.recent.truncate(MAX_RECENT);
        self.find_history.retain(|q| !q.is_empty());
        self.find_history.truncate(crate::find::MAX_HISTORY);
        if self.sidebar_tab != "open" {
            self.sidebar_tab = "explorer".to_owned();
        }
    }

    pub fn theme(&self) -> ThemeId {
        ThemeId::from_id(&self.theme)
    }

    pub fn load(dir: &Path) -> Self {
        let path = dir.join("settings.json");
        let mut settings = std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
            .unwrap_or_default();
        settings.sanitize();
        settings
    }

    pub fn save(&self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("settings.json"), raw);
        }
    }

    pub fn add_recent(&mut self, path: &Path) {
        let path_str = path.to_string_lossy().into_owned();
        self.recent.retain(|p| p != &path_str);
        self.recent.insert(0, path_str);
        self.recent.truncate(MAX_RECENT);
    }

    pub fn remove_recent(&mut self, path: &str) {
        self.recent.retain(|p| p != path);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub workspace: Option<String>,
    pub tabs: Vec<SessionTab>,
    pub active: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionTab {
    pub path: String,
    pub line: usize,
    pub col: usize,
}

impl Session {
    pub fn load(dir: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(dir.join("session.json")).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn save(&self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("session.json"), raw);
        }
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(custom) = std::env::var_os("RUSTNOTEPAD_CONFIG_DIR") {
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("RustNotepad")
}

/// Human-friendly relative time, e.g. "刚刚", "5 分钟前", "昨天".
pub fn relative_time(time: SystemTime) -> String {
    let now = SystemTime::now();
    let secs = now.duration_since(time).map(|d| d.as_secs()).unwrap_or(0);
    if secs < 60 {
        "刚刚".to_owned()
    } else if secs < 3600 {
        format!("{} 分钟前", secs / 60)
    } else if secs < 86_400 {
        format!("{} 小时前", secs / 3600)
    } else if secs < 86_400 * 2 {
        "昨天".to_owned()
    } else if secs < 86_400 * 30 {
        format!("{} 天前", secs / 86_400)
    } else {
        let days = (time.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 86_400) as i64;
        // Civil date from days since epoch (Howard Hinnant's algorithm).
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        format!("{y}-{m:02}-{d:02}")
    }
}

/// Compact display path: replaces the home directory with `~`.
pub fn pretty_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(home) = dirs::home_dir() {
        let home = home.to_string_lossy();
        if let Some(rest) = raw.strip_prefix(home.as_ref()) {
            if rest.is_empty() {
                return "~".to_owned();
            }
            if rest.starts_with('/') || rest.starts_with('\\') {
                return format!("~{rest}");
            }
        }
    }
    raw.into_owned()
}
