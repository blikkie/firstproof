use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use firstproof_app_core::LibraryPhotoItem;
use firstproof_core::db::PhotoRecord;
use firstproof_engine::{format_camera_display_name, ImageMetadataRecord};
use gtk4::gdk;
use gtk4::prelude::*;

const STANDARD_FSTOPS: &[f32] = &[
    1.0, 1.1, 1.2, 1.4, 1.6, 1.8, 2.0, 2.2, 2.5, 2.8, 3.2, 3.5, 4.0, 4.5, 5.0, 5.6, 6.3, 7.1, 8.0,
    9.0, 10.0, 11.0, 13.0, 14.0, 16.0, 18.0, 20.0, 22.0, 25.0, 29.0, 32.0, 45.0, 64.0,
];

/// Formatted capture metadata displayed in the persistent Inspector header card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhotoHeaderData {
    pub file_path: String,
    pub file_name: String,
    pub ext_label: String,
    pub focal_text: Option<String>,
    pub camera_text: String,
    pub iso_text: String,
    pub aperture_text: String,
    pub shutter_text: String,
}

impl PhotoHeaderData {
    /// Resolves capture metadata purely from in-memory catalog / `LoadedPhoto` EXIF state
    /// (strictly zero main-thread disk or SQLite I/O).
    pub fn resolve(
        file_path: &str,
        item: Option<&LibraryPhotoItem>,
        record: Option<&PhotoRecord>,
        loaded_exif: Option<&ImageMetadataRecord>,
    ) -> Self {
        let p = Path::new(file_path);
        let file_name = item
            .map(|i| i.file_name.clone())
            .or_else(|| p.file_name().and_then(|s| s.to_str()).map(str::to_string))
            .unwrap_or_else(|| file_path.to_string());
        let ext_label = p
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_uppercase();

        let make = record
            .and_then(|r| r.camera_make.as_deref())
            .or_else(|| item.and_then(|i| i.camera_make.as_deref()))
            .or_else(|| loaded_exif.and_then(|m| m.camera_make.as_deref()));
        let model = record
            .and_then(|r| r.camera_model.as_deref())
            .or_else(|| item.and_then(|i| i.camera_model.as_deref()))
            .or_else(|| loaded_exif.and_then(|m| m.camera_model.as_deref()));
        let focal = record
            .and_then(|r| r.focal_length)
            .or_else(|| item.and_then(|i| i.focal_length))
            .or_else(|| loaded_exif.and_then(|m| m.focal_length));
        let iso = record
            .and_then(|r| r.iso)
            .or_else(|| loaded_exif.and_then(|m| m.iso));
        let aperture = record
            .and_then(|r| r.aperture)
            .or_else(|| loaded_exif.and_then(|m| m.aperture));
        let shutter = record
            .and_then(|r| r.shutter_speed.as_deref())
            .or_else(|| loaded_exif.and_then(|m| m.shutter_speed.as_deref()));

        Self {
            file_path: file_path.to_string(),
            file_name,
            ext_label,
            focal_text: format_focal_length_mm(focal),
            camera_text: format_camera_label(make, model),
            iso_text: format_iso(iso),
            aperture_text: format_aperture(aperture),
            shutter_text: format_shutter_speed(shutter),
        }
    }
}

pub fn format_camera_label(make: Option<&str>, model: Option<&str>) -> String {
    format_camera_display_name(make, model).unwrap_or_else(|| "\u{2014}".to_string())
}

pub fn format_focal_length_mm(focal: Option<f32>) -> Option<String> {
    let val = focal?;
    if !val.is_finite() || val <= 0.0 {
        return None;
    }
    Some(format!("{}mm", val.round() as i32))
}

pub fn format_iso(iso: Option<u32>) -> String {
    match iso {
        Some(v) if v > 0 => v.to_string(),
        _ => "\u{2014}".to_string(),
    }
}

pub fn format_aperture(val: Option<f32>) -> String {
    let Some(v) = val.filter(|v| v.is_finite() && *v > 0.0) else {
        return "\u{2014}".to_string();
    };
    for &fstop in STANDARD_FSTOPS {
        if (v - fstop).abs() / fstop < 0.03 {
            return format_f_number(fstop);
        }
    }
    let rounded = (v * 10.0).round() / 10.0;
    format_f_number(rounded)
}

fn format_f_number(val: f32) -> String {
    let int_val = val.round() as i32;
    if (val - int_val as f32).abs() < 0.05 {
        format!("f/{int_val}")
    } else {
        format!("f/{val:.1}")
    }
}

