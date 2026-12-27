use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::{format_gps_coordinates, parse_gps_coordinates};
use gtk4::glib;
use gtk4::prelude::*;

use super::culling_inspector::MetadataEditPayload;
use super::photo_header_card::{PhotoHeaderCard, PhotoHeaderData};
use crate::state::DarkroomAppState;

/// Detail-mode left sidebar mirroring macOS `MetadataSidebarView`: read-only EXIF/capture
/// card, editable/removable GPS coordinates with map launch, XMP sidecar size, and editable
/// IPTC metadata with 400ms debounced auto-save and flush on photo switch / view change.
pub struct MetadataSidebarPanel {
    header_card: Rc<PhotoHeaderCard>,
    capture_box: gtk4::Box,
    gps_entry: gtk4::Entry,
    gps_clear_btn: gtk4::Button,
    gps_map_btn: gtk4::Button,
    gps_status_lbl: gtk4::Label,
    saved_gps: RefCell<Option<(f64, f64)>>,
    title_entry: gtk4::Entry,
    desc_buffer: gtk4::TextBuffer,
    keywords_entry: gtk4::Entry,
    creator_entry: gtk4::Entry,
    copyright_entry: gtk4::Entry,
    save_status_lbl: gtk4::Label,
    active_path: RefCell<Option<String>>,
    pending_timer: Rc<RefCell<Option<glib::SourceId>>>,
    dirty_path: Rc<RefCell<Option<String>>>,
    is_syncing: Rc<Cell<bool>>,
    is_flushing: Cell<bool>,
    state: Rc<RefCell<DarkroomAppState>>,
    on_save_metadata: Rc<dyn Fn(String, MetadataEditPayload)>,
    on_save_gps: Rc<dyn Fn(String, Option<(f64, f64)>)>,
}

