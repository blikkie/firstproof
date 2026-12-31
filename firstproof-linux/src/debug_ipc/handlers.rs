use std::path::PathBuf;

use firstproof_app_core::{
    apply_debug_edit_command_json, build_debug_state_snapshot_value, AppEffect, DebugAlbumSummary,
    DebugLensSummary, DebugSmartAlbumSummary, DebugStateSnapshotInput, LibraryScope,
    WorkspaceScope,
};
use firstproof_engine::{compute_ev_histogram_from_f16_buffer, EditSettings};
use serde_json::{json, Value};

use crate::io::LoadedPhoto;
use crate::state::{DarkroomAppState, ViewMode};
use crate::thumbnails::render_thumbnail_from_loaded_photo;

/// Optional UI side-effect requested by a pure Debug IPC command handler.
#[derive(Clone, Debug)]
pub enum IpcCommandOutcome {
    None,
    RefreshDevelop(Vec<AppEffect>),
    SwitchMode(ViewMode),
    OpenPhoto(PathBuf),
    InspectGridScroll,
    SetGridScope(LibraryScope),
    ScrollGridTo {
        index: Option<u32>,
        y: Option<f64>,
    },
    CaptureCanvasBg {
        photo: LoadedPhoto,
        edits: EditSettings,
        out_path: String,
    },
    SampleViewportBg {
        photo: LoadedPhoto,
        edits: EditSettings,
        points: Vec<Value>,
    },
}

/// Produces the canonical JSON state snapshot shared with macOS `DebugIPCService.swift`.
pub fn state_snapshot_json(state: &DarkroomAppState) -> Value {
    let selected_photo = state
        .active_photo
        .as_ref()
        .map(|p| p.path.to_string_lossy().to_string())
        .or_else(|| state.library.active_path().map(str::to_string));

    let is_raw = state
        .active_photo
        .as_ref()
        .map(|p| p.is_linear_raw)
        .or_else(|| {
            selected_photo
                .as_deref()
                .and_then(|p| state.library.get_item(p))
                .map(|i| i.is_raw)
        })
        .unwrap_or(false);

    let canvas_mode = match state.view_mode {
        ViewMode::Grid => "grid",
        ViewMode::Detail => "detail",
        ViewMode::Empty => "empty",
    };

    let current_scope = match state.workspace_scope {
        WorkspaceScope::MainLibrary => "main_library",
        WorkspaceScope::Session { .. } => "session",
    };

    let (active_album_id, active_smart_album_id) = match state.library.scope() {
        LibraryScope::ManualAlbum { name } => (
            state.albums.iter().find(|a| a.name == *name).map(|a| a.id),
            None,
        ),
        LibraryScope::SmartAlbum { id, .. } => (None, Some(*id)),
        _ => (None, None),
    };

    let filter = state.library.filter();
    let camera_filter = match state.library.scope() {
        LibraryScope::Camera { camera_name } => Some(camera_name.clone()),
        _ => None,
    };
    let visible = state.library.visible_paths();
    let input = DebugStateSnapshotInput {
        selected_photo,
        is_raw,
        canvas_mode: canvas_mode.to_string(),
        is_clipping_overlay_active: state.clipping_overlay_active,
        is_histogram_visible: true,
        current_scope: current_scope.to_string(),
        current_folder_path: state
            .folder_root
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        is_external_volume: false,
        active_album_id,
        albums: state
            .albums
            .iter()
            .map(|a| DebugAlbumSummary {
                id: a.id,
                name: a.name.clone(),
                description: a.description.clone(),
                photo_count: a.photo_count,
            })
            .collect(),
        active_smart_album_id,
        smart_albums: state
            .smart_albums
            .iter()
            .map(|s| DebugSmartAlbumSummary {
                id: s.id,
                name: s.name.clone(),
                match_count: s.match_count,
                rule_count: s.query.rules.len() as u32,
            })
            .collect(),
        sort_order: state.library.sort_order(),
        camera_filter,
        rating_filter: (filter.min_rating > 0).then_some(filter.min_rating),
        status_filter: filter.status_filter.clone(),
        raw_only_filter: filter.raw_only,
        hide_derivative_clones: filter.hide_derivatives,
        total_photos: state.library.sidebar_counts().total,
        filtered_photos: visible.len() as u32,
        selected_photo_paths_count: state.library.selected_paths().len() as u32,
        is_bulk_selection_mode: state.library.is_bulk_selection_mode(),
        active_album_photo_order: Vec::new(),
        filtered_photo_paths_preview: visible.iter().take(50).cloned().collect(),
        indexing: None,
        edits: state.session.edits.clone(),
        lens_coefficients: state
            .active_photo
            .as_ref()
            .and_then(|p| p.lens_coefficients.as_ref())
            .map(|lens| DebugLensSummary {
                model: lens.distortion_model.clone(),
                distortion: lens.distortion.clone(),
                has_distortion: lens.has_distortion,
            }),
    };
    build_debug_state_snapshot_value(&input)
}

