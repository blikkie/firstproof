//! Canonical Debug IPC state snapshot builder and edit-command router.
//!
//! Shared between macOS (`DebugIPCService.swift`) and Linux (`firstproof-linux/src/debug_ipc/`)
//! so both clients emit one JSON schema and route edit-mutating commands through
//! `firstproof_engine::command::DarkroomCommand`.

use firstproof_engine::catalog::CatalogSortOrder;
use firstproof_engine::command::{reset_workspace_category, DarkroomCommand};
use firstproof_engine::{EditSettings, EmulsionArchetype, EmulsionFormat, WorkspaceCategory};
use serde_json::{json, Value};

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugAlbumSummary {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub photo_count: u32,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugSmartAlbumSummary {
    pub id: i64,
    pub name: String,
    pub match_count: u32,
    pub rule_count: u32,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq)]
pub struct DebugLensSummary {
    pub model: String,
    pub distortion: Vec<f32>,
    pub has_distortion: bool,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugIndexingSummary {
    pub is_scanning: bool,
    pub completed: u32,
    pub total: u32,
    pub phase: String,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq)]
pub struct DebugStateSnapshotInput {
    pub selected_photo: Option<String>,
    pub is_raw: bool,
    pub canvas_mode: String,
    pub is_clipping_overlay_active: bool,
    pub is_histogram_visible: bool,
    pub current_scope: String,
    pub current_folder_path: Option<String>,
    pub is_external_volume: bool,
    pub active_album_id: Option<i64>,
    pub albums: Vec<DebugAlbumSummary>,
    pub active_smart_album_id: Option<i64>,
    pub smart_albums: Vec<DebugSmartAlbumSummary>,
    pub sort_order: CatalogSortOrder,
    pub camera_filter: Option<String>,
    pub rating_filter: Option<i32>,
    pub status_filter: Option<String>,
    pub raw_only_filter: bool,
    pub hide_derivative_clones: bool,
    pub total_photos: u32,
    pub filtered_photos: u32,
    pub selected_photo_paths_count: u32,
    pub is_bulk_selection_mode: bool,
    pub active_album_photo_order: Vec<String>,
    pub filtered_photo_paths_preview: Vec<String>,
    pub indexing: Option<DebugIndexingSummary>,
    pub edits: EditSettings,
    pub lens_coefficients: Option<DebugLensSummary>,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq)]
pub struct DebugEditCommandOutcome {
    pub edits: EditSettings,
    pub label: String,
    pub response_json: String,
    pub is_full_reset: bool,
}

pub fn sort_order_key(order: CatalogSortOrder) -> &'static str {
    match order {
        CatalogSortOrder::DateNewest => "dateNewest",
        CatalogSortOrder::DateOldest => "dateOldest",
        CatalogSortOrder::FileName => "fileName",
        CatalogSortOrder::RatingDescending => "ratingDescending",
        CatalogSortOrder::CustomSequence => "customSequence",
    }
}

pub fn sort_order_display_title(order: CatalogSortOrder) -> &'static str {
    match order {
        CatalogSortOrder::DateNewest => "Date Newest",
        CatalogSortOrder::DateOldest => "Date Oldest",
        CatalogSortOrder::FileName => "File Name",
        CatalogSortOrder::RatingDescending => "Rating",
        CatalogSortOrder::CustomSequence => "Custom Sequence",
    }
}

/// Computes canonical reasons blocking manual sequence reordering inside the active scope.
pub fn compute_reorder_block_reasons(
    active_album_id: Option<i64>,
    sort_order: CatalogSortOrder,
    camera_filter: Option<&str>,
    rating_filter: Option<i32>,
    status_filter: Option<&str>,
    raw_only_filter: bool,
) -> Vec<String> {
    let mut reasons = Vec::new();
    if active_album_id.is_none() {
        reasons.push("no_active_album".to_string());
    }
    if sort_order != CatalogSortOrder::CustomSequence {
        reasons.push(format!(
            "sort_order_not_custom_sequence:{}",
            sort_order_key(sort_order)
        ));
    }
    if let Some(cam) = camera_filter {
        reasons.push(format!("camera_filter_active:{cam}"));
    }
    if let Some(r) = rating_filter {
        reasons.push(format!("rating_filter_active:{r}"));
    }
    if let Some(s) = status_filter {
        reasons.push(format!("status_filter_active:{s}"));
    }
    if raw_only_filter {
        reasons.push("raw_only_filter_active".to_string());
    }
    reasons
}

