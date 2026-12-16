use exif::{In, Reader, Tag, Value};
use std::io::Cursor;

use super::{read_u16, read_u32, ImageMetadataRecord};

fn parse_exif_date(date_str: &str) -> Option<i64> {
    let parts: Vec<&str> = date_str.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }
    let date_parts: Vec<&str> = parts[0].split(':').collect();
    let time_parts: Vec<&str> = parts[1].split(':').collect();
    if date_parts.len() < 3 || time_parts.len() < 3 {
        return None;
    }
    let year = date_parts[0].parse::<i32>().ok()?;
    let month = date_parts[1].parse::<i32>().ok()?;
    let day = date_parts[2].parse::<i32>().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let hour = time_parts[0].parse::<i32>().ok()?;
    let min = time_parts[1].parse::<i32>().ok()?;
    let sec = time_parts[2].parse::<i32>().ok()?;

    let mut days =
        (year - 1970) * 365 + (year - 1969) / 4 - (year - 1901) / 100 + (year - 1601) / 400;
    let month_days = [0, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    for m in 1..month {
        days += month_days[m as usize];
        if m == 2 && is_leap {
            days += 1;
        }
    }
    days += day - 1;
    Some((days as i64) * 86400 + (hour as i64) * 3600 + (min as i64) * 60 + (sec as i64))
}

pub fn parse_exif_date_str(date_str: &str) -> Option<i64> {
    parse_exif_date(date_str)
}

fn parse_gps(exif: &exif::Exif, tag: Tag, ref_tag: Tag) -> Option<f64> {
    let field = exif.get_field(tag, In::PRIMARY).or_else(|| exif.fields().find(|f| f.tag == tag))?;
    let ref_field = exif.get_field(ref_tag, In::PRIMARY).or_else(|| exif.fields().find(|f| f.tag == ref_tag))?;

    let rationals = match &field.value {
        Value::Rational(v) => v,
        _ => return None,
    };

    if rationals.len() < 3 {
        return None;
    }

    let deg = rationals[0].num as f64 / rationals[0].denom as f64;
    let min = rationals[1].num as f64 / rationals[1].denom as f64;
    let sec = rationals[2].num as f64 / rationals[2].denom as f64;

    let mut val = deg + (min / 60.0) + (sec / 3600.0);

    if let Value::Ascii(ref v) = ref_field.value {
        if let Some(s) = v.first() {
            if let Ok(string) = std::str::from_utf8(s) {
                let sign = string.trim().to_uppercase();
                if sign.starts_with('S') || sign.starts_with('W') {
                    val = -val;
                }
            }
        }
    }

    Some(val)
}

