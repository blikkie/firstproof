use crate::*;
use std::path::Path;

#[derive(uniffi::Record)]
pub struct ImageMetadata {
    pub file_path: String,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub iso: Option<u32>,
    pub aperture: Option<f32>,
    pub shutter_speed: Option<String>,
    pub focal_length: Option<f32>,
    pub taken_time: Option<i64>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub description: Option<String>,
    pub creator: Option<String>,
    pub copyright: Option<String>,
    pub orientation: Option<u32>,
}


#[derive(uniffi::Record)]
pub struct XmpDataRecord {
    pub rating: Option<i32>,
    pub status: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub creator: Option<String>,
    pub copyright: Option<String>,
    pub keywords: Vec<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub edits: EditSettings,
    pub as_shot_temperature: Option<f32>,
    pub as_shot_tint: Option<f32>,
    pub collections: Vec<CollectionMembership>,
}

#[derive(uniffi::Record)]
pub struct TakeoutMetadataRecord {
    pub title: String,
    pub description: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub altitude: Option<f64>,
    pub taken_time: Option<i64>,
}

#[derive(uniffi::Record)]
pub struct TakeoutMatchRecord {
    pub image_path: String,
    pub json_path: String,
}

#[uniffi::export]
pub fn extract_metadata(path: String) -> Option<ImageMetadata> {
    match raw::extract_metadata(&path) {
        Ok(m) => Some(ImageMetadata {
            file_path: path,
            camera_make: m.camera_make,
            camera_model: m.camera_model,
            lens_model: m.lens_model,
            iso: m.iso,
            aperture: m.aperture,
            shutter_speed: m.shutter_speed,
            focal_length: m.focal_length,
            taken_time: m.taken_time,
            latitude: m.latitude,
            longitude: m.longitude,
            description: m.description,
            creator: m.creator,
            copyright: m.copyright,
            orientation: m.orientation,
        }),
        Err(_) => None,
    }
}

#[uniffi::export]
pub fn extract_preview(path: String) -> Option<Vec<u8>> {
    raw::extract_preview_jpeg(&path).ok()
}

#[uniffi::export]
pub fn read_xmp(path: String) -> Option<XmpDataRecord> {
    match xmp::read_xmp_file(&path) {
        Ok(x) => Some(XmpDataRecord {
            rating: x.rating,
            status: x.status,
            title: x.title,
            description: x.description,
            creator: x.creator,
            copyright: x.copyright,
            keywords: x.keywords,
            latitude: x.latitude,
            longitude: x.longitude,
            edits: x.edits,
            as_shot_temperature: x.as_shot_temperature,
            as_shot_tint: x.as_shot_tint,
            collections: x.collections,
        }),
        Err(_) => None,
    }
}

#[uniffi::export]
pub fn write_xmp(path: String, record: XmpDataRecord) -> bool {
    let data = xmp::XmpData {
        rating: record.rating,
        status: record.status,
        title: record.title,
        description: record.description,
        creator: record.creator,
        copyright: record.copyright,
        keywords: record.keywords,
        latitude: record.latitude,
        longitude: record.longitude,
        edits: record.edits,
        as_shot_temperature: record.as_shot_temperature,
        as_shot_tint: record.as_shot_tint,
        collections: record.collections,
    };
    xmp::write_xmp_file(&path, &data).is_ok()
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct GainMapMetadataRecord {
    pub min_gain: f32,
    pub max_gain: f32,
    pub gamma: f32,
    pub offset_sdr: f32,
    pub offset_hdr: f32,
    pub hdr_capacity_min: f32,
    pub hdr_capacity_max: f32,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct GainMapRecord {
    pub metadata: GainMapMetadataRecord,
    pub jpeg_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[uniffi::export]
pub fn has_ultra_hdr_gain_map(file_path: String) -> bool {
    if let Ok(bytes) = std::fs::read(&file_path) {
        gainmap::has_gain_map(&bytes)
    } else {
        false
    }
}

#[uniffi::export]
pub fn extract_ultra_hdr_gain_map(file_path: String) -> Option<GainMapRecord> {
    let bytes = std::fs::read(&file_path).ok()?;
    let (meta, jpeg_bytes, width, height) = gainmap::extract_gain_map(&bytes)?;
    Some(GainMapRecord {
        metadata: GainMapMetadataRecord {
            min_gain: meta.min_gain,
            max_gain: meta.max_gain,
            gamma: meta.gamma,
            offset_sdr: meta.offset_sdr,
            offset_hdr: meta.offset_hdr,
            hdr_capacity_min: meta.hdr_capacity_min,
            hdr_capacity_max: meta.hdr_capacity_max,
        },
        jpeg_bytes,
        width,
        height,
    })
}


#[uniffi::export]
pub fn match_takeout_json(image_path: String) -> Option<String> {
    takeout::match_takeout_json(Path::new(&image_path))
        .map(|p| p.to_string_lossy().into_owned())
}

#[uniffi::export]
pub fn parse_takeout_json(json_path: String) -> Option<TakeoutMetadataRecord> {
    match takeout::parse_takeout_json(Path::new(&json_path)) {
        Ok(t) => Some(TakeoutMetadataRecord {
            title: t.title,
            description: t.description,
            latitude: t.latitude,
            longitude: t.longitude,
            altitude: t.altitude,
            taken_time: t.taken_time,
        }),
        Err(_) => None,
    }
}

#[uniffi::export]
pub fn scan_directory_for_takeout(dir_path: String) -> Vec<TakeoutMatchRecord> {
    takeout::scan_directory_for_takeout(Path::new(&dir_path))
        .into_iter()
        .map(|m| TakeoutMatchRecord {
            image_path: m.image_path.to_string_lossy().into_owned(),
            json_path: m.json_path.to_string_lossy().into_owned(),
        })
        .collect()
}

