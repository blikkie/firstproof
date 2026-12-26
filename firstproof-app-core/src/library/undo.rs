use firstproof_engine::catalog::normalize_catalog_status;

/// Maximum number of catalog culling actions (rating/flag) retained in the session undo stack.
pub const MAX_CATALOG_HISTORY: usize = 100;

/// Single photo's star-rating delta captured for reversible catalog undo/redo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RatingTransition {
    pub path: String,
    pub old_rating: i32,
    pub new_rating: i32,
}

/// Single photo's cull-flag delta captured for reversible catalog undo/redo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusTransition {
    pub path: String,
    pub old_status: String,
    pub new_status: String,
}

/// Reversible catalog culling payload (batch ratings or pick/reject flags).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogUndoPayload {
    Rating(Vec<RatingTransition>),
    Status(Vec<StatusTransition>),
}

/// Entry stored on the catalog-level undo/redo stacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogUndoEntry {
    pub title: String,
    pub primary_path: String,
    pub payload: CatalogUndoPayload,
}

/// Applied deltas returned to platform shells so SQLite, caches, and XMP sidecars stay in sync.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogUndoOutcome {
    pub title: String,
    pub primary_path: String,
    pub rating_updates: Vec<(String, i32)>,
    pub status_updates: Vec<(String, String)>,
}

/// Session-scoped FIFO-capped undo/redo stack for catalog rating and flag mutations.
#[derive(Clone, Debug, Default)]
pub struct CatalogUndoHistory {
    undo_stack: Vec<CatalogUndoEntry>,
    redo_stack: Vec<CatalogUndoEntry>,
}

impl CatalogUndoHistory {
    pub fn push(&mut self, entry: CatalogUndoEntry) {
        self.redo_stack.clear();
        if self.undo_stack.len() >= MAX_CATALOG_HISTORY {
            let overflow = self.undo_stack.len() + 1 - MAX_CATALOG_HISTORY;
            self.undo_stack.drain(0..overflow);
        }
        self.undo_stack.push(entry);
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_title(&self) -> Option<String> {
        self.undo_stack.last().map(|e| format!("Undo {}", e.title))
    }

    pub fn redo_title(&self) -> Option<String> {
        self.redo_stack.last().map(|e| format!("Redo {}", e.title))
    }

    pub fn undo_labels(&self) -> Vec<String> {
        self.undo_stack.iter().map(|e| e.title.clone()).collect()
    }

    pub fn redo_labels(&self) -> Vec<String> {
        self.redo_stack.iter().rev().map(|e| e.title.clone()).collect()
    }

    pub fn pop_undo(&mut self) -> Option<CatalogUndoEntry> {
        let entry = self.undo_stack.pop()?;
        self.redo_stack.push(entry.clone());
        Some(entry)
    }

    pub fn pop_redo(&mut self) -> Option<CatalogUndoEntry> {
        let entry = self.redo_stack.pop()?;
        self.undo_stack.push(entry.clone());
        Some(entry)
    }
}

/// Formats a rating action label matching macOS `AppViewModel+Selection.swift`.
pub fn format_rating_action_title(rating: i32, count: usize) -> String {
    let clamped = rating.clamp(0, 5);
    let base = if clamped > 0 {
        format!("Set Rating {}", "★".repeat(clamped as usize))
    } else {
        "Clear Rating".to_string()
    };
    if count > 1 {
        format!("{base} ({count} photos)")
    } else {
        base
    }
}

/// Formats a cull-flag action label matching macOS `AppViewModel+Selection.swift`.
pub fn format_status_action_title(status: &str, count: usize) -> String {
    let label = match normalize_catalog_status(status) {
        "pick" => "Pick",
        "reject" => "Reject",
        _ => "Unflag",
    };
    if count > 1 {
        format!("Set {label} ({count} photos)")
    } else {
        format!("Set {label}")
    }
}

impl super::LibrarySession {
    pub(super) fn record_rating_undo(
        &mut self,
        targets: &[String],
        clamped: i32,
        transitions: Vec<RatingTransition>,
    ) {
        if transitions.is_empty() {
            return;
        }
        let primary = self.active_path.clone().unwrap_or_else(|| targets[0].clone());
        self.catalog_undo.push(CatalogUndoEntry {
            title: format_rating_action_title(clamped, targets.len()),
            primary_path: primary,
            payload: CatalogUndoPayload::Rating(transitions),
        });
    }

