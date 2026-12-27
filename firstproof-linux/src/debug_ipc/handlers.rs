use std::path::PathBuf;

use firstproof_app_core::{AppEffect, LibraryScope, WorkspaceScope};
use firstproof_engine::catalog::CatalogSortOrder;
use firstproof_engine::{compute_ev_histogram_from_f16_buffer, EditSettings};
use serde_json::{json, Value};

use super::params::{
    apply_edit_delta, apply_emulsion_params, apply_print_media_params, apply_reset_category,
    finite_f32,
};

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

/// Produces the JSON state snapshot matching `DebugIPCService.swift`'s `stateSnapshot(for:)`.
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

    let (active_album, active_album_id, active_smart_album, active_smart_id) =
        match state.library.scope() {
            LibraryScope::ManualAlbum { name } => {
                let rec = state.albums.iter().find(|a| a.name == *name);
                let id = rec.map(|a| a.id);
                let obj = rec.map(|a| {
                    json!({
                        "id": a.id,
                        "name": a.name,
                        "description": a.description,
                        "photoCount": a.photo_count,
                    })
                });
                (obj, id, None, None)
            }
            LibraryScope::SmartAlbum { id, name, query } => {
                let rec = state.smart_albums.iter().find(|s| s.id == *id);
                let obj = json!({
                    "id": id,
                    "name": name,
                    "matchCount": rec.map(|s| s.match_count).unwrap_or(0),
                    "ruleCount": query.rules.len(),
                });
                (None, None, Some(obj), Some(*id))
            }
            _ => (None, None, None, None),
        };

    let sort_order = state.library.sort_order();
    let sort_key = match sort_order {
        CatalogSortOrder::DateNewest => "dateNewest",
        CatalogSortOrder::DateOldest => "dateOldest",
        CatalogSortOrder::FileName => "fileName",
        CatalogSortOrder::RatingDescending => "ratingDescending",
        CatalogSortOrder::CustomSequence => "customSequence",
    };

    let filter = state.library.filter();
    let camera_filter = match state.library.scope() {
        LibraryScope::Camera { camera_name } => Some(camera_name.clone()),
        _ => None,
    };
    let rating_filter = (filter.min_rating > 0).then_some(filter.min_rating);
    let mut block_reasons: Vec<String> = Vec::new();
    if active_album_id.is_none() {
        block_reasons.push("no_active_album".to_string());
    }
    if sort_order != CatalogSortOrder::CustomSequence {
        block_reasons.push(format!("sort_order_not_custom_sequence:{sort_key}"));
    }
    if let Some(ref cam) = camera_filter {
        block_reasons.push(format!("camera_filter_active:{cam}"));
    }
    if let Some(r) = rating_filter {
        block_reasons.push(format!("rating_filter_active:{r}"));
    }
    if let Some(ref s) = filter.status_filter {
        block_reasons.push(format!("status_filter_active:{s}"));
    }
    if filter.raw_only {
        block_reasons.push("raw_only_filter_active".to_string());
    }
    let can_reorder = block_reasons.is_empty();

    let albums_json: Vec<Value> = state
        .albums
        .iter()
        .map(|a| {
            json!({
                "id": a.id,
                "name": a.name,
                "description": a.description,
                "photoCount": a.photo_count,
            })
        })
        .collect();
    let smart_albums_json: Vec<Value> = state
        .smart_albums
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "name": s.name,
                "matchCount": s.match_count,
                "ruleCount": s.query.rules.len(),
            })
        })
        .collect();

    let e = &state.session.edits;
    let visible = state.library.visible_paths();
    let mut snap = json!({
        "status": "ok",
        "selectedPhoto": selected_photo,
        "isRaw": is_raw,
        "canvasMode": canvas_mode,
        "lensCorrectionEnabled": e.lens_correction_enabled,
        "isClippingOverlayActive": state.clipping_overlay_active,
        "isHistogramVisible": true,
        "emulsionArchetype": format!("{:?}", e.emulsion_archetype),
        "emulsionFormat": format!("{:?}", e.emulsion_format),
        "emulsionExposure": e.emulsion_exposure,
        "currentScope": current_scope,
        "currentFolderPath": state.folder_root.as_ref().map(|p| p.to_string_lossy().to_string()),
        "isExternalVolume": false,
        "activeAlbumId": active_album_id,
        "activeAlbum": active_album,
        "albums": albums_json,
        "activeSmartAlbumId": active_smart_id,
        "activeSmartAlbum": active_smart_album,
        "smartAlbums": smart_albums_json,
        "sortOrder": sort_key,
        "canReorderActiveAlbum": can_reorder,
        "reorderBlockReasons": block_reasons,
        "filters": {
            "cameraFilter": camera_filter,
            "ratingFilter": rating_filter,
            "statusFilter": filter.status_filter,
            "rawOnlyFilter": filter.raw_only,
            "hideDerivativeClones": filter.hide_derivatives,
        },
        "catalogCounts": {
            "totalPhotos": state.library.sidebar_counts().total,
            "filteredPhotos": visible.len(),
            "selectedPhotoPathsCount": state.library.selected_paths().len(),
            "isBulkSelectionMode": state.library.is_bulk_selection_mode(),
        },
        "filteredPhotoPathsPreview": visible.iter().take(50).cloned().collect::<Vec<_>>(),
        "edits": {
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
        }
    });

    if let Some(lens) = state.active_photo.as_ref().and_then(|p| p.lens_coefficients.as_ref()) {
        snap["lensCoefficients"] = json!({
            "model": lens.distortion_model,
            "distortion": lens.distortion,
            "hasDistortion": lens.has_distortion,
        });
    }
    snap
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
        "set_exposure" => match finite_f32(params.get("ev").or_else(|| params.get("exposure"))) {
            Some(ev) => {
                let mut next = state.session.edits.clone();
                next.exposure = ev;
                let eff = state.session.commit_edits("IPC Exposure", next);
                (json!({ "status": "ok", "exposure": ev }), IpcCommandOutcome::RefreshDevelop(eff))
            }
            None => (json!({ "status": "error", "message": "Missing or invalid 'ev'" }), IpcCommandOutcome::None),
        },
        "set_temperature" => {
            match finite_f32(params.get("kelvin").or_else(|| params.get("temperature"))) {
                Some(k) => {
                    let mut next = state.session.edits.clone();
                    next.temperature = k;
                    let eff = state.session.commit_edits("IPC Temperature", next);
                    (json!({ "status": "ok", "temperature": k }), IpcCommandOutcome::RefreshDevelop(eff))
                }
                None => (json!({ "status": "error", "message": "Missing or invalid 'kelvin'" }), IpcCommandOutcome::None),
            }
        }
        "set_tint" => match finite_f32(params.get("tint")) {
            Some(t) => {
                let mut next = state.session.edits.clone();
                next.tint = t;
                let eff = state.session.commit_edits("IPC Tint", next);
                (json!({ "status": "ok", "tint": t }), IpcCommandOutcome::RefreshDevelop(eff))
            }
            None => (json!({ "status": "error", "message": "Missing or invalid 'tint'" }), IpcCommandOutcome::None),
        },
        "set_tone_profile" => (
            json!({ "status": "ok", "toneProfile": "none" }),
            IpcCommandOutcome::None,
        ),
        "set_emulsion" => {
            let mut next = state.session.edits.clone();
            apply_emulsion_params(&mut next, params);
            let eff = state.session.commit_edits("IPC Emulsion", next);
            (json!({ "status": "ok" }), IpcCommandOutcome::RefreshDevelop(eff))
        }
        "set_print_media" => {
            let mut next = state.session.edits.clone();
            apply_print_media_params(&mut next, params);
            let eff = state.session.commit_edits("IPC Print Media", next);
            (json!({ "status": "ok" }), IpcCommandOutcome::RefreshDevelop(eff))
        }
        "apply_edit_delta" => {
            let delta = params.get("delta").unwrap_or(params);
            let mut next = state.session.edits.clone();
            apply_edit_delta(&mut next, delta);
            let eff = state.session.commit_edits("IPC Edit Delta", next);
            (json!({ "status": "ok" }), IpcCommandOutcome::RefreshDevelop(eff))
        }
        "reset_workspace" => {
            let cat = params.get("category").and_then(Value::as_str);
            let mut next = state.session.edits.clone();
            apply_reset_category(&mut next, cat);
            let eff = state.session.commit_edits("IPC Reset", next);
            (
                json!({ "status": "ok", "reset": cat.unwrap_or("all") }),
                IpcCommandOutcome::RefreshDevelop(eff),
            )
        }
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
