use super::{CanvasPoint, CanvasRect, CropHandle, ViewportCursorHint};
use firstproof_engine::{CropAspectRatioPreset, EditSettings};

const CORNER_HIT_RADIUS: f64 = 16.0;
const EDGE_HIT_BAND: f64 = 8.0;
pub(crate) const MIN_CROP_UV_SPAN: f64 = 0.05;

/// Stationary hit-testing: resolves corner (16 px), edge (8 px), inside-pan, or outside-rotate target.
pub fn hit_test_crop_rect(pt: CanvasPoint, crop_rect: CanvasRect) -> CropHandle {
    let dist = |ax: f64, ay: f64| ((pt.x - ax).powi(2) + (pt.y - ay).powi(2)).sqrt();
    let l = crop_rect.x;
    let t = crop_rect.y;
    let r = crop_rect.max_x();
    let b = crop_rect.max_y();

    if dist(l, t) <= CORNER_HIT_RADIUS {
        return CropHandle::TopLeft;
    }
    if dist(r, t) <= CORNER_HIT_RADIUS {
        return CropHandle::TopRight;
    }
    if dist(l, b) <= CORNER_HIT_RADIUS {
        return CropHandle::BottomLeft;
    }
    if dist(r, b) <= CORNER_HIT_RADIUS {
        return CropHandle::BottomRight;
    }

    if (pt.y - t).abs() <= EDGE_HIT_BAND && pt.x >= l && pt.x <= r {
        return CropHandle::Top;
    }
    if (pt.y - b).abs() <= EDGE_HIT_BAND && pt.x >= l && pt.x <= r {
        return CropHandle::Bottom;
    }
    if (pt.x - l).abs() <= EDGE_HIT_BAND && pt.y >= t && pt.y <= b {
        return CropHandle::Left;
    }
    if (pt.x - r).abs() <= EDGE_HIT_BAND && pt.y >= t && pt.y <= b {
        return CropHandle::Right;
    }

    if crop_rect.contains(pt) {
        CropHandle::Inside
    } else {
        CropHandle::Rotate
    }
}

pub(crate) fn cursor_for_crop_handle(handle: CropHandle, dragging: bool) -> ViewportCursorHint {
    match handle {
        CropHandle::TopLeft | CropHandle::BottomRight => ViewportCursorHint::ResizeNwSe,
        CropHandle::TopRight | CropHandle::BottomLeft => ViewportCursorHint::ResizeNeSw,
        CropHandle::Top | CropHandle::Bottom => ViewportCursorHint::ResizeNs,
        CropHandle::Left | CropHandle::Right => ViewportCursorHint::ResizeEw,
        CropHandle::Inside => {
            if dragging {
                ViewportCursorHint::Grabbing
            } else {
                ViewportCursorHint::Grab
            }
        }
        CropHandle::Rotate => ViewportCursorHint::Rotate,
    }
}