fn extract_metadata_from_exif(exif: &exif::Exif) -> ImageMetadataRecord {
    let mut camera_make = None;
    let mut camera_model = None;
    let mut lens_model = None;
    let mut iso = None;
    let mut aperture = None;
    let mut shutter_speed = None;
    let mut focal_length = None;
    let mut taken_time = None;
    let mut description = None;
    let mut creator = None;
    let mut copyright = None;
    let mut orientation = None;
    let mut raw_width = None;
    let mut raw_height = None;

    let find_field = |tag: Tag| {
        exif.get_field(tag, In::PRIMARY)
            .or_else(|| exif.fields().find(|f| f.tag == tag))
    };

    if let Some(field) = find_field(Tag::Make) {
        if let Value::Ascii(ref v) = field.value {
            if let Some(s) = v.first() {
                if let Ok(string) = std::str::from_utf8(s) {
                    camera_make = Some(string.trim().to_string());
                }
            }
        }
    }
    if let Some(field) = find_field(Tag::Model) {
        if let Value::Ascii(ref v) = field.value {
            if let Some(s) = v.first() {
                if let Ok(string) = std::str::from_utf8(s) {
                    camera_model = Some(string.trim().to_string());
                }
            }
        }
    }
    if let Some(field) = find_field(Tag::LensModel) {
        if let Value::Ascii(ref v) = field.value {
            if let Some(s) = v.first() {
                if let Ok(string) = std::str::from_utf8(s) {
                    lens_model = Some(string.trim().to_string());
                }
            }
        }
    }
    if let Some(field) = find_field(Tag::PhotographicSensitivity)
        .or_else(|| find_field(Tag::ISOSpeed))
    {
        match field.value {
            Value::Short(ref v) => {
                if let Some(&iso_val) = v.first() {
                    iso = Some(iso_val as u32);
                }
            }
            Value::Long(ref v) => {
                if let Some(&iso_val) = v.first() {
                    iso = Some(iso_val);
                }
            }
            _ => {}
        }
    }
    if let Some(field) = find_field(Tag::FNumber) {
        if let Value::Rational(ref v) = field.value {
            if let Some(ratio) = v.first() {
                if ratio.denom > 0 {
                    aperture = Some(ratio.num as f32 / ratio.denom as f32);
                }
            }
        }
    }
    if let Some(field) = find_field(Tag::FocalLength) {
        if let Value::Rational(ref v) = field.value {
            if let Some(ratio) = v.first() {
                if ratio.denom > 0 {
                    focal_length = Some(ratio.num as f32 / ratio.denom as f32);
                }
            }
        }
    }
    if let Some(field) = find_field(Tag::ExposureTime) {
        if let Value::Rational(ref v) = field.value {
            if let Some(ratio) = v.first() {
                if ratio.denom > 0 {
                    if ratio.num >= ratio.denom {
                        shutter_speed = Some(format!("{}", ratio.num / ratio.denom));
                    } else {
                        shutter_speed = Some(format!("{}/{}", ratio.num, ratio.denom));
                    }
                }
            }
        }
    }
    if let Some(field) = find_field(Tag::DateTimeOriginal) {
        if let Value::Ascii(ref v) = field.value {
            if let Some(s) = v.first() {
                if let Ok(string) = std::str::from_utf8(s) {
                    taken_time = parse_exif_date(string);
                }
            }
        }
    }
    let latitude = parse_gps(exif, Tag::GPSLatitude, Tag::GPSLatitudeRef);
    let longitude = parse_gps(exif, Tag::GPSLongitude, Tag::GPSLongitudeRef);

    if let Some(field) = find_field(Tag::ImageDescription) {
        if let Value::Ascii(ref v) = field.value {
            if let Some(s) = v.first() {
                if let Ok(string) = std::str::from_utf8(s) {
                    description = Some(string.trim().to_string());
                }
            }
        }
    }

    if let Some(field) = find_field(Tag::Artist) {
        if let Value::Ascii(ref v) = field.value {
            if let Some(s) = v.first() {
                if let Ok(string) = std::str::from_utf8(s) {
                    creator = Some(string.trim().to_string());
                }
            }
        }
    }

    if let Some(field) = find_field(Tag::Copyright) {
        if let Value::Ascii(ref v) = field.value {
            if let Some(s) = v.first() {
                if let Ok(string) = std::str::from_utf8(s) {
                    copyright = Some(string.trim().to_string());
                }
            }
        }
    }
    if let Some(field) = find_field(Tag::Orientation) {
        if let Value::Short(ref v) = field.value {
            if let Some(&val) = v.first() {
                orientation = Some(val as u32);
            }
        }
    }

    let mut max_w = 0u32;
    let mut max_h = 0u32;
    for field in exif.fields() {
        let tag_num = field.tag.number();
        if tag_num == 0xC620 {
            // DefaultCropSize in DNG (Tag 50720): 2 values [width, height]
            match &field.value {
                Value::Rational(ref v) if v.len() >= 2 => {
                    if v[0].denom > 0 { max_w = max_w.max(v[0].num / v[0].denom); }
                    if v[1].denom > 0 { max_h = max_h.max(v[1].num / v[1].denom); }
                }
                Value::Long(ref v) if v.len() >= 2 => {
                    max_w = max_w.max(v[0]);
                    max_h = max_h.max(v[1]);
                }
                Value::Short(ref v) if v.len() >= 2 => {
                    max_w = max_w.max(v[0] as u32);
                    max_h = max_h.max(v[1] as u32);
                }
                _ => {}
            }
        } else if tag_num == 0xA002 || field.tag == Tag::PixelXDimension {
            match field.value {
                Value::Short(ref v) => { if let Some(&w) = v.first() { max_w = max_w.max(w as u32); } }
                Value::Long(ref v) => { if let Some(&w) = v.first() { max_w = max_w.max(w); } }
                _ => {}
            }
        } else if tag_num == 0xA003 || field.tag == Tag::PixelYDimension {
            match field.value {
                Value::Short(ref v) => { if let Some(&h) = v.first() { max_h = max_h.max(h as u32); } }
                Value::Long(ref v) => { if let Some(&h) = v.first() { max_h = max_h.max(h); } }
                _ => {}
            }
        }
    }
    if max_w > 0 { raw_width = Some(max_w); }
    if max_h > 0 { raw_height = Some(max_h); }

    ImageMetadataRecord {
        camera_make,
        camera_model,
        lens_model,
        iso,
        aperture,
        shutter_speed,
        focal_length,
        taken_time,
        latitude,
        longitude,
        description,
        creator,
        copyright,
        orientation,
        raw_width,
        raw_height,
        baseline_sharpness: None,
    }
}

/// Streams EXIF header tags directly from a seekable reader without buffering the full file.
pub fn extract_metadata_from_reader<R: std::io::BufRead + std::io::Seek>(
    reader: &mut R,
) -> Option<ImageMetadataRecord> {
    let exif = Reader::new().read_from_container(reader).ok()?;
    Some(extract_metadata_from_exif(&exif))
}