    pub(super) fn record_status_undo(
        &mut self,
        targets: &[String],
        normalized: &str,
        transitions: Vec<StatusTransition>,
    ) {
        if transitions.is_empty() {
            return;
        }
        let primary = self.active_path.clone().unwrap_or_else(|| targets[0].clone());
        self.catalog_undo.push(CatalogUndoEntry {
            title: format_status_action_title(normalized, targets.len()),
            primary_path: primary,
            payload: CatalogUndoPayload::Status(transitions),
        });
    }

    pub fn can_undo_catalog(&self) -> bool {
        self.catalog_undo.can_undo()
    }

    pub fn can_redo_catalog(&self) -> bool {
        self.catalog_undo.can_redo()
    }

    pub fn catalog_undo_title(&self) -> Option<String> {
        self.catalog_undo.undo_title()
    }

    pub fn catalog_redo_title(&self) -> Option<String> {
        self.catalog_undo.redo_title()
    }

    pub fn catalog_undo_labels(&self) -> Vec<String> {
        self.catalog_undo.undo_labels()
    }

    pub fn catalog_redo_labels(&self) -> Vec<String> {
        self.catalog_undo.redo_labels()
    }

    pub fn apply_batch_rating_to_paths(
        &mut self,
        targets: &[String],
        rating: i32,
    ) -> Option<CatalogUndoOutcome> {
        if targets.is_empty() {
            return None;
        }
        let clamped = rating.clamp(0, 5);
        let mut transitions = Vec::new();
        let mut updates = Vec::new();
        for path in targets {
            if let Some(&idx) = self.path_to_index.get(path) {
                let old = self.all_items[idx].rating;
                if old != clamped {
                    self.all_items[idx].rating = clamped;
                    transitions.push(RatingTransition {
                        path: path.clone(),
                        old_rating: old,
                        new_rating: clamped,
                    });
                    updates.push((path.clone(), clamped));
                }
            }
        }
        if transitions.is_empty() {
            return None;
        }
        let title = format_rating_action_title(clamped, targets.len());
        let primary_path = self.active_path.clone().unwrap_or_else(|| targets[0].clone());
        self.record_rating_undo(targets, clamped, transitions);
        self.recompute_sidebar_counts();
        if self.filter_depends_on_cull_state() {
            self.rebuild_visible_paths(false);
        }
        Some(CatalogUndoOutcome {
            title,
            primary_path,
            rating_updates: updates,
            status_updates: Vec::new(),
        })
    }

    fn filter_depends_on_cull_state(&self) -> bool {
        self.filter.min_rating > 0
            || self.filter.exact_rating.is_some()
            || self.filter.status_filter.is_some()
            || matches!(self.scope, super::LibraryScope::SmartAlbum { .. })
    }

    pub fn apply_batch_status_to_paths(
        &mut self,
        targets: &[String],
        status: &str,
    ) -> Option<CatalogUndoOutcome> {
        if targets.is_empty() {
            return None;
        }
        let normalized = normalize_catalog_status(status).to_string();
        let mut transitions = Vec::new();
        let mut updates = Vec::new();
        for path in targets {
            if let Some(&idx) = self.path_to_index.get(path) {
                let old = normalize_catalog_status(&self.all_items[idx].status).to_string();
                if old != normalized {
                    self.all_items[idx].status = normalized.clone();
                    transitions.push(StatusTransition {
                        path: path.clone(),
                        old_status: old,
                        new_status: normalized.clone(),
                    });
                    updates.push((path.clone(), normalized.clone()));
                }
            }
        }
        if transitions.is_empty() {
            return None;
        }
        let title = format_status_action_title(&normalized, targets.len());
        let primary_path = self.active_path.clone().unwrap_or_else(|| targets[0].clone());
        self.record_status_undo(targets, &normalized, transitions);
        self.recompute_sidebar_counts();
        if self.filter_depends_on_cull_state() {
            self.rebuild_visible_paths(false);
        }
        Some(CatalogUndoOutcome {
            title,
            primary_path,
            rating_updates: Vec::new(),
            status_updates: updates,
        })
    }