pub fn format_shutter_speed(shutter: Option<&str>) -> String {
    let Some(s) = shutter.map(str::trim).filter(|s| !s.is_empty()) else {
        return "\u{2014}".to_string();
    };
    if s.ends_with('s') {
        return s.to_string();
    }
    if s.contains('/') {
        return format!("{s}s");
    }
    if let Ok(val) = s.parse::<f64>() {
        if val > 0.0 {
            if val >= 0.4 {
                let rounded = (val * 10.0).round() / 10.0;
                if (rounded - rounded.round()).abs() < 0.05 {
                    return format!("{}s", rounded.round() as i32);
                }
                return format!("{rounded:.1}s");
            }
            let denom = (1.0 / val).round().max(1.0) as i32;
            return format!("1/{denom}s");
        }
    }
    format!("{s}s")
}

/// Extracts the trailing filename component from a path string for clipboard actions.
pub fn extract_filename(file_path: &str) -> String {
    Path::new(file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(file_path)
        .to_string()
}

/// Persistent header card displaying filename, format/focal badges, camera, and exposure triangle.
pub struct PhotoHeaderCard {
    root: gtk4::Box,
    filename_label: gtk4::Label,
    ext_badge: gtk4::Label,
    focal_label: gtk4::Label,
    camera_value: gtk4::Label,
    iso_value: gtk4::Label,
    aperture_value: gtk4::Label,
    shutter_value: gtk4::Label,
    active_path: Rc<RefCell<String>>,
}

impl PhotoHeaderCard {
    pub fn build(parent: &gtk4::Box) -> Rc<Self> {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 7);
        root.add_css_class("photo-header-card");

        let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let filename_label = gtk4::Label::new(None);
        filename_label.set_xalign(0.0);
        filename_label.set_hexpand(true);
        filename_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
        filename_label.add_css_class("photo-header-filename");
        top_row.append(&filename_label);

        let active_path = Rc::new(RefCell::new(String::new()));
        let copy_btn = gtk4::Button::from_icon_name("edit-copy-symbolic");
        copy_btn.add_css_class("flat");
        copy_btn.set_tooltip_text(Some("Copy file path"));
        let ap_ref = Rc::clone(&active_path);
        copy_btn.connect_clicked(move |_| {
            let path = ap_ref.borrow().clone();
            if !path.is_empty() {
                if let Some(display) = gdk::Display::default() {
                    display.clipboard().set_text(&path);
                }
            }
        });
        top_row.append(&copy_btn);
        root.append(&top_row);

        let meta_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let ext_badge = gtk4::Label::new(None);
        ext_badge.add_css_class("badge-raw");
        let focal_label = gtk4::Label::new(None);
        focal_label.add_css_class("slider-readout");
        meta_row.append(&ext_badge);
        meta_row.append(&focal_label);
        root.append(&meta_row);

        let (camera_box, camera_value) = build_exif_badge("CAMERA", true);
        root.append(&camera_box);

        let triangle = gtk4::Box::new(gtk4::Orientation::Horizontal, 5);
        triangle.set_homogeneous(true);
        let (iso_box, iso_value) = build_exif_badge("ISO", false);
        let (ap_box, aperture_value) = build_exif_badge("APERTURE", false);
        let (sh_box, shutter_value) = build_exif_badge("SHUTTER", false);
        triangle.append(&iso_box);
        triangle.append(&ap_box);
        triangle.append(&sh_box);
        root.append(&triangle);

        attach_header_context_menu(&root, &active_path);

        parent.append(&root);
        Rc::new(Self {
            root,
            filename_label,
            ext_badge,
            focal_label,
            camera_value,
            iso_value,
            aperture_value,
            shutter_value,
            active_path,
        })
    }

    pub fn update(&self, data: Option<&PhotoHeaderData>) {
        let Some(d) = data else {
            self.root.set_visible(false);
            self.active_path.borrow_mut().clear();
            return;
        };
        *self.active_path.borrow_mut() = d.file_path.clone();
        self.root.set_visible(true);
        self.filename_label.set_text(&d.file_name);
        self.root.set_tooltip_text(Some(&d.file_path));
        self.ext_badge.set_visible(!d.ext_label.is_empty());
        self.ext_badge.set_text(&d.ext_label);
        if let Some(ref fl) = d.focal_text {
            self.focal_label.set_text(fl);
            self.focal_label.set_visible(true);
        } else {
            self.focal_label.set_visible(false);
        }
        self.camera_value.set_text(&d.camera_text);
        self.iso_value.set_text(&d.iso_text);
        self.aperture_value.set_text(&d.aperture_text);
        self.shutter_value.set_text(&d.shutter_text);
    }
}

