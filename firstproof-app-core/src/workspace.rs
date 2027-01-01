use std::collections::HashMap;
use firstproof_engine::catalog::CatalogSortOrder;
use serde::{Deserialize, Serialize};

pub const GRID_TILE_SIZE_MIN: f64 = 100.0;
pub const GRID_TILE_SIZE_MAX: f64 = 320.0;
pub const GRID_TILE_SIZE_DEFAULT: f64 = 180.0;

fn default_true() -> bool {
    true
}

fn default_grid_tile_size() -> f64 {
    GRID_TILE_SIZE_DEFAULT
}

fn default_unit_intensity() -> f32 {
    1.0
}

fn default_proof_profile_id() -> String {
    "builtin:srgb".to_string()
}

fn default_proof_intent() -> String {
    "relative_colorimetric".to_string()
}

fn default_sort_order() -> CatalogSortOrder {
    CatalogSortOrder::DateOldest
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    #[serde(default = "default_grid_tile_size")]
    pub grid_tile_size: f64,
    #[serde(default)]
    pub default_auto_distortion: bool,
    #[serde(default = "default_true")]
    pub default_auto_tca: bool,
    #[serde(default)]
    pub default_auto_vignetting: bool,
    #[serde(default)]
    pub default_look_lut_name: Option<String>,
    #[serde(default = "default_unit_intensity")]
    pub default_look_lut_intensity: f32,
    #[serde(default = "default_proof_profile_id")]
    pub default_proof_profile_id: String,
    #[serde(default = "default_proof_intent")]
    pub default_proof_intent: String,
    #[serde(default)]
    pub last_active_photo_per_scope: HashMap<String, String>,
    #[serde(default)]
    pub last_scroll_anchor_per_scope: HashMap<String, String>,
    #[serde(default = "default_sort_order")]
    pub sort_order: CatalogSortOrder,
    #[serde(default)]
    pub last_active_album_per_scope: HashMap<String, String>,
    #[serde(default)]
    pub last_active_smart_album_per_scope: HashMap<String, String>,
    #[serde(default = "default_true")]
    pub auto_detect_memory_cards: bool,
    #[serde(default)]
    pub originals_only_per_folder: HashMap<String, bool>,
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
            grid_tile_size: GRID_TILE_SIZE_DEFAULT,
            default_auto_distortion: false,
            default_auto_tca: true,
            default_auto_vignetting: false,
            default_look_lut_name: None,
            default_look_lut_intensity: 1.0,
            default_proof_profile_id: default_proof_profile_id(),
            default_proof_intent: default_proof_intent(),
            last_active_photo_per_scope: HashMap::new(),
            last_scroll_anchor_per_scope: HashMap::new(),
            sort_order: default_sort_order(),
            last_active_album_per_scope: HashMap::new(),
            last_active_smart_album_per_scope: HashMap::new(),
            auto_detect_memory_cards: true,
            originals_only_per_folder: HashMap::new(),
        }
    }
}

impl WorkspacePreferences {
    /// Persists the preferred non-album sort order; `CustomSequence` is album-local and ignored.
    pub fn set_sort_order(&mut self, order: CatalogSortOrder) {
        if order != CatalogSortOrder::CustomSequence {
            self.sort_order = order;
        }
    }
    /// Returns the grid thumbnail tile width clamped to the canonical `100..=320` range.
    pub fn clamped_grid_tile_size(&self) -> f64 {
        if self.grid_tile_size.is_finite() {
            self.grid_tile_size.clamp(GRID_TILE_SIZE_MIN, GRID_TILE_SIZE_MAX)
        } else {
            GRID_TILE_SIZE_DEFAULT
        }
    }

    pub fn set_grid_tile_size(&mut self, size: f64) {
        self.grid_tile_size = if size.is_finite() {
            size.clamp(GRID_TILE_SIZE_MIN, GRID_TILE_SIZE_MAX)
        } else {
            GRID_TILE_SIZE_DEFAULT
        };
    }

