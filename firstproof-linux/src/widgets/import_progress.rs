use std::cell::Cell;

use gtk4::pango::EllipsizeMode;
use gtk4::prelude::*;

use super::import_sheet::ImportCompletion;
use crate::trash_flow::format_reclaimed_bytes;

pub(super) fn format_import_summary(completion: &ImportCompletion) -> String {
    let report = &completion.report;
    let lead = if completion.cancelled {
        format!("Import cancelled: {} photo(s) imported", report.imported_count)
    } else {
        format!("Imported {} photo(s)", report.imported_count)
    };
    let mut parts = Vec::new();
    if report.skipped_duplicates > 0 {
        parts.push(format!("{} skipped", report.skipped_duplicates));
    }
    if report.dng_converted_count > 0 {
        parts.push(format!("{} converted to DNG", report.dng_converted_count));
    }
    if let Some(ref trash) = completion.duplicate_trash {
        if !trash.trashed_master_paths.is_empty() {
            parts.push(format!(
                "{} duplicate(s) trashed ({} reclaimed)",
                trash.trashed_master_paths.len(),
                format_reclaimed_bytes(trash.reclaimed_bytes)
            ));
        }
        if !trash.failed_paths.is_empty() {
            parts.push(format!("{} duplicate trash failed", trash.failed_paths.len()));
        }
    }
    if report.error_count > 0 {
        let first = report
            .error_messages
            .first()
            .map(|m| format!(": {m}"))
            .unwrap_or_default();
        parts.push(format!("{} failed{first}", report.error_count));
    }
    if parts.is_empty() {
        format!("{lead}.")
    } else {
        format!("{lead} ({}).", parts.join(", "))
    }
}

/// Dedicated `"progress"` and `"done"` pages shown inside the Import Sheet `gtk4::Stack`.
pub(super) struct ImportProgressViews {
    pub progress_page: gtk4::Box,
    pub done_page: gtk4::Box,
    pub bg_btn: gtk4::Button,
    pub cancel_btn: gtk4::Button,
    pub done_btn: gtk4::Button,
    phase_lbl: gtk4::Label,
    count_lbl: gtk4::Label,
    pct_lbl: gtk4::Label,
    bar: gtk4::ProgressBar,
    detail_lbl: gtk4::Label,
    eta_lbl: gtk4::Label,
    done_heading_lbl: gtk4::Label,
    done_summary_lbl: gtk4::Label,
    indeterminate: Cell<bool>,
}

