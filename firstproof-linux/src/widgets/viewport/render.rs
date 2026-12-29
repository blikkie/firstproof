use firstproof_app_core::{effective_display_dimensions, ViewportController, ViewportTool};
use firstproof_engine::ShaderUniformsRaw;
use firstproof_renderer::{RenderGeometry, SurfaceColorMode};

use crate::io::PhotoPixels;
use crate::state::DarkroomAppState;

/// Computes physical backing pixel dimensions for the viewport, returning `None` while the
/// widget is still unallocated (`<= 1px`) so we never render a `1x1` flat-color placeholder.
pub(super) fn compute_physical_size(
    logical_w: i32,
    logical_h: i32,
    surface_scale: f64,
) -> Option<(u32, u32)> {
    if logical_w <= 1 || logical_h <= 1 {
        return None;
    }
    let scale = surface_scale.clamp(1.0, 8.0);
    let phys_w = (logical_w as f64 * scale).round().max(1.0) as u32;
    let phys_h = (logical_h as f64 * scale).round().max(1.0) as u32;
    Some((phys_w, phys_h))
}

/// Per-frame GPU arguments prepared while borrowing [`DarkroomAppState`].
pub(super) struct PreparedFrame {
    pub uniforms: ShaderUniformsRaw,
    pub geom: RenderGeometry,
    pub color_mode: SurfaceColorMode,
}

