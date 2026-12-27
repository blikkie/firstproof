use std::collections::HashMap;

use super::LibraryScope;

/// Saved vertical scroll position and optional top-visible item path for a grid scope.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedGridScroll {
    pub y: f64,
    pub anchor_path: Option<String>,
}

/// Builds a stable scope key combining active folder root and album/camera scope.
pub fn grid_scroll_scope_key(folder_root: Option<&str>, scope: &LibraryScope) -> String {
    let root = folder_root.unwrap_or("none");
    match scope {
        LibraryScope::AllPhotos => format!("{root}|all"),
        LibraryScope::Folder { path } => format!("{root}|folder:{path}"),
        LibraryScope::ManualAlbum { name } => format!("{root}|album:{name}"),
        LibraryScope::SmartAlbum { id, .. } => format!("{root}|smart:{id}"),
        LibraryScope::Camera { camera_name } => format!("{root}|camera:{camera_name}"),
    }
}

/// Resolves a saved vertical scroll offset against scrollable bounds, falling back to `0.0`
/// if out of range (e.g., switching to a shorter album).
pub fn resolve_restored_scroll_y(saved_y: Option<f64>, upper: f64, page_size: f64) -> f64 {
    let Some(y) = saved_y else {
        return 0.0;
    };
    let max_y = (upper - page_size).max(0.0);
    if y.is_finite() && y >= 0.0 && y <= max_y {
        y
    } else {
        0.0
    }
}

/// Computes the vertical scroll offset that aligns a realized tile's top edge (`tile_top_y`
/// relative to the scroll viewport) with `top_inset`, clamped to `[0.0, max(0.0, upper - page_size)]`.
pub fn align_tile_top_scroll_y(
    current_scroll_y: f64,
    tile_top_y: f64,
    top_inset: f64,
    upper: f64,
    page_size: f64,
) -> f64 {
    if !current_scroll_y.is_finite()
        || !tile_top_y.is_finite()
        || !top_inset.is_finite()
        || !upper.is_finite()
        || !page_size.is_finite()
    {
        return 0.0;
    }
    let max_y = (upper - page_size).max(0.0);
    (current_scroll_y + (tile_top_y - top_inset)).clamp(0.0, max_y)
}

/// Per-scope grid scroll offset memory shared across macOS and Linux.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridScrollMemory {
    last_scope_key: Option<String>,
    saved_by_scope: HashMap<String, SavedGridScroll>,
    pending_restore: Option<Option<SavedGridScroll>>,
}

impl GridScrollMemory {
    /// Seeds scroll memory with persisted anchor paths from previous sessions.
    pub fn from_saved_anchors(anchors: &HashMap<String, String>) -> Self {
        let saved_by_scope = anchors
            .iter()
            .filter(|(k, v)| !k.is_empty() && !v.is_empty())
            .map(|(k, v)| {
                (
                    k.clone(),
                    SavedGridScroll {
                        y: 0.0,
                        anchor_path: Some(v.clone()),
                    },
                )
            })
            .collect();
        Self {
            last_scope_key: None,
            saved_by_scope,
            pending_restore: None,
        }
    }

    pub fn saved_scroll(&self, scope_key: &str) -> Option<&SavedGridScroll> {
        self.saved_by_scope.get(scope_key)
    }

    pub fn active_scope_key(&self) -> Option<&str> {
        self.last_scope_key.as_deref()
    }

    /// Exports all scopes with a non-empty anchor path for workspace persistence.
    pub fn saved_anchors_map(&self) -> HashMap<String, String> {
        self.saved_by_scope
            .iter()
            .filter_map(|(k, v)| {
                v.anchor_path
                    .as_deref()
                    .filter(|p| !p.is_empty())
                    .map(|p| (k.clone(), p.to_string()))
            })
            .collect()
    }

    pub fn has_pending_restore(&self) -> bool {
        self.pending_restore.is_some()
    }

    /// Saves the active grid scope's scroll position without changing scopes (e.g. before entering Detail).
    pub fn record_scroll(&mut self, scope_key: String, scroll: SavedGridScroll) {
        if scroll.y.is_finite() && scroll.y >= 0.0 {
            self.last_scope_key = Some(scope_key.clone());
            self.saved_by_scope.insert(scope_key, scroll);
        }
    }

