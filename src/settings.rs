//! User options (the Options dialog) and, under `"session"`, the window layout
//! and open tabs (session.rs): Hyas's one config file,
//! `%APPDATA%\hyas\settings.json`. Options are written when the dialog is
//! closed with OK, the session at exit; each keeps the other's part.
//! `HYAS_THEME` and `HYAS_LOG` still override options (tests, benchmarks).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Language {
    #[default]
    System,
    English,
    German,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Folders {
    #[default]
    First,
    Last,
    Mixed,
}

/// Size of the toolbar glyphs.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum ToolbarIcons {
    #[default]
    Small,
    Medium,
    Large,
}

impl ToolbarIcons {
    /// Glyph size in 96-dpi pixels.
    pub fn px(self) -> i32 {
        [16, 20, 24][self as usize]
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub language: Language,
    pub toolbar_icons: ToolbarIcons,
    /// Open this folder at start instead of restoring the last session's tabs.
    pub start_folder: Option<PathBuf>,
    pub show_hidden: bool,
    /// Drive letters without a medium (empty DVD drive, card reader) in the sidebar.
    pub show_empty_drives: bool,
    pub folders: Folders,
    /// Scan an SSD drive's folder sizes as soon as a pane shows a folder on it.
    pub auto_sizes: bool,
    /// Append timings and events to `hyas.log` in the settings folder.
    pub log: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: Theme::System, language: Language::System, toolbar_icons: ToolbarIcons::Small, start_folder: None, show_hidden: false, show_empty_drives: false, folders: Folders::First, auto_sizes: false, log: false }
    }
}

impl Settings {
    pub fn dark(&self) -> bool {
        match std::env::var("HYAS_THEME").as_deref() {
            Ok("dark") => return true,
            Ok("light") => return false,
            _ => {}
        }
        match self.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => crate::theme::system_prefers_dark(),
        }
    }

    pub fn lang(&self) -> crate::tr::Lang {
        match self.language {
            Language::English => crate::tr::Lang::English,
            Language::German => crate::tr::Lang::German,
            Language::System => crate::tr::system(),
        }
    }

    pub fn folder_order(&self) -> crate::model::pane::FolderOrder {
        use crate::model::pane::FolderOrder;
        match self.folders {
            Folders::First => FolderOrder::FoldersFirst,
            Folders::Last => FolderOrder::FoldersLast,
            Folders::Mixed => FolderOrder::Mixed,
        }
    }

    pub fn logging(&self) -> bool {
        self.log || std::env::var_os("HYAS_LOG").is_some()
    }
}

pub fn folder() -> PathBuf {
    // config_dir() honours HYAS_CONFIG_DIR.
    crate::backend::util::config::config_dir()
}

/// The whole file: the options at the top level, the session beside them.
#[derive(Serialize, Deserialize, Default)]
struct File {
    #[serde(flatten)]
    settings: Settings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<serde_json::Value>,
}

#[allow(clippy::disallowed_methods)] // reason: a few KB, at start, on OK in Options and at exit
fn read() -> File {
    std::fs::read(folder().join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[allow(clippy::disallowed_methods)] // reason: a few KB, on OK in Options and at exit
fn write(file: &File) -> std::io::Result<()> {
    let dir = folder();
    std::fs::create_dir_all(&dir)?;
    let json = serde_json::to_vec_pretty(file).map_err(std::io::Error::other)?;
    // Write-then-rename so a crash mid-write never leaves a truncated file.
    let tmp = dir.join("settings.json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, dir.join("settings.json"))
}

pub fn load() -> Settings {
    read().settings
}

pub fn save(settings: &Settings) -> std::io::Result<()> {
    let mut file = read();
    file.settings = settings.clone();
    write(&file)
}

/// The `"session"` part (session.rs owns its shape).
pub fn load_session() -> Option<serde_json::Value> {
    read().session
}

pub fn save_session(session: serde_json::Value) -> std::io::Result<()> {
    let mut file = read();
    file.session = Some(session);
    write(&file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_fills_missing_fields() {
        let s = Settings { theme: Theme::Dark, show_hidden: true, folders: Folders::Mixed, start_folder: Some("C:\\x".into()), ..Default::default() };
        let back: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        let old: Settings = serde_json::from_str(r#"{"show_hidden": true}"#).unwrap();
        assert!(old.show_hidden && old.folders == Folders::First && old.theme == Theme::System);
        // Options and session share the file; older files have no session.
        let file: File = serde_json::from_str(r#"{"theme": "Dark", "session": {"split": true}}"#).unwrap();
        assert!(file.settings.theme == Theme::Dark && file.session.unwrap()["split"] == true);
        let file: File = serde_json::from_str(r#"{"log": true}"#).unwrap();
        assert!(file.settings.log && file.session.is_none());
        assert!(!serde_json::to_string(&file).unwrap().contains("session"));
    }
}