/// Uploads dirty photo pixels, tone curves, creative 3D LUTs, and display/soft-proof LUTs
/// into the active [`ActiveViewportRenderer`] and returns packed uniforms + geometry.
pub(super) fn prepare_frame_and_uniforms(
    st: &mut DarkroomAppState,
    logical_w: f64,
    logical_h: f64,
) -> Option<PreparedFrame> {
    st.renderer.as_ref()?;

    if st.pending_gpu_upload {
        let upload_ok = if let Some(photo) = st.active_photo.as_ref() {
            let pixels = photo.pixels.clone();
            let w = photo.width;
            let h = photo.height;
            if let Some(ref mut r) = st.renderer {
                let res = match &*pixels {
                    PhotoPixels::RawF16(buf) => r.upload_raw_f16(w, h, buf),
                    PhotoPixels::RasterRgba8(buf) => r.upload_rgba8(w, h, buf),
                };
                if let Err(err) = res {
                    eprintln!("firstproof-linux: GPU photo upload error: {err}");
                    false
                } else {
                    true
                }
            } else {
                false
            }
        } else {
            false
        };
        if upload_ok {
            st.pending_gpu_upload = false;
            st.last_uploaded_curves = None;
        }
    }

    let needs_curves = st
        .last_uploaded_curves
        .as_ref()
        .is_none_or(|prev| prev.curves != st.session.edits.curves);
    if needs_curves {
        let edits_snapshot = st.session.edits.clone();
        if let Some(ref mut r) = st.renderer {
            if let Err(err) = r.upload_tone_curves(&edits_snapshot) {
                eprintln!("firstproof-linux: tone curve upload error: {err}");
            }
        }
        st.last_uploaded_curves = Some(edits_snapshot);
    }

    let target_lut = st.session.edits.lut_name.clone();
    let cached_name = st.last_uploaded_lut.as_ref().map(|(n, _)| n.as_str());
    if cached_name != target_lut.as_deref() {
        let uploaded_size = if let Some(ref mut r) = st.renderer {
            match target_lut.as_deref() {
                Some(name) if !name.is_empty() => {
                    if let Ok(cube) = firstproof_core::lut::load_global_or_cube_lut(name) {
                        if let Err(err) = r.upload_lut3d(cube.size as u32, &cube.data) {
                            eprintln!("firstproof-linux: 3D LUT upload error: {err}");
                            0.0
                        } else {
                            cube.size as f32
                        }
                    } else {
                        let _ = r.clear_lut3d();
                        0.0
                    }
                }
                _ => {
                    let _ = r.clear_lut3d();
                    0.0
                }
            }
        } else {
            0.0
        };
        st.last_uploaded_lut = target_lut.map(|name| (name, uploaded_size));
    }
    let lut_size = st
        .last_uploaded_lut
        .as_ref()
        .map(|(_, sz)| *sz)
        .unwrap_or(0.0);

    let (img_w, img_h) = match &st.active_photo {
        Some(p) => (p.width.max(1) as f64, p.height.max(1) as f64),
        None => (1.0, 1.0),
    };
    let is_linear_raw = st.active_photo.as_ref().is_some_and(|p| p.is_linear_raw);
    let rot = st.session.edits.rotation;
    let is_crop_active = st.viewport.tool == ViewportTool::Crop;
    let (fit_img_w, fit_img_h) = effective_display_dimensions(
        img_w,
        img_h,
        &st.session.edits,
        is_crop_active,
        st.session.is_showing_original,
    );
    let fit =
        ViewportController::compute_image_rect(logical_w, logical_h, fit_img_w, fit_img_h, rot);
    let zoom_scale = st.viewport.camera.zoom_scale as f32;
    let pan_offset = [
        (2.0 * st.viewport.camera.pan_x / logical_w) as f32,
        -(2.0 * st.viewport.camera.pan_y / logical_h) as f32,
    ];
    let geom = RenderGeometry {
        fit_scale: [(fit.width / logical_w) as f32, (fit.height / logical_h) as f32],
        zoom_scale,
        pan_offset,
        flip: [
            if st.session.edits.flip_horizontal { 1.0 } else { 0.0 },
            if st.session.edits.flip_vertical { 1.0 } else { 0.0 },
        ],
        rotation_deg: rot.rem_euclid(360),
    };

    let lens_coeffs = st
        .active_photo
        .as_ref()
        .and_then(|p| p.lens_coefficients.as_ref());
    let mut uniforms = st.session.pack_uniforms(
        (img_w / img_h) as f32,
        is_linear_raw,
        is_crop_active,
        false,
        lens_coeffs,
        lut_size,
    );

    let desired_proof_key = if st.soft_proof_enabled && !st.session.is_showing_original {
        if let Some((ref pid, intent, _, _)) = st.soft_proof_lut {
            if pid == &st.soft_proof_profile_id && intent == st.soft_proof_intent {
                format!("soft:{pid}:{intent:?}")
            } else {
                "identity".to_string()
            }
        } else {
            "identity".to_string()
        }
    } else if st.color_state.display_icc_lut.is_some() && !st.session.is_showing_original {
        "display_icc".to_string()
    } else {
        "identity".to_string()
    };

    if st.last_uploaded_proof_key.as_deref() != Some(desired_proof_key.as_str()) {
        let mut uploaded = false;
        let s = &mut *st;
        if let Some(ref mut r) = s.renderer {
            if desired_proof_key.starts_with("soft:") {
                if let Some((_, _, sz, ref bytes)) = s.soft_proof_lut {
                    if r.upload_display_icc_lut(sz, bytes).is_ok() {
                        uploaded = true;
                    }
                }
            } else if desired_proof_key == "display_icc" {
                if let Some(ref lut) = s.color_state.display_icc_lut {
                    if r.upload_display_icc_lut(lut.size, &lut.data_rgba32f).is_ok() {
                        uploaded = true;
                    }
                }
            }
            if !uploaded {
                let _ = r.clear_display_icc_lut();
            }
        }
        s.last_uploaded_proof_key = Some(desired_proof_key.clone());
    }

    let has_proof = st
        .renderer
        .as_ref()
        .is_some_and(|r| r.has_display_icc_lut());
    if desired_proof_key.starts_with("soft:") {
        uniforms.soft_proof_enabled = 1;
        uniforms.gamut_warning_enabled = i32::from(st.gamut_warning_enabled);
    } else if desired_proof_key == "display_icc" && has_proof {
        uniforms.soft_proof_enabled = 1;
        uniforms.gamut_warning_enabled = 0;
    } else {
        uniforms.soft_proof_enabled = 0;
        uniforms.gamut_warning_enabled = 0;
    }
    uniforms.clipping_overlay_active =
        i32::from(st.clipping_overlay_active && !st.session.is_showing_original);

    let hdr_active = st.hdr_enabled
        && st.color_state.display_color_info.is_hdr_capable
        && st.color_state.display_color_info.edr_headroom > 1.001;
    let color_mode = if hdr_active {
        uniforms.edr_enabled = 1;
        uniforms.edr_headroom = st.color_state.display_color_info.edr_headroom;
        SurfaceColorMode::HdrLinear
    } else {
        uniforms.edr_enabled = 0;
        uniforms.edr_headroom = 1.0;
        SurfaceColorMode::SdrSrgb
    };

    Some(PreparedFrame {
        uniforms,
        geom,
        color_mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_physical_size_skips_unallocated_and_applies_fractional_scale() {
        assert_eq!(compute_physical_size(0, 0, 1.0), None);
        assert_eq!(compute_physical_size(1, 500, 2.0), None);
        assert_eq!(compute_physical_size(500, 1, 1.5), None);
        assert_eq!(compute_physical_size(1000, 800, 1.0), Some((1000, 800)));
        assert_eq!(compute_physical_size(1000, 800, 1.25), Some((1250, 1000)));
        assert_eq!(compute_physical_size(1000, 800, 1.5), Some((1500, 1200)));
        assert_eq!(compute_physical_size(1000, 800, 2.0), Some((2000, 1600)));
    }
}
