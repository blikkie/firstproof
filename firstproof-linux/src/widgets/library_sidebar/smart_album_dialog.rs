use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_engine::catalog::{
    evaluate_smart_album_query, EqualityOp, MatchMode, NumericOp, PredicateRule,
    SmartAlbumPhotoView, SmartAlbumQuery, SmartAlbumRecord, StringMatchOp,
};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::smart_album_autocomplete::{attach_autocomplete_popover, AutocompletePool};
use crate::catalog::save_smart_album_rule;
use crate::state::DarkroomAppState;

const FIELD_LABELS: [&str; 10] = [
    "Rating",
    "Flag Status",
    "File Format",
    "Develop Edits",
    "Camera",
    "Lens",
    "Focal Length (mm)",
    "Capture Date",
    "Keyword",
    "Album",
];

const RATING_OPS: [&str; 4] = ["is at least", "is at most", "is exactly", "is unrated"];
const RATING_CHOICES: [&str; 5] = ["1 ★", "2 ★★", "3 ★★★", "4 ★★★★", "5 ★★★★★"];
const STATUS_OPS: [&str; 2] = ["is", "is not"];
const STATUS_CHOICES: [&str; 3] = ["Pick", "Reject", "Unflagged"];
const FORMAT_CHOICES: [&str; 2] = ["RAW Negative", "JPEG / Raster"];
const EDITS_CHOICES: [&str; 2] = ["Edited", "Unedited"];
const STRING_OPS: [&str; 3] = ["contains", "is", "does not contain"];
const FOCAL_OPS: [&str; 3] = ["between", "at least (≥)", "at most (≤)"];
const DATE_OPS: [&str; 3] = ["after", "before", "between"];
const ALBUM_OPS: [&str; 2] = ["is in", "is not in"];

#[derive(Clone)]
struct RuleRowWidgets {
    root: gtk4::Box,
    field_dd: gtk4::DropDown,
    op_dd: gtk4::DropDown,
    choice_dd: gtk4::DropDown,
    text_entry: gtk4::Entry,
    spin_min: gtk4::SpinButton,
    spin_max: gtk4::SpinButton,
    date_start: gtk4::Entry,
    date_end: gtk4::Entry,
    album_names: Vec<String>,
}

impl RuleRowWidgets {
    fn from_rule(rule: &PredicateRule, album_names: Vec<String>) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let field_dd = gtk4::DropDown::from_strings(&FIELD_LABELS);
        let op_dd = gtk4::DropDown::from_strings(&RATING_OPS);
        let choice_dd = gtk4::DropDown::from_strings(&RATING_CHOICES);
        choice_dd.set_hexpand(true);

        let text_entry = gtk4::Entry::new();
        text_entry.set_hexpand(true);

        let spin_min = gtk4::SpinButton::with_range(1.0, 2000.0, 1.0);
        spin_min.set_value(24.0);
        spin_min.set_width_chars(6);
        let spin_max = gtk4::SpinButton::with_range(1.0, 2000.0, 1.0);
        spin_max.set_value(70.0);
        spin_max.set_width_chars(6);

        let date_start = gtk4::Entry::new();
        date_start.set_placeholder_text(Some("YYYY-MM-DD"));
        date_start.set_width_chars(11);
        let date_end = gtk4::Entry::new();
        date_end.set_placeholder_text(Some("YYYY-MM-DD"));
        date_end.set_width_chars(11);

