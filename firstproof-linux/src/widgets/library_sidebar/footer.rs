use std::cell::RefCell;

use gtk4::pango::EllipsizeMode;
use gtk4::prelude::*;

/// Progress state for an asynchronous sidebar task (folder indexing or library import).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgressTask {
    pub label: String,
    pub completed: usize,
    pub total: usize,
    pub detail: Option<String>,
}

/// Combined background activity tracked by the left sidebar footer.
#[derive(Clone, Debug, Default)]
pub struct SidebarProgressState {
    pub indexing: Option<ProgressTask>,
    pub importing: Option<ProgressTask>,
}

/// Formatted presentation payload rendered by [`SidebarProgressFooter`].
#[derive(Clone, Debug, PartialEq)]
pub struct FormattedProgress {
    pub title: String,
    pub pct_text: Option<String>,
    pub fraction: Option<f64>,
    pub detail: Option<String>,
}

/// Formats the active sidebar task; `importing` takes precedence over `indexing` (macOS parity).
pub fn format_progress_card(state: &SidebarProgressState) -> Option<FormattedProgress> {
    let task = state.importing.as_ref().or(state.indexing.as_ref())?;
    if task.total > 0 {
        let ratio = (task.completed as f64 / task.total as f64).clamp(0.0, 1.0);
        let pct_text = (task.completed > 0)
            .then(|| format!("{}%", (ratio * 100.0).round().clamp(0.0, 100.0) as u32));
        Some(FormattedProgress {
            title: format!("{} ({}/{})", task.label, task.completed, task.total),
            pct_text,
            fraction: Some(ratio),
            detail: task.detail.clone().filter(|d| !d.is_empty()),
        })
    } else {
        Some(FormattedProgress {
            title: format!("{}…", task.label),
            pct_text: None,
            fraction: None,
            detail: task.detail.clone().filter(|d| !d.is_empty()),
        })
    }
}

/// Pinned footer card at the bottom of the Library sidebar displaying indexing/import progress.
pub struct SidebarProgressFooter {
    container: gtk4::Box,
    title_label: gtk4::Label,
    pct_label: gtk4::Label,
    bar: gtk4::ProgressBar,
    detail_label: gtk4::Label,
    state: RefCell<SidebarProgressState>,
}

impl SidebarProgressFooter {
    pub fn build(container: &gtk4::Box) -> Self {
        container.set_spacing(5);

        let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let title_label = gtk4::Label::new(None);
        title_label.set_use_markup(false);
        title_label.set_xalign(0.0);
        title_label.set_hexpand(true);
        title_label.set_ellipsize(EllipsizeMode::End);
        title_label.add_css_class("sidebar-progress-title");

        let pct_label = gtk4::Label::new(None);
        pct_label.set_use_markup(false);
        pct_label.set_xalign(1.0);
        pct_label.add_css_class("sidebar-progress-detail");
        pct_label.set_visible(false);

        top_row.append(&title_label);
        top_row.append(&pct_label);
        container.append(&top_row);

        let bar = gtk4::ProgressBar::new();
        bar.add_css_class("sidebar-progress-bar");
        bar.set_hexpand(true);
        container.append(&bar);

        let detail_label = gtk4::Label::new(None);
        detail_label.set_use_markup(false);
        detail_label.set_xalign(0.0);
        detail_label.set_ellipsize(EllipsizeMode::Middle);
        detail_label.add_css_class("sidebar-progress-detail");
        detail_label.set_visible(false);
        container.append(&detail_label);

        container.set_visible(false);

        Self {
            container: container.clone(),
            title_label,
            pct_label,
            bar,
            detail_label,
            state: RefCell::new(SidebarProgressState::default()),
        }
    }

    pub fn set_indexing(&self, task: Option<ProgressTask>) {
        let formatted = {
            let mut st = self.state.borrow_mut();
            st.indexing = task;
            format_progress_card(&st)
        };
        self.apply(formatted);
    }

    pub fn set_importing(&self, task: Option<ProgressTask>) {
        let formatted = {
            let mut st = self.state.borrow_mut();
            st.importing = task;
            format_progress_card(&st)
        };
        self.apply(formatted);
    }

    /// Advances the indeterminate progress bar pulse while visible with no known total.
    pub fn tick_pulse(&self) {
        let should_pulse = {
            let st = self.state.borrow();
            format_progress_card(&st).is_some_and(|card| card.fraction.is_none())
        };
        if should_pulse && self.container.is_visible() {
            self.bar.pulse();
        }
    }

    fn apply(&self, formatted: Option<FormattedProgress>) {
        let Some(card) = formatted else {
            self.container.set_visible(false);
            return;
        };
        self.title_label.set_text(&card.title);
        if let Some(pct) = card.pct_text {
            self.pct_label.set_text(&pct);
            self.pct_label.set_visible(true);
        } else {
            self.pct_label.set_visible(false);
        }
        if let Some(frac) = card.fraction {
            self.bar.set_fraction(frac);
        } else {
            self.bar.pulse();
        }
        if let Some(detail) = card.detail {
            self.detail_label.set_text(&detail);
            self.detail_label.set_visible(true);
        } else {
            self.detail_label.set_visible(false);
        }
        self.container.set_visible(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_progress_card_prioritizes_import_over_indexing() {
        let state = SidebarProgressState {
            indexing: Some(ProgressTask {
                label: "Indexing".into(),
                completed: 2,
                total: 10,
                detail: None,
            }),
            importing: Some(ProgressTask {
                label: "Importing".into(),
                completed: 3,
                total: 4,
                detail: Some("IMG_0003.CR3".into()),
            }),
        };
        let card = format_progress_card(&state).expect("active card");
        assert_eq!(card.title, "Importing (3/4)");
        assert_eq!(card.pct_text.as_deref(), Some("75%"));
        assert_eq!(card.fraction, Some(0.75));
        assert_eq!(card.detail.as_deref(), Some("IMG_0003.CR3"));
    }

    #[test]
    fn format_progress_card_formats_determinate_and_indeterminate_states() {
        let indet = SidebarProgressState {
            indexing: Some(ProgressTask {
                label: "Indexing".into(),
                completed: 0,
                total: 0,
                detail: Some("2026-Trip".into()),
            }),
            importing: None,
        };
        let c1 = format_progress_card(&indet).expect("indeterminate card");
        assert_eq!(c1.title, "Indexing…");
        assert_eq!(c1.pct_text, None);
        assert_eq!(c1.fraction, None);
        assert_eq!(c1.detail.as_deref(), Some("2026-Trip"));

        let det_zero = SidebarProgressState {
            indexing: Some(ProgressTask {
                label: "Scanning".into(),
                completed: 0,
                total: 120,
                detail: Some(String::new()),
            }),
            importing: None,
        };
        let c2 = format_progress_card(&det_zero).expect("determinate zero card");
        assert_eq!(c2.title, "Scanning (0/120)");
        assert_eq!(c2.pct_text, None);
        assert_eq!(c2.fraction, Some(0.0));
        assert_eq!(c2.detail, None);

        assert_eq!(format_progress_card(&SidebarProgressState::default()), None);
    }
}