fn album_to_json(a: &DebugAlbumSummary) -> Value {
    json!({
        "id": a.id,
        "name": a.name,
        "description": a.description,
        "photoCount": a.photo_count,
    })
}

fn smart_album_to_json(s: &DebugSmartAlbumSummary) -> Value {
    json!({
        "id": s.id,
        "name": s.name,
        "matchCount": s.match_count,
        "ruleCount": s.rule_count,
    })
}

/// Builds the canonical `stateSnapshot` JSON object shared by macOS and Linux Debug IPC.
pub fn build_debug_state_snapshot_value(input: &DebugStateSnapshotInput) -> Value {
    let active_album = input
        .active_album_id
        .and_then(|id| input.albums.iter().find(|a| a.id == id))
        .map(album_to_json);
    let active_smart_album = input
        .active_smart_album_id
        .and_then(|id| input.smart_albums.iter().find(|s| s.id == id))
        .map(smart_album_to_json);

    let block_reasons = compute_reorder_block_reasons(
        input.active_album_id,
        input.sort_order,
        input.camera_filter.as_deref(),
        input.rating_filter,
        input.status_filter.as_deref(),
        input.raw_only_filter,
    );
    let can_reorder = block_reasons.is_empty();
    let e = &input.edits;

    let mut map = serde_json::Map::new();
    map.insert("status".into(), json!("ok"));
    map.insert("selectedPhoto".into(), json!(input.selected_photo));
    map.insert("isRaw".into(), json!(input.is_raw));
    map.insert("canvasMode".into(), json!(input.canvas_mode));
    map.insert("lensCorrectionEnabled".into(), json!(e.lens_correction_enabled));
    map.insert("isClippingOverlayActive".into(), json!(input.is_clipping_overlay_active));
    map.insert("isHistogramVisible".into(), json!(input.is_histogram_visible));
    map.insert("emulsionArchetype".into(), json!(format!("{:?}", e.emulsion_archetype)));
    map.insert("emulsionFormat".into(), json!(format!("{:?}", e.emulsion_format)));
    map.insert("emulsionExposure".into(), json!(e.emulsion_exposure));
    map.insert("currentScope".into(), json!(input.current_scope));
    map.insert("currentFolderPath".into(), json!(input.current_folder_path));
    map.insert("isExternalVolume".into(), json!(input.is_external_volume));
    map.insert("activeAlbumId".into(), json!(input.active_album_id));
    map.insert("activeAlbum".into(), json!(active_album));
    map.insert(
        "albums".into(),
        Value::Array(input.albums.iter().map(album_to_json).collect()),
    );
    map.insert("activeSmartAlbumId".into(), json!(input.active_smart_album_id));
    map.insert("activeSmartAlbum".into(), json!(active_smart_album));
    map.insert(
        "smartAlbums".into(),
        Value::Array(input.smart_albums.iter().map(smart_album_to_json).collect()),
    );
    map.insert("sortOrder".into(), json!(sort_order_key(input.sort_order)));
    map.insert(
        "sortOrderDisplayTitle".into(),
        json!(sort_order_display_title(input.sort_order)),
    );
    map.insert("canReorderActiveAlbum".into(), json!(can_reorder));
    map.insert("reorderBlockReasons".into(), json!(block_reasons));
    map.insert(
        "filters".into(),
        json!({
            "cameraFilter": input.camera_filter,
            "ratingFilter": input.rating_filter,
            "statusFilter": input.status_filter,
            "rawOnlyFilter": input.raw_only_filter,
            "hideDerivativeClones": input.hide_derivative_clones,
        }),
    );
    map.insert(
        "catalogCounts".into(),
        json!({
            "totalPhotos": input.total_photos,
            "filteredPhotos": input.filtered_photos,
            "activeAlbumPhotoOrderCount": input.active_album_photo_order.len(),
            "selectedPhotoPathsCount": input.selected_photo_paths_count,
            "isBulkSelectionMode": input.is_bulk_selection_mode,
        }),
    );
    map.insert(
        "activeAlbumPhotoOrder".into(),
        json!(input.active_album_photo_order.iter().take(200).cloned().collect::<Vec<_>>()),
    );
    map.insert(
        "filteredPhotoPathsPreview".into(),
        json!(input.filtered_photo_paths_preview.iter().take(50).cloned().collect::<Vec<_>>()),
    );
    map.insert(
        "edits".into(),
        json!({
            "temperature": e.temperature,
            "tint": e.tint,
            "exposure": e.exposure,
            "contrast": e.contrast,
            "highlights": e.highlights,
            "shadows": e.shadows,
            "whites": e.whites,
            "blacks": e.blacks,
            "saturation": e.saturation,
            "vibrance": e.vibrance,
            "rotation": e.rotation,
            "crop": [e.crop_left, e.crop_top, e.crop_right, e.crop_bottom],
        }),
    );
    if let Some(ref idx) = input.indexing {
        map.insert(
            "indexing".into(),
            json!({
                "isScanning": idx.is_scanning,
                "completed": idx.completed,
                "total": idx.total,
                "phase": idx.phase,
            }),
        );
    }
    if let Some(ref lens) = input.lens_coefficients {
        map.insert(
            "lensCoefficients".into(),
            json!({
                "model": lens.model,
                "distortion": lens.distortion,
                "hasDistortion": lens.has_distortion,
            }),
        );
    }
    Value::Object(map)
}