    pub fn set_default_look_lut(&mut self, name: Option<String>, intensity: f32) {
        self.default_look_lut_name = name
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty());
        self.default_look_lut_intensity = if intensity.is_finite() {
            intensity.clamp(0.0, 1.0)
        } else {
            1.0
        };
    }

    pub fn set_default_proof(&mut self, profile_id: String, intent: String) {
        let pid = profile_id.trim();
        self.default_proof_profile_id = if pid.is_empty() {
            default_proof_profile_id()
        } else {
            pid.to_string()
        };
        let norm_intent = intent.trim().to_ascii_lowercase();
        self.default_proof_intent = match norm_intent.as_str() {
            "perceptual" => "perceptual".to_string(),
            "absolute_colorimetric" | "absolutecolorimetric" => "absolute_colorimetric".to_string(),
            _ => default_proof_intent(),
        };
    }

    pub fn set_last_active_photo(&mut self, scope_key: String, path: String) {
        if !scope_key.is_empty() && !path.is_empty() {
            self.last_active_photo_per_scope.insert(scope_key, path);
        }
    }

    pub fn last_active_photo(&self, scope_key: &str) -> Option<&str> {
        self.last_active_photo_per_scope.get(scope_key).map(String::as_str)
    }

    pub fn set_scroll_anchor(&mut self, scope_key: String, anchor_path: Option<String>) {
        if scope_key.is_empty() {
            return;
        }
        match anchor_path.filter(|p| !p.is_empty()) {
            Some(path) => {
                self.last_scroll_anchor_per_scope.insert(scope_key, path);
            }
            None => {
                self.last_scroll_anchor_per_scope.remove(&scope_key);
            }
        }
    }

    pub fn scroll_anchor(&self, scope_key: &str) -> Option<&str> {
        self.last_scroll_anchor_per_scope.get(scope_key).map(String::as_str)
    }

    pub fn set_last_active_album(&mut self, scope_key: &str, album_name: Option<&str>) {
        if scope_key.is_empty() {
            return;
        }
        match album_name.filter(|n| !n.is_empty()) {
            Some(name) => {
                self.last_active_album_per_scope
                    .insert(scope_key.to_string(), name.to_string());
            }
            None => {
                self.last_active_album_per_scope.remove(scope_key);
            }
        }
    }

    pub fn last_active_album(&self, scope_key: &str) -> Option<&str> {
        self.last_active_album_per_scope.get(scope_key).map(String::as_str)
    }

    pub fn set_last_active_smart_album(
        &mut self,
        scope_key: &str,
        smart_album_name: Option<&str>,
    ) {
        if scope_key.is_empty() {
            return;
        }
        match smart_album_name.filter(|n| !n.is_empty()) {
            Some(name) => {
                self.last_active_smart_album_per_scope
                    .insert(scope_key.to_string(), name.to_string());
            }
            None => {
                self.last_active_smart_album_per_scope.remove(scope_key);
            }
        }
    }

    pub fn last_active_smart_album(&self, scope_key: &str) -> Option<&str> {
        self.last_active_smart_album_per_scope
            .get(scope_key)
            .map(String::as_str)
    }

    pub fn set_originals_only(&mut self, folder_path: &str, value: bool) {
        if !folder_path.is_empty() {
            self.originals_only_per_folder
                .insert(folder_path.to_string(), value);
        }
    }

    pub fn is_originals_only(&self, folder_path: &str, fallback: bool) -> bool {
        self.originals_only_per_folder
            .get(folder_path)
            .copied()
            .unwrap_or(fallback)
    }

    pub fn apply_default_develop_preferences(&self, edits: &mut firstproof_engine::EditSettings) {
        edits.lens_correction_enabled = self.default_auto_distortion;
        edits.tca_correction_enabled = self.default_auto_tca;
        edits.vignetting_correction_enabled = self.default_auto_vignetting;
        if let Some(ref default_lut) = self.default_look_lut_name {
            edits.lut_name = Some(default_lut.clone());
            edits.lut_intensity = self.default_look_lut_intensity;
        }
    }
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

/// Returns `true` when a saved LUT reference (file path, title, or id) matches the target record.
pub fn lut_matches_reference(
    reference: Option<&str>,
    id: &str,
    title: &str,
    file_path: &str,
) -> bool {
    let Some(r) = reference.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    r == file_path || r == title || r == id
}

/// Computes `(clear_active, clear_default)` when a custom global LUT is deleted.
pub fn cascade_lut_deletion(
    active_lut: Option<&str>,
    default_lut: Option<&str>,
    deleted_id: &str,
    deleted_title: &str,
    deleted_path: &str,
) -> (bool, bool) {
    (
        lut_matches_reference(active_lut, deleted_id, deleted_title, deleted_path),
        lut_matches_reference(default_lut, deleted_id, deleted_title, deleted_path),
    )
}

