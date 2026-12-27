use std::collections::BTreeSet;
use std::rc::Rc;

use firstproof_engine::catalog::{
    aggregate_keyword_counts, rank_autocomplete_options, AutocompleteOption,
};
use gtk4::prelude::*;

use crate::state::DarkroomAppState;

/// Deduplicated autocomplete candidate pools sampled from the active catalog when opening
/// the Smart Album editor (Camera, Lens, Keyword).
#[derive(Clone, Default)]
pub(super) struct AutocompletePool {
    cameras: Vec<AutocompleteOption>,
    lenses: Vec<AutocompleteOption>,
    keywords: Vec<AutocompleteOption>,
}

impl AutocompletePool {
    pub(super) fn from_state(state: &DarkroomAppState) -> Self {
        let mut cams = BTreeSet::new();
        let mut lenses = BTreeSet::new();
        let mut raw_keywords: Vec<&str> = Vec::new();
        for c in &state.library.sidebar_counts().cameras {
            let trimmed = c.camera_name.trim();
            if !trimmed.is_empty() {
                cams.insert(trimmed.to_string());
            }
        }
        for it in state.library.all_items() {
            if let Some(ref l) = it.lens_model {
                let t = l.trim();
                if !t.is_empty() {
                    lenses.insert(t.to_string());
                }
            }
            if let Some(ref k) = it.keywords {
                if !k.trim().is_empty() {
                    raw_keywords.push(k.as_str());
                }
            }
        }
        let keywords = aggregate_keyword_counts(raw_keywords)
            .into_iter()
            .map(|kc| AutocompleteOption {
                value: kc.keyword,
                detail: Some(kc.count.to_string()),
            })
            .collect();
        let mut cameras: Vec<AutocompleteOption> = cams
            .into_iter()
            .map(|value| AutocompleteOption { value, detail: None })
            .collect();
        cameras.sort_by_key(|a| a.value.to_lowercase());
        let mut lenses: Vec<AutocompleteOption> = lenses
            .into_iter()
            .map(|value| AutocompleteOption { value, detail: None })
            .collect();
        lenses.sort_by_key(|a| a.value.to_lowercase());
        Self {
            cameras,
            lenses,
            keywords,
        }
    }

    pub(super) fn suggestions(&self, field_idx: u32, query: &str) -> Vec<AutocompleteOption> {
        let pool = match field_idx {
            4 => &self.cameras,
            5 => &self.lenses,
            8 => &self.keywords,
            _ => return Vec::new(),
        };
        if query.trim().is_empty() {
            return Vec::new();
        }
        rank_autocomplete_options(pool, query, 6, true)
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
            let label = match suggestion.detail {
                Some(ref detail) => format!("{} ({detail})", suggestion.value),
                None => suggestion.value.clone(),
            };
            let btn = gtk4::Button::with_label(&label);
            btn.add_css_class("flat");
            if let Some(lbl) = btn.child().and_downcast::<gtk4::Label>() {
                lbl.set_xalign(0.0);
            }
            let e_w = e.downgrade();
            let p_c = p.downgrade();
            let insert_val = suggestion.value;
            btn.connect_clicked(move |_| {
                if let Some(ent) = e_w.upgrade() {
                    ent.set_text(&insert_val);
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

    fn opt(value: &str, detail: Option<&str>) -> AutocompleteOption {
        AutocompleteOption {
            value: value.into(),
            detail: detail.map(str::to_string),
        }
    }

    #[test]
    fn autocomplete_filters_case_insensitively_excludes_exact_and_caps_at_six() {
        let pool = AutocompletePool {
            cameras: vec![
                opt("Canon EOS R5", None),
                opt("Leica Q3", None),
                opt("Leica M11", None),
                opt("Leica SL3", None),
                opt("Leica Q2", None),
                opt("Leica M10", None),
                opt("Leica M6", None),
                opt("Leica CL", None),
            ],
            lenses: vec![opt("EF 28mm f/2.8 IS USM", None)],
            keywords: vec![opt("street", Some("5")), opt("night-street", Some("2"))],
        };

        let cams = pool.suggestions(4, "leica");
        assert_eq!(cams.len(), 6);
        assert!(cams.iter().all(|c| c.value.starts_with("Leica")));

        assert_eq!(
            pool.suggestions(5, "28MM")
                .iter()
                .map(|o| o.value.as_str())
                .collect::<Vec<_>>(),
            vec!["EF 28mm f/2.8 IS USM"]
        );
        assert_eq!(
            pool.suggestions(8, "street"),
            vec![opt("night-street", Some("2"))]
        );
        // Prefix matches rank ahead of substring matches.
        let prefix_pool = AutocompletePool {
            cameras: vec![
                opt("Apple Leica", None),
                opt("Leica M11", None),
                opt("Old Leica Q", None),
            ],
            lenses: Vec::new(),
            keywords: Vec::new(),
        };
        assert_eq!(
            prefix_pool
                .suggestions(4, "leica")
                .iter()
                .map(|o| o.value.as_str())
                .collect::<Vec<_>>(),
            vec!["Leica M11", "Apple Leica", "Old Leica Q"]
        );
        assert!(pool.suggestions(4, "   ").is_empty());
        assert!(pool.suggestions(0, "leica").is_empty());
    }
}
