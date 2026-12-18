use std::cell::RefCell;
use std::rc::Rc;

use firstproof_app_core::AppEffect;
use gtk4::prelude::*;

use crate::state::DarkroomAppState;

/// Callbacks triggered when jumping to a history entry or stepping Undo/Redo.
pub struct HistoryPanelCallbacks {
    pub on_redraw: Rc<dyn Fn()>,
    pub on_effects: Rc<dyn Fn(Vec<AppEffect>)>,
    pub on_sync_inspector: Rc<dyn Fn()>,
}

/// Collapsible edit history list enabling direct time-travel across applied and redo steps.
pub struct HistoryPanel {
    count_label: gtk4::Label,
    undo_btn: gtk4::Button,
    redo_btn: gtk4::Button,
    rows_box: gtk4::Box,
    last_signature: RefCell<Option<(Vec<String>, Vec<String>)>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: HistoryPanelCallbacks,
}

impl HistoryPanel {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: HistoryPanelCallbacks,
    ) -> Rc<Self> {
        let sep = gtk4::Separator::new(gtk4::Orientation::Horizontal);
        container.append(&sep);

        let header_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let title = gtk4::Label::new(Some("HISTORY"));
        title.add_css_class("inspector-section-title");
        title.set_xalign(0.0);
        title.set_hexpand(true);

        let count_label = gtk4::Label::new(Some("As-Shot"));
        count_label.add_css_class("slider-readout");
        header_row.append(&title);
        header_row.append(&count_label);

        let expander = gtk4::Expander::builder().expanded(false).build();
        expander.set_label_widget(Some(&header_row));

        let inner = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        inner.set_margin_top(6);

        let toolbar = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let undo_btn = gtk4::Button::with_label("Undo");
        undo_btn.set_hexpand(true);
        let redo_btn = gtk4::Button::with_label("Redo");
        redo_btn.set_hexpand(true);
        toolbar.append(&undo_btn);
        toolbar.append(&redo_btn);
        inner.append(&toolbar);

        let rows_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        inner.append(&rows_box);
        expander.set_child(Some(&inner));
        container.append(&expander);

        let panel = Rc::new(Self {
            count_label,
            undo_btn,
            redo_btn,
            rows_box,
            last_signature: RefCell::new(None),
            state,
            callbacks,
        });

        Self::wire_step_button(&panel.undo_btn, true, &panel);
        Self::wire_step_button(&panel.redo_btn, false, &panel);
        panel.refresh();
        panel
    }

    fn wire_step_button(btn: &gtk4::Button, is_undo: bool, panel: &Rc<Self>) {
        let pw = Rc::downgrade(panel);
        btn.connect_clicked(move |_| {
            let Some(p) = pw.upgrade() else {
                return;
            };
            let effects = {
                let mut st = p.state.borrow_mut();
                if is_undo {
                    st.session.undo()
                } else {
                    st.session.redo()
                }
            };
            if let Some(eff) = effects {
                if eff.is_empty() {
                    (p.callbacks.on_sync_inspector)();
                }
                (p.callbacks.on_redraw)();
                (p.callbacks.on_effects)(eff);
            }
        });
    }

    pub fn refresh(self: &Rc<Self>) {
        let (undo_labels, redo_labels, can_undo, can_redo) = {
            let st = self.state.borrow();
            (
                st.session.undo_labels(),
                st.session.redo_labels(),
                st.session.can_undo(),
                st.session.can_redo(),
            )
        };

        self.undo_btn.set_sensitive(can_undo);
        self.redo_btn.set_sensitive(can_redo);
        let sig = (undo_labels.clone(), redo_labels.clone());
        if self.last_signature.borrow().as_ref() == Some(&sig) {
            return;
        }
        *self.last_signature.borrow_mut() = Some(sig);

        let step_count = undo_labels.len();
        self.count_label.set_text(&if step_count == 0 {
            "As-Shot".to_string()
        } else if step_count == 1 {
            "1 step".to_string()
        } else {
            format!("{step_count} steps")
        });

        while let Some(child) = self.rows_box.first_child() {
            self.rows_box.remove(&child);
        }

        self.append_history_row(0, "Original (As-Shot)", step_count == 0, false);
        for (i, label) in undo_labels.iter().enumerate() {
            let idx = i + 1;
            self.append_history_row(idx, label, idx == step_count, false);
        }
        for (i, label) in redo_labels.iter().enumerate() {
            let idx = step_count + i + 1;
            self.append_history_row(idx, label, false, true);
        }
    }

    fn append_history_row(
        self: &Rc<Self>,
        target_idx: usize,
        title: &str,
        is_active: bool,
        is_future: bool,
    ) {
        let btn = gtk4::Button::new();
        btn.add_css_class("flat");
        btn.add_css_class("history-row-btn");
        if is_active {
            btn.add_css_class("history-row-active");
        } else if is_future {
            btn.add_css_class("history-row-future");
        }

        let lbl = gtk4::Label::new(Some(title));
        lbl.set_xalign(0.0);
        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        btn.set_child(Some(&lbl));

        let pw = Rc::downgrade(self);
        btn.connect_clicked(move |_| {
            let Some(p) = pw.upgrade() else {
                return;
            };
            let effects = p.state.borrow_mut().session.jump_to_history_index(target_idx);
            if let Some(eff) = effects {
                if eff.is_empty() {
                    (p.callbacks.on_sync_inspector)();
                }
                (p.callbacks.on_redraw)();
                (p.callbacks.on_effects)(eff);
            }
        });
        self.rows_box.append(&btn);
    }
}