        let row = Self {
            root,
            field_dd,
            op_dd,
            choice_dd,
            text_entry,
            spin_min,
            spin_max,
            date_start,
            date_end,
            album_names,
        };
        row.root.append(&row.field_dd);
        row.root.append(&row.op_dd);
        row.root.append(&row.choice_dd);
        row.root.append(&row.text_entry);
        row.root.append(&row.spin_min);
        row.root.append(&row.spin_max);
        row.root.append(&row.date_start);
        row.root.append(&row.date_end);
        row.hydrate_from_rule(rule);
        row
    }

    fn configure_for_field(&self, field_idx: u32) {
        let set_model = |dd: &gtk4::DropDown, items: &[&str]| {
            dd.set_model(Some(&gtk4::StringList::new(items)));
            dd.set_selected(0);
        };
        match field_idx {
            0 => {
                set_model(&self.op_dd, &RATING_OPS);
                set_model(&self.choice_dd, &RATING_CHOICES);
                self.choice_dd.set_selected(2); // 3★ default
            }
            1 => {
                set_model(&self.op_dd, &STATUS_OPS);
                set_model(&self.choice_dd, &STATUS_CHOICES);
            }
            2 => set_model(&self.choice_dd, &FORMAT_CHOICES),
            3 => set_model(&self.choice_dd, &EDITS_CHOICES),
            4 | 5 | 8 => {
                set_model(&self.op_dd, &STRING_OPS);
                self.text_entry.set_placeholder_text(Some(match field_idx {
                    4 => "Camera (e.g. Leica Q3)",
                    5 => "Lens (e.g. 28mm)",
                    _ => "Keyword (e.g. street)",
                }));
            }
            6 => set_model(&self.op_dd, &FOCAL_OPS),
            7 => set_model(&self.op_dd, &DATE_OPS),
            _ => {
                set_model(&self.op_dd, &ALBUM_OPS);
                if self.album_names.is_empty() {
                    set_model(&self.choice_dd, &["No albums yet"]);
                } else {
                    let refs: Vec<&str> = self.album_names.iter().map(String::as_str).collect();
                    set_model(&self.choice_dd, &refs);
                }
            }
        }
        self.sync_visibility();
    }

    fn sync_visibility(&self) {
        let f = self.field_dd.selected();
        let op = self.op_dd.selected();
        self.op_dd.set_visible(!matches!(f, 2 | 3));
        self.choice_dd.set_visible(match f {
            0 => op != 3, // hide star picker when "is unrated"
            1 | 2 | 3 | 9 => true,
            _ => false,
        });
        self.text_entry.set_visible(matches!(f, 4 | 5 | 8));
        self.spin_min.set_visible(f == 6 && matches!(op, 0 | 1));
        self.spin_max.set_visible(f == 6 && matches!(op, 0 | 2));
        self.date_start.set_visible(f == 7 && matches!(op, 0 | 2));
        self.date_end.set_visible(f == 7 && matches!(op, 1 | 2));
    }

    fn hydrate_from_rule(&self, rule: &PredicateRule) {
        let field_idx = match rule {
            PredicateRule::Rating { .. } => 0,
            PredicateRule::Status { .. } => 1,
            PredicateRule::RawOnly { .. } => 2,
            PredicateRule::HasEdits { .. } => 3,
            PredicateRule::Camera { .. } => 4,
            PredicateRule::Lens { .. } => 5,
            PredicateRule::FocalLength { .. } => 6,
            PredicateRule::CaptureDate { .. } => 7,
            PredicateRule::Keyword { .. } => 8,
            PredicateRule::InAlbum { .. } => 9,
        };
        self.field_dd.set_selected(field_idx);
        self.configure_for_field(field_idx);

        match rule {
            PredicateRule::Rating { op, value } => {
                self.op_dd.set_selected(match op {
                    NumericOp::Gte => 0,
                    NumericOp::Lte => 1,
                    NumericOp::Eq => 2,
                    NumericOp::Unrated => 3,
                });
                self.choice_dd.set_selected((*value).clamp(1, 5) as u32 - 1);
            }
            PredicateRule::Status { op, value } => {
                self.op_dd.set_selected(u32::from(*op == EqualityOp::IsNot));
                let idx = match value.to_lowercase().as_str() {
                    "pick" | "picked" => 0,
                    "reject" | "rejected" => 1,
                    _ => 2,
                };
                self.choice_dd.set_selected(idx);
            }
            PredicateRule::RawOnly { value } => self.choice_dd.set_selected(u32::from(!*value)),
            PredicateRule::HasEdits { value } => self.choice_dd.set_selected(u32::from(!*value)),
            PredicateRule::Camera { op, value }
            | PredicateRule::Lens { op, value }
            | PredicateRule::Keyword { op, value } => {
                self.op_dd.set_selected(str_op_idx(*op));
                self.text_entry.set_text(value);
            }
            PredicateRule::FocalLength { min_mm, max_mm } => {
                let op = match (min_mm, max_mm) {
                    (Some(_), Some(_)) => 0,
                    (Some(_), None) => 1,
                    (None, Some(_)) => 2,
                    (None, None) => 0,
                };
                self.op_dd.set_selected(op);
                if let Some(v) = min_mm {
                    self.spin_min.set_value(*v as f64);
                }
                if let Some(v) = max_mm {
                    self.spin_max.set_value(*v as f64);
                }
            }
            PredicateRule::CaptureDate { start_unix, end_unix } => {
                let op = match (start_unix, end_unix) {
                    (Some(_), None) => 0,
                    (None, Some(_)) => 1,
                    _ => 2,
                };
                self.op_dd.set_selected(op);
                if let Some(ts) = start_unix {
                    self.date_start.set_text(&format_unix_ymd(*ts));
                }
                if let Some(ts) = end_unix {
                    self.date_end.set_text(&format_unix_ymd(*ts));
                }
            }
            PredicateRule::InAlbum { album_name, negate } => {
                self.op_dd.set_selected(u32::from(*negate));
                if let Some(idx) = self.album_names.iter().position(|n| n == album_name) {
                    self.choice_dd.set_selected(idx as u32);
                }
            }
        }
        self.sync_visibility();
    }

    fn to_rule(&self) -> PredicateRule {
        let op = self.op_dd.selected();
        let choice = self.choice_dd.selected();
        let text = self.text_entry.text().trim().to_string();
        match self.field_dd.selected() {
            0 => {
                let num_op = match op {
                    0 => NumericOp::Gte,
                    1 => NumericOp::Lte,
                    2 => NumericOp::Eq,
                    _ => NumericOp::Unrated,
                };
                let val = if num_op == NumericOp::Unrated { 0 } else { (choice as i32 + 1).clamp(1, 5) };
                PredicateRule::Rating { op: num_op, value: val }
            }
            1 => PredicateRule::Status {
                op: if op == 1 { EqualityOp::IsNot } else { EqualityOp::Is },
                value: match choice {
                    0 => "Pick",
                    1 => "Reject",
                    _ => "None",
                }
                .to_string(),
            },
            2 => PredicateRule::RawOnly { value: choice == 0 },
            3 => PredicateRule::HasEdits { value: choice == 0 },
            4 => PredicateRule::Camera { op: idx_str_op(op), value: text },
            5 => PredicateRule::Lens { op: idx_str_op(op), value: text },
            6 => match op {
                1 => PredicateRule::FocalLength { min_mm: Some(self.spin_min.value() as f32), max_mm: None },
                2 => PredicateRule::FocalLength { min_mm: None, max_mm: Some(self.spin_max.value() as f32) },
                _ => PredicateRule::FocalLength {
                    min_mm: Some(self.spin_min.value() as f32),
                    max_mm: Some(self.spin_max.value() as f32),
                },
            },
            7 => {
                let start = parse_ymd_unix(self.date_start.text().trim(), false);
                let end = parse_ymd_unix(self.date_end.text().trim(), true);
                match op {
                    0 => PredicateRule::CaptureDate { start_unix: start, end_unix: None },
                    1 => PredicateRule::CaptureDate { start_unix: None, end_unix: end },
                    _ => PredicateRule::CaptureDate { start_unix: start, end_unix: end },
                }
            }
            8 => PredicateRule::Keyword { op: idx_str_op(op), value: text },
            _ => {
                let album_name = self.album_names.get(choice as usize).cloned().unwrap_or_default();
                PredicateRule::InAlbum { album_name, negate: op == 1 }
            }
        }
    }
}