impl MetadataSidebarPanel {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        on_save_metadata: Rc<dyn Fn(String, MetadataEditPayload)>,
        on_save_gps: Rc<dyn Fn(String, Option<(f64, f64)>)>,
    ) -> Rc<Self> {
        let header_card = PhotoHeaderCard::build(container);
        header_card.update(None);

        let capture_box = build_collapsible_section(container, "CAPTURE & FILE");
        let gps_box = build_collapsible_section(container, "LOCATION & GPS");
        let gps_entry =
            add_labeled_entry(&gps_box, "Coordinates", "lat, lon (e.g. 37.7749, -122.4194)");
        let gps_btns = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let gps_apply_btn = gtk4::Button::with_label("Apply");
        gps_apply_btn.add_css_class("flat");
        let gps_clear_btn = gtk4::Button::with_label("Clear");
        gps_clear_btn.add_css_class("flat");
        gps_clear_btn.set_sensitive(false);
        let gps_map_btn = gtk4::Button::with_label("Open in Maps");
        gps_map_btn.add_css_class("flat");
        gps_map_btn.set_sensitive(false);
        gps_btns.append(&gps_apply_btn);
        gps_btns.append(&gps_clear_btn);
        gps_btns.append(&gps_map_btn);
        gps_box.append(&gps_btns);
        let gps_status_lbl = gtk4::Label::new(None);
        gps_status_lbl.set_xalign(0.0);
        gps_status_lbl.set_wrap(true);
        gps_status_lbl.add_css_class("slider-readout");
        gps_status_lbl.set_visible(false);
        gps_box.append(&gps_status_lbl);

        let iptc_box = build_collapsible_section(container, "IPTC METADATA");

        let title_entry = add_labeled_entry(&iptc_box, "Title", "Add title...");
        let desc_lbl = gtk4::Label::new(Some("Description"));
        desc_lbl.set_xalign(0.0);
        desc_lbl.add_css_class("slider-readout");
        let desc_view = gtk4::TextView::new();
        desc_view.set_wrap_mode(gtk4::WrapMode::WordChar);
        desc_view.set_left_margin(6);
        desc_view.set_right_margin(6);
        desc_view.set_top_margin(4);
        desc_view.set_bottom_margin(4);
        let desc_buffer = desc_view.buffer();
        let desc_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .min_content_height(76)
            .child(&desc_view)
            .build();
        desc_scroll.add_css_class("instrument-surface");
        iptc_box.append(&desc_lbl);
        iptc_box.append(&desc_scroll);

        let keywords_entry =
            add_labeled_entry(&iptc_box, "Keywords", "comma, separated, keywords");
        let creator_entry = add_labeled_entry(&iptc_box, "Creator", "Photographer name");
        let copyright_entry = add_labeled_entry(&iptc_box, "Copyright", "Copyright notice");

        let save_status_lbl = gtk4::Label::new(None);
        save_status_lbl.set_xalign(0.0);
        save_status_lbl.add_css_class("slider-readout");
        save_status_lbl.set_visible(false);
        iptc_box.append(&save_status_lbl);

        let pending_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let timer_destroy = Rc::clone(&pending_timer);
        container.connect_destroy(move |_| {
            if let Some(src) = timer_destroy.borrow_mut().take() {
                src.remove();
            }
        });

        let panel = Rc::new(Self {
            header_card,
            capture_box,
            gps_entry: gps_entry.clone(),
            gps_clear_btn: gps_clear_btn.clone(),
            gps_map_btn: gps_map_btn.clone(),
            gps_status_lbl,
            saved_gps: RefCell::new(None),
            title_entry: title_entry.clone(),
            desc_buffer: desc_buffer.clone(),
            keywords_entry: keywords_entry.clone(),
            creator_entry: creator_entry.clone(),
            copyright_entry: copyright_entry.clone(),
            save_status_lbl,
            active_path: RefCell::new(None),
            pending_timer,
            dirty_path: Rc::new(RefCell::new(None)),
            is_syncing: Rc::new(Cell::new(false)),
            is_flushing: Cell::new(false),
            state,
            on_save_metadata,
            on_save_gps,
        });

        let pw_gps_apply = Rc::downgrade(&panel);
        gps_apply_btn.connect_clicked(move |_| {
            if let Some(p) = pw_gps_apply.upgrade() {
                p.commit_gps_from_entry();
            }
        });
        let pw_gps_enter = Rc::downgrade(&panel);
        gps_entry.connect_activate(move |_| {
            if let Some(p) = pw_gps_enter.upgrade() {
                p.commit_gps_from_entry();
            }
        });
        let pw_gps_clear = Rc::downgrade(&panel);
        gps_clear_btn.connect_clicked(move |_| {
            if let Some(p) = pw_gps_clear.upgrade() {
                p.apply_gps_value(None);
            }
        });
        let pw_gps_map = Rc::downgrade(&panel);
        gps_map_btn.connect_clicked(move |btn| {
            let Some(p) = pw_gps_map.upgrade() else { return };
            let Some((lat, lon)) = *p.saved_gps.borrow() else { return };
            let url = format!("https://www.openstreetmap.org/?mlat={lat:.6}&mlon={lon:.6}#map=15/{lat:.6}/{lon:.6}");
            let win = btn.root().and_downcast::<gtk4::Window>();
            gtk4::UriLauncher::new(&url).launch(win.as_ref(), None::<&gtk4::gio::Cancellable>, |res| {
                if let Err(err) = res {
                    eprintln!("firstproof-linux: open map failed: {err}");
                }
            });
        });

        for entry in [&title_entry, &keywords_entry, &creator_entry, &copyright_entry] {
            let pw = Rc::downgrade(&panel);
            entry.connect_changed(move |_| {
                if let Some(p) = pw.upgrade() {
                    p.schedule_debounced_save();
                }
            });
        }
        let pw_desc = Rc::downgrade(&panel);
        desc_buffer.connect_changed(move |_| {
            if let Some(p) = pw_desc.upgrade() {
                p.schedule_debounced_save();
            }
        });

        panel
    }

    pub fn refresh(&self) {
        if self.is_flushing.get() {
            return;
        }
        let data = {
            let st = self.state.borrow();
            let Some(photo) = st.active_photo.as_ref() else {
                return;
            };
            let path = photo.path.to_string_lossy().to_string();
            let item = st.library.get_item(&path);
            let header = PhotoHeaderData::resolve(&path, item, None, Some(&photo.exif));
            let exif = photo.exif.clone();
            let dims = (photo.width, photo.height);
            let xmp_bytes = photo.xmp_byte_size;
            let (iptc, gps) = if let Some(rec) = st
                .db
                .as_ref()
                .and_then(|db| db.get_photo(&path).ok().flatten())
            {
                let payload = if let Some(ov) = st.iptc_overrides.get(&path) {
                    ov.clone()
                } else {
                    MetadataEditPayload {
                        title: rec.title,
                        description: rec.description,
                        keywords: rec.keywords,
                        creator: rec.creator,
                        copyright: rec.copyright,
                    }
                };
                let coords = rec.latitude.zip(rec.longitude);
                (payload, coords)
            } else {
                let payload = if let Some(ov) = st.iptc_overrides.get(&path) {
                    ov.clone()
                } else {
                    MetadataEditPayload {
                        title: None,
                        description: photo.exif.description.clone(),
                        keywords: item.and_then(|i| i.keywords.clone()),
                        creator: photo.exif.creator.clone(),
                        copyright: photo.exif.copyright.clone(),
                    }
                };
                (payload, photo.exif.latitude.zip(photo.exif.longitude))
            };
            (path, header, exif, dims, xmp_bytes, iptc, gps)
        };

        let (path, header, exif, (w, h), xmp_bytes, iptc, gps) = data;
        let same_photo = self.active_path.borrow().as_deref() == Some(path.as_str());
        if same_photo {
            return;
        }
        self.flush_pending_save();
        *self.active_path.borrow_mut() = Some(path);
        self.header_card.update(Some(&header));

        while let Some(c) = self.capture_box.first_child() {
            self.capture_box.remove(&c);
        }
        let cam = [exif.camera_make.as_deref(), exif.camera_model.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        if !cam.is_empty() {
            add_kv_row(&self.capture_box, "Camera", &cam);
        }
        if let Some(ref lens) = exif.lens_model {
            add_kv_row(&self.capture_box, "Lens", lens);
        }
        if let Some(fl) = exif.focal_length {
            add_kv_row(&self.capture_box, "Focal", &format!("{fl:.0} mm"));
        }
        if let Some(ap) = exif.aperture {
            add_kv_row(&self.capture_box, "Aperture", &format!("f/{ap:.1}"));
        }
        if let Some(ref sh) = exif.shutter_speed {
            add_kv_row(&self.capture_box, "Shutter", sh);
        }
        if let Some(iso) = exif.iso {
            add_kv_row(&self.capture_box, "ISO", &iso.to_string());
        }
        add_kv_row(&self.capture_box, "Dimensions", &format!("{w} × {h}"));
        if let Some(ts) = exif.taken_time {
            add_kv_row(&self.capture_box, "Date Taken", &format_unix_date(ts));
        }
        if let Some(bytes) = xmp_bytes {
            add_kv_row(&self.capture_box, "XMP Sidecar", &format_byte_size(bytes));
        }

        self.is_syncing.set(true);
        *self.saved_gps.borrow_mut() = gps;
        let gps_text = gps
            .map(|(lat, lon)| format_gps_coordinates(lat, lon))
            .unwrap_or_default();
        self.gps_entry.set_text(&gps_text);
        self.gps_clear_btn.set_sensitive(gps.is_some());
        self.gps_map_btn.set_sensitive(gps.is_some());
        self.gps_status_lbl.set_visible(false);
        self.title_entry.set_text(iptc.title.as_deref().unwrap_or(""));
        self.desc_buffer
            .set_text(iptc.description.as_deref().unwrap_or(""));
        self.keywords_entry
            .set_text(iptc.keywords.as_deref().unwrap_or(""));
        self.creator_entry
            .set_text(iptc.creator.as_deref().unwrap_or(""));
        self.copyright_entry
            .set_text(iptc.copyright.as_deref().unwrap_or(""));
        self.save_status_lbl.set_visible(false);
        self.is_syncing.set(false);
    }

    fn commit_gps_from_entry(&self) {
        let raw = self.gps_entry.text().to_string();
        match parse_gps_coordinates(&raw) {
            Ok(parsed) => self.apply_gps_value(parsed),
            Err(err) => {
                self.gps_status_lbl.set_text(&err);
                self.gps_status_lbl.set_visible(true);
            }
        }
    }

    fn apply_gps_value(&self, gps: Option<(f64, f64)>) {
        let Some(path) = self.active_path.borrow().clone() else {
            return;
        };
        *self.saved_gps.borrow_mut() = gps;
        let text = gps
            .map(|(lat, lon)| format_gps_coordinates(lat, lon))
            .unwrap_or_default();
        self.is_syncing.set(true);
        self.gps_entry.set_text(&text);
        self.gps_clear_btn.set_sensitive(gps.is_some());
        self.gps_map_btn.set_sensitive(gps.is_some());
        self.gps_status_lbl
            .set_text(if gps.is_some() { "Saved" } else { "Cleared" });
        self.gps_status_lbl.set_visible(true);
        self.is_syncing.set(false);
        (self.on_save_gps)(path, gps);
    }

    fn current_payload(&self) -> MetadataEditPayload {
        let opt = |s: String| {
            let t = s.trim().to_string();
            (!t.is_empty()).then_some(t)
        };
        let (start, end) = self.desc_buffer.bounds();
        let desc = self.desc_buffer.text(&start, &end, false).to_string();
        MetadataEditPayload {
            title: opt(self.title_entry.text().to_string()),
            description: opt(desc),
            keywords: opt(self.keywords_entry.text().to_string()),
            creator: opt(self.creator_entry.text().to_string()),
            copyright: opt(self.copyright_entry.text().to_string()),
        }
    }

    fn schedule_debounced_save(self: &Rc<Self>) {
        if self.is_syncing.get() {
            return;
        }
        let Some(path) = self.active_path.borrow().clone() else {
            return;
        };
        *self.dirty_path.borrow_mut() = Some(path);
        self.save_status_lbl.set_text("Saving…");
        self.save_status_lbl.set_visible(true);
        if let Some(old) = self.pending_timer.borrow_mut().take() {
            old.remove();
        }
        let pw = Rc::downgrade(self);
        let src = glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
            if let Some(p) = pw.upgrade() {
                p.pending_timer.borrow_mut().take();
                p.flush_pending_save();
            }
        });
        *self.pending_timer.borrow_mut() = Some(src);
    }

    /// Cancels any pending debounce timer and persists dirty IPTC edits immediately.
    pub fn flush_pending_save(&self) {
        if let Some(src) = self.pending_timer.borrow_mut().take() {
            src.remove();
        }
        let Some(path) = self.dirty_path.borrow_mut().take() else {
            return;
        };
        let payload = self.current_payload();
        self.is_flushing.set(true);
        (self.on_save_metadata)(path.clone(), payload);
        self.is_flushing.set(false);
        if self.active_path.borrow().as_deref() == Some(path.as_str()) {
            self.save_status_lbl.set_text("Saved");
            self.save_status_lbl.set_visible(true);
        }
    }
}

