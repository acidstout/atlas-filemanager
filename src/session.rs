//! Window layout and open tabs, restored on the next start. Stored under
//! `"session"` in settings.json (settings.rs); older versions wrote
//! `window-session.json`, read once and removed after the first save.
//! (`HYAS_CONFIG_DIR` overrides the folder, e.g. for clean benchmarks.)

use std::path::PathBuf;

use crate::model::file_entry::{SortColumn, SortDir};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Session {
    /// Normal (restored) window rect in screen pixels and whether it was maximized.
    pub window: Option<(i32, i32, i32, i32, bool)>,
    pub sidebar_width: Option<i32>,
    /// Older sessions: two panes and the first one's share. Newer ones use `pane_widths`.
    pub split: bool,
    pub split_ratio: Option<f32>,
    /// Column of the active pane.
    pub active_pane: usize,
    /// Shown panes, left to right.
    pub panes: Vec<PaneSession>,
    /// Each shown pane's share of the pane area.
    pub pane_widths: Vec<f32>,
    /// Column widths in 96-dpi units.
    pub columns: Vec<i32>,
    /// Older sessions: the large-icon grid was on. Newer ones use `view`.
    pub grid: bool,
    /// `grid::View::code()`: 0 extra large icons .. 5 details .. 7 content.
    pub view: Option<u8>,
    pub preview: bool,
    pub preview_width: Option<i32>,
    /// Pinned Quick access folders in order (None = the default known folders).
    pub quick_access: Option<Vec<PathBuf>>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct PaneSession {
    pub tabs: Vec<TabSession>,
    pub active: usize,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct TabSession {
    pub path: PathBuf,
    /// 0 name, 1 modified, 2 type, 3 size.
    pub sort: u8,
    pub descending: bool,
}

pub fn sort_to_u8(col: &SortColumn) -> u8 {
    match col {
        SortColumn::Modified => 1,
        SortColumn::Extension => 2,
        SortColumn::Size => 3,
        _ => 0,
    }
}

pub fn sort_from(code: u8, descending: bool) -> (SortColumn, SortDir) {
    let col = match code {
        1 => SortColumn::Modified,
        2 => SortColumn::Extension,
        3 => SortColumn::Size,
        _ => SortColumn::Name,
    };
    (col, if descending { SortDir::Desc } else { SortDir::Asc })
}

/// The session file of older versions.
fn legacy() -> PathBuf {
    crate::settings::folder().join("window-session.json")
}

#[allow(clippy::disallowed_methods)] // reason: a few KB, once at start
pub fn load() -> Session {
    crate::settings::load_session()
        .and_then(|v| serde_json::from_value(v).ok())
        .or_else(|| std::fs::read(legacy()).ok().and_then(|b| serde_json::from_slice(&b).ok()))
        .unwrap_or_default()
}

#[allow(clippy::disallowed_methods)] // reason: a few KB, at exit
pub fn save(session: &Session) {
    let Ok(value) = serde_json::to_value(session) else { return };
    if crate::settings::save_session(value).is_ok() {
        let _ = std::fs::remove_file(legacy()); // migrated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_tolerates_missing_fields() {
        let s = Session {
            split: true,
            panes: vec![PaneSession { tabs: vec![TabSession { path: "C:\\x".into(), sort: 3, descending: true }], active: 0 }],
            ..Default::default()
        };
        let back: Session = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(back.split);
        assert_eq!(back.panes[0].tabs[0].sort, 3);
        let old: Session = serde_json::from_str(r#"{"split": true}"#).unwrap();
        assert!(old.panes.is_empty() && old.split);
        assert!(matches!(sort_from(3, true), (SortColumn::Size, SortDir::Desc)));
    }
}
