use firstproof_engine::CurvePointRecord;

#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct ColorWheelPolarRecord {
    pub hue: f32,
    pub saturation: f32,
}

#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct ColorWheelPointRecord {
    pub x: f64,
    pub y: f64,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CurveInsertOutcomeRecord {
    pub points: Vec<CurvePointRecord>,
    pub inserted_index: u32,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct EvZoneReadoutRecord {
    pub zone: String,
    pub ev: String,
    pub description: String,
}

#[uniffi::export]
pub fn wheel_xy_to_hue_sat(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    inset_px: f64,
    clockwise: bool,
) -> ColorWheelPolarRecord {
    let (hue, saturation) =
        firstproof_app_core::wheel_xy_to_hue_sat_with_options(x, y, width, height, inset_px, clockwise);
    ColorWheelPolarRecord { hue, saturation }
}

#[uniffi::export]
pub fn hue_sat_to_wheel_xy(
    hue: f32,
    saturation: f32,
    width: f64,
    height: f64,
    inset_px: f64,
    clockwise: bool,
) -> ColorWheelPointRecord {
    let (x, y) = firstproof_app_core::hue_sat_to_wheel_xy_with_options(
        hue,
        saturation,
        width,
        height,
        inset_px,
        clockwise,
    );
    ColorWheelPointRecord { x, y }
}

#[uniffi::export]
pub fn hit_test_curve_point(
    points: Vec<CurvePointRecord>,
    px: f64,
    py: f64,
    width: f64,
    height: f64,
    radius_px: f64,
) -> Option<u32> {
    firstproof_app_core::hit_test_curve_point(&points, px, py, width, height, radius_px)
        .map(|i| i as u32)
}

#[uniffi::export]
pub fn insert_curve_point(
    mut points: Vec<CurvePointRecord>,
    x: f32,
    y: f32,
) -> CurveInsertOutcomeRecord {
    let inserted_index =
        firstproof_app_core::insert_curve_point(&mut points, CurvePointRecord { x, y }) as u32;
    CurveInsertOutcomeRecord {
        points,
        inserted_index,
    }
}

#[uniffi::export]
pub fn move_curve_point(
    mut points: Vec<CurvePointRecord>,
    index: u32,
    nx: f32,
    ny: f32,
) -> Vec<CurvePointRecord> {
    firstproof_app_core::move_curve_point(&mut points, index as usize, nx, ny);
    points
}

#[uniffi::export]
pub fn remove_curve_point(
    mut points: Vec<CurvePointRecord>,
    index: u32,
) -> Vec<CurvePointRecord> {
    let _ = firstproof_app_core::remove_curve_point(&mut points, index as usize);
    points
}

#[uniffi::export]
pub fn delete_or_reset_curve_point(
    mut points: Vec<CurvePointRecord>,
    index: u32,
) -> Vec<CurvePointRecord> {
    let _ = firstproof_app_core::delete_or_reset_curve_point(&mut points, index as usize);
    points
}

#[uniffi::export]
pub fn ev_zone_readout(frac: f64) -> EvZoneReadoutRecord {
    let (zone, ev, description) = firstproof_app_core::ev_zone_readout(frac);
    EvZoneReadoutRecord {
        zone: zone.to_string(),
        ev,
        description: description.to_string(),
    }
}