fn build_exif_badge(title: &str, left_align: bool) -> (gtk4::Box, gtk4::Label) {
    let box_ui = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
    box_ui.add_css_class("exif-badge");
    box_ui.set_hexpand(true);

    let lbl = gtk4::Label::new(Some(title));
    lbl.add_css_class("exif-badge-label");
    lbl.set_xalign(if left_align { 0.0 } else { 0.5 });

    let val = gtk4::Label::new(Some("\u{2014}"));
    val.add_css_class("exif-badge-value");
    val.set_xalign(if left_align { 0.0 } else { 0.5 });
    if left_align {
        val.set_wrap(true);
    } else {
        val.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    }

    box_ui.append(&lbl);
    box_ui.append(&val);
    (box_ui, val)
}

fn attach_header_context_menu(root: &gtk4::Box, active_path: &Rc<RefCell<String>>) {
    let pop = gtk4::Popover::new();
    pop.set_has_arrow(false);
    pop.set_parent(root);
    let menu = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    menu.set_margin_top(4);
    menu.set_margin_bottom(4);
    menu.set_margin_start(4);
    menu.set_margin_end(4);

    let add_item = |label: &str, handler: Box<dyn Fn(String)>| {
        let btn = gtk4::Button::with_label(label);
        btn.add_css_class("flat");
        if let Some(lbl) = btn.child().and_downcast::<gtk4::Label>() {
            lbl.set_xalign(0.0);
        }
        let ap_ref = Rc::clone(active_path);
        let pop_w = pop.downgrade();
        btn.connect_clicked(move |_| {
            if let Some(p) = pop_w.upgrade() {
                p.popdown();
            }
            let path = ap_ref.borrow().clone();
            if !path.is_empty() {
                handler(path);
            }
        });
        menu.append(&btn);
    };

    add_item(
        "Copy Filename",
        Box::new(|path| {
            if let Some(display) = gdk::Display::default() {
                display.clipboard().set_text(&extract_filename(&path));
            }
        }),
    );
    add_item(
        "Copy Full Path",
        Box::new(|path| {
            if let Some(display) = gdk::Display::default() {
                display.clipboard().set_text(&path);
            }
        }),
    );
    add_item(
        "Reveal in File Manager",
        Box::new(|path| {
            let file = gtk4::gio::File::for_path(&path);
            let launcher = gtk4::FileLauncher::new(Some(&file));
            launcher.open_containing_folder(
                None::<&gtk4::Window>,
                None::<&gtk4::gio::Cancellable>,
                |res| {
                    if let Err(err) = res {
                        eprintln!("firstproof-linux: reveal in file manager failed: {err}");
                    }
                },
            );
        }),
    );

    pop.set_child(Some(&menu));
    let rclick = gtk4::GestureClick::new();
    rclick.set_button(3);
    let ap_rc = Rc::clone(active_path);
    let pop_rc = pop.downgrade();
    rclick.connect_pressed(move |_g, _n, x, y| {
        if ap_rc.borrow().is_empty() {
            return;
        }
        if let Some(p) = pop_rc.upgrade() {
            p.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            p.popup();
        }
    });
    root.add_controller(rclick);

    let pop_d = pop.downgrade();
    root.connect_destroy(move |_| {
        if let Some(p) = pop_d.upgrade() {
            p.unparent();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_exif_badges_concisely_for_header_card() {
        assert_eq!(
            format_camera_label(Some("SONY"), Some("ILCE-7M4")),
            "SONY ILCE-7M4"
        );
        assert_eq!(
            format_camera_label(Some("Canon"), Some("Canon EOS R5")),
            "Canon EOS R5"
        );
        assert_eq!(format_camera_label(None, None), "\u{2014}");

        assert_eq!(format_focal_length_mm(Some(50.0)), Some("50mm".to_string()));
        assert_eq!(format_focal_length_mm(Some(0.0)), None);
        assert_eq!(format_iso(Some(800)), "800");
        assert_eq!(format_iso(None), "\u{2014}");
        assert_eq!(format_aperture(Some(2.83)), "f/2.8");
        assert_eq!(format_aperture(Some(8.0)), "f/8");
        assert_eq!(format_shutter_speed(Some("0.004")), "1/250s");
        assert_eq!(format_shutter_speed(Some("1/125")), "1/125s");
        assert_eq!(format_shutter_speed(Some("2.0")), "2s");
    }

    #[test]
    fn extracts_filename_for_header_context_menu() {
        assert_eq!(extract_filename("/photos/2026/IMG_0042.DNG"), "IMG_0042.DNG");
        assert_eq!(extract_filename("bare_frame.raf"), "bare_frame.raf");
        assert_eq!(extract_filename(""), "");
    }
}
