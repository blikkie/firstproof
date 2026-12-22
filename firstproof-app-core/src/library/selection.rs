use super::LibrarySession;

impl LibrarySession {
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
}