fn str_op_idx(op: StringMatchOp) -> u32 {
    match op {
        StringMatchOp::Contains => 0,
        StringMatchOp::Equals => 1,
        StringMatchOp::NotContains => 2,
    }
}

fn idx_str_op(idx: u32) -> StringMatchOp {
    match idx {
        1 => StringMatchOp::Equals,
        2 => StringMatchOp::NotContains,
        _ => StringMatchOp::Contains,
    }
}

/// Converts a `YYYY-MM-DD` civil date string into UTC Unix seconds (start or end of day).
fn parse_ymd_unix(s: &str, end_of_day: bool) -> Option<i64> {
    let mut parts = s.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y_adj = y - i64::from(m <= 2);
    let era = y_adj.div_euclid(400);
    let yoe = y_adj.rem_euclid(400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;
    Some(days * 86_400 + if end_of_day { 86_399 } else { 0 })
}

/// Formats UTC Unix seconds as `YYYY-MM-DD`.
fn format_unix_ymd(ts: i64) -> String {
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

fn count_matches(state: &DarkroomAppState, query: &SmartAlbumQuery) -> usize {
    state
        .library
        .visible_items()
        .iter()
        .filter(|it| {
            let names: Vec<String> = it.album_memberships.iter().map(|m| m.album_name.clone()).collect();
            let view = SmartAlbumPhotoView {
                file_path: &it.path,
                camera_make: it.camera_make.as_deref(),
                camera_model: it.camera_model.as_deref(),
                lens_model: it.lens_model.as_deref(),
                focal_length: it.focal_length,
                taken_time: it.taken_time,
                keywords: it.keywords.as_deref(),
                rating: Some(it.rating),
                status: &it.status,
                has_edits: it.has_edits,
                album_names: &names,
            };
            evaluate_smart_album_query(query, &view)
        })
        .count()
}

/// Presents the multi-rule Smart Album editor with per-field valid operators, typed value
/// controls across all 10 `PredicateRule` variants, `MatchMode::All`/`Any`, and live match count.
pub(super) fn prompt_smart_album_editor(
    parent_window: &adw::ApplicationWindow,
    state: &Rc<RefCell<DarkroomAppState>>,
    existing: Option<&SmartAlbumRecord>,
    on_changed: &Rc<dyn Fn()>,
) {
    let (album_names, ac_pool) = {
        let st = state.borrow();
        (
            st.albums.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
            Rc::new(AutocompletePool::from_state(&st)),
        )
    };
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    root.set_width_request(560);

    let name_entry = gtk4::Entry::new();
    name_entry.set_placeholder_text(Some("Smart album name"));
    if let Some(rec) = existing {
        name_entry.set_text(&rec.name);
    }

    let mode_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let mode_lbl = gtk4::Label::new(Some("Match:"));
    let mode_dd = gtk4::DropDown::from_strings(&["All rules", "Any rule"]);
    if existing.is_some_and(|r| r.query.match_mode == MatchMode::Any) {
        mode_dd.set_selected(1);
    }
    let count_lbl = gtk4::Label::new(Some(""));
    count_lbl.set_hexpand(true);
    count_lbl.set_xalign(1.0);
    count_lbl.add_css_class("slider-readout");
    mode_row.append(&mode_lbl);
    mode_row.append(&mode_dd);
    mode_row.append(&count_lbl);

    let rules_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    let add_rule_btn = gtk4::Button::with_label("+ Add Rule");
    add_rule_btn.set_halign(gtk4::Align::Start);
    add_rule_btn.add_css_class("flat");

    root.append(&name_entry);
    root.append(&mode_row);
    root.append(&rules_box);
    root.append(&add_rule_btn);

    let rows: Rc<RefCell<Vec<RuleRowWidgets>>> = Rc::new(RefCell::new(Vec::new()));
    let is_syncing = Rc::new(Cell::new(false));
    let build_query = {
        let rows_q = Rc::downgrade(&rows);
        let mode_q = mode_dd.downgrade();
        move || {
            let match_mode = if mode_q.upgrade().is_some_and(|d| d.selected() == 1) {
                MatchMode::Any
            } else {
                MatchMode::All
            };
            let rules = rows_q
                .upgrade()
                .map(|r| r.borrow().iter().map(RuleRowWidgets::to_rule).collect())
                .unwrap_or_default();
            SmartAlbumQuery { match_mode, rules }
        }
    };
    let refresh_count = Rc::new({
        let st_c = Rc::clone(state);
        let bq = build_query.clone();
        let cl = count_lbl.downgrade();
        let sync_c = Rc::clone(&is_syncing);
        move || {
            if sync_c.get() {
                return;
            }
            if let Some(lbl) = cl.upgrade() {
                let n = count_matches(&st_c.borrow(), &bq());
                lbl.set_text(&format!("{n} matching"));
            }
        }
    });

    let initial_rules = existing
        .map(|r| r.query.rules.clone())
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| vec![PredicateRule::Rating { op: NumericOp::Gte, value: 3 }]);
    for rule in &initial_rules {
        append_rule_row(&rules_box, &rows, rule, &album_names, &ac_pool, &is_syncing, &refresh_count);
    }
    refresh_count();

    let rc_mode = Rc::clone(&refresh_count);
    mode_dd.connect_selected_notify(move |_| rc_mode());

    let push_rows = Rc::downgrade(&rows);
    let push_box = rules_box.downgrade();
    let sync_add = Rc::clone(&is_syncing);
    let rc_add = Rc::clone(&refresh_count);
    let albums_add = album_names.clone();
    let ac_add = Rc::clone(&ac_pool);
    add_rule_btn.connect_clicked(move |_| {
        let (Some(bx), Some(r_rc)) = (push_box.upgrade(), push_rows.upgrade()) else {
            return;
        };
        append_rule_row(
            &bx,
            &r_rc,
            &PredicateRule::RawOnly { value: true },
            &albums_add,
            &ac_add,
            &sync_add,
            &rc_add,
        );
        rc_add();
    });

    let heading = if existing.is_some() { "Edit Smart Album" } else { "New Smart Album" };
    let edit_id = existing.map(|r| r.id);
    let dialog = adw::AlertDialog::builder()
        .heading(heading)
        .body("Matches photos automatically across SQLite & in-memory predicates.")
        .build();
    dialog.set_extra_child(Some(&root));
    dialog.add_responses(&[("cancel", "Cancel"), ("save", "Save")]);
    dialog.set_default_response(Some("save"));
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("save", !name_entry.text().trim().is_empty());
    let dlg_en = dialog.downgrade();
    name_entry.connect_changed(move |e| {
        if let Some(d) = dlg_en.upgrade() {
            d.set_response_enabled("save", !e.text().trim().is_empty());
        }
    });

    let st_save = Rc::clone(state);
    let cb_save = Rc::clone(on_changed);
    let rows_keep = Rc::clone(&rows);
    dialog.connect_response(None, move |_dlg, resp| {
        let _keep = &rows_keep;
        if resp != "save" {
            return;
        }
        let name = name_entry.text().trim().to_string();
        if name.is_empty() {
            return;
        }
        let query = build_query();
        let ok = {
            let mut st = st_save.borrow_mut();
            match save_smart_album_rule(st.db.as_ref(), edit_id, &name, &query) {
                Ok(rec) => {
                    let rec_id = rec.id;
                    let rec_name = rec.name.clone();
                    let rec_query = rec.query.clone();
                    if let Some(slot) = st.smart_albums.iter_mut().find(|s| s.id == rec_id) {
                        *slot = rec;
                    } else {
                        st.smart_albums.push(rec);
                    }
                    if matches!(
                        st.library.scope(),
                        firstproof_app_core::LibraryScope::SmartAlbum { id, .. } if *id == rec_id
                    ) {
                        st.library.set_scope(firstproof_app_core::LibraryScope::SmartAlbum {
                            id: rec_id,
                            name: rec_name,
                            query: rec_query,
                        });
                    }
                    true
                }
                Err(err) => {
                    eprintln!("firstproof-linux: smart album save failed: {err}");
                    false
                }
            }
        };
        if ok {
            cb_save();
        }
    });
    dialog.present(Some(parent_window));
}

fn append_rule_row(
    rules_box: &gtk4::Box,
    rows: &Rc<RefCell<Vec<RuleRowWidgets>>>,
    rule: &PredicateRule,
    album_names: &[String],
    ac_pool: &Rc<AutocompletePool>,
    is_syncing: &Rc<Cell<bool>>,
    refresh_count: &Rc<impl Fn() + 'static>,
) {
    let rw = RuleRowWidgets::from_rule(rule, album_names.to_vec());
    let rm_btn = gtk4::Button::from_icon_name("window-close-symbolic");
    rm_btn.add_css_class("flat");
    let row_ref = rw.root.downgrade();
    let rows_rm = Rc::downgrade(rows);
    let rb_rm = rules_box.downgrade();
    let rc_rm = Rc::clone(refresh_count);
    rm_btn.connect_clicked(move |_| {
        let (Some(rows_rc), Some(row_w)) = (rows_rm.upgrade(), row_ref.upgrade()) else {
            return;
        };
        let mut list = rows_rc.borrow_mut();
        if list.len() <= 1 {
            return;
        }
        if let Some(pos) = list.iter().position(|r| r.root == row_w) {
            list.remove(pos);
            if let Some(box_w) = rb_rm.upgrade() {
                box_w.remove(&row_w);
            }
        }
        drop(list);
        rc_rm();
    });
    rw.root.append(&rm_btn);

    let rc2 = Rc::clone(refresh_count);
    let ac_pop_w = attach_autocomplete_popover(&rw.text_entry, &rw.field_dd, ac_pool, rc2);
    let rows_f = Rc::downgrade(rows);
    let row_f = rw.root.downgrade();
    let sync_f = Rc::clone(is_syncing);
    let rc_f = Rc::clone(refresh_count);
    rw.field_dd.connect_selected_notify(move |dd| {
        if let Some(p) = ac_pop_w.upgrade() {
            p.popdown();
        }
        if sync_f.get() {
            return;
        }
        let (Some(r_rc), Some(row_w)) = (rows_f.upgrade(), row_f.upgrade()) else {
            return;
        };
        sync_f.set(true);
        let item = r_rc.borrow().iter().find(|r| r.root == row_w).cloned();
        if let Some(item) = item {
            item.configure_for_field(dd.selected());
        }
        sync_f.set(false);
        rc_f();
    });

    let rows_o = Rc::downgrade(rows);
    let row_o = rw.root.downgrade();
    let sync_o = Rc::clone(is_syncing);
    let rc_o = Rc::clone(refresh_count);
    rw.op_dd.connect_selected_notify(move |_| {
        if sync_o.get() {
            return;
        }
        if let (Some(r_rc), Some(row_w)) = (rows_o.upgrade(), row_o.upgrade()) {
            let item = r_rc.borrow().iter().find(|r| r.root == row_w).cloned();
            if let Some(item) = item {
                item.sync_visibility();
            }
        }
        rc_o();
    });

    let rc1 = Rc::clone(refresh_count);
    rw.choice_dd.connect_selected_notify(move |_| rc1());
    let rc3 = Rc::clone(refresh_count);
    rw.spin_min.connect_value_changed(move |_| rc3());
    let rc4 = Rc::clone(refresh_count);
    rw.spin_max.connect_value_changed(move |_| rc4());
    let rc5 = Rc::clone(refresh_count);
    rw.date_start.connect_changed(move |_| rc5());
    let rc6 = Rc::clone(refresh_count);
    rw.date_end.connect_changed(move |_| rc6());

    rules_box.append(&rw.root);
    rows.borrow_mut().push(rw);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_date_roundtrips_unix_timestamps() {
        let start = parse_ymd_unix("2025-08-22", false).expect("valid date");
        let end = parse_ymd_unix("2025-08-22", true).expect("valid date");
        assert_eq!(end - start, 86_399);
        assert_eq!(format_unix_ymd(start), "2025-08-22");
        assert_eq!(format_unix_ymd(0), "1970-01-01");
        assert!(parse_ymd_unix("2025-13-01", false).is_none());
        assert!(parse_ymd_unix("not-a-date", false).is_none());
    }
}
