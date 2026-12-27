use crate::*;

pub(crate) static LENSFUN_DB: std::sync::RwLock<Option<LensfunDatabase>> = std::sync::RwLock::new(None);

#[wasm_bindgen]
pub fn load_lensfun_database(json_str: &str) -> bool {
    match LensfunDatabase::from_json_str(json_str) {
        Ok(db) => {
            if let Ok(mut guard) = LENSFUN_DB.write() {
                *guard = Some(db);
                true
            } else {
                false
            }
        }
        Err(e) => {
            web_sys::console::warn_1(&format!("[firstproof-wasm] Failed to parse lensfun JSON: {}", e).into());
            false
        }
    }
}

#[wasm_bindgen]
pub fn resolve_lens_coefficients(
    camera_make: &str,
    camera_model: &str,
    lens_model: &str,
    focal_length: f32,
    aperture: Option<f32>,
) -> JsValue {
    if let Ok(guard) = LENSFUN_DB.read() {
        if let Some(db) = guard.as_ref() {
            let coeffs = db.resolve_coefficients(camera_make, camera_model, lens_model, focal_length, aperture);
            return serde_wasm_bindgen::to_value(&coeffs).unwrap_or(JsValue::NULL);
        }
    }
    let default_coeffs = LensCorrectionCoefficients::default();
    serde_wasm_bindgen::to_value(&default_coeffs).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn convert_kelvin_to_mired_norm(kelvin: f64) -> f64 {
    kelvin_to_mired_norm(kelvin)
}

#[wasm_bindgen]
pub fn convert_mired_norm_to_kelvin(norm: f64) -> f64 {
    mired_norm_to_kelvin(norm)
}

#[wasm_bindgen]
pub fn calculate_target_crop_ratio(
    preset_name: &str,
    image_aspect: f32,
    is_portrait: bool,
) -> Option<f32> {
    let preset = match preset_name {
        "original" | "Original" => CropAspectRatioPreset::Original,
        "1:1" | "square" | "Square" => CropAspectRatioPreset::Square,
        "4:3" | "fourThree" | "FourThree" => CropAspectRatioPreset::FourThree,
        "3:2" | "threeTwo" | "ThreeTwo" => CropAspectRatioPreset::ThreeTwo,
        "16:9" | "sixteenNine" | "SixteenNine" => CropAspectRatioPreset::SixteenNine,
        _ => CropAspectRatioPreset::Freeform,
    };
    preset.target_ratio(image_aspect, is_portrait)
}

#[wasm_bindgen]
pub fn get_white_balance_preset_values(preset_name: &str) -> Option<js_sys::Float64Array> {
    let preset = match preset_name {
        "Daylight" | "daylight" => WhiteBalancePreset::Daylight,
        "Cloudy" | "cloudy" => WhiteBalancePreset::Cloudy,
        "Shade" | "shade" => WhiteBalancePreset::Shade,
        "Tungsten" | "tungsten" => WhiteBalancePreset::Tungsten,
        "Fluorescent" | "fluorescent" => WhiteBalancePreset::Fluorescent,
        "SodiumVapor" | "sodiumVapor" | "sodium_vapor" => WhiteBalancePreset::SodiumVapor,
        "Flash" | "flash" => WhiteBalancePreset::Flash,
        _ => return None,
    };
    preset.kelvin_and_tint().map(|(t, tint)| {
        let arr = js_sys::Float64Array::new_with_length(2);
        arr.set_index(0, t);
        arr.set_index(1, tint);
        arr
    })
}

#[wasm_bindgen]
pub fn detect_white_balance_preset(
    temperature: f64,
    tint: f64,
    as_shot_temp: f64,
    as_shot_tint: f64,
) -> String {
    let preset = WhiteBalancePreset::detect(temperature, tint, as_shot_temp, as_shot_tint);
    match preset {
        WhiteBalancePreset::AsShot => "AsShot".to_string(),
        WhiteBalancePreset::Auto => "Auto".to_string(),
        WhiteBalancePreset::Daylight => "Daylight".to_string(),
        WhiteBalancePreset::Cloudy => "Cloudy".to_string(),
        WhiteBalancePreset::Shade => "Shade".to_string(),
        WhiteBalancePreset::Tungsten => "Tungsten".to_string(),
        WhiteBalancePreset::Fluorescent => "Fluorescent".to_string(),
        WhiteBalancePreset::SodiumVapor => "SodiumVapor".to_string(),
        WhiteBalancePreset::Flash => "Flash".to_string(),
        WhiteBalancePreset::Custom => "Custom".to_string(),
    }
}

#[wasm_bindgen(typescript_custom_section)]
const TS_DEFINITIONS: &'static str = r#"
export type CropAspectRatioPreset =
    | 'Original'
    | '1:1'
    | '4:3'
    | '3:2'
    | '16:9'
    | 'Free';

export type WhiteBalancePreset =
    | 'AsShot'
    | 'Auto'
    | 'Daylight'
    | 'Cloudy'
    | 'Shade'
    | 'Tungsten'
    | 'Fluorescent'
    | 'SodiumVapor'
    | 'Flash'
    | 'Custom';

export interface ExifOrientationRecord {
    rotation: number;
    flip_horizontal: boolean;
    flip_vertical: boolean;
}

export interface ImageMetadataRecord {
    camera_make?: string;
    camera_model?: string;
    lens_model?: string;
    iso?: number;
    aperture?: number;
    shutter_speed?: string;
    focal_length?: number;
    taken_time?: number;
    orientation?: number;
    raw_width?: number;
    raw_height?: number;
    baseline_sharpness?: number;
    latitude?: number | null;
    longitude?: number | null;
    description?: string | null;
    creator?: string | null;
    copyright?: string | null;
}

export interface PreviewResultRecord {
    preview_offset: number;
    preview_len: number;
    width: number;
    height: number;
    is_jpeg: boolean;
    metadata: ImageMetadataRecord;
}

export interface RawLinearResultRecord {
    linear_offset: number;
    linear_len: number;
    width: number;
    height: number;
    is_linear: boolean;
    metadata: ImageMetadataRecord;
}

export interface CurvePointRecord {
    x: number;
    y: number;
}

export interface ToneCurvesRecord {
    master: CurvePointRecord[];
    red: CurvePointRecord[];
    green: CurvePointRecord[];
    blue: CurvePointRecord[];
    [key: string]: CurvePointRecord[];
}

export interface AllCurvesLutRecord {
    master: number[];
    red: number[];
    green: number[];
    blue: number[];
}

export type ExportColorSpace =
    | 'Srgb'
    | 'DisplayP3';

export type ExportRenderingIntent =
    | 'Perceptual'
    | 'RelativeColorimetric';

export type EmulsionArchetype =
    | 'None'
    | 'RochesterPortrait400'
    | 'AshigaraChrome50'
    | 'RochesterK14Chrome64'
    | 'RochesterCinema500'
    | 'RochesterDaylight200'
    | 'MobberleySilver400'
    | 'CambridgeDiffusion100'
    | 'LeverkusenPortrait160'
    | 'AshigaraPortrait400'
    | 'LiguriaCinema80'
    | 'BaodingSilver100';

export type EmulsionFormat =
    | 'Format35mm'
    | 'Format120'
    | 'MediumFormat'
    | 'Format4x5'
    | 'LargeFormat4x5'
    | 'Super8'
    | 'Format16mm';

export type EmulsionGrainMode =
    | 'Off'
    | 'SeedFromSensor'
    | 'SynthesizePhysical';

export type RemjetBackingMode =
    | 'Intact'
    | 'Stripped';

export type PrintMediaMode =
    | 'None'
    | 'ChromogenicTypeC'
    | 'SilverDyeBleach'
    | 'BarytaSilverGelatin'
    | 'WarmtoneChlorobromide'
    | 'PlatinumPalladium'
    | 'Cyanotype'
    | 'BamakoSilverContact';

export type EnlargerFilterMode =
    | 'NeutralPanchromatic'
    | 'YellowK2'
    | 'Orange16'
    | 'Red25A'
    | 'GreenX1'
    | 'OrthochromaticVintage';

export interface EditSettings {
    exposure: number;
    contrast: number;
    highlights: number;
    shadows: number;
    whites: number;
    blacks: number;
    vibrance: number;
    saturation: number;
    deep_blue: number;
    foliage: number;
    temperature: number;
    tint: number;
    crop_left: number;
    crop_top: number;
    crop_right: number;
    crop_bottom: number;
    crop_angle: number;
    perspective_vertical: number;
    perspective_horizontal: number;
    crop_constrain: boolean;
    rotation: number;
    flip_horizontal: boolean;
    flip_vertical: boolean;
    lut_name?: string;
    lut_intensity: number;
    sharpening_amount: number;
    sharpening_radius: number;
    sharpening_masking: number;
    noise_reduction: number;
    emulsion_archetype: EmulsionArchetype;
    emulsion_format: EmulsionFormat;
    emulsion_exposure: number;
    remjet_backing: RemjetBackingMode;
    emulsion_grain_mode: EmulsionGrainMode;
    grain_scale: number;
    grain_size?: number;
    grain_amount?: number;
    curves: ToneCurvesRecord;
    split_toning_shadow_hue: number;
    split_toning_shadow_sat: number;
    split_toning_highlight_hue: number;
    split_toning_highlight_sat: number;
    split_toning_balance: number;
    print_media: PrintMediaMode;
    enlarger_filter: EnlargerFilterMode;
    print_paper_grade: number;
    print_base_warmth: number;
    print_process_depth: number;
    defringe_amount?: number;
    lens_correction_enabled?: boolean;
    tca_correction_enabled?: boolean;
    vignetting_correction_enabled?: boolean;
}

export interface CollectionMembership {
    album_name: string;
    position: number;
}

export interface XmpData {
    rating?: number;
    status?: string;
    title?: string;
    description?: string;
    creator?: string;
    copyright?: string;
    keywords?: string[];
    latitude?: number;
    longitude?: number;
    edits: EditSettings;
    collections?: CollectionMembership[];
}

export interface AutoAdjustments {
    exposure: number;
    contrast: number;
    highlights: number;
    shadows: number;
}

export interface AutoWhiteBalanceResult {
    temperature: number;
    tint: number;
}

export type WorkspaceCategory = 'Light' | 'Color' | 'Detail' | 'Emulsion';
export type ScaleMode = 'Linear' | 'Mired';

export interface AdjustmentDescriptor {
    id: string;
    name: string;
    category: WorkspaceCategory;
    min: number;
    max: number;
    step: number;
    default: number;
    scale_mode: ScaleMode;
    unit: string;
    precision: number;
}

export type SliderCategory = 'Light' | 'Color' | 'Detail' | 'Emulsion' | 'OpticsGeometry';

export type SliderScale =
    | 'Linear'
    | 'Mired'
    | 'Logarithmic'
    | { Power: { gamma: number } }
    | { SymmetricPower: { gamma: number } };

export interface SliderSpec {
    id: string;
    key: string;
    name: string;
    category: SliderCategory;
    min: number;
    max: number;
    hard_min: number;
    hard_max: number;
    step: number;
    default: number;
    scale: SliderScale;
    unit: string;
    precision: number;
    display_scale: number;
    is_bipolar: boolean;
}

export type CatalogSortOrder =
    | 'DateNewest'
    | 'DateOldest'
    | 'FileName'
    | 'RatingDescending'
    | 'CustomSequence';

export type MatchMode = 'all' | 'any';
export type NumericOp = 'eq' | 'gte' | 'lte' | 'unrated';
export type EqualityOp = 'is' | 'is_not';
export type StringMatchOp = 'contains' | 'equals' | 'not_contains';

export type PredicateRule =
    | { kind: 'rating'; op: NumericOp; value: number }
    | { kind: 'status'; op: EqualityOp; value: string }
    | { kind: 'camera'; op: StringMatchOp; value: string }
    | { kind: 'lens'; op: StringMatchOp; value: string }
    | { kind: 'focal_length'; min_mm?: number; max_mm?: number }
    | { kind: 'capture_date'; start_unix?: number; end_unix?: number }
    | { kind: 'has_edits'; value: boolean }
    | { kind: 'raw_only'; value: boolean }
    | { kind: 'keyword'; op: StringMatchOp; value: string }
    | { kind: 'in_album'; album_name: string; negate: boolean };

export interface SmartAlbumQuery {
    match_mode: MatchMode;
    rules: PredicateRule[];
}

export interface LibraryPhotoItem {
    path: string;
    file_name: string;
    camera_make?: string;
    camera_model?: string;
    lens_model?: string;
    focal_length?: number;
    taken_time?: number;
    keywords?: string;
    rating: number;
    status: string;
    has_edits: boolean;
    album_memberships: CollectionMembership[];
    is_raw: boolean;
    derivative_stem?: string;
}

export type LibraryScope =
    | 'AllPhotos'
    | { Folder: { path: string } }
    | { ManualAlbum: { name: string } }
    | { SmartAlbum: { id: number; name: string; query: SmartAlbumQuery } }
    | { Camera: { camera_name: string } };

export interface LibraryFilter {
    min_rating: number;
    exact_rating?: number;
    camera_filter?: string;
    status_filter?: string;
    raw_only: boolean;
    search_query: string;
    hide_derivatives: boolean;
}

export interface CameraCountRecord {
    camera_name: string;
    count: number;
}

export interface SidebarCounts {
    total: number;
    raw_count: number;
    picks: number;
    rejects: number;
    rating_1_to_5: number[];
    cameras: CameraCountRecord[];
}

export interface GridDiff {
    visible_count: number;
    dirty_indices: number[];
    full_reset: boolean;
}

export interface AlbumPositionEntry {
    photo_id: string;
    position: number;
}

export type AppEffect =
    | { ScheduleXmpSave: { photo_id: string } }
    | { InvalidateThumbnail: { photo_id: string } }
    | { PrefetchRawPreview: { photo_ids: string[] } }
    | { PersistBatchRating: { photo_ids: string[]; rating: number } }
    | { PersistBatchStatus: { photo_ids: string[]; status: string } }
    | { PersistAlbumSequence: { album_name: string; ordered_positions: AlbumPositionEntry[] } }
    | 'PickFolder'
    | { ShowNotification: { title: string; body: string } }
    | { RequestPrint: { photo_id: string } };

export interface BatchCullOutcome {
    affected_paths: string[];
    dirty_indices: number[];
    effects: AppEffect[];
}

export interface SliderScrubResult {
    id: string;
    value: number;
    norm: number;
    formatted: string;
}

export interface AlbumReorderResult {
    ordered_positions: AlbumPositionEntry[];
    effect: AppEffect;
}
"#;

/// Executes a canonical [`DarkroomCommand`] in the Web darkroom via WASM.
#[wasm_bindgen]
pub fn execute_darkroom_command(json_str: &str) -> String {
    let cmd = match firstproof_engine::DarkroomCommand::from_json(json_str) {
        Ok(c) => c,
        Err(e) => return firstproof_engine::CommandResponse::error(e).to_json(),
    };

    match cmd {
        firstproof_engine::DarkroomCommand::ApplyEditDelta { delta } => {
            let mut settings = firstproof_engine::EditSettings::default();
            delta.apply_to(&mut settings);
            match serde_json::to_value(&settings) {
                Ok(val) => firstproof_engine::CommandResponse::ok(serde_json::json!({
                    "settings": val
                })).to_json(),
                Err(e) => firstproof_engine::CommandResponse::error(e.to_string()).to_json(),
            }
        }
        firstproof_engine::DarkroomCommand::ResetWorkspace { category } => {
            firstproof_engine::CommandResponse::ok(serde_json::json!({
                "action": "reset_workspace",
                "category": category,
            })).to_json()
        }
        firstproof_engine::DarkroomCommand::SetExposure { ev } => {
            firstproof_engine::CommandResponse::ok(serde_json::json!({
                "action": "set_exposure",
                "ev": ev,
            })).to_json()
        }
        firstproof_engine::DarkroomCommand::SetTemperature { kelvin } => {
            firstproof_engine::CommandResponse::ok(serde_json::json!({
                "action": "set_temperature",
                "kelvin": kelvin,
            })).to_json()
        }
        firstproof_engine::DarkroomCommand::SetTint { tint } => {
            firstproof_engine::CommandResponse::ok(serde_json::json!({
                "action": "set_tint",
                "tint": tint,
            })).to_json()
        }
        firstproof_engine::DarkroomCommand::SetEmulsion { archetype, format, exposure } => {
            firstproof_engine::CommandResponse::ok(serde_json::json!({
                "action": "set_emulsion",
                "archetype": archetype,
                "format": format,
                "exposure": exposure,
            })).to_json()
        }
        firstproof_engine::DarkroomCommand::SetPrintMedia { media, paper_grade, base_warmth, process_depth } => {
            firstproof_engine::CommandResponse::ok(serde_json::json!({
                "action": "set_print_media",
                "media": media,
                "paper_grade": paper_grade,
                "base_warmth": base_warmth,
                "process_depth": process_depth,
            })).to_json()
        }
        other => {
            firstproof_engine::CommandResponse::ok(serde_json::json!({
                "command": format!("{:?}", other),
                "status": "acknowledged"
            })).to_json()
        }
    }
}