/// Serializes [`build_debug_state_snapshot_value`] to a JSON string.
pub fn build_debug_state_snapshot_json(input: &DebugStateSnapshotInput) -> String {
    build_debug_state_snapshot_value(input).to_string()
}

fn clamp_emulsion_format(edits: &mut EditSettings) {
    if edits.emulsion_archetype == EmulsionArchetype::CambridgeDiffusion100
        && matches!(
            edits.emulsion_format,
            EmulsionFormat::Super8 | EmulsionFormat::Format16mm
        )
    {
        edits.emulsion_format = EmulsionFormat::Format35mm;
    }
}

/// Routes edit-mutating Debug IPC commands through [`DarkroomCommand::from_json`].
///
/// Returns `Ok(outcome)` for `set_exposure`, `set_temperature`, `set_tint`, `set_emulsion`,
/// `set_print_media`, `apply_edit_delta`, and `reset_workspace`.
pub fn apply_debug_edit_command_json(
    current_edits: &EditSettings,
    request_json: &str,
) -> Result<DebugEditCommandOutcome, String> {
    let cmd = DarkroomCommand::from_json(request_json)?;
    let mut next = current_edits.clone();
    let (label, response, is_full_reset) = match cmd {
        DarkroomCommand::SetExposure { ev } => {
            next.exposure = ev;
            ("IPC Exposure", json!({ "status": "ok", "exposure": ev }), false)
        }
        DarkroomCommand::SetTemperature { kelvin } => {
            next.temperature = kelvin as f32;
            ("IPC Temperature", json!({ "status": "ok", "temperature": kelvin }), false)
        }
        DarkroomCommand::SetTint { tint } => {
            next.tint = tint;
            ("IPC Tint", json!({ "status": "ok", "tint": tint }), false)
        }
        DarkroomCommand::SetEmulsion {
            archetype,
            format,
            exposure,
        } => {
            next.emulsion_archetype = archetype;
            if let Some(f) = format {
                next.emulsion_format = f;
            }
            if let Some(e) = exposure {
                next.emulsion_exposure = e;
            }
            clamp_emulsion_format(&mut next);
            ("IPC Emulsion", json!({ "status": "ok" }), false)
        }
        DarkroomCommand::SetPrintMedia {
            media,
            paper_grade,
            base_warmth,
            process_depth,
        } => {
            next.print_media = media;
            if let Some(g) = paper_grade {
                next.print_paper_grade = g;
            }
            if let Some(w) = base_warmth {
                next.print_base_warmth = w;
            }
            if let Some(d) = process_depth {
                next.print_process_depth = d;
            }
            ("IPC Print Media", json!({ "status": "ok" }), false)
        }
        DarkroomCommand::ApplyEditDelta { delta } => {
            delta.apply_to(&mut next);
            clamp_emulsion_format(&mut next);
            ("IPC Edit Delta", json!({ "status": "ok" }), false)
        }
        DarkroomCommand::ResetWorkspace { category } => {
            reset_workspace_category(&mut next, category);
            let reset_name = match category {
                Some(WorkspaceCategory::Light) => "light",
                Some(WorkspaceCategory::Color) => "color",
                Some(WorkspaceCategory::Detail) => "detail",
                Some(WorkspaceCategory::Emulsion) => "emulsion",
                None => "all",
            };
            (
                "IPC Reset",
                json!({ "status": "ok", "reset": reset_name }),
                category.is_none(),
            )
        }
        other => {
            return Err(format!("Command is not an edit command: {other:?}"));
        }
    };

    Ok(DebugEditCommandOutcome {
        edits: next,
        label: label.to_string(),
        response_json: response.to_string(),
        is_full_reset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use firstproof_engine::PrintMediaMode;

    #[test]
    fn snapshot_reports_reorder_blockers_and_albums() {
        let mut input = DebugStateSnapshotInput {
            selected_photo: Some("/a.dng".into()),
            is_raw: true,
            canvas_mode: "grid".into(),
            is_clipping_overlay_active: false,
            is_histogram_visible: true,
            current_scope: "main_library".into(),
            current_folder_path: Some("/lib".into()),
            is_external_volume: false,
            active_album_id: None,
            albums: vec![DebugAlbumSummary {
                id: 7,
                name: "Audit".into(),
                description: Some("Deck".into()),
                photo_count: 2,
            }],
            active_smart_album_id: None,
            smart_albums: vec![],
            sort_order: CatalogSortOrder::DateOldest,
            camera_filter: None,
            rating_filter: Some(3),
            status_filter: None,
            raw_only_filter: true,
            hide_derivative_clones: false,
            total_photos: 5,
            filtered_photos: 2,
            selected_photo_paths_count: 1,
            is_bulk_selection_mode: false,
            active_album_photo_order: vec![],
            filtered_photo_paths_preview: vec!["/a.dng".into()],
            indexing: None,
            edits: EditSettings::default(),
            lens_coefficients: None,
        };
        let blocked = build_debug_state_snapshot_value(&input);
        assert_eq!(blocked["canReorderActiveAlbum"], false);
        let reasons = blocked["reorderBlockReasons"].as_array().unwrap();
        assert!(reasons.iter().any(|v| v == "no_active_album"));
        assert!(reasons
            .iter()
            .any(|v| v == "sort_order_not_custom_sequence:dateOldest"));
        assert!(reasons.iter().any(|v| v == "rating_filter_active:3"));
        assert!(reasons.iter().any(|v| v == "raw_only_filter_active"));

        input.active_album_id = Some(7);
        input.sort_order = CatalogSortOrder::CustomSequence;
        input.rating_filter = None;
        input.raw_only_filter = false;
        let ready = build_debug_state_snapshot_value(&input);
        assert_eq!(ready["canReorderActiveAlbum"], true);
        assert_eq!(ready["activeAlbum"]["name"], "Audit");
        assert_eq!(ready["sortOrderDisplayTitle"], "Custom Sequence");
    }

    #[test]
    fn edit_command_router_handles_print_media_emulsion_clamping_and_reset() {
        let base = EditSettings::default();
        let pm = apply_debug_edit_command_json(
            &base,
            r#"{"command":"set_print_media","media":"SilverDyeBleach","print_paper_grade":2.0}"#,
        )
        .unwrap();
        assert_eq!(pm.edits.print_media, PrintMediaMode::SilverDyeBleach);
        assert_eq!(pm.edits.print_paper_grade, 2.0);
        assert!(!pm.is_full_reset);

        let em = apply_debug_edit_command_json(
            &base,
            r#"{"command":"set_emulsion","archetype":7,"format":3}"#,
        )
        .unwrap();
        assert_eq!(
            em.edits.emulsion_archetype,
            EmulsionArchetype::CambridgeDiffusion100
        );
        assert_eq!(em.edits.emulsion_format, EmulsionFormat::Format35mm);

        let reset = apply_debug_edit_command_json(&pm.edits, r#"{"command":"reset_workspace"}"#)
            .unwrap();
        assert!(reset.is_full_reset);
        assert_eq!(reset.edits, EditSettings::default());
        assert!(reset.response_json.contains("\"reset\":\"all\""));
    }
}
