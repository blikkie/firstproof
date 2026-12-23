use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

/// Active top-level workspace source matching macOS `MAIN LIBRARY` vs `PROJECT SESSIONS`.
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceScope {
    MainLibrary,
    Session { folder_path: String },
}

/// Persisted workspace preferences stored in `$XDG_CONFIG_HOME/firstproof/workspace.json`
/// (or platform equivalent). Pure data & transitions without filesystem I/O.
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspacePreferences {
    #[serde(default)]
    pub custom_main_library_path: Option<String>,
    #[serde(default)]
    pub opened_sessions: Vec<String>,
    #[serde(default)]
    pub last_selected_scope: Option<String>,
    #[serde(default)]
    pub raw_only: bool,
    #[serde(default = "default_true")]
    pub hide_derivatives: bool,
    #[serde(default)]
    pub window_width: Option<i32>,
    #[serde(default)]
    pub window_height: Option<i32>,
    #[serde(default)]
    pub window_maximized: bool,
}

impl Default for WorkspacePreferences {
    fn default() -> Self {
        Self {
            custom_main_library_path: None,
            opened_sessions: Vec::new(),
            last_selected_scope: None,
            raw_only: false,
            hide_derivatives: true,
            window_width: None,
            window_height: None,
            window_maximized: false,
        }
    }
}

impl WorkspacePreferences {
    /// Updates persisted window geometry. Maximizing preserves the last non-maximized size.
    pub fn set_window_geometry(&mut self, width: i32, height: i32, maximized: bool) {
        self.window_maximized = maximized;
        if !maximized && width >= 640 && height >= 480 {
            self.window_width = Some(width);
            self.window_height = Some(height);
        }
    }

    /// Returns clamped persisted window dimensions if both are valid positive values.
    pub fn restored_window_size(&self) -> Option<(i32, i32)> {
        match (self.window_width, self.window_height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => Some((w.clamp(640, 7680), h.clamp(480, 4320))),
            _ => None,
        }
    }

    /// Resolves the Main (Home) Library root from either user override or `<pictures>/First Proof Library`.
    pub fn resolve_main_library_path(&self, default_pictures_dir: &str) -> String {
        if let Some(ref custom) = self.custom_main_library_path {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        let base = default_pictures_dir.trim_end_matches(['/', '\\']);
        if base.is_empty() {
            "First Proof Library".to_string()
        } else {
            format!("{base}/First Proof Library")
        }
    }

    pub fn set_main_library_path(&mut self, path: Option<String>) {
        self.custom_main_library_path = path
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());
    }

    /// Registers a folder as a pinned Project Session (deduplicated) and selects it.
    pub fn add_session(&mut self, folder_path: String) -> WorkspaceScope {
        let normalized = folder_path.trim().to_string();
        if !normalized.is_empty() {
            if !self.opened_sessions.iter().any(|s| s == &normalized) {
                self.opened_sessions.push(normalized.clone());
            }
            self.last_selected_scope = Some(normalized.clone());
            return WorkspaceScope::Session {
                folder_path: normalized,
            };
        }
        self.startup_scope()
    }

    /// Removes `folder_path` from pinned sessions and returns the fallback active scope.
    pub fn remove_session(
        &mut self,
        folder_path: &str,
        active: &WorkspaceScope,
    ) -> WorkspaceScope {
        self.opened_sessions.retain(|s| s != folder_path);
        let next = match active {
            WorkspaceScope::Session { folder_path: curr } if curr == folder_path => {
                if let Some(first) = self.opened_sessions.first() {
                    WorkspaceScope::Session {
                        folder_path: first.clone(),
                    }
                } else {
                    WorkspaceScope::MainLibrary
                }
            }
            other => other.clone(),
        };
        self.set_active_scope(&next);
        next
    }

    pub fn set_active_scope(&mut self, scope: &WorkspaceScope) {
        self.last_selected_scope = Some(match scope {
            WorkspaceScope::MainLibrary => "main_library".to_string(),
            WorkspaceScope::Session { folder_path } => folder_path.clone(),
        });
    }

    pub fn startup_scope(&self) -> WorkspaceScope {
        let Some(ref last) = self.last_selected_scope else {
            return WorkspaceScope::MainLibrary;
        };
        if last == "main_library" {
            return WorkspaceScope::MainLibrary;
        }
        if self.opened_sessions.iter().any(|s| s == last) {
            return WorkspaceScope::Session {
                folder_path: last.clone(),
            };
        }
        WorkspaceScope::MainLibrary
    }

    pub fn from_json(raw: &str) -> Option<Self> {
        serde_json::from_str(raw).ok()
    }

    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Failed serializing workspace preferences: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_workspace_preferences_roundtrip_and_sessions() {
        let mut prefs = WorkspacePreferences::default();
        assert_eq!(
            prefs.resolve_main_library_path("/home/ada/Pictures"),
            "/home/ada/Pictures/First Proof Library"
        );
        prefs.set_main_library_path(Some(" /mnt/archive/Photos ".to_string()));
        assert_eq!(
            prefs.resolve_main_library_path("/home/ada/Pictures"),
            "/mnt/archive/Photos"
        );

        let s1 = prefs.add_session("/media/sd1/shoot".to_string());
        let s2 = prefs.add_session("/media/sd2/wedding".to_string());
        // Deduplicates duplicate session additions
        let _ = prefs.add_session("/media/sd1/shoot".to_string());
        assert_eq!(prefs.opened_sessions.len(), 2);

        let json = serde_json::to_string(&prefs).unwrap();
        let parsed: WorkspacePreferences = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, prefs);
        assert_eq!(parsed.startup_scope(), s1);

        let fallback = prefs.remove_session("/media/sd2/wedding", &s2);
        assert_eq!(fallback, s1);
        let fallback_home = prefs.remove_session("/media/sd1/shoot", &s1);
        assert_eq!(fallback_home, WorkspaceScope::MainLibrary);
        assert_eq!(prefs.startup_scope(), WorkspaceScope::MainLibrary);
    }

    #[test]
    fn test_window_geometry_persistence_and_clamping() {
        // Legacy JSON without geometry fields deserializes cleanly with defaults.
        let legacy = r#"{"raw_only":true,"opened_sessions":[]}"#;
        let parsed = WorkspacePreferences::from_json(legacy).expect("legacy json parses");
        assert_eq!(parsed.window_width, None);
        assert_eq!(parsed.window_height, None);
        assert!(!parsed.window_maximized);
        assert_eq!(parsed.restored_window_size(), None);

        let mut prefs = WorkspacePreferences::default();
        prefs.set_window_geometry(1440, 900, false);
        assert_eq!(prefs.restored_window_size(), Some((1440, 900)));
        assert!(!prefs.window_maximized);

        // Maximizing preserves the prior non-maximized dimensions.
        prefs.set_window_geometry(1920, 1080, true);
        assert!(prefs.window_maximized);
        assert_eq!(prefs.restored_window_size(), Some((1440, 900)));

        // Undersized/non-positive dimensions are ignored when not maximized.
        prefs.set_window_geometry(320, 200, false);
        assert!(!prefs.window_maximized);
        assert_eq!(prefs.restored_window_size(), Some((1440, 900)));

        // JSON roundtrip retains geometry fields.
        let json = prefs.to_json_pretty().expect("serialize");
        let roundtrip = WorkspacePreferences::from_json(&json).expect("deserialize");
        assert_eq!(roundtrip, prefs);

        // Extreme dimensions are clamped safely.
        prefs.window_width = Some(200);
        prefs.window_height = Some(9999);
        assert_eq!(prefs.restored_window_size(), Some((640, 4320)));
    }
}