pub(crate) fn apply_aspect_ratio_preset_bounds(
    edits: &mut EditSettings,
    image_aspect: f32,
    preset: CropAspectRatioPreset,
) -> bool {
    let img_asp = (image_aspect as f64).max(0.05);
    let cur_w = ((edits.crop_right - edits.crop_left) as f64).clamp(MIN_CROP_UV_SPAN, 1.0);
    let cur_h = ((edits.crop_bottom - edits.crop_top) as f64).clamp(MIN_CROP_UV_SPAN, 1.0);
    let cur_photo_aspect = (cur_w / cur_h) * img_asp;
    let is_portrait = if (cur_w >= 0.99 && cur_h >= 0.99) || (cur_photo_aspect - 1.0).abs() < 1e-3 {
        img_asp < 1.0
    } else {
        cur_photo_aspect < 1.0
    };

    let Some(target_ratio) = preset
        .target_ratio(image_aspect, is_portrait)
        .map(|r| (r as f64).max(0.05))
    else {
        return is_portrait;
    };

    let cx = ((edits.crop_left + edits.crop_right) * 0.5) as f64;
    let cy = ((edits.crop_top + edits.crop_bottom) * 0.5) as f64;

    let r_curr = cur_photo_aspect / img_asp;
    let max_w_curr = if r_curr >= 1.0 { 1.0 } else { r_curr };
    let max_h_curr = if r_curr >= 1.0 { 1.0 / r_curr.max(0.001) } else { 1.0 };
    let raw_scale = (cur_w / max_w_curr.max(0.001))
        .min(cur_h / max_h_curr.max(0.001))
        .min(1.0);
    let scale = if raw_scale > 0.995 { 1.0 } else { raw_scale };

    let r_target = target_ratio / img_asp;
    let max_w_target = if r_target >= 1.0 { 1.0 } else { r_target };
    let max_h_target = if r_target >= 1.0 { 1.0 / r_target.max(0.001) } else { 1.0 };
    let w = (max_w_target * scale).clamp(MIN_CROP_UV_SPAN, 1.0);
    let h = (max_h_target * scale).clamp(MIN_CROP_UV_SPAN, 1.0);

    let nl = (cx - w * 0.5).clamp(0.0, 1.0 - w);
    let nt = (cy - h * 0.5).clamp(0.0, 1.0 - h);
    edits.crop_left = nl as f32;
    edits.crop_top = nt as f32;
    edits.crop_right = (nl + w) as f32;
    edits.crop_bottom = (nt + h) as f32;
    is_portrait
}

pub(crate) fn reset_crop_bounds(edits: &mut EditSettings) {
    edits.crop_left = 0.0;
    edits.crop_top = 0.0;
    edits.crop_right = 1.0;
    edits.crop_bottom = 1.0;
    edits.crop_angle = 0.0;
}

pub(crate) fn toggle_aspect_orientation_bounds(
    edits: &mut EditSettings,
    image_aspect: f32,
    preset: CropAspectRatioPreset,
    currently_portrait: bool,
) {
    let next_portrait = !currently_portrait;
    let target_ratio = preset
        .target_ratio(image_aspect, next_portrait)
        .unwrap_or_else(|| {
            let w_uv = (edits.crop_right - edits.crop_left).max(0.05);
            let h_uv = (edits.crop_bottom - edits.crop_top).max(0.05);
            let cur_px_ratio = (w_uv * image_aspect) / h_uv;
            1.0 / cur_px_ratio.max(0.05)
        }) as f64;

    let img_asp = (image_aspect as f64).max(0.05);
    let cx = ((edits.crop_left + edits.crop_right) * 0.5) as f64;
    let cy = ((edits.crop_top + edits.crop_bottom) * 0.5) as f64;
    let cur_h = ((edits.crop_bottom - edits.crop_top) as f64).max(MIN_CROP_UV_SPAN);
    let mut h = cur_h;
    let mut w = (h * target_ratio) / img_asp;
    if w > 1.0 {
        w = 1.0;
        h = (w * img_asp) / target_ratio;
    }
    if h > 1.0 {
        h = 1.0;
        w = (h * target_ratio) / img_asp;
    }
    let nl = (cx - w * 0.5).clamp(0.0, 1.0 - w);
    let nt = (cy - h * 0.5).clamp(0.0, 1.0 - h);
    edits.crop_left = nl as f32;
    edits.crop_top = nt as f32;
    edits.crop_right = (nl + w) as f32;
    edits.crop_bottom = (nt + h) as f32;
}