    /// Records the outgoing scope's scroll state when switching scopes while in Grid mode
    /// and returns `(should_restore_now, target_saved_scroll)`. Scope switches occurring
    /// outside Grid mode defer restoration until Grid view is next entered.
    pub fn switch_scope(
        &mut self,
        new_scope_key: String,
        outgoing_scroll: Option<SavedGridScroll>,
        in_grid_mode: bool,
    ) -> (bool, Option<SavedGridScroll>) {
        let scope_changed = self.last_scope_key.as_deref() != Some(new_scope_key.as_str());
        if scope_changed {
            if in_grid_mode {
                if let (Some(prev), Some(scroll)) = (self.last_scope_key.take(), outgoing_scroll) {
                    if scroll.y.is_finite() && scroll.y >= 0.0 {
                        self.saved_by_scope.insert(prev, scroll);
                    }
                }
            }
            let target = self.saved_by_scope.get(&new_scope_key).cloned();
            self.last_scope_key = Some(new_scope_key);
            if in_grid_mode {
                self.pending_restore = None;
                return (true, target);
            }
            self.pending_restore = Some(target);
            return (false, None);
        }
        if in_grid_mode {
            if let Some(target) = self.pending_restore.take() {
                return (true, target);
            }
        }
        (false, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use firstproof_engine::catalog::{MatchMode, SmartAlbumQuery};

    fn saved(y: f64, anchor: Option<&str>) -> SavedGridScroll {
        SavedGridScroll {
            y,
            anchor_path: anchor.map(str::to_string),
        }
    }

    #[test]
    fn grid_scroll_memory_persists_per_scope_and_falls_back_to_top() {
        let root = Some("/photos/main");
        let k_all = grid_scroll_scope_key(root, &LibraryScope::AllPhotos);
        let k_album = grid_scroll_scope_key(
            root,
            &LibraryScope::ManualAlbum {
                name: "Print".to_string(),
            },
        );
        let k_smart = grid_scroll_scope_key(
            root,
            &LibraryScope::SmartAlbum {
                id: -1,
                name: "5 Stars".to_string(),
                query: SmartAlbumQuery {
                    match_mode: MatchMode::All,
                    rules: Vec::new(),
                },
            },
        );
        assert_eq!(k_all, "/photos/main|all");
        assert_eq!(k_album, "/photos/main|album:Print");
        assert_eq!(k_smart, "/photos/main|smart:-1");

        let mut mem = GridScrollMemory::default();
        assert_eq!(mem.switch_scope(k_all.clone(), None, true), (true, None));
        assert_eq!(
            mem.switch_scope(k_all.clone(), Some(saved(400.0, Some("/a.dng"))), true),
            (false, None)
        );
        assert_eq!(
            mem.switch_scope(k_album.clone(), Some(saved(620.0, Some("/b.dng"))), true),
            (true, None)
        );
        // Switching scopes while in Detail mode defers restoring k_all until Grid mode returns.
        assert_eq!(
            mem.switch_scope(k_all.clone(), Some(saved(0.0, None)), false),
            (false, None)
        );
        assert!(mem.has_pending_restore());
        assert_eq!(
            mem.switch_scope(k_all.clone(), Some(saved(0.0, None)), true),
            (true, Some(saved(620.0, Some("/b.dng"))))
        );
        assert!(!mem.has_pending_restore());
        assert_eq!(
            mem.switch_scope(k_album, Some(saved(50.0, Some("/c.dng"))), true),
            (true, None)
        );
        assert_eq!(
            mem.switch_scope(k_all, Some(saved(150.0, None)), true),
            (true, Some(saved(50.0, Some("/c.dng"))))
        );

        assert_eq!(resolve_restored_scroll_y(Some(620.0), 1200.0, 400.0), 620.0);
        // Out of range on a shorter album falls back cleanly to top (0.0).
        assert_eq!(resolve_restored_scroll_y(Some(950.0), 1200.0, 400.0), 0.0);
        assert_eq!(resolve_restored_scroll_y(None, 1200.0, 400.0), 0.0);

        // Tile at bottom of 400px viewport (y=300) shifts scroll down by 290px to top_inset=10.
        assert_eq!(align_tile_top_scroll_y(200.0, 300.0, 10.0, 1200.0, 400.0), 490.0);
        // Idempotent when already aligned at top_inset=10.
        assert_eq!(align_tile_top_scroll_y(490.0, 10.0, 10.0, 1200.0, 400.0), 490.0);
        // Clamps to [0, upper - page_size] and guards non-finite inputs.
        assert_eq!(align_tile_top_scroll_y(50.0, -100.0, 10.0, 1200.0, 400.0), 0.0);
        assert_eq!(align_tile_top_scroll_y(700.0, 350.0, 10.0, 1200.0, 400.0), 800.0);
        assert_eq!(align_tile_top_scroll_y(f64::NAN, 10.0, 10.0, 1200.0, 400.0), 0.0);

        // Seed from persisted anchor map and export back across restarts.
        let mut persisted = HashMap::new();
        persisted.insert("/photos/main|all".to_string(), "/photos/main/042.dng".to_string());
        persisted.insert("".to_string(), "/ignored.dng".to_string());
        let mut seeded = GridScrollMemory::from_saved_anchors(&persisted);
        assert_eq!(seeded.active_scope_key(), None);
        assert_eq!(
            seeded.saved_scroll("/photos/main|all"),
            Some(&saved(0.0, Some("/photos/main/042.dng")))
        );
        assert_eq!(
            seeded.switch_scope("/photos/main|all".to_string(), None, true),
            (true, Some(saved(0.0, Some("/photos/main/042.dng"))))
        );
        assert_eq!(seeded.active_scope_key(), Some("/photos/main|all"));
        let _ = seeded.switch_scope(
            "/photos/main|album:Print".to_string(),
            Some(saved(300.0, Some("/photos/main/099.dng"))),
            true,
        );
        let exported = seeded.saved_anchors_map();
        assert_eq!(exported.len(), 1);
        assert_eq!(exported.get("/photos/main|all").map(String::as_str), Some("/photos/main/099.dng"));

        // Recording active grid scroll before entering Detail preserves it when switching scopes in Detail.
        let mut detail_mem = GridScrollMemory::default();
        assert_eq!(detail_mem.switch_scope("/lib|all".to_string(), None, true), (true, None));
        detail_mem.record_scroll("/lib|all".to_string(), saved(540.0, Some("/lib/mid.dng")));
        assert_eq!(detail_mem.switch_scope("/lib|album:A".to_string(), None, false), (false, None));
        assert_eq!(detail_mem.switch_scope("/lib|all".to_string(), None, true), (true, Some(saved(540.0, Some("/lib/mid.dng")))));
    }
}
