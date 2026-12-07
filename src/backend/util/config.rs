//! Where Hyas keeps its settings.

use std::path::PathBuf;

const APP_NAME: &str = "hyas";

pub fn config_dir() -> PathBuf {
    // A separate profile directory makes diagnostic/UI-lab runs reproducible
    // without overwriting the user's session or preferences.
    if let Some(path) = std::env::var_os("HYAS_CONFIG_DIR").filter(|path| !path.is_empty()) {
        return PathBuf::from(path);
    }
    let Some(base) = dirs::config_dir() else { return PathBuf::from(".") };
    let dir = base.join(APP_NAME);
    // Hyas was called Atlas: bring its settings along once.
    let old = base.join("atlas").join("settings.json");
    if !dir.exists() && old.is_file() && std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::copy(old, dir.join("settings.json"));
    }
    dir
}