/// Computes `(next_active_if_changed, next_default_if_changed)` when a custom global LUT is renamed.
pub fn cascade_lut_rename(
    active_lut: Option<&str>,
    default_lut: Option<&str>,
    old_id: &str,
    old_title: &str,
    old_path: &str,
    new_ref: &str,
) -> (Option<String>, Option<String>) {
    let next_active = lut_matches_reference(active_lut, old_id, old_title, old_path)
        .then(|| new_ref.to_string());
    let next_default = lut_matches_reference(default_lut, old_id, old_title, old_path)
        .then(|| new_ref.to_string());
    (next_active, next_default)
}

/// Formats `(badge_text, tooltip_text)` for the display color-management / HDR status surface,
/// keeping SDR calibrated as the default.
pub fn format_display_color_status(
    backend_label: &str,
    info: &crate::DisplayColorInfo,
    is_hdr_enabled: bool,
) -> (String, String) {
    if info.is_hdr_capable && info.edr_headroom > 1.001 {
        if is_hdr_enabled {
            (
                format!("{backend_label} · HDR {:.1}×", info.edr_headroom),
                format!(
                    "Display: {backend_label} (HDR headroom {:.1}× active).",
                    info.edr_headroom
                ),
            )
        } else {
            (
                format!("{backend_label} · SDR (HDR {:.1}× ready)", info.edr_headroom),
                format!(
                    "Display: {backend_label} (SDR calibrated; {:.1}× HDR headroom available).",
                    info.edr_headroom
                ),
            )
        }
    } else {
        (
            format!("{backend_label} · SDR (1.0×)"),
            format!(
                "Display: {backend_label} — Standard Dynamic Range (1.0× headroom). Calibrated for SDR print and web proofing."
            ),
        )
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

    #[test]
    fn test_extended_workspace_preferences_defaults_clamping_and_pointers() {
        let legacy = r#"{"raw_only":false,"opened_sessions":[]}"#;
        let mut prefs = WorkspacePreferences::from_json(legacy).expect("legacy json parses");
        assert_eq!(prefs.clamped_grid_tile_size(), GRID_TILE_SIZE_DEFAULT);
        assert!(!prefs.default_auto_distortion);
        assert!(prefs.default_auto_tca);
        assert!(!prefs.default_auto_vignetting);
        assert_eq!(prefs.default_look_lut_name, None);
        assert_eq!(prefs.default_look_lut_intensity, 1.0);
        assert_eq!(prefs.default_proof_profile_id, "builtin:srgb");
        assert_eq!(prefs.default_proof_intent, "relative_colorimetric");
        assert_eq!(prefs.sort_order, CatalogSortOrder::DateOldest);
        assert!(prefs.last_active_photo_per_scope.is_empty());
        assert!(prefs.last_scroll_anchor_per_scope.is_empty());

        prefs.set_sort_order(CatalogSortOrder::CustomSequence);
        assert_eq!(prefs.sort_order, CatalogSortOrder::DateOldest);
        prefs.set_sort_order(CatalogSortOrder::DateNewest);
        assert_eq!(prefs.sort_order, CatalogSortOrder::DateNewest);

        prefs.set_grid_tile_size(999.0);
        assert_eq!(prefs.clamped_grid_tile_size(), GRID_TILE_SIZE_MAX);
        prefs.set_grid_tile_size(40.0);
        assert_eq!(prefs.clamped_grid_tile_size(), GRID_TILE_SIZE_MIN);
        prefs.set_grid_tile_size(f64::NAN);
        assert_eq!(prefs.clamped_grid_tile_size(), GRID_TILE_SIZE_DEFAULT);

        prefs.set_default_look_lut(Some(" Portra 400 ".to_string()), 0.75);
        prefs.set_default_proof("user:paper.icc".to_string(), "perceptual".to_string());
        prefs.set_last_active_photo("main|all".to_string(), "/lib/a.dng".to_string());
        assert_eq!(prefs.last_active_photo("main|all"), Some("/lib/a.dng"));

        prefs.set_scroll_anchor("main|all".to_string(), Some("/lib/top.dng".to_string()));
        assert_eq!(prefs.scroll_anchor("main|all"), Some("/lib/top.dng"));
        prefs.set_scroll_anchor("main|album:Print".to_string(), Some("/lib/p.dng".to_string()));
        prefs.set_scroll_anchor("main|album:Print".to_string(), None);
        assert_eq!(prefs.scroll_anchor("main|album:Print"), None);

        let json = prefs.to_json_pretty().expect("serialize");
        let rt = WorkspacePreferences::from_json(&json).expect("deserialize");
        assert_eq!(rt, prefs);
    }

    #[test]
    fn test_lut_cascade_and_display_color_status_helpers() {
        assert!(lut_matches_reference(Some("global:film.cube"), "global:film.cube", "Film", "/luts/film.cube"));
        assert!(lut_matches_reference(Some(" Film "), "global:film.cube", "Film", "/luts/film.cube"));
        assert!(lut_matches_reference(Some("/luts/film.cube"), "global:film.cube", "Film", "/luts/film.cube"));
        assert!(!lut_matches_reference(Some("Other"), "global:film.cube", "Film", "/luts/film.cube"));
        assert!(!lut_matches_reference(Some("   "), "global:film.cube", "Film", "/luts/film.cube"));
        assert!(!lut_matches_reference(None, "global:film.cube", "Film", "/luts/film.cube"));

        assert_eq!(
            cascade_lut_deletion(Some("Film"), Some("/other.cube"), "global:film.cube", "Film", "/luts/film.cube"),
            (true, false)
        );
        assert_eq!(
            cascade_lut_deletion(Some("/luts/film.cube"), Some("global:film.cube"), "global:film.cube", "Film", "/luts/film.cube"),
            (true, true)
        );

        assert_eq!(
            cascade_lut_rename(Some("Film"), Some("global:film.cube"), "global:film.cube", "Film", "/luts/film.cube", "/luts/portra.cube"),
            (Some("/luts/portra.cube".to_string()), Some("/luts/portra.cube".to_string()))
        );
        assert_eq!(
            cascade_lut_rename(Some("Other"), None, "global:film.cube", "Film", "/luts/film.cube", "/luts/portra.cube"),
            (None, None)
        );

        let sdr = crate::DisplayColorInfo::default();
        let (badge, tip) = format_display_color_status("Wayland sRGB", &sdr, false);
        assert_eq!(badge, "Wayland sRGB · SDR (1.0×)");
        assert!(tip.contains("Standard Dynamic Range"));

        let hdr = crate::DisplayColorInfo {
            is_hdr_capable: true,
            edr_headroom: 2.5,
            icc_profile_path: None,
        };
        let (ready_badge, ready_tip) = format_display_color_status("Display P3", &hdr, false);
        assert_eq!(ready_badge, "Display P3 · SDR (HDR 2.5× ready)");
        assert!(ready_tip.contains("SDR calibrated"));

        let (active_badge, active_tip) = format_display_color_status("Display P3", &hdr, true);
        assert_eq!(active_badge, "Display P3 · HDR 2.5×");
        assert!(active_tip.contains("HDR headroom 2.5× active"));
    }

    #[test]
    fn test_workspace_prefs_legacy_defaults_and_develop_helpers() {
        let legacy = WorkspacePreferences::from_json(r#"{"raw_only":true}"#).expect("legacy json");
        assert!(legacy.raw_only);
        assert!(legacy.auto_detect_memory_cards);
        assert!(legacy.last_active_album_per_scope.is_empty());
        assert!(legacy.last_active_smart_album_per_scope.is_empty());
        assert!(legacy.originals_only_per_folder.is_empty());

        let mut prefs = WorkspacePreferences::default();
        prefs.set_last_active_album("main", Some("Selects"));
        assert_eq!(prefs.last_active_album("main"), Some("Selects"));
        prefs.set_last_active_album("main", None);
        assert_eq!(prefs.last_active_album("main"), None);

        prefs.set_last_active_smart_album("main", Some("Five Stars"));
        assert_eq!(prefs.last_active_smart_album("main"), Some("Five Stars"));
        prefs.set_last_active_smart_album("main", Some(""));
        assert_eq!(prefs.last_active_smart_album("main"), None);

        assert!(prefs.is_originals_only("/session/a", true));
        prefs.set_originals_only("/session/a", false);
        assert!(!prefs.is_originals_only("/session/a", true));

        prefs.default_auto_distortion = true;
        prefs.default_auto_tca = false;
        prefs.default_auto_vignetting = true;
        prefs.set_default_look_lut(Some("Kodak 2383".to_string()), 0.65);
        let mut edits = firstproof_engine::EditSettings::default();
        prefs.apply_default_develop_preferences(&mut edits);
        assert!(edits.lens_correction_enabled);
        assert!(!edits.tca_correction_enabled);
        assert!(edits.vignetting_correction_enabled);
        assert_eq!(edits.lut_name.as_deref(), Some("Kodak 2383"));
        assert!((edits.lut_intensity - 0.65).abs() < 1e-6);
    }
}
