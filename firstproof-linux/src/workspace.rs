use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use firstproof_app_core::{PlatformHost, WorkspacePreferences};

use crate::platform::LinuxPlatformHost;

static WORKSPACE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn workspace_config_path(host: &LinuxPlatformHost) -> PathBuf {
    PathBuf::from(&host.storage_paths().config_dir).join("workspace.json")
}

/// Loads `workspace.json` from `$XDG_CONFIG_HOME/firstproof/`, returning defaults on first run.
pub fn load_workspace_preferences(host: &LinuxPlatformHost) -> WorkspacePreferences {
    let path = workspace_config_path(host);
    load_workspace_preferences_from(&path)
}

pub fn load_workspace_preferences_from(path: &Path) -> WorkspacePreferences {
    let Ok(raw) = fs::read_to_string(path) else {
        return WorkspacePreferences::default();
    };
    WorkspacePreferences::from_json(&raw).unwrap_or_default()
}

/// Atomically writes `workspace.json` inside `$XDG_CONFIG_HOME/firstproof/`.
pub fn save_workspace_preferences(
    host: &LinuxPlatformHost,
    prefs: &WorkspacePreferences,
) -> Result<(), String> {
    let path = workspace_config_path(host);
    save_workspace_preferences_to(prefs, &path)
}

pub fn save_workspace_preferences_to(
    prefs: &WorkspacePreferences,
    path: &Path,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir '{}': {e}", parent.display()))?;
    }
    let json = prefs.to_json_pretty()?;
    let seq = WORKSPACE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("json.{}.{}.tmp", std::process::id(), seq));
    fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Failed writing '{}': {e}", tmp.display()))?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed committing '{}': {e}", path.display()));
    }
    Ok(())
}

/// Resolves the user's XDG Pictures directory (respecting `XDG_PICTURES_DIR`,
/// `~/.config/user-dirs.dirs`, and falling back to `$HOME/Pictures`).
pub fn default_pictures_dir() -> PathBuf {
    if let Ok(p) = std::env::var("XDG_PICTURES_DIR") {
        let trimmed = p.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let cfg_home = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{home}/.config"));
    let user_dirs = Path::new(&cfg_home).join("user-dirs.dirs");
    if let Ok(content) = fs::read_to_string(&user_dirs) {
        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("XDG_PICTURES_DIR=") {
                let unquoted = rest.trim_matches('"').trim();
                if let Some(rel) = unquoted.strip_prefix("$HOME/") {
                    return PathBuf::from(format!("{home}/{rel}"));
                }
                if unquoted == "$HOME" {
                    return PathBuf::from(&home);
                }
                if !unquoted.is_empty() {
                    return PathBuf::from(unquoted);
                }
            }
        }
    }
    PathBuf::from(home).join("Pictures")
}

pub fn resolve_main_library_dir(prefs: &WorkspacePreferences) -> PathBuf {
    let pics = default_pictures_dir();
    PathBuf::from(prefs.resolve_main_library_path(&pics.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_workspace_preferences_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_ws_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let cfg = dir.join("workspace.json");

        let mut prefs = WorkspacePreferences::default();
        prefs.set_main_library_path(Some("/data/PhotoLibrary".to_string()));
        prefs.add_session("/media/camera_roll".to_string());
        prefs.raw_only = true;

        save_workspace_preferences_to(&prefs, &cfg).expect("save workspace json");
        let loaded = load_workspace_preferences_from(&cfg);
        assert_eq!(loaded, prefs);

        let _ = fs::remove_dir_all(&dir);
    }
}
