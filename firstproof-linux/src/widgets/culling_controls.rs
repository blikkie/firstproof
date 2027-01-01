use std::rc::Rc;

use firstproof_engine::normalize_catalog_status;
use gtk4::prelude::*;

/// Action callbacks for interactive star-rating and Pick/Reject/Unflag controls.
#[derive(Clone)]
pub struct CullingActionCallbacks {
    pub on_set_rating: Rc<dyn Fn(i32)>,
    pub on_set_status: Rc<dyn Fn(&'static str)>,
}

/// Computes active button states `(star_active[1..=5], pick_active, reject_active)`.
///
/// Cumulative `1..=rating` stars highlight when rating is in `1..=5`, matching macOS.
/// Status strings are normalized via `firstproof_engine::normalize_catalog_status`.
pub fn culling_button_states(rating: Option<i32>, status: Option<&str>) -> ([bool; 5], bool, bool) {
    let mut stars = [false; 5];
    if let Some(r) = rating {
        if (1..=5).contains(&r) {
            for star in stars.iter_mut().take(r as usize) {
                *star = true;
            }
        }
    }
    let (pick, reject) = match status.map(normalize_catalog_status) {
        Some("pick") => (true, false),
        Some("reject") => (false, true),
        _ => (false, false),
    };
    (stars, pick, reject)
}

/// Reusable star-rating (`1`..`5` cumulative gold stars + clear) and flag (`Pick`, `Reject`,
/// `Clear`) control bar shared between the Grid Culling Inspector and the Detail Metadata Sidebar.
pub struct CullingControlsWidget {
    root: gtk4::Box,
    star_buttons: [gtk4::Button; 5],
    star_icons: [gtk4::Image; 5],
    pick_btn: gtk4::Button,
    reject_btn: gtk4::Button,
}

impl CullingControlsWidget {
    pub fn build(
        parent: &gtk4::Box,
        show_heading: bool,
        callbacks: &CullingActionCallbacks,
    ) -> Rc<Self> {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        if show_heading {
            let hdr = gtk4::Label::new(Some("CULL & RATING"));
            hdr.set_xalign(0.0);
            hdr.add_css_class("inspector-section-title");
            root.append(&hdr);
        }

        let stars_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        stars_row.add_css_class("linked");
        let mut star_btns: Vec<gtk4::Button> = Vec::with_capacity(5);
        let mut star_imgs: Vec<gtk4::Image> = Vec::with_capacity(5);
        for star in 1..=5 {
            let img = gtk4::Image::from_icon_name("fp-star-outline-symbolic");
            img.set_pixel_size(14);
            let btn = gtk4::Button::new();
            btn.set_child(Some(&img));
            btn.add_css_class("cull-star-btn");
            btn.set_hexpand(true);
            let tooltip = if star == 1 {
                "Rate 1 Star (1)".to_string()
            } else {
                format!("Rate {star} Stars ({star})")
            };
            btn.set_tooltip_text(Some(&tooltip));
            let cb = Rc::clone(&callbacks.on_set_rating);
            btn.connect_clicked(move |_| cb(star));
            stars_row.append(&btn);
            star_btns.push(btn);
            star_imgs.push(img);
        }
        let clear_star_img = gtk4::Image::from_icon_name("window-close-symbolic");
        clear_star_img.set_pixel_size(12);
        let clear_star_btn = gtk4::Button::new();
        clear_star_btn.set_child(Some(&clear_star_img));
        clear_star_btn.add_css_class("cull-star-clear-btn");
        clear_star_btn.set_tooltip_text(Some("Clear Rating (0)"));
        let cb_clear = Rc::clone(&callbacks.on_set_rating);
        clear_star_btn.connect_clicked(move |_| cb_clear(0));
        stars_row.append(&clear_star_btn);
        root.append(&stars_row);

        let flags_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        flags_row.add_css_class("linked");
        let pick_btn = make_flag_button("Pick (P)", "Mark as Pick (P)", "Pick", &callbacks.on_set_status);
        let reject_btn = make_flag_button("Reject (X)", "Mark as Reject (X)", "Reject", &callbacks.on_set_status);
        let clear_btn = make_flag_button("Clear (U)", "Unflag / Neutral (U)", "None", &callbacks.on_set_status);
        flags_row.append(&pick_btn);
        flags_row.append(&reject_btn);
        flags_row.append(&clear_btn);
        root.append(&flags_row);

        parent.append(&root);
        let star_buttons: [gtk4::Button; 5] = star_btns
            .try_into()
            .expect("exact 5 star buttons");
        let star_icons: [gtk4::Image; 5] = star_imgs
            .try_into()
            .expect("exact 5 star icons");
        Rc::new(Self {
            root,
            star_buttons,
            star_icons,
            pick_btn,
            reject_btn,
        })
    }

    pub fn sync(&self, current_rating: Option<i32>, current_status: Option<&str>, sensitive: bool) {
        self.root.set_sensitive(sensitive);
        let (stars, pick_active, reject_active) =
            culling_button_states(current_rating, current_status);
        for ((btn, img), active) in self
            .star_buttons
            .iter()
            .zip(self.star_icons.iter())
            .zip(stars)
        {
            img.set_icon_name(Some(if active {
                "fp-star-filled-symbolic"
            } else {
                "fp-star-outline-symbolic"
            }));
            set_css_class(btn, "cull-star-active", active);
        }
        set_css_class(&self.pick_btn, "cull-pick-active", pick_active);
        set_css_class(&self.reject_btn, "cull-reject-active", reject_active);
    }
}

fn make_flag_button(
    label: &str,
    tooltip: &str,
    status_val: &'static str,
    on_set_status: &Rc<dyn Fn(&'static str)>,
) -> gtk4::Button {
    let btn = gtk4::Button::with_label(label);
    btn.set_hexpand(true);
    btn.set_tooltip_text(Some(tooltip));
    let cb = Rc::clone(on_set_status);
    btn.connect_clicked(move |_| cb(status_val));
    btn
}

fn set_css_class(widget: &impl IsA<gtk4::Widget>, class_name: &str, active: bool) {
    if active {
        widget.add_css_class(class_name);
    } else {
        widget.remove_css_class(class_name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn culling_button_states_highlights_rating_and_normalized_status() {
        assert_eq!(culling_button_states(None, None), ([false; 5], false, false));
        assert_eq!(culling_button_states(Some(0), Some("None")), ([false; 5], false, false));

        for r in 1..=5 {
            let (stars, pick, reject) = culling_button_states(Some(r), Some("none"));
            for (i, &active) in stars.iter().enumerate() {
                assert_eq!(active, (i + 1) <= r as usize);
            }
            assert!(!pick && !reject);
        }

        assert_eq!(culling_button_states(Some(3), Some("Pick")).1, true);
        assert_eq!(culling_button_states(Some(3), Some("pick")).1, true);
        assert_eq!(culling_button_states(Some(3), Some("Reject")).2, true);
        assert_eq!(culling_button_states(Some(3), Some("reject")).2, true);
        assert_eq!(culling_button_states(Some(9), Some("unknown")), ([false; 5], false, false));
    }
}