fn build_collapsible_section(parent: &gtk4::Box, heading: &str) -> gtk4::Box {
    parent.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
    let lbl = gtk4::Label::new(Some(&format!("\u{25BE} {heading}")));
    lbl.set_xalign(0.0);
    lbl.set_hexpand(true);
    lbl.add_css_class("inspector-section-title");
    let btn = gtk4::Button::new();
    btn.add_css_class("flat");
    btn.set_focus_on_click(false);
    btn.set_child(Some(&lbl));
    parent.append(&btn);

    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    parent.append(&body);

    let expanded = Rc::new(Cell::new(true));
    let body_w = body.downgrade();
    let lbl_w = lbl.downgrade();
    let h = heading.to_string();
    btn.connect_clicked(move |_| {
        let next = !expanded.get();
        expanded.set(next);
        if let Some(b) = body_w.upgrade() {
            b.set_visible(next);
        }
        if let Some(l) = lbl_w.upgrade() {
            l.set_text(&format!("{} {h}", if next { "\u{25BE}" } else { "\u{25B8}" }));
        }
    });
    body
}

fn add_labeled_entry(parent: &gtk4::Box, label: &str, placeholder: &str) -> gtk4::Entry {
    let lbl = gtk4::Label::new(Some(label));
    lbl.set_xalign(0.0);
    lbl.add_css_class("slider-readout");
    let entry = gtk4::Entry::new();
    entry.set_placeholder_text(Some(placeholder));
    parent.append(&lbl);
    parent.append(&entry);
    entry
}

fn add_kv_row(parent: &gtk4::Box, key: &str, val: &str) {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let k = gtk4::Label::new(Some(key));
    k.set_xalign(0.0);
    k.add_css_class("slider-readout");
    let v = gtk4::Label::new(Some(val));
    v.set_xalign(1.0);
    v.set_hexpand(true);
    v.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    row.append(&k);
    row.append(&v);
    parent.append(&row);
}

fn format_byte_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

fn format_unix_date(ts: i64) -> String {
    let z = ts.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y_final = y + i64::from(m <= 2);
    format!("{y_final:04}-{m:02}-{d:02}")
}
