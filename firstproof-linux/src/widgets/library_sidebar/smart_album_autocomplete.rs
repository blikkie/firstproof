use std::collections::BTreeSet;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::state::DarkroomAppState;

/// Deduplicated autocomplete candidate pools sampled from the active catalog when opening
/// the Smart Album editor (Camera, Lens, Keyword).
#[derive(Clone, Default)]
pub(super) struct AutocompletePool {
    cameras: Vec<String>,
    lenses: Vec<String>,
    keywords: Vec<String>,
}

impl AutocompletePool {
    pub(super) fn from_state(state: &DarkroomAppState) -> Self {
        let mut cams = BTreeSet::new();
        let mut lenses = BTreeSet::new();
        let mut kws = BTreeSet::new();
        for c in &state.library.sidebar_counts().cameras {
            let trimmed = c.camera_name.trim();
            if !trimmed.is_empty() {
                cams.insert(trimmed.to_string());
            }
        }
        for it in state.library.visible_items() {
            if let Some(ref l) = it.lens_model {
                let t = l.trim();
                if !t.is_empty() {
                    lenses.insert(t.to_string());
                }
            }
            if let Some(ref k) = it.keywords {
                for part in k.split([',', ';']) {
                    let t = part.trim();
                    if !t.is_empty() {
                        kws.insert(t.to_string());
                    }
                }
            }
        }
        Self {
            cameras: cams.into_iter().collect(),
            lenses: lenses.into_iter().collect(),
            keywords: kws.into_iter().collect(),
        }
    }

    pub(super) fn suggestions(&self, field_idx: u32, query: &str) -> Vec<String> {
        let pool = match field_idx {
            4 => &self.cameras,
            5 => &self.lenses,
            8 => &self.keywords,
            _ => return Vec::new(),
        };
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut matches: Vec<(bool, String)> = pool
            .iter()
            .filter_map(|s| {
                let low = s.to_lowercase();
                if low.contains(&q) && low != q {
                    Some((!low.starts_with(&q), s.clone()))
                } else {
                    None
                }
            })
            .collect();
        matches.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));
        matches.into_iter().take(6).map(|(_, s)| s).collect()
    }
}

/// Attaches a non-focus-stealing find-as-you-type autocomplete popover to a Smart Album
/// rule text entry, unparenting it cleanly on destroy to satisfy GTK 4 lifecycle invariants.
/// Returns the `gtk4::Popover` weak handle so field switches can dismiss stale suggestions.
pub(super) fn attach_autocomplete_popover(
    entry: &gtk4::Entry,
    field_dd: &gtk4::DropDown,
    ac_pool: &Rc<AutocompletePool>,
    on_changed: Rc<impl Fn() + 'static>,
) -> gtk4::glib::WeakRef<gtk4::Popover> {
    let pop = gtk4::Popover::new();
    pop.set_has_arrow(false);
    pop.set_autohide(false);
    pop.set_can_focus(false);
    pop.set_position(gtk4::PositionType::Bottom);
    pop.set_parent(entry);

    let ac_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    pop.set_child(Some(&ac_box));

    let pop_d = pop.downgrade();
    entry.connect_destroy(move |_| {
        if let Some(p) = pop_d.upgrade() {
            p.unparent();
        }
    });

    let ac_ref = Rc::clone(ac_pool);
    let fd_w = field_dd.downgrade();
    let pop_w = pop.downgrade();
    let box_w = ac_box.downgrade();
    entry.connect_changed(move |e| {
        on_changed();
        let (Some(fd), Some(p), Some(bx)) = (fd_w.upgrade(), pop_w.upgrade(), box_w.upgrade())
        else {
            return;
        };
        while let Some(child) = bx.first_child() {
            bx.remove(&child);
        }
        let matches = ac_ref.suggestions(fd.selected(), &e.text());
        if matches.is_empty() {
            p.popdown();
            return;
        }
        for suggestion in matches {
            let btn = gtk4::Button::with_label(&suggestion);
            btn.add_css_class("flat");
            if let Some(lbl) = btn.child().and_downcast::<gtk4::Label>() {
                lbl.set_xalign(0.0);
            }
            let e_w = e.downgrade();
            let p_c = p.downgrade();
            btn.connect_clicked(move |_| {
                if let Some(ent) = e_w.upgrade() {
                    ent.set_text(&suggestion);
                    ent.set_position(-1);
                }
                if let Some(pp) = p_c.upgrade() {
                    pp.popdown();
                }
            });
            bx.append(&btn);
        }
        p.popup();
    });

    let focus_ctrl = gtk4::EventControllerFocus::new();
    let pop_blur = pop.downgrade();
    focus_ctrl.connect_leave(move |_| {
        if let Some(p) = pop_blur.upgrade() {
            p.popdown();
        }
    });
    entry.add_controller(focus_ctrl);

    pop.downgrade()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autocomplete_filters_case_insensitively_excludes_exact_and_caps_at_six() {
        let pool = AutocompletePool {
            cameras: vec![
                "Canon EOS R5".into(),
                "Leica Q3".into(),
                "Leica M11".into(),
                "Leica SL3".into(),
                "Leica Q2".into(),
                "Leica M10".into(),
                "Leica M6".into(),
                "Leica CL".into(),
            ],
            lenses: vec!["EF 28mm f/2.8 IS USM".into()],
            keywords: vec!["street".into(), "night-street".into()],
        };

        let cams = pool.suggestions(4, "leica");
        assert_eq!(cams.len(), 6);
        assert!(cams.iter().all(|c| c.starts_with("Leica")));

        assert_eq!(pool.suggestions(5, "28MM"), vec!["EF 28mm f/2.8 IS USM"]);
        assert_eq!(pool.suggestions(8, "street"), vec!["night-street"]);
        // Prefix matches rank ahead of substring matches.
        let prefix_pool = AutocompletePool {
            cameras: vec!["Apple Leica".into(), "Leica M11".into(), "Old Leica Q".into()],
            lenses: Vec::new(),
            keywords: Vec::new(),
        };
        assert_eq!(
            prefix_pool.suggestions(4, "leica"),
            vec!["Leica M11", "Apple Leica", "Old Leica Q"]
        );
        assert!(pool.suggestions(4, "   ").is_empty());
        assert!(pool.suggestions(0, "leica").is_empty());
    }
}