impl ImportProgressViews {
    pub fn build() -> Self {
        let progress_page = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        progress_page.set_margin_start(18);
        progress_page.set_margin_end(18);
        progress_page.set_margin_top(20);
        progress_page.set_margin_bottom(16);

        let phase_lbl = gtk4::Label::new(Some("Scanning source folder…"));
        phase_lbl.set_xalign(0.0);
        phase_lbl.add_css_class("title-3");
        progress_page.append(&phase_lbl);

        let stats_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let count_lbl = gtk4::Label::new(Some("Preparing…"));
        count_lbl.set_xalign(0.0);
        count_lbl.set_hexpand(true);
        count_lbl.add_css_class("slider-name");
        let pct_lbl = gtk4::Label::new(None);
        pct_lbl.set_xalign(1.0);
        pct_lbl.add_css_class("slider-readout");
        pct_lbl.set_visible(false);
        stats_row.append(&count_lbl);
        stats_row.append(&pct_lbl);
        progress_page.append(&stats_row);

        let bar = gtk4::ProgressBar::new();
        bar.set_hexpand(true);
        progress_page.append(&bar);

        let detail_lbl = gtk4::Label::new(None);
        detail_lbl.set_xalign(0.0);
        detail_lbl.set_ellipsize(EllipsizeMode::Middle);
        detail_lbl.add_css_class("slider-readout");
        detail_lbl.set_visible(false);
        progress_page.append(&detail_lbl);

        let eta_lbl = gtk4::Label::new(None);
        eta_lbl.set_xalign(0.0);
        eta_lbl.add_css_class("slider-readout");
        eta_lbl.set_visible(false);
        progress_page.append(&eta_lbl);

        let spacer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        spacer.set_vexpand(true);
        progress_page.append(&spacer);

        let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let bg_btn = gtk4::Button::with_label("Run in Background");
        let btn_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        btn_spacer.set_hexpand(true);
        let cancel_btn = gtk4::Button::with_label("Cancel");
        btn_row.append(&bg_btn);
        btn_row.append(&btn_spacer);
        btn_row.append(&cancel_btn);
        progress_page.append(&btn_row);

        let done_page = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        done_page.set_margin_start(18);
        done_page.set_margin_end(18);
        done_page.set_margin_top(20);
        done_page.set_margin_bottom(16);

        let done_heading_lbl = gtk4::Label::new(Some("Import Complete"));
        done_heading_lbl.set_xalign(0.0);
        done_heading_lbl.add_css_class("title-3");
        done_page.append(&done_heading_lbl);

        let done_summary_lbl = gtk4::Label::new(None);
        done_summary_lbl.set_xalign(0.0);
        done_summary_lbl.set_wrap(true);
        done_summary_lbl.set_selectable(true);
        done_page.append(&done_summary_lbl);

        let done_spacer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        done_spacer.set_vexpand(true);
        done_page.append(&done_spacer);

        let done_btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        done_btn_row.set_halign(gtk4::Align::End);
        let done_btn = gtk4::Button::with_label("Done");
        done_btn.add_css_class("suggested-action");
        done_btn_row.append(&done_btn);
        done_page.append(&done_btn_row);

        Self {
            progress_page,
            done_page,
            bg_btn,
            cancel_btn,
            done_btn,
            phase_lbl,
            count_lbl,
            pct_lbl,
            bar,
            detail_lbl,
            eta_lbl,
            done_heading_lbl,
            done_summary_lbl,
            indeterminate: Cell::new(true),
        }
    }

    pub fn update_progress(
        &self,
        phase_label: &str,
        completed: u32,
        total: u32,
        detail: &str,
        eta: Option<&str>,
    ) {
        self.phase_lbl.set_text(&format!("{phase_label}…"));
        if total > 0 {
            self.indeterminate.set(false);
            let frac = (completed as f64 / total as f64).clamp(0.0, 1.0);
            self.bar.set_fraction(frac);
            self.count_lbl.set_text(&format!("{completed} of {total}"));
            if completed > 0 {
                let pct = (frac * 100.0).round().clamp(0.0, 100.0) as u32;
                self.pct_lbl.set_text(&format!("{pct}%"));
                self.pct_lbl.set_visible(true);
            } else {
                self.pct_lbl.set_visible(false);
            }
        } else {
            self.indeterminate.set(true);
            self.count_lbl.set_text("Preparing…");
            self.pct_lbl.set_visible(false);
            self.bar.pulse();
        }
        let detail_trim = detail.trim();
        let is_redundant = detail_trim.is_empty()
            || detail_trim == phase_label
            || detail_trim == format!("{phase_label}…");
        if is_redundant {
            self.detail_lbl.set_visible(false);
        } else {
            self.detail_lbl.set_text(detail_trim);
            self.detail_lbl.set_visible(true);
        }
        if let Some(eta_text) = eta {
            self.eta_lbl.set_text(eta_text);
            self.eta_lbl.set_visible(true);
        } else {
            self.eta_lbl.set_visible(false);
        }
    }

    pub fn show_cancelling(&self) {
        self.phase_lbl.set_text("Cancelling…");
        self.detail_lbl
            .set_text("Stopping after current in-flight files.");
        self.detail_lbl.set_visible(true);
        self.cancel_btn.set_sensitive(false);
        self.cancel_btn.set_label("Cancelling…");
        self.eta_lbl.set_visible(false);
    }

    pub fn show_done(&self, heading: &str, summary: &str) {
        self.done_heading_lbl.set_text(heading);
        self.done_summary_lbl.set_text(summary);
    }

    pub fn tick_pulse(&self) {
        if self.indeterminate.get() {
            self.bar.pulse();
        }
    }
}