pub fn extract_metadata_from_bytes(bytes: &[u8]) -> ImageMetadataRecord {
    let mut cursor = Cursor::new(bytes);
    let mut rec = extract_metadata_from_reader(&mut cursor).unwrap_or(ImageMetadataRecord {
        camera_make: None,
        camera_model: None,
        lens_model: None,
        iso: None,
        aperture: None,
        shutter_speed: None,
        focal_length: None,
        taken_time: None,
        latitude: None,
        longitude: None,
        description: None,
        creator: None,
        copyright: None,
        orientation: None,
        raw_width: None,
        raw_height: None,
        baseline_sharpness: None,
    });

    let mut camera_make = rec.camera_make.take();
    let mut camera_model = rec.camera_model.take();
    let mut orientation = rec.orientation.take();
    let mut raw_width = rec.raw_width.take();
    let mut raw_height = rec.raw_height.take();

    // Direct TIFF IFD sweep to extract full sensor resolution (e.g. SubIFD1 raw dimensions 5184x3456)
    let len = bytes.len();
    let is_le = if len >= 4 {
        if &bytes[0..2] == b"II" { Some(true) }
        else if &bytes[0..2] == b"MM" { Some(false) }
        else { None }
    } else { None };

    if let Some(le) = is_le {
        let mut visited_ifds = std::collections::HashSet::new();
        let mut ifd_queue = Vec::new();
        if let Some(ifd0) = read_u32(bytes, 4, le) {
            ifd_queue.push(ifd0 as usize);
        }

        let mut max_tiff_w = raw_width.unwrap_or(0);
        let mut max_tiff_h = raw_height.unwrap_or(0);

        while let Some(ifd_off) = ifd_queue.pop() {
            if ifd_off == 0 || ifd_off + 2 > bytes.len() || !visited_ifds.insert(ifd_off) {
                continue;
            }
            let entry_count = match read_u16(bytes, ifd_off, le) {
                Some(c) => c as usize,
                None => continue,
            };

            let mut next_ifd_off = 0usize;
            if ifd_off + 2 + entry_count * 12 + 4 <= bytes.len() {
                if let Some(n) = read_u32(bytes, ifd_off + 2 + entry_count * 12, le) {
                    next_ifd_off = n as usize;
                }
            }
            if next_ifd_off > 0 {
                ifd_queue.push(next_ifd_off);
            }

            for k in 0..entry_count {
                let entry_off = ifd_off + 2 + k * 12;
                if entry_off + 12 > bytes.len() { break; }
                let tag = match read_u16(bytes, entry_off, le) { Some(t) => t, None => continue };
                let val = match read_u32(bytes, entry_off + 8, le) { Some(v) => v as usize, None => continue };

                if tag == 0x0100 { // ImageWidth
                    max_tiff_w = max_tiff_w.max(val as u32);
                } else if tag == 0x0101 { // ImageLength
                    max_tiff_h = max_tiff_h.max(val as u32);
                } else if tag == 0x0112 && orientation.is_none() { // Orientation
                    if let Some(orient_val) = read_u16(bytes, entry_off + 8, le) {
                        if (1..=8).contains(&orient_val) {
                            orientation = Some(orient_val as u32);
                        }
                    }
                } else if tag == 0x014A || tag == 0x8769 { // SubIFDs or ExifIFD
                    let count = read_u32(bytes, entry_off + 4, le).unwrap_or(1) as usize;
                    if count == 1 {
                        if val + 2 <= bytes.len() { ifd_queue.push(val); }
                    } else if count > 1 && count < 100 {
                        for i in 0..count {
                            let sub_off_pos = val + i * 4;
                            if let Some(sub_off) = read_u32(bytes, sub_off_pos, le) {
                                let sub_u = sub_off as usize;
                                if sub_u + 2 <= bytes.len() { ifd_queue.push(sub_u); }
                            }
                        }
                    }
                }
            }
        }

        if max_tiff_w > 0 { raw_width = Some(max_tiff_w); }
        if max_tiff_h > 0 { raw_height = Some(max_tiff_h); }
    }

    if camera_make.is_none() || camera_model.is_none() {
        if let Some(manifest) = crate::container::RawContainerManifest::parse(bytes) {
            if camera_make.is_none() {
                camera_make = manifest.camera_make;
            }
            if camera_model.is_none() {
                camera_model = manifest.camera_model.or(manifest.unique_camera_model);
            }
        }
    }

    let baseline_sharpness = Some(crate::raw::resolve_baseline_sharpness(
        bytes,
        camera_make.as_deref().unwrap_or(""),
        camera_model.as_deref().unwrap_or(""),
    ));

    ImageMetadataRecord {
        camera_make,
        camera_model,
        lens_model: rec.lens_model,
        iso: rec.iso,
        aperture: rec.aperture,
        shutter_speed: rec.shutter_speed,
        focal_length: rec.focal_length,
        taken_time: rec.taken_time,
        latitude: rec.latitude,
        longitude: rec.longitude,
        description: rec.description,
        creator: rec.creator,
        copyright: rec.copyright,
        orientation,
        raw_width,
        raw_height,
        baseline_sharpness,
    }
}