    pub fn clear_catalog_undo(&mut self) {
        self.catalog_undo.clear();
    }

    pub fn undo_catalog(&mut self) -> Option<CatalogUndoOutcome> {
        let entry = self.catalog_undo.pop_undo()?;
        Some(self.apply_catalog_undo_entry(entry, true))
    }

    pub fn redo_catalog(&mut self) -> Option<CatalogUndoOutcome> {
        let entry = self.catalog_undo.pop_redo()?;
        Some(self.apply_catalog_undo_entry(entry, false))
    }

    fn apply_catalog_undo_entry(
        &mut self,
        entry: CatalogUndoEntry,
        is_undo: bool,
    ) -> CatalogUndoOutcome {
        let mut rating_updates = Vec::new();
        let mut status_updates = Vec::new();
        match entry.payload {
            CatalogUndoPayload::Rating(ts) => {
                for t in ts {
                    let r = if is_undo { t.old_rating } else { t.new_rating };
                    if let Some(&idx) = self.path_to_index.get(&t.path) {
                        self.all_items[idx].rating = r;
                    }
                    rating_updates.push((t.path, r));
                }
            }
            CatalogUndoPayload::Status(ts) => {
                for t in ts {
                    let s = if is_undo { t.old_status } else { t.new_status };
                    if let Some(&idx) = self.path_to_index.get(&t.path) {
                        self.all_items[idx].status = s.clone();
                    }
                    status_updates.push((t.path, s));
                }
            }
        }
        self.recompute_sidebar_counts();
        if self.filter_depends_on_cull_state() {
            self.rebuild_visible_paths(false);
        }
        CatalogUndoOutcome {
            title: entry.title,
            primary_path: entry.primary_path,
            rating_updates,
            status_updates,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{LibraryFilter, LibraryPhotoItem, LibrarySession};

    fn make_item(path: &str, rating: i32, status: &str) -> LibraryPhotoItem {
        let mut item = LibraryPhotoItem::from_path(path);
        item.rating = rating;
        item.status = status.to_string();
        item
    }

    #[test]
    fn batch_rating_undo_redo_restores_heterogeneous_prior_ratings() {
        let mut lib = LibrarySession::new();
        lib.set_photos(vec![
            make_item("/a.dng", 0, "none"),
            make_item("/b.dng", 3, "none"),
            make_item("/c.dng", 5, "none"),
        ]);
        lib.select_single("/a.dng");
        lib.toggle_select("/b.dng");

        lib.apply_batch_rating(5);
        assert!(lib.can_undo_catalog());
        assert!(!lib.can_redo_catalog());
        assert_eq!(lib.catalog_undo_title().as_deref(), Some("Undo Set Rating ★★★★★ (2 photos)"));
        assert_eq!(lib.get_item("/a.dng").unwrap().rating, 5);
        assert_eq!(lib.get_item("/b.dng").unwrap().rating, 5);
        assert_eq!(lib.sidebar_counts().rating_1_to_5[4], 3);

        let undone = lib.undo_catalog().expect("undo outcome");
        assert_eq!(undone.title, "Set Rating ★★★★★ (2 photos)");
        assert_eq!(lib.get_item("/a.dng").unwrap().rating, 0);
        assert_eq!(lib.get_item("/b.dng").unwrap().rating, 3);
        assert_eq!(lib.sidebar_counts().rating_1_to_5[4], 1);
        assert!(lib.can_redo_catalog());
        assert_eq!(lib.catalog_redo_title().as_deref(), Some("Redo Set Rating ★★★★★ (2 photos)"));

        let redone = lib.redo_catalog().expect("redo outcome");
        assert_eq!(redone.rating_updates.len(), 2);
        assert_eq!(lib.get_item("/a.dng").unwrap().rating, 5);
        assert_eq!(lib.get_item("/b.dng").unwrap().rating, 5);
        assert_eq!(lib.sidebar_counts().rating_1_to_5[4], 3);
    }

    #[test]
    fn batch_status_undo_redo_updates_filtered_visible_paths() {
        let mut lib = LibrarySession::new();
        lib.set_photos(vec![
            make_item("/a.dng", 0, "pick"),
            make_item("/b.dng", 0, "none"),
        ]);
        lib.set_filter(LibraryFilter {
            status_filter: Some("pick".to_string()),
            ..LibraryFilter::default()
        });
        assert_eq!(lib.visible_paths(), &["/a.dng"]);

        lib.select_single("/a.dng");
        lib.apply_batch_status("reject");
        // apply_batch_status keeps items visible until the next filter refresh so frames don't jump mid-cull.
        assert_eq!(lib.get_item("/a.dng").unwrap().status, "reject");
        assert_eq!(lib.catalog_undo_title().as_deref(), Some("Undo Set Reject"));
        assert_eq!(lib.sidebar_counts().picks, 0);
        assert_eq!(lib.sidebar_counts().rejects, 1);

        lib.undo_catalog().expect("undo reject");
        assert_eq!(lib.get_item("/a.dng").unwrap().status, "pick");
        assert_eq!(lib.visible_paths(), &["/a.dng"]);
        assert_eq!(lib.sidebar_counts().picks, 1);
        assert_eq!(lib.sidebar_counts().rejects, 0);

        lib.redo_catalog().expect("redo reject");
        assert_eq!(lib.get_item("/a.dng").unwrap().status, "reject");
        assert!(lib.visible_paths().is_empty());
        assert_eq!(lib.sidebar_counts().rejects, 1);
    }

    #[test]
    fn noop_does_not_push_new_action_clears_redo_and_caps_at_max() {
        let mut lib = LibrarySession::new();
        lib.set_photos(vec![make_item("/a.dng", 3, "none")]);
        lib.select_single("/a.dng");

        // No-op mutation does not record an undo entry.
        lib.apply_batch_rating(3);
        assert!(!lib.can_undo_catalog());

        lib.apply_batch_rating(4);
        lib.undo_catalog();
        assert!(lib.can_redo_catalog());

        // New mutation clears redo stack.
        lib.apply_batch_rating(2);
        assert!(!lib.can_redo_catalog());

        // Enforce FIFO cap at MAX_CATALOG_HISTORY.
        for i in 0..(MAX_CATALOG_HISTORY + 15) {
            lib.apply_batch_rating(if i % 2 == 0 { 1 } else { 5 });
        }
        let mut popped = 0usize;
        while lib.undo_catalog().is_some() {
            popped += 1;
        }
        assert_eq!(popped, MAX_CATALOG_HISTORY);

        lib.clear_catalog_undo();
        assert!(!lib.can_undo_catalog());
        assert!(!lib.can_redo_catalog());
    }

    #[test]
    fn exact_rating_filter_matches_strictly_and_updates_on_undo() {
        let mut lib = LibrarySession::new();
        lib.set_photos(vec![
            make_item("/3.dng", 3, "none"),
            make_item("/4.dng", 4, "none"),
            make_item("/5.dng", 5, "none"),
        ]);

        lib.set_filter(LibraryFilter {
            min_rating: 3,
            ..LibraryFilter::default()
        });
        assert_eq!(lib.visible_paths(), &["/3.dng", "/4.dng", "/5.dng"]);

        lib.set_filter(LibraryFilter {
            exact_rating: Some(3),
            ..LibraryFilter::default()
        });
        assert_eq!(lib.visible_paths(), &["/3.dng"]);

        let outcome = lib
            .apply_batch_rating_to_paths(&["/3.dng".to_string()], 5)
            .expect("rating transition");
        assert_eq!(outcome.rating_updates.len(), 1);
        assert!(lib.visible_paths().is_empty());

        lib.undo_catalog().expect("undo rating");
        assert_eq!(lib.visible_paths(), &["/3.dng"]);
    }
}