pub(crate) fn resize_crop_bounds(
    handle: CropHandle,
    start: [f64; 4],
    dx: f64,
    dy: f64,
    target_ratio: Option<f64>,
    image_aspect: f64,
) -> (f64, f64, f64, f64) {
    let [sl, st, sr, sb] = start;
    let mut l = sl;
    let mut t = st;
    let mut r = sr;
    let mut b = sb;

    match handle {
        CropHandle::TopLeft => {
            l = (sl + dx).clamp(0.0, sr - MIN_CROP_UV_SPAN);
            t = (st + dy).clamp(0.0, sb - MIN_CROP_UV_SPAN);
        }
        CropHandle::TopRight => {
            r = (sr + dx).clamp(sl + MIN_CROP_UV_SPAN, 1.0);
            t = (st + dy).clamp(0.0, sb - MIN_CROP_UV_SPAN);
        }
        CropHandle::BottomLeft => {
            l = (sl + dx).clamp(0.0, sr - MIN_CROP_UV_SPAN);
            b = (sb + dy).clamp(st + MIN_CROP_UV_SPAN, 1.0);
        }
        CropHandle::BottomRight => {
            r = (sr + dx).clamp(sl + MIN_CROP_UV_SPAN, 1.0);
            b = (sb + dy).clamp(st + MIN_CROP_UV_SPAN, 1.0);
        }
        CropHandle::Top => t = (st + dy).clamp(0.0, sb - MIN_CROP_UV_SPAN),
        CropHandle::Bottom => b = (sb + dy).clamp(st + MIN_CROP_UV_SPAN, 1.0),
        CropHandle::Left => l = (sl + dx).clamp(0.0, sr - MIN_CROP_UV_SPAN),
        CropHandle::Right => r = (sr + dx).clamp(sl + MIN_CROP_UV_SPAN, 1.0),
        CropHandle::Inside | CropHandle::Rotate => {}
    }

    if let Some(ratio) = target_ratio {
        let uv_ratio = (ratio / image_aspect.max(1e-4)).max(1e-4);
        let anchor_left = matches!(
            handle,
            CropHandle::TopRight | CropHandle::BottomRight | CropHandle::Right
        );
        let anchor_top = matches!(
            handle,
            CropHandle::BottomLeft | CropHandle::BottomRight | CropHandle::Bottom
        );

        let mut w = (r - l).max(MIN_CROP_UV_SPAN);
        let mut h = (b - t).max(MIN_CROP_UV_SPAN);
        if matches!(handle, CropHandle::Top | CropHandle::Bottom) {
            w = h * uv_ratio;
        } else {
            h = w / uv_ratio;
        }

        let max_w = if anchor_left { 1.0 - sl } else { sr };
        let max_h = if anchor_top { 1.0 - st } else { sb };
        if matches!(handle, CropHandle::Top | CropHandle::Bottom) {
            if w > 1.0 {
                w = 1.0;
                h = w / uv_ratio;
            }
            if h > max_h {
                h = max_h;
                w = h * uv_ratio;
            }
            let cx = (sl + sr) * 0.5;
            l = (cx - w * 0.5).clamp(0.0, 1.0 - w);
            r = l + w;
            if anchor_top {
                t = st;
                b = st + h;
            } else {
                b = sb;
                t = sb - h;
            }
        } else if matches!(handle, CropHandle::Left | CropHandle::Right) {
            if h > 1.0 {
                h = 1.0;
                w = h * uv_ratio;
            }
            if w > max_w {
                w = max_w;
                h = w / uv_ratio;
            }
            let cy = (st + sb) * 0.5;
            t = (cy - h * 0.5).clamp(0.0, 1.0 - h);
            b = t + h;
            if anchor_left {
                l = sl;
                r = sl + w;
            } else {
                r = sr;
                l = sr - w;
            }
        } else {
            if w > max_w {
                w = max_w;
                h = w / uv_ratio;
            }
            if h > max_h {
                h = max_h;
                w = h * uv_ratio;
            }
            if anchor_left {
                l = sl;
                r = sl + w;
            } else {
                r = sr;
                l = sr - w;
            }
            if anchor_top {
                t = st;
                b = st + h;
            } else {
                b = sb;
                t = sb - h;
            }
        }
    }

    (
        l.clamp(0.0, 1.0),
        t.clamp(0.0, 1.0),
        r.clamp(0.0, 1.0),
        b.clamp(0.0, 1.0),
    )
}
