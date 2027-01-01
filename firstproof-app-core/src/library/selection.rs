use std::collections::HashSet;

use firstproof_engine::catalog::normalize_catalog_status;

use super::{GridDiff, LibrarySession};

impl LibrarySession {
    pub fn is_in_rejects_filter(&self) -> bool {
        self.filter
            .status_filter
            .as_deref()
            .map(normalize_catalog_status)
            == Some("reject")
    }

    pub fn sync_selected_paths(&mut self, paths: &[String]) {
        let visible_set: HashSet<&str> =
            self.visible_paths.iter().map(String::as_str).collect();
        self.selected_paths.clear();
        for p in paths {
            if visible_set.contains(p.as_str()) {
                self.selected_paths.insert(p.clone());
            }
        }
        if let Some(first) = self
            .visible_paths
            .iter()
            .find(|p| self.selected_paths.contains(p.as_str()))
        {
            self.active_path = Some(first.clone());
        } else {
            self.active_path = None;
        }
    }

    /// Returns visible selected photo paths that are explicitly flagged as rejects,
    /// strictly when the active status filter is `Rejects`.
    pub fn selected_reject_paths(&self) -> Vec<String> {
        if !self.is_in_rejects_filter() {
            return Vec::new();
        }
        self.visible_paths
            .iter()
            .filter(|path| {
                self.selected_paths.contains(path.as_str())
                    && self
                        .get_item(path)
                        .map(|item| normalize_catalog_status(&item.status) == "reject")
                        .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    pub fn can_trash_selected_rejects(&self) -> bool {
        !self.selected_reject_paths().is_empty()
    }

    /// Removes trashed paths from the in-memory catalog, updates sidebar counts, intersects
    /// remaining selection with visible items, and reconciles `active_path` without
    /// auto-selecting a new target inside `Rejects`.
    pub fn remove_trashed_paths(&mut self, trashed_paths: &[String]) -> GridDiff {
        if trashed_paths.is_empty() {
            return GridDiff {
                visible_count: self.visible_paths.len() as u32,
                dirty_indices: Vec::new(),
                full_reset: false,
            };
        }

        let trashed_set: HashSet<&str> = trashed_paths.iter().map(String::as_str).collect();
        let active_was_trashed = self
            .active_path
            .as_deref()
            .map(|p| trashed_set.contains(p))
            .unwrap_or(false);

        self.all_items
            .retain(|item| !trashed_set.contains(item.path.as_str()));
        self.path_to_index.clear();
        for (idx, item) in self.all_items.iter().enumerate() {
            self.path_to_index.insert(item.path.clone(), idx);
        }
        self.selected_paths
            .retain(|path| !trashed_set.contains(path.as_str()));
        self.recompute_sidebar_counts();

        let diff = self.rebuild_visible_paths(true);

        if self.selected_paths.is_empty() {
            self.is_bulk_selection_mode = false;
        }

        if active_was_trashed {
            if let Some(next) = self.visible_paths.first().cloned() {
                self.active_path = Some(next.clone());
                self.anchor_path = Some(next.clone());
                if !self.is_in_rejects_filter()
                    && self.selected_paths.is_empty()
                    && !self.is_bulk_selection_mode
                {
                    self.selected_paths.insert(next);
                }
            } else {
                self.active_path = None;
                self.anchor_path = None;
            }
        }

        diff
    }

    /// Moves the active/anchor focus to `path` without modifying `selected_paths` (used in bulk mode).
    pub fn set_active_path(&mut self, path: &str) -> bool {
        if !self.path_to_index.contains_key(path) {
            return false;
        }
        self.active_path = Some(path.to_string());
        self.anchor_path = Some(path.to_string());
        true
    }

    pub fn is_bulk_selection_mode(&self) -> bool {
        self.is_bulk_selection_mode
    }

    /// Mirrors macOS `AppViewModel.handleSpacebarInGrid()`: the first `Space` enters Bulk
    /// Selection Mode keeping the active photo selected; subsequent presses toggle the active
    /// photo in/out of `selected_paths` without clearing `active_path`.
    pub fn handle_spacebar_in_grid(&mut self) -> bool {
        if self.visible_paths.is_empty() {
            return false;
        }
        if !self.is_bulk_selection_mode {
            self.is_bulk_selection_mode = true;
            if let Some(target) = self
                .active_path
                .clone()
                .or_else(|| self.visible_paths.first().cloned())
            {
                self.active_path = Some(target.clone());
                self.anchor_path = Some(target.clone());
                self.selected_paths.clear();
                self.selected_paths.insert(target);
            }
        } else if let Some(cur) = self.active_path.clone() {
            if !self.selected_paths.remove(&cur) {
                self.selected_paths.insert(cur);
            }
        }
        true
    }

    /// Mirrors macOS `AppViewModel.toggleBulkSelection(for:)`: enters Bulk Selection Mode,
    /// moves focus to `path`, and toggles `path` in `selected_paths` without clearing focus.
    pub fn toggle_bulk_selection_for(&mut self, path: &str) -> bool {
        if !self.visible_paths.iter().any(|p| p == path) {
            return false;
        }
        self.is_bulk_selection_mode = true;
        self.active_path = Some(path.to_string());
        self.anchor_path = Some(path.to_string());
        if !self.selected_paths.remove(path) {
            self.selected_paths.insert(path.to_string());
        }
        true
    }

    /// Mirrors macOS `AppViewModel.exitBulkSelectionMode()`: leaves Bulk Selection Mode and
    /// collapses selection to the active photo (or first visible selected photo).
    pub fn exit_bulk_selection_mode(&mut self) {
        self.is_bulk_selection_mode = false;
        if let Some(cur) = self.active_path.clone() {
            self.selected_paths.clear();
            self.selected_paths.insert(cur);
        } else if let Some(first) = self
            .visible_paths
            .iter()
            .find(|p| self.selected_paths.contains(*p))
            .cloned()
        {
            self.active_path = Some(first.clone());
            self.anchor_path = Some(first.clone());
            self.selected_paths.clear();
            self.selected_paths.insert(first);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{GridDirection, LibraryPhotoItem, LibrarySession};

    #[test]
    fn bulk_selection_mode_spacebar_navigation_and_exit() {
        let mut lib = LibrarySession::new();
        lib.set_photos(vec![
            LibraryPhotoItem::from_path("/tmp/a.dng"),
            LibraryPhotoItem::from_path("/tmp/b.dng"),
            LibraryPhotoItem::from_path("/tmp/c.dng"),
        ]);
        let vis = lib.visible_paths().to_vec();
        assert_eq!(vis.len(), 3);
        lib.select_single(&vis[0]);

        // First Space enters bulk mode and keeps the active photo selected.
        assert!(lib.handle_spacebar_in_grid());
        assert!(lib.is_bulk_selection_mode());
        assert_eq!(lib.active_path(), Some(vis[0].as_str()));
        assert_eq!(lib.selected_paths(), vec![vis[0].clone()]);

        // Arrow navigation moves active focus while preserving selected_paths.
        lib.move_selection(GridDirection::Right, 3, false);
        assert_eq!(lib.active_path(), Some(vis[1].as_str()));
        assert_eq!(lib.selected_paths(), vec![vis[0].clone()]);

        // Space in bulk mode toggles the focused photo without clearing active_path.
        assert!(lib.handle_spacebar_in_grid());
        assert_eq!(lib.active_path(), Some(vis[1].as_str()));
        assert!(lib.selected_paths().contains(&vis[0]));
        assert!(lib.selected_paths().contains(&vis[1]));

        assert!(lib.handle_spacebar_in_grid());
        assert_eq!(lib.active_path(), Some(vis[1].as_str()));
        assert!(!lib.selected_paths().contains(&vis[1]));

        // Plain click helper toggles in bulk mode.
        assert!(lib.toggle_bulk_selection_for(&vis[2]));
        assert!(lib.selected_paths().contains(&vis[0]));
        assert!(lib.selected_paths().contains(&vis[2]));

        // Exit collapses back to single selection on active_path.
        lib.exit_bulk_selection_mode();
        assert!(!lib.is_bulk_selection_mode());
        assert_eq!(lib.selected_paths(), vec![vis[2].clone()]);
    }

    #[test]
    fn reject_trash_guardrails_require_rejects_filter_and_fresh_explicit_selection() {
        let mut a = super::super::LibraryPhotoItem::from_path("/tmp/a.dng");
        a.status = "reject".to_string();
        let mut b = super::super::LibraryPhotoItem::from_path("/tmp/b.dng");
        b.status = "reject".to_string();
        let mut c = super::super::LibraryPhotoItem::from_path("/tmp/c.dng");
        c.status = "pick".to_string();

        let mut lib = LibrarySession::new();
        lib.set_photos(vec![a, b, c]);

        // Selecting a rejected photo outside Rejects must never enable Trash.
        lib.select_single("/tmp/a.dng");
        assert!(!lib.is_in_rejects_filter());
        assert!(!lib.can_trash_selected_rejects());
        assert!(lib.selected_reject_paths().is_empty());

        // Entering Rejects clears any prior selection and bulk mode.
        let mut filter = lib.filter().clone();
        filter.status_filter = Some("reject".to_string());
        lib.set_filter(filter);
        assert!(lib.is_in_rejects_filter());
        assert!(!lib.has_selection());
        assert!(!lib.is_bulk_selection_mode());
        assert!(!lib.can_trash_selected_rejects());

        // Explicit selection of >= 1 rejected photo enables Trash.
        lib.select_single("/tmp/a.dng");
        assert!(lib.can_trash_selected_rejects());
        assert_eq!(lib.selected_reject_paths(), vec!["/tmp/a.dng".to_string()]);

        // Trashing active reject removes it, updates counts, and does not auto-select next reject.
        lib.remove_trashed_paths(&["/tmp/a.dng".to_string()]);
        assert_eq!(lib.sidebar_counts().rejects, 1);
        assert_eq!(lib.visible_paths(), &["/tmp/b.dng".to_string()]);
        assert_eq!(lib.active_path(), Some("/tmp/b.dng"));
        assert!(!lib.has_selection());
        assert!(!lib.can_trash_selected_rejects());

        // Trashing the last visible reject clears active_path cleanly.
        lib.remove_trashed_paths(&["/tmp/b.dng".to_string()]);
        assert_eq!(lib.sidebar_counts().rejects, 0);
        assert!(lib.visible_paths().is_empty());
        assert_eq!(lib.active_path(), None);
        assert!(!lib.can_trash_selected_rejects());
    }

    #[test]
    fn sync_selected_paths_filters_visible_updates_active_and_rejects() {
        let mut a = LibraryPhotoItem::from_path("/a.dng");
        a.status = "reject".to_string();
        let mut b = LibraryPhotoItem::from_path("/b.dng");
        b.status = "pick".to_string();

        let mut lib = LibrarySession::new();
        lib.set_photos(vec![a, b]);
        lib.set_filter(super::super::LibraryFilter {
            status_filter: Some("reject".to_string()),
            ..super::super::LibraryFilter::default()
        });
        assert_eq!(lib.visible_paths(), &["/a.dng"]);
        assert!(lib.is_in_rejects_filter());
        assert!(!lib.can_trash_selected_rejects());

        lib.sync_selected_paths(&["/a.dng".to_string(), "/b.dng".to_string()]);
        assert_eq!(lib.selected_reject_paths(), vec!["/a.dng".to_string()]);
        assert_eq!(lib.active_path(), Some("/a.dng"));
        assert!(lib.can_trash_selected_rejects());

        // Non-visible paths clear selection and active_path.
        lib.sync_selected_paths(&["/missing.dng".to_string(), "/b.dng".to_string()]);
        assert!(lib.selected_paths().is_empty());
        assert_eq!(lib.active_path(), None);
        assert!(!lib.can_trash_selected_rejects());

        // Restore selection, then verify empty sync clears active_path.
        lib.sync_selected_paths(&["/a.dng".to_string()]);
        assert_eq!(lib.active_path(), Some("/a.dng"));
        lib.sync_selected_paths(&[]);
        assert!(lib.selected_paths().is_empty());
        assert_eq!(lib.active_path(), None);
        assert!(!lib.can_trash_selected_rejects());
    }

    #[test]
    fn set_active_path_preserves_bulk_selection_and_rejects_unknown() {
        let mut lib = LibrarySession::new();
        lib.set_photos(vec![
            LibraryPhotoItem::from_path("/a.dng"),
            LibraryPhotoItem::from_path("/b.dng"),
        ]);
        assert!(lib.select_single("/a.dng"));
        assert!(lib.handle_spacebar_in_grid());
        assert!(lib.set_active_path("/b.dng"));
        assert_eq!(lib.active_path(), Some("/b.dng"));
        assert_eq!(lib.selected_paths(), vec!["/a.dng".to_string()]);
        assert!(!lib.set_active_path("/missing.dng"));
        assert_eq!(lib.active_path(), Some("/b.dng"));
    }
}
