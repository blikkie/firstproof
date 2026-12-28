mod camera;
mod crop;

use crop::{
    apply_aspect_ratio_preset_bounds, cursor_for_crop_handle, hit_test_crop_rect,
    reset_crop_bounds, resize_crop_bounds, toggle_aspect_orientation_bounds,
};
use firstproof_engine::{CropAspectRatioPreset, EditSettings};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewportTool {
    None,
    Crop,
    WhiteBalanceEyedropper,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CropHandle {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Top,
    Bottom,
    Left,
    Right,
    Inside,
    Rotate,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewportCursorHint {
    Default,
    Grab,
    Grabbing,
    Crosshair,
    ResizeNwSe,
    ResizeNeSw,
    ResizeNs,
    ResizeEw,
    Rotate,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasPoint {
    pub x: f64,
    pub y: f64,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl CanvasRect {
    pub fn max_x(&self) -> f64 {
        self.x + self.width
    }

    pub fn max_y(&self) -> f64 {
        self.y + self.height
    }

    pub fn center(&self) -> CanvasPoint {
        CanvasPoint {
            x: self.x + self.width * 0.5,
            y: self.y + self.height * 0.5,
        }
    }

    pub fn contains(&self, pt: CanvasPoint) -> bool {
        pt.x >= self.x && pt.x <= self.max_x() && pt.y >= self.y && pt.y <= self.max_y()
    }
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewportCameraState {
    pub zoom_scale: f64,
    pub pan_x: f64,
    pub pan_y: f64,
    pub is_zoomed_100: bool,
}

impl Default for ViewportCameraState {
    fn default() -> Self {
        Self {
            zoom_scale: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            is_zoomed_100: false,
        }
    }
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverlayPrimitives {
    pub image_rect: CanvasRect,
    pub crop_rect: CanvasRect,
    pub thirds_vertical_x: Vec<f64>,
    pub thirds_horizontal_y: Vec<f64>,
    pub active_handle: Option<CropHandle>,
    pub is_rotating: bool,
    pub straighten_angle_deg: f32,
    pub cursor_hint: ViewportCursorHint,
}

#[derive(Clone, Debug)]
struct ActiveCropDrag {
    handle: CropHandle,
    start_point: CanvasPoint,
    start_crop: [f32; 4],
    start_angle: f32,
    target_ratio: Option<f64>,
}

/// Platform-agnostic viewport camera & stationary full-canvas crop/straighten controller.
#[derive(Clone, Debug)]
pub struct ViewportController {
    pub tool: ViewportTool,
    pub camera: ViewportCameraState,
    pub crop_aspect_preset: CropAspectRatioPreset,
    pub crop_is_portrait: bool,
    crop_session_snapshot: Option<EditSettings>,
    active_drag: Option<ActiveCropDrag>,
}

impl Default for ViewportController {
    fn default() -> Self {
        Self::new()
    }
}

impl ViewportController {
    pub fn new() -> Self {
        Self {
            tool: ViewportTool::None,
            camera: ViewportCameraState::default(),
            crop_aspect_preset: CropAspectRatioPreset::Original,
            crop_is_portrait: false,
            crop_session_snapshot: None,
            active_drag: None,
        }
    }

    fn effective_image_aspect(img_w: f64, img_h: f64, rotation_deg: i32) -> f32 {
        let rot = rotation_deg.rem_euclid(360);
        let (eff_w, eff_h) = if rot == 90 || rot == 270 {
            (img_h.max(1.0), img_w.max(1.0))
        } else {
            (img_w.max(1.0), img_h.max(1.0))
        };
        (eff_w / eff_h) as f32
    }

    pub fn enter_crop_mode(&mut self, edits: &EditSettings, img_w: f64, img_h: f64) {
        self.tool = ViewportTool::Crop;
        self.crop_session_snapshot = Some(edits.clone());
        let img_aspect = Self::effective_image_aspect(img_w, img_h, edits.rotation);
        let cur_w = (edits.crop_right - edits.crop_left).max(0.05);
        let cur_h = (edits.crop_bottom - edits.crop_top).max(0.05);
        self.crop_is_portrait = if cur_w >= 0.99 && cur_h >= 0.99 {
            img_aspect < 1.0
        } else {
            (cur_w / cur_h) * img_aspect < 1.0
        };
        self.zoom_to_fit();
    }

    pub fn commit_crop_mode(&mut self) -> Option<EditSettings> {
        self.tool = ViewportTool::None;
        self.active_drag = None;
        self.crop_session_snapshot.take()
    }

    pub fn cancel_crop_mode(&mut self) -> Option<EditSettings> {
        self.tool = ViewportTool::None;
        self.active_drag = None;
        self.crop_session_snapshot.take()
    }

    pub fn apply_crop_aspect_preset(
        &mut self,
        edits: &mut EditSettings,
        img_w: f64,
        img_h: f64,
        preset: CropAspectRatioPreset,
    ) {
        self.crop_aspect_preset = preset;
        let img_aspect = Self::effective_image_aspect(img_w, img_h, edits.rotation);
        self.crop_is_portrait = apply_aspect_ratio_preset_bounds(edits, img_aspect, preset);
    }

    pub fn flip_crop_orientation(&mut self, edits: &mut EditSettings, img_w: f64, img_h: f64) {
        let img_aspect = Self::effective_image_aspect(img_w, img_h, edits.rotation);
        toggle_aspect_orientation_bounds(
            edits,
            img_aspect,
            self.crop_aspect_preset,
            self.crop_is_portrait,
        );
        self.crop_is_portrait = !self.crop_is_portrait;
    }

    pub fn reset_crop(&mut self, edits: &mut EditSettings, img_w: f64, img_h: f64) {
        reset_crop_bounds(edits);
        let img_aspect = Self::effective_image_aspect(img_w, img_h, edits.rotation);
        self.crop_is_portrait = img_aspect < 1.0;
    }

    /// Computes aspect-fit image bounds in logical canvas points, accounting for orthogonal rotation.
    pub fn compute_image_rect(
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        rotation_deg: i32,
    ) -> CanvasRect {
        let cw = canvas_w.max(1.0);
        let ch = canvas_h.max(1.0);
        let rot = rotation_deg.rem_euclid(360);
        let (eff_w, eff_h) = if rot == 90 || rot == 270 {
            (img_h.max(1.0), img_w.max(1.0))
        } else {
            (img_w.max(1.0), img_h.max(1.0))
        };
        let image_aspect = eff_w / eff_h;
        let view_aspect = cw / ch;

        let (render_w, render_h) = if view_aspect > image_aspect {
            (ch * image_aspect, ch)
        } else {
            (cw, cw / image_aspect)
        };

        CanvasRect {
            x: (cw - render_w) * 0.5,
            y: (ch - render_h) * 0.5,
            width: render_w,
            height: render_h,
        }
    }

    pub fn zoom_to_fit(&mut self) {
        self.camera = ViewportCameraState::default();
    }

    fn compute_zoom_to_100_scale(
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        rotation_deg: i32,
        backing_scale: f64,
    ) -> f64 {
        let fit = Self::compute_image_rect(canvas_w, canvas_h, img_w, img_h, rotation_deg);
        let rot = rotation_deg.rem_euclid(360);
        let eff_w = if rot == 90 || rot == 270 { img_h } else { img_w };
        let scale = backing_scale.max(1.0);
        (eff_w / (fit.width * scale)).clamp(1.0, 16.0)
    }

    pub fn zoom_to_100(
        &mut self,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        rotation_deg: i32,
        backing_scale: f64,
    ) {
        self.camera.zoom_scale = Self::compute_zoom_to_100_scale(
            canvas_w,
            canvas_h,
            img_w,
            img_h,
            rotation_deg,
            backing_scale,
        );
        self.camera.is_zoomed_100 = true;
        self.clamp_pan(canvas_w, canvas_h);
    }

    pub fn zoom_to_100_at_point(
        &mut self,
        anchor: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        rotation_deg: i32,
        backing_scale: f64,
    ) {
        let target = Self::compute_zoom_to_100_scale(
            canvas_w,
            canvas_h,
            img_w,
            img_h,
            rotation_deg,
            backing_scale,
        );
        if (target - 1.0).abs() < 1e-4 {
            self.zoom_to_fit();
            return;
        }
        let factor = target / self.camera.zoom_scale.max(1e-6);
        self.zoom_at_point(factor, anchor, canvas_w, canvas_h);
        self.camera.is_zoomed_100 = true;
    }

    /// Double-click loupe zoom anchored at `anchor`: targets 200% on HiDPI/Retina displays
    /// (`backing_scale > 1.0`) and 100% on standard-DPI displays (`backing_scale <= 1.0`).
    pub fn zoom_to_double_click_at_point(
        &mut self,
        anchor: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        rotation_deg: i32,
        backing_scale: f64,
    ) {
        let raw_100 = Self::compute_zoom_to_100_scale(
            canvas_w,
            canvas_h,
            img_w,
            img_h,
            rotation_deg,
            backing_scale,
        );
        let base = if raw_100 > 1.05 { raw_100 } else { 2.0 };
        let target = if backing_scale > 1.0 {
            (base * 2.0).clamp(1.0, 16.0)
        } else {
            base.clamp(1.0, 16.0)
        };
        let factor = target / self.camera.zoom_scale.max(1e-6);
        self.zoom_at_point(factor, anchor, canvas_w, canvas_h);
        self.camera.is_zoomed_100 = true;
    }

    /// Steps zoom around canvas center (e.g. `1.3` for zoom in, `1.0 / 1.3` for zoom out).
    pub fn zoom_step(&mut self, factor: f64, canvas_w: f64, canvas_h: f64) {
        let center = CanvasPoint {
            x: canvas_w * 0.5,
            y: canvas_h * 0.5,
        };
        self.zoom_at_point(factor, center, canvas_w, canvas_h);
    }

    pub fn zoom_at_point(
        &mut self,
        factor: f64,
        anchor: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
    ) {
        let old_zoom = self.camera.zoom_scale;
        let new_zoom = (old_zoom * factor).clamp(1.0, 16.0);
        if (new_zoom - 1.0).abs() < 1e-4 {
            self.zoom_to_fit();
            return;
        }
        let ratio = new_zoom / old_zoom.max(1e-6);
        let cx = canvas_w * 0.5;
        let cy = canvas_h * 0.5;
        self.camera.pan_x = (self.camera.pan_x - (anchor.x - cx)) * ratio + (anchor.x - cx);
        self.camera.pan_y = (self.camera.pan_y - (anchor.y - cy)) * ratio + (anchor.y - cy);
        self.camera.zoom_scale = new_zoom;
        self.camera.is_zoomed_100 = false;
        self.clamp_pan(canvas_w, canvas_h);
    }

    pub fn pan_by(&mut self, dx: f64, dy: f64, canvas_w: f64, canvas_h: f64) {
        if self.camera.zoom_scale <= 1.001 {
            self.camera.pan_x = 0.0;
            self.camera.pan_y = 0.0;
            return;
        }
        self.camera.pan_x += dx;
        self.camera.pan_y += dy;
        self.clamp_pan(canvas_w, canvas_h);
    }

    pub fn clamp_pan(&mut self, canvas_w: f64, canvas_h: f64) {
        let max_x = ((self.camera.zoom_scale - 1.0) * canvas_w * 0.5).max(0.0);
        let max_y = ((self.camera.zoom_scale - 1.0) * canvas_h * 0.5).max(0.0);
        self.camera.pan_x = self.camera.pan_x.clamp(-max_x, max_x);
        self.camera.pan_y = self.camera.pan_y.clamp(-max_y, max_y);
    }

    /// Converts a logical canvas point into normalized image UV `[0.0, 1.0]`, returning `None` if outside image bounds.
    pub fn canvas_to_image_uv(
        &self,
        pt: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        rotation_deg: i32,
    ) -> Option<CanvasPoint> {
        let rect = Self::compute_image_rect(canvas_w, canvas_h, img_w, img_h, rotation_deg);
        let cx = canvas_w * 0.5;
        let cy = canvas_h * 0.5;
        let unzoomed = CanvasPoint {
            x: (pt.x - cx - self.camera.pan_x) / self.camera.zoom_scale + cx,
            y: (pt.y - cy - self.camera.pan_y) / self.camera.zoom_scale + cy,
        };
        if !rect.contains(unzoomed) {
            return None;
        }
        Some(CanvasPoint {
            x: ((unzoomed.x - rect.x) / rect.width.max(1e-6)).clamp(0.0, 1.0),
            y: ((unzoomed.y - rect.y) / rect.height.max(1e-6)).clamp(0.0, 1.0),
        })
    }

    pub fn hit_test_crop(pt: CanvasPoint, crop_rect: CanvasRect) -> CropHandle {
        hit_test_crop_rect(pt, crop_rect)
    }

    fn crop_rect_for_image(image_rect: CanvasRect, edits: &EditSettings) -> CanvasRect {
        let l = edits.crop_left.clamp(0.0, 1.0) as f64;
        let t = edits.crop_top.clamp(0.0, 1.0) as f64;
        let r = edits.crop_right.clamp(0.0, 1.0) as f64;
        let b = edits.crop_bottom.clamp(0.0, 1.0) as f64;
        CanvasRect {
            x: image_rect.x + l * image_rect.width,
            y: image_rect.y + t * image_rect.height,
            width: ((r - l) * image_rect.width).max(1.0),
            height: ((b - t) * image_rect.height).max(1.0),
        }
    }

    pub fn begin_crop_drag(
        &mut self,
        pt: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        edits: &EditSettings,
        aspect_preset: CropAspectRatioPreset,
        is_portrait: bool,
    ) -> CropHandle {
        let image_rect = Self::compute_image_rect(canvas_w, canvas_h, img_w, img_h, edits.rotation);
        let crop_rect = Self::crop_rect_for_image(image_rect, edits);
        let handle = hit_test_crop_rect(pt, crop_rect);
        let image_aspect = (image_rect.width / image_rect.height.max(1.0)) as f32;
        let target_ratio = aspect_preset
            .target_ratio(image_aspect, is_portrait)
            .map(|r| r as f64);

        self.active_drag = Some(ActiveCropDrag {
            handle,
            start_point: pt,
            start_crop: [
                edits.crop_left,
                edits.crop_top,
                edits.crop_right,
                edits.crop_bottom,
            ],
            start_angle: edits.crop_angle,
            target_ratio,
        });
        handle
    }

    pub fn update_crop_drag(
        &self,
        pt: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        edits: &mut EditSettings,
    ) -> OverlayPrimitives {
        let image_rect = Self::compute_image_rect(canvas_w, canvas_h, img_w, img_h, edits.rotation);
        if let Some(drag) = &self.active_drag {
            let dx_uv = (pt.x - drag.start_point.x) / image_rect.width.max(1.0);
            let dy_uv = (pt.y - drag.start_point.y) / image_rect.height.max(1.0);
            let [sl, st, sr, sb] = [
                drag.start_crop[0] as f64,
                drag.start_crop[1] as f64,
                drag.start_crop[2] as f64,
                drag.start_crop[3] as f64,
            ];

            if drag.handle == CropHandle::Rotate {
                let center = image_rect.center();
                let a0 = (drag.start_point.y - center.y).atan2(drag.start_point.x - center.x);
                let a1 = (pt.y - center.y).atan2(pt.x - center.x);
                let mut delta_deg = (a1 - a0) * (180.0 / PI);
                if delta_deg > 180.0 {
                    delta_deg -= 360.0;
                } else if delta_deg < -180.0 {
                    delta_deg += 360.0;
                }
                edits.crop_angle = ((drag.start_angle as f64 + delta_deg).clamp(-45.0, 45.0)) as f32;
            } else if drag.handle == CropHandle::Inside {
                let w = sr - sl;
                let h = sb - st;
                let nl = (sl + dx_uv).clamp(0.0, 1.0 - w);
                let nt = (st + dy_uv).clamp(0.0, 1.0 - h);
                edits.crop_left = nl as f32;
                edits.crop_top = nt as f32;
                edits.crop_right = (nl + w) as f32;
                edits.crop_bottom = (nt + h) as f32;
            } else {
                let (nl, nt, nr, nb) = resize_crop_bounds(
                    drag.handle,
                    [sl, st, sr, sb],
                    dx_uv,
                    dy_uv,
                    drag.target_ratio,
                    image_rect.width / image_rect.height.max(1.0),
                );
                edits.crop_left = nl as f32;
                edits.crop_top = nt as f32;
                edits.crop_right = nr as f32;
                edits.crop_bottom = nb as f32;
            }
        }
        self.overlay_primitives(canvas_w, canvas_h, img_w, img_h, edits)
    }

    pub fn cancel_crop_drag(&mut self, edits: &mut EditSettings) {
        if let Some(drag) = self.active_drag.take() {
            edits.crop_left = drag.start_crop[0];
            edits.crop_top = drag.start_crop[1];
            edits.crop_right = drag.start_crop[2];
            edits.crop_bottom = drag.start_crop[3];
            edits.crop_angle = drag.start_angle;
        }
    }

    pub fn end_crop_drag(&mut self, edits: &EditSettings) -> bool {
        let Some(drag) = self.active_drag.take() else {
            return false;
        };
        let current = [
            edits.crop_left,
            edits.crop_top,
            edits.crop_right,
            edits.crop_bottom,
        ];
        current != drag.start_crop || (edits.crop_angle - drag.start_angle).abs() > 1e-5
    }

    pub fn toggle_aspect_orientation(
        &self,
        edits: &mut EditSettings,
        image_aspect: f32,
        preset: CropAspectRatioPreset,
        currently_portrait: bool,
    ) {
        toggle_aspect_orientation_bounds(edits, image_aspect, preset, currently_portrait);
    }

    pub fn cursor_hint_at(
        &self,
        pt: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        edits: &EditSettings,
    ) -> ViewportCursorHint {
        match self.tool {
            ViewportTool::WhiteBalanceEyedropper => ViewportCursorHint::Crosshair,
            ViewportTool::None => {
                if self.camera.zoom_scale > 1.001 {
                    ViewportCursorHint::Grab
                } else {
                    ViewportCursorHint::Default
                }
            }
            ViewportTool::Crop => {
                let handle = self
                    .active_drag
                    .as_ref()
                    .map(|d| d.handle)
                    .unwrap_or_else(|| {
                        let ir = Self::compute_image_rect(
                            canvas_w,
                            canvas_h,
                            img_w,
                            img_h,
                            edits.rotation,
                        );
                        hit_test_crop_rect(pt, Self::crop_rect_for_image(ir, edits))
                    });
                cursor_for_crop_handle(handle, self.active_drag.is_some())
            }
        }
    }

    pub fn overlay_primitives(
        &self,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        edits: &EditSettings,
    ) -> OverlayPrimitives {
        let image_rect = Self::compute_image_rect(canvas_w, canvas_h, img_w, img_h, edits.rotation);
        let crop_rect = Self::crop_rect_for_image(image_rect, edits);
        let active_handle = self.active_drag.as_ref().map(|d| d.handle);
        let is_rotating = active_handle == Some(CropHandle::Rotate);
        let cursor_hint = match active_handle {
            Some(h) => cursor_for_crop_handle(h, true),
            None => match self.tool {
                ViewportTool::WhiteBalanceEyedropper => ViewportCursorHint::Crosshair,
                ViewportTool::None if self.camera.zoom_scale > 1.001 => ViewportCursorHint::Grab,
                _ => ViewportCursorHint::Default,
            },
        };
        OverlayPrimitives {
            image_rect,
            crop_rect,
            thirds_vertical_x: vec![
                crop_rect.x + crop_rect.width / 3.0,
                crop_rect.x + (crop_rect.width * 2.0) / 3.0,
            ],
            thirds_horizontal_y: vec![
                crop_rect.y + crop_rect.height / 3.0,
                crop_rect.y + (crop_rect.height * 2.0) / 3.0,
            ],
            active_handle,
            is_rotating,
            straighten_angle_deg: edits.crop_angle,
            cursor_hint,
        }
    }

    /// Computes displayed image dimensions, cropping aspect ratio when Crop mode and Original toggle are inactive.
    pub fn effective_display_dimensions(
        img_w: f64,
        img_h: f64,
        edits: &EditSettings,
        is_crop_active: bool,
        is_showing_original: bool,
    ) -> (f64, f64) {
        self::effective_display_dimensions(img_w, img_h, edits, is_crop_active, is_showing_original)
    }
}

/// Computes displayed image dimensions, cropping aspect ratio when Crop mode and Original toggle are inactive.
pub fn effective_display_dimensions(
    img_w: f64,
    img_h: f64,
    edits: &EditSettings,
    is_crop_active: bool,
    is_showing_original: bool,
) -> (f64, f64) {
    if is_crop_active || is_showing_original {
        return (img_w.max(1.0), img_h.max(1.0));
    }
    let crop_w = (edits.crop_right - edits.crop_left).clamp(0.01, 1.0) as f64;
    let crop_h = (edits.crop_bottom - edits.crop_top).clamp(0.01, 1.0) as f64;
    ((img_w * crop_w).max(1.0), (img_h * crop_h).max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_display_dimensions_preserves_cropped_aspect_ratio() {
        let mut edits = EditSettings::default();
        edits.crop_left = 0.25;
        edits.crop_right = 0.75;
        edits.crop_top = 0.0;
        edits.crop_bottom = 1.0;
        let (w, h) = effective_display_dimensions(3000.0, 2000.0, &edits, false, false);
        assert!((w - 1500.0).abs() < 1e-6);
        assert!((h - 2000.0).abs() < 1e-6);

        let (cw, ch) = ViewportController::effective_display_dimensions(3000.0, 2000.0, &edits, true, false);
        assert!((cw - 3000.0).abs() < 1e-6);
        assert!((ch - 2000.0).abs() < 1e-6);

        let (ow, oh) = effective_display_dimensions(3000.0, 2000.0, &edits, false, true);
        assert!((ow - 3000.0).abs() < 1e-6);
        assert!((oh - 2000.0).abs() < 1e-6);
    }
}
