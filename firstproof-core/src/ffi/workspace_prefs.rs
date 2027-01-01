use firstproof_app_core::WorkspacePreferences;
use firstproof_engine::EditSettings;

#[uniffi::export]
pub fn default_workspace_preferences() -> WorkspacePreferences {
    WorkspacePreferences::default()
}

#[uniffi::export]
pub fn decode_workspace_preferences_json(json: String) -> Option<WorkspacePreferences> {
    WorkspacePreferences::from_json(&json)
}

#[uniffi::export]
pub fn encode_workspace_preferences_json(prefs: WorkspacePreferences) -> String {
    prefs
        .to_json_pretty()
        .expect("WorkspacePreferences serialization must succeed")
}

#[uniffi::export]
pub fn clamp_workspace_grid_tile_size(size: f64) -> f64 {
    let mut prefs = WorkspacePreferences::default();
    prefs.set_grid_tile_size(size);
    prefs.grid_tile_size
}

#[uniffi::export]
pub fn workspace_prefs_apply_default_develop(
    prefs: WorkspacePreferences,
    mut edits: EditSettings,
) -> EditSettings {
    prefs.apply_default_develop_preferences(&mut edits);
    edits
}

#[uniffi::export]
pub fn workspace_prefs_set_last_active_album(
    mut prefs: WorkspacePreferences,
    scope_key: String,
    album_name: Option<String>,
) -> WorkspacePreferences {
    prefs.set_last_active_album(&scope_key, album_name.as_deref());
    prefs
}

#[uniffi::export]
pub fn workspace_prefs_set_last_active_smart_album(
    mut prefs: WorkspacePreferences,
    scope_key: String,
    smart_album_name: Option<String>,
) -> WorkspacePreferences {
    prefs.set_last_active_smart_album(&scope_key, smart_album_name.as_deref());
    prefs
}

#[uniffi::export]
pub fn workspace_prefs_set_originals_only(
    mut prefs: WorkspacePreferences,
    folder_path: String,
    value: bool,
) -> WorkspacePreferences {
    prefs.set_originals_only(&folder_path, value);
    prefs
}

#[uniffi::export]
pub fn workspace_prefs_is_originals_only(
    prefs: WorkspacePreferences,
    folder_path: String,
    fallback: bool,
) -> bool {
    prefs.is_originals_only(&folder_path, fallback)
}

#[uniffi::export]
pub fn workspace_prefs_set_default_look_lut(
    mut prefs: WorkspacePreferences,
    name: Option<String>,
    intensity: f32,
) -> WorkspacePreferences {
    prefs.set_default_look_lut(name, intensity);
    prefs
}

#[uniffi::export]
pub fn workspace_prefs_set_default_proof(
    mut prefs: WorkspacePreferences,
    profile_id: String,
    intent: String,
) -> WorkspacePreferences {
    prefs.set_default_proof(profile_id, intent);
    prefs
}
