use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use firstproof_app_core::LibraryPhotoItem;
use firstproof_core::db::PhotoRecord;
use firstproof_core::xmp::read_xmp_file;
use firstproof_engine::{normalize_catalog_status, ImageMetadataRecord};
use gtk4::prelude::*;

use super::photo_header_card::{PhotoHeaderCard, PhotoHeaderData};
use crate::io::has_adjacent_xmp_sidecar;
use crate::state::DarkroomAppState;

/// Editable IPTC metadata payload saved to SQLite + `.xmp` sidecars from Grid Culling mode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetadataEditPayload {
    pub title: Option<String>,
    pub description: Option<String>,
    pub keywords: Option<String>,
    pub creator: Option<String>,
    pub copyright: Option<String>,
}

/// Action hooks invoked from the Grid-mode Culling & EXIF/IPTC Metadata panel.
pub struct CullingInspectorCallbacks {
    pub on_set_rating: Rc<dyn Fn(i32)>,
    pub on_set_status: Rc<dyn Fn(&'static str)>,
    pub on_open_detail: Rc<dyn Fn()>,
    pub on_save_metadata: Rc<dyn Fn(String, MetadataEditPayload)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum RenderedTarget {
    Uninitialized,
    Empty,
    Multi { count: usize, has_active: bool },
    Single(String),
}

enum CullingSnapshot {
    Empty,
    Multi {
        count: usize,
        has_active: bool,
    },
    Single {
        item: Box<LibraryPhotoItem>,
        record: Option<Box<PhotoRecord>>,
        loaded_exif: Option<Box<ImageMetadataRecord>>,
        iptc: MetadataEditPayload,
        has_xmp_sidecar: bool,
    },
}

/// Context-sensitive right inspector shown in Grid mode (hides Detail-only develop sliders).
pub struct CullingInspectorPanel {
    container: gtk4::Box,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: CullingInspectorCallbacks,
    rendered_target: RefCell<RenderedTarget>,
}

impl CullingInspectorPanel {
    pub fn build(
        container: gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: CullingInspectorCallbacks,
    ) -> Rc<Self> {
        let panel = Rc::new(Self {
            container,
            state,
            callbacks,
            rendered_target: RefCell::new(RenderedTarget::Uninitialized),
        });
        panel.refresh();
        panel
    }

    pub fn refresh(&self) {
        let current_target = {
            let st = self.state.borrow();
            resolve_rendered_target(&st)
        };
        if current_target == *self.rendered_target.borrow()
            && container_has_focused_editable(&self.container)
        {
            return;
        }
        self.refresh_forced();
    }

    pub fn refresh_forced(&self) {
        let (target, snapshot) = {
            let st = self.state.borrow();
            let target = resolve_rendered_target(&st);
            let snapshot = match &target {
                RenderedTarget::Uninitialized | RenderedTarget::Empty => CullingSnapshot::Empty,
                RenderedTarget::Multi { count, has_active } => CullingSnapshot::Multi {
                    count: *count,
                    has_active: *has_active,
                },
                RenderedTarget::Single(target_path) => {
                    if let Some(item) = st.library.get_item(target_path).cloned() {
                        let record = st
                            .db
                            .as_ref()
                            .and_then(|db| db.get_photo(target_path).ok().flatten())
                            .map(Box::new);
                        let has_xmp_sidecar = has_adjacent_xmp_sidecar(Path::new(target_path));
                        let iptc = resolve_iptc_payload(
                            target_path,
                            &item,
                            record.as_deref(),
                            has_xmp_sidecar,
                            st.iptc_overrides.get(target_path),
                        );
                        let loaded_exif = st
                            .active_photo
                            .as_ref()
                            .filter(|p| p.path.to_string_lossy() == *target_path)
                            .map(|p| Box::new(p.exif.clone()));
                        CullingSnapshot::Single {
                            item: Box::new(item),
                            record,
                            loaded_exif,
                            iptc,
                            has_xmp_sidecar,
                        }
                    } else {
                        CullingSnapshot::Empty
                    }
                }
            };
            (target, snapshot)
        };
        *self.rendered_target.borrow_mut() = target;

        while let Some(child) = self.container.first_child() {
            self.container.remove(&child);
        }

        match snapshot {
            CullingSnapshot::Empty => {
                let lbl = gtk4::Label::new(Some("Select a photo to cull or inspect metadata."));
                lbl.set_wrap(true);
                lbl.set_xalign(0.0);
                lbl.add_css_class("slider-readout");
                self.container.append(&lbl);
            }
            CullingSnapshot::Multi { count, has_active } => {
                let title = gtk4::Label::new(Some(&format!("{count} Photos Selected")));
                title.set_xalign(0.0);
                title.add_css_class("inspector-section-title");
                self.container.append(&title);

                let hint = gtk4::Label::new(Some(
                    "Apply batch star ratings (0-5) or pick/reject flags across selected frames.",
                ));
                hint.set_wrap(true);
                hint.set_xalign(0.0);
                hint.add_css_class("slider-readout");
                self.container.append(&hint);

                self.append_culling_controls(None, None);
                if has_active {
                    self.append_develop_button();
                }
            }
            CullingSnapshot::Single {
                item,
                record,
                loaded_exif,
                iptc,
                has_xmp_sidecar,
            } => {
                let header_data = PhotoHeaderData::resolve(
                    &item.path,
                    Some(&item),
                    record.as_deref(),
                    loaded_exif.as_deref(),
                );
                let card = PhotoHeaderCard::build(&self.container);
                card.update(Some(&header_data));
                let norm_status = normalize_catalog_status(&item.status);
                self.append_culling_controls(Some(item.rating), Some(norm_status));
                self.append_develop_button();
                self.append_exif_section(&item, record.as_deref(), has_xmp_sidecar);
                self.append_iptc_editor(&item.path, &iptc);
            }
        }
    }

    fn append_culling_controls(&self, current_rating: Option<i32>, current_status: Option<&str>) {
        let hdr = gtk4::Label::new(Some("CULL & RATING"));
        hdr.set_xalign(0.0);
        hdr.add_css_class("inspector-section-title");
        self.container.append(&hdr);

        let stars_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        stars_row.add_css_class("linked");
        for star in 0..=5 {
            let label = if star == 0 {
                "0".to_string()
            } else {
                format!("{star}★")
            };
            let btn = gtk4::Button::with_label(&label);
            btn.set_hexpand(true);
            if current_rating == Some(star) && star > 0 {
                btn.add_css_class("cull-btn-active");
            }
            let cb = Rc::clone(&self.callbacks.on_set_rating);
            btn.connect_clicked(move |_| cb(star));
            stars_row.append(&btn);
        }
        self.container.append(&stars_row);

        let flags_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        flags_row.add_css_class("linked");
        for (label, status_val, active_cls) in [
            ("Pick (P)", "Pick", Some("cull-pick-active")),
            ("Reject (X)", "Reject", Some("cull-reject-active")),
            ("Clear (U)", "None", None),
        ] {
            let btn = gtk4::Button::with_label(label);
            btn.set_hexpand(true);
            if let Some(cls) = active_cls {
                if current_status == Some(&status_val.to_ascii_lowercase()) {
                    btn.add_css_class(cls);
                }
            }
            let cb = Rc::clone(&self.callbacks.on_set_status);
            btn.connect_clicked(move |_| cb(status_val));
            flags_row.append(&btn);
        }
        self.container.append(&flags_row);
    }

    fn append_develop_button(&self) {
        let btn = gtk4::Button::with_label("Open in Detail View (Return / D)");
        btn.add_css_class("suggested-action");
        let cb = Rc::clone(&self.callbacks.on_open_detail);
        btn.connect_clicked(move |_| cb());
        self.container.append(&btn);
    }

    fn append_exif_section(
        &self,
        item: &LibraryPhotoItem,
        record: Option<&PhotoRecord>,
        has_xmp_sidecar: bool,
    ) {
        self.container
            .append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        let hdr = gtk4::Label::new(Some("CAPTURE METADATA"));
        hdr.set_xalign(0.0);
        hdr.add_css_class("inspector-section-title");
        self.container.append(&hdr);

        let cam_name = [
            item.camera_make.as_deref().unwrap_or("").trim(),
            item.camera_model.as_deref().unwrap_or("").trim(),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
        if !cam_name.is_empty() {
            append_meta_row(&self.container, "Camera", &cam_name);
        }
        if let Some(ref lens) = item.lens_model {
            if !lens.trim().is_empty() {
                append_meta_row(&self.container, "Lens", lens.trim());
            }
        }
        if let Some(fl) = item.focal_length {
            append_meta_row(&self.container, "Focal Length", &format!("{fl:.0} mm"));
        }
        if let Some(rec) = record {
            if let Some(iso) = rec.iso {
                append_meta_row(&self.container, "ISO", &iso.to_string());
            }
            if let Some(ap) = rec.aperture {
                append_meta_row(&self.container, "Aperture", &format!("f/{ap:.1}"));
            }
            if let Some(ref ss) = rec.shutter_speed {
                if !ss.is_empty() {
                    let formatted =
                        crate::widgets::photo_header_card::format_shutter_speed(Some(ss));
                    append_meta_row(&self.container, "Shutter", &formatted);
                }
            }
            if let (Some(lat), Some(lon)) = (rec.latitude, rec.longitude) {
                append_meta_row(&self.container, "GPS", &format!("{lat:.4}, {lon:.4}"));
            }
            if rec.file_size > 0 {
                append_meta_row(&self.container, "File Size", &format_size(rec.file_size));
            }
        }
        append_meta_row(
            &self.container,
            "XMP Sidecar",
            if has_xmp_sidecar { "Present" } else { "None" },
        );
    }

    fn append_iptc_editor(&self, path: &str, iptc: &MetadataEditPayload) {
        self.container
            .append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        let hdr = gtk4::Label::new(Some("IPTC METADATA"));
        hdr.set_xalign(0.0);
        hdr.add_css_class("inspector-section-title");
        self.container.append(&hdr);

        let title_entry = add_entry_field(
            &self.container,
            "Title / Headline",
            iptc.title.as_deref().unwrap_or(""),
        );
        let keywords_entry = add_entry_field(
            &self.container,
            "Keywords (comma-separated)",
            iptc.keywords.as_deref().unwrap_or(""),
        );
        let creator_entry = add_entry_field(
            &self.container,
            "Creator",
            iptc.creator.as_deref().unwrap_or(""),
        );
        let copyright_entry = add_entry_field(
            &self.container,
            "Copyright",
            iptc.copyright.as_deref().unwrap_or(""),
        );
        let desc_entry = add_entry_field(
            &self.container,
            "Description / Notes",
            iptc.description.as_deref().unwrap_or(""),
        );

        let save_btn = gtk4::Button::with_label("Save Metadata");
        let path_owned = path.to_string();
        let cb = Rc::clone(&self.callbacks.on_save_metadata);
        let te = title_entry.clone();
        let ke = keywords_entry.clone();
        let ce = creator_entry.clone();
        let cpe = copyright_entry.clone();
        let de = desc_entry.clone();
        let commit_fn: Rc<dyn Fn()> = Rc::new(move || {
            let payload = MetadataEditPayload {
                title: opt_trimmed(&te),
                keywords: opt_trimmed(&ke),
                creator: opt_trimmed(&ce),
                copyright: opt_trimmed(&cpe),
                description: opt_trimmed(&de),
            };
            cb(path_owned.clone(), payload);
        });
        for entry in [
            &title_entry,
            &keywords_entry,
            &creator_entry,
            &copyright_entry,
            &desc_entry,
        ] {
            let cf = Rc::clone(&commit_fn);
            entry.connect_activate(move |_| cf());
        }
        let cf_btn = Rc::clone(&commit_fn);
        save_btn.connect_clicked(move |_| cf_btn());
        self.container.append(&save_btn);
    }
}

fn opt_trimmed(entry: &gtk4::Entry) -> Option<String> {
    let text = entry.text();
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn add_entry_field(container: &gtk4::Box, placeholder: &str, value: &str) -> gtk4::Entry {
    let entry = gtk4::Entry::new();
    entry.set_placeholder_text(Some(placeholder));
    entry.set_text(value);
    container.append(&entry);
    entry
}

fn append_meta_row(container: &gtk4::Box, label: &str, value: &str) {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let k = gtk4::Label::new(Some(label));
    k.set_xalign(0.0);
    k.add_css_class("slider-readout");
    let v = gtk4::Label::new(Some(value));
    v.set_xalign(1.0);
    v.set_hexpand(true);
    v.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    v.add_css_class("slider-name");
    row.append(&k);
    row.append(&v);
    container.append(&row);
}

fn format_size(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b >= 1_000_000.0 {
        format!("{:.1} MB", b / 1_000_000.0)
    } else if b >= 1_000.0 {
        format!("{:.0} KB", b / 1_000.0)
    } else {
        format!("{bytes} B")
    }
}

fn resolve_rendered_target(st: &DarkroomAppState) -> RenderedTarget {
    let selected = st.library.selected_paths();
    let active = st.library.active_path().map(str::to_string);
    if selected.len() > 1 {
        RenderedTarget::Multi {
            count: selected.len(),
            has_active: active.is_some(),
        }
    } else if let Some(target_path) = active.or_else(|| selected.into_iter().next()) {
        RenderedTarget::Single(target_path)
    } else {
        RenderedTarget::Empty
    }
}

fn resolve_iptc_payload(
    target_path: &str,
    item: &LibraryPhotoItem,
    record: Option<&PhotoRecord>,
    has_xmp_sidecar: bool,
    override_payload: Option<&MetadataEditPayload>,
) -> MetadataEditPayload {
    if let Some(r) = record {
        return MetadataEditPayload {
            title: r.title.clone(),
            description: r.description.clone(),
            keywords: r.keywords.clone().or_else(|| item.keywords.clone()),
            creator: r.creator.clone(),
            copyright: r.copyright.clone(),
        };
    }
    if let Some(cached) = override_payload {
        return MetadataEditPayload {
            keywords: cached.keywords.clone().or_else(|| item.keywords.clone()),
            ..cached.clone()
        };
    }
    if has_xmp_sidecar {
        if let Ok(xmp) = read_xmp_file(Path::new(target_path)) {
            let keywords = (!xmp.keywords.is_empty())
                .then(|| xmp.keywords.join(", "))
                .or_else(|| item.keywords.clone());
            return MetadataEditPayload {
                title: xmp.title,
                description: xmp.description,
                keywords,
                creator: xmp.creator,
                copyright: xmp.copyright,
            };
        }
    }
    MetadataEditPayload {
        keywords: item.keywords.clone(),
        ..MetadataEditPayload::default()
    }
}

fn container_has_focused_editable(root: &gtk4::Box) -> bool {
    let Some(gtk_root) = root.root() else {
        return false;
    };
    let Some(mut widget) = RootExt::focus(&gtk_root) else {
        return false;
    };
    let root_widget: gtk4::Widget = root.clone().upcast();
    let mut saw_editable = false;
    loop {
        if widget.is::<gtk4::Editable>() || widget.is::<gtk4::TextView>() {
            saw_editable = true;
        }
        if widget == root_widget {
            return saw_editable;
        }
        let Some(parent) = widget.parent() else {
            return false;
        };
        widget = parent;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::write_xmp_atomic_for_photo;
    use firstproof_engine::XmpData;
    use std::fs;

    #[test]
    fn dbless_iptc_hydrates_from_override_and_xmp_without_blanking() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_iptc_hydrate_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("DSC0099.ARW");
        fs::write(&p, b"stub").unwrap();
        let mut xmp = XmpData::default();
        xmp.title = Some("Alpenglow".to_string());
        xmp.creator = Some("R. Designer".to_string());
        xmp.copyright = Some("2026".to_string());
        xmp.description = Some("Dusk ridge".to_string());
        xmp.keywords = vec!["mountain".to_string(), "ridge".to_string()];
        write_xmp_atomic_for_photo(&p, &xmp).unwrap();

        let p_str = p.to_string_lossy().to_string();
        let item = LibraryPhotoItem::from_path(p_str.clone());
        let from_xmp = resolve_iptc_payload(&p_str, &item, None, true, None);
        assert_eq!(from_xmp.title.as_deref(), Some("Alpenglow"));
        assert_eq!(from_xmp.creator.as_deref(), Some("R. Designer"));
        assert_eq!(from_xmp.copyright.as_deref(), Some("2026"));
        assert_eq!(from_xmp.description.as_deref(), Some("Dusk ridge"));
        assert_eq!(from_xmp.keywords.as_deref(), Some("mountain, ridge"));

        let cached = MetadataEditPayload {
            title: Some("Updated Title".to_string()),
            creator: None,
            copyright: None,
            description: Some("Updated notes".to_string()),
            keywords: Some("alpine".to_string()),
        };
        let from_cache = resolve_iptc_payload(&p_str, &item, None, true, Some(&cached));
        assert_eq!(from_cache.title.as_deref(), Some("Updated Title"));
        assert_eq!(from_cache.description.as_deref(), Some("Updated notes"));
        assert_eq!(from_cache.keywords.as_deref(), Some("alpine"));

        let _ = fs::remove_dir_all(&dir);
    }
}