/// Executes a parsed Debug IPC JSON command against `DarkroomAppState` without touching GTK.
pub fn handle_ipc_command(state: &mut DarkroomAppState, payload: &Value) -> (String, IpcCommandOutcome) {
    let method = payload
        .get("command")
        .or_else(|| payload.get("method"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let params = payload.get("params").unwrap_or(payload);

    let (resp, outcome) = match method {
        "get_state" => (state_snapshot_json(state), IpcCommandOutcome::None),
        "open_detail_view" | "select_photo" => {
            if let Some(path) = params
                .get("photo_path")
                .or_else(|| params.get("path"))
                .and_then(Value::as_str)
            {
                if state.library.select_single(path) {
                    (
                        json!({ "status": "ok", "selectedPhoto": path, "canvasMode": "detail" }),
                        IpcCommandOutcome::OpenPhoto(PathBuf::from(path)),
                    )
                } else {
                    (
                        json!({ "status": "error", "message": "Could not locate photo in active library" }),
                        IpcCommandOutcome::None,
                    )
                }
            } else {
                let selected = state
                    .active_photo
                    .as_ref()
                    .map(|p| p.path.to_string_lossy().to_string())
                    .unwrap_or_default();
                (
                    json!({ "status": "ok", "selectedPhoto": selected, "canvasMode": "detail" }),
                    IpcCommandOutcome::SwitchMode(ViewMode::Detail),
                )
            }
        }
        "set_canvas_mode" => match params.get("mode").and_then(Value::as_str) {
            Some("grid") => (
                json!({ "status": "ok", "canvasMode": "grid" }),
                IpcCommandOutcome::SwitchMode(ViewMode::Grid),
            ),
            Some("detail") | None => (
                json!({ "status": "ok", "canvasMode": "detail" }),
                IpcCommandOutcome::SwitchMode(ViewMode::Detail),
            ),
            Some(other) => (
                json!({ "status": "error", "message": format!("Invalid canvas mode: {other}") }),
                IpcCommandOutcome::None,
            ),
        },
        "capture_canvas" => {
            let out_path = params
                .get("output_path")
                .and_then(Value::as_str)
                .unwrap_or("/tmp/firstproof_viewport.png")
                .to_string();
            match state.active_photo.as_ref() {
                Some(photo) => (
                    Value::Null,
                    IpcCommandOutcome::CaptureCanvasBg {
                        photo: photo.clone(),
                        edits: state.session.edits.clone(),
                        out_path,
                    },
                ),
                None => (
                    json!({ "status": "error", "message": "No active photo loaded" }),
                    IpcCommandOutcome::None,
                ),
            }
        }
        "sample_viewport" | "sample_pixel" => {
            let pts = params
                .get("points")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            match state.active_photo.as_ref() {
                Some(photo) => (
                    Value::Null,
                    IpcCommandOutcome::SampleViewportBg {
                        photo: photo.clone(),
                        edits: state.session.edits.clone(),
                        points: pts,
                    },
                ),
                None => (
                    json!({ "status": "ok", "samples": [] }),
                    IpcCommandOutcome::None,
                ),
            }
        }
        "set_exposure"
        | "set_temperature"
        | "set_tint"
        | "set_emulsion"
        | "set_print_media"
        | "apply_edit_delta"
        | "reset_workspace" => match apply_debug_edit_command_json(&state.session.edits, &payload.to_string()) {
            Ok(outcome) => {
                let mut next = outcome.edits;
                if outcome.is_full_reset {
                    next.temperature = state.session.as_shot_temperature;
                    next.tint = state.session.as_shot_tint;
                }
                let eff = state.session.commit_edits(&outcome.label, next);
                let parsed = serde_json::from_str::<Value>(&outcome.response_json)
                    .unwrap_or_else(|_| json!({ "status": "ok" }));
                (parsed, IpcCommandOutcome::RefreshDevelop(eff))
            }
            Err(msg) => (
                json!({ "status": "error", "message": msg }),
                IpcCommandOutcome::None,
            ),
        },
        "set_tone_profile" => (
            json!({ "status": "ok", "toneProfile": "none" }),
            IpcCommandOutcome::None,
        ),
        "inspect_metadata" => {
            let path = params
                .get("photo_path")
                .or_else(|| params.get("path"))
                .and_then(Value::as_str);
            (inspect_metadata_json(state, path), IpcCommandOutcome::None)
        }
        "toggle_clipping_overlay" => {
            state.clipping_overlay_active = !state.clipping_overlay_active;
            (
                json!({ "status": "ok", "isClippingOverlayActive": state.clipping_overlay_active }),
                IpcCommandOutcome::RefreshDevelop(Vec::new()),
            )
        }
        "set_clipping_overlay" => {
            let active = params
                .get("active")
                .or_else(|| params.get("enabled"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            state.clipping_overlay_active = active;
            (
                json!({ "status": "ok", "isClippingOverlayActive": active }),
                IpcCommandOutcome::RefreshDevelop(Vec::new()),
            )
        }
        "get_histogram" => (histogram_json(state), IpcCommandOutcome::None),
        "get_grid_scroll" => (Value::Null, IpcCommandOutcome::InspectGridScroll),
        "set_grid_scope" => match params.get("scope").and_then(Value::as_str) {
            Some("all") => (
                json!({ "status": "ok", "scope": "all" }),
                IpcCommandOutcome::SetGridScope(LibraryScope::AllPhotos),
            ),
            Some(s) if s.starts_with("album:") => {
                let name = s["album:".len()..].to_string();
                (
                    json!({ "status": "ok", "scope": s }),
                    IpcCommandOutcome::SetGridScope(LibraryScope::ManualAlbum { name }),
                )
            }
            Some(s) if s.starts_with("smart:") => {
                let id_str = &s["smart:".len()..];
                match id_str.parse::<i64>().ok().and_then(|id| {
                    crate::catalog::builtin_smart_albums()
                        .into_iter()
                        .chain(state.smart_albums.iter().cloned())
                        .find(|a| a.id == id)
                }) {
                    Some(sa) => (
                        json!({ "status": "ok", "scope": s }),
                        IpcCommandOutcome::SetGridScope(LibraryScope::SmartAlbum {
                            id: sa.id,
                            name: sa.name,
                            query: sa.query,
                        }),
                    ),
                    None => (
                        json!({ "status": "error", "message": format!("Unknown smart album scope: {s}") }),
                        IpcCommandOutcome::None,
                    ),
                }
            }
            Some(other) => (
                json!({ "status": "error", "message": format!("Invalid grid scope: {other}") }),
                IpcCommandOutcome::None,
            ),
            None => (
                json!({ "status": "error", "message": "Missing 'scope'" }),
                IpcCommandOutcome::None,
            ),
        },
        "scroll_grid_to" => {
            let index = params.get("index").and_then(Value::as_u64).map(|i| i as u32);
            let y = params.get("y").and_then(Value::as_f64).filter(|v| v.is_finite());
            if index.is_none() && y.is_none() {
                (
                    json!({ "status": "error", "message": "Missing 'index' or 'y'" }),
                    IpcCommandOutcome::None,
                )
            } else {
                (Value::Null, IpcCommandOutcome::ScrollGridTo { index, y })
            }
        }
        _ => (
            json!({ "status": "error", "message": format!("Unknown command or method: {method}") }),
            IpcCommandOutcome::None,
        ),
    };

    (format!("{resp}\n"), outcome)
}

/// Renders `photo` with `edits` into a PNG file at `out_path` (safe to run on a worker thread).
pub fn capture_canvas_from_photo(photo: &LoadedPhoto, edits: &EditSettings, out_path: &str) -> Value {
    let rendered = render_thumbnail_from_loaded_photo(photo, edits, 1600);
    let Some(img) = image::RgbaImage::from_raw(rendered.width, rendered.height, rendered.rgba8) else {
        return json!({ "status": "error", "message": "Failed constructing rendered buffer" });
    };
    match img.save_with_format(out_path, image::ImageFormat::Png) {
        Ok(()) => json!({
            "status": "ok",
            "output_path": out_path,
            "width": rendered.width,
            "height": rendered.height,
        }),
        Err(err) => json!({ "status": "error", "message": format!("Failed writing PNG: {err}") }),
    }
}

/// Samples normalized `[u, v]` points from a rendered view of `photo` (safe to run on a worker thread).
pub fn sample_viewport_from_photo(photo: &LoadedPhoto, edits: &EditSettings, points: &[Value]) -> Value {
    let rendered = render_thumbnail_from_loaded_photo(photo, edits, 1024);
    let w = rendered.width as usize;
    let h = rendered.height as usize;
    let mut samples = Vec::new();
    if w > 0 && h > 0 {
        for pt in points {
            let Some(arr) = pt.as_array() else { continue };
            if arr.len() < 2 {
                continue;
            }
            let (Some(u), Some(v)) = (arr[0].as_f64(), arr[1].as_f64()) else {
                continue;
            };
            let px = ((w as f64) * u).floor().clamp(0.0, (w - 1) as f64) as usize;
            let py = ((h as f64) * v).floor().clamp(0.0, (h - 1) as f64) as usize;
            let offset = (py * w + px) * 4;
            if offset + 4 <= rendered.rgba8.len() {
                let r = rendered.rgba8[offset] as u32;
                let g = rendered.rgba8[offset + 1] as u32;
                let b = rendered.rgba8[offset + 2] as u32;
                let gr = if r > 0 { g as f64 / r as f64 } else { 0.0 };
                samples.push(json!({
                    "uv": [u, v],
                    "rgb": [r, g, b],
                    "green_red_ratio": gr,
                }));
            }
        }
    }
    json!({ "status": "ok", "samples": samples })
}

fn histogram_json(state: &DarkroomAppState) -> Value {
    let mut out = json!({
        "status": "ok",
        "isHistogramVisible": true,
        "isClippingOverlayActive": state.clipping_overlay_active,
    });
    if let Some(ref photo) = state.active_photo {
        let (pw, ph, ref bytes) = photo.histogram_f16;
        let e = &state.session.edits;
        let (vk1, vk2, vk3) = photo
            .lens_coefficients
            .as_ref()
            .filter(|c| c.has_vignetting && c.vignetting.len() >= 3)
            .map(|c| (c.vignetting[0], c.vignetting[1], c.vignetting[2]))
            .unwrap_or((0.0, 0.0, 0.0));
        if let Some(hist) = compute_ev_histogram_from_f16_buffer(
            pw,
            ph,
            bytes,
            e.exposure,
            e.contrast,
            e.highlights,
            e.shadows,
            e.whites,
            e.blacks,
            e.crop_left,
            e.crop_top,
            e.crop_right,
            e.crop_bottom,
            e.lens_correction_enabled,
            e.tca_correction_enabled,
            e.vignetting_correction_enabled,
            vk1,
            vk2,
            vk3,
        ) {
            out["evMin"] = json!(hist.ev_min);
            out["evMax"] = json!(hist.ev_max);
            out["numBins"] = json!(hist.num_bins);
            out["shadowClipPercent"] = json!(hist.shadow_clip_percent);
            out["sensorClipPercent"] = json!(hist.sensor_clip_percent);
            out["displayRolloffPercent"] = json!(hist.display_rolloff_percent);
            out["binsLuminance"] = json!(hist.bins_luminance);
            return out;
        }
    }
    out["message"] = json!("No histogram computed yet");
    out
}

fn inspect_metadata_json(state: &DarkroomAppState, path: Option<&str>) -> Value {
    let resolved = path.map(str::to_string).or_else(|| {
        state
            .active_photo
            .as_ref()
            .map(|p| p.path.to_string_lossy().to_string())
    });
    let mut out = json!({ "status": "ok" });
    if let Some(ref p) = resolved {
        out["photo_path"] = json!(p);
        if let Some(ref photo) = state.active_photo {
            if photo.path.to_string_lossy() == *p {
                out["camera_make"] = json!(photo.exif.camera_make);
                out["camera_model"] = json!(photo.exif.camera_model);
                out["lens_model"] = json!(photo.exif.lens_model);
                out["iso"] = json!(photo.exif.iso);
                out["aperture"] = json!(photo.exif.aperture);
                out["shutter_speed"] = json!(photo.exif.shutter_speed);
                out["focal_length"] = json!(photo.exif.focal_length);
            }
        }
    }
    out
}
