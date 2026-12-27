pub mod query;
pub mod scroll;
mod selection;
pub mod undo;

use crate::platform::{AlbumPositionEntry, AppEffect};
use firstproof_engine::catalog::{
    normalize_catalog_status, normalize_stem, reorder_sequence_paths, CatalogSortOrder,
    CollectionMembership,
};
use query::{file_stem, matches_scope, matches_search, parent_folder, sort_items};
use std::collections::{HashMap, HashSet};

pub use query::{
    compute_sidebar_counts, BatchCullOutcome, GridDiff, GridDirection, LibraryFilter,
    LibraryPhotoItem, LibraryScope, SequenceBlock, SidebarCounts,
};
pub use scroll::{
    align_tile_top_scroll_y, grid_scroll_scope_key, resolve_restored_scroll_y, GridScrollMemory,
    SavedGridScroll,
};
pub use undo::{
    format_rating_action_title, format_status_action_title, CatalogUndoEntry, CatalogUndoHistory,
    CatalogUndoOutcome, CatalogUndoPayload, RatingTransition, StatusTransition,
    MAX_CATALOG_HISTORY,
};

/// Platform-agnostic Library & Contact Sheet Grid controller shared by Linux, Web, macOS, and Android.
#[derive(Clone, Debug)]
pub struct LibrarySession {
    all_items: Vec<LibraryPhotoItem>,
    path_to_index: HashMap<String, usize>,
    scope: LibraryScope,
    filter: LibraryFilter,
    sort_order: CatalogSortOrder,
    non_album_sort_order: CatalogSortOrder,
    visible_paths: Vec<String>,
    active_path: Option<String>,
    anchor_path: Option<String>,
    selected_paths: HashSet<String>,
    is_bulk_selection_mode: bool,
    sidebar_counts: SidebarCounts,
    catalog_undo: CatalogUndoHistory,
}

impl Default for LibrarySession {
    fn default() -> Self {
        Self::new()
    }
}

impl LibrarySession {
    pub fn new() -> Self {
        Self {
            all_items: Vec::new(),
            path_to_index: HashMap::new(),
            scope: LibraryScope::AllPhotos,
            filter: LibraryFilter::default(),
            sort_order: CatalogSortOrder::DateOldest,
            non_album_sort_order: CatalogSortOrder::DateOldest,
            visible_paths: Vec::new(),
            active_path: None,
            anchor_path: None,
            selected_paths: HashSet::new(),
            is_bulk_selection_mode: false,
            sidebar_counts: SidebarCounts::default(),
            catalog_undo: CatalogUndoHistory::default(),
        }
    }

    pub fn set_photos(&mut self, items: Vec<LibraryPhotoItem>) -> GridDiff {
        self.all_items = items;
        self.path_to_index.clear();
        for (idx, item) in self.all_items.iter().enumerate() {
            self.path_to_index.insert(item.path.clone(), idx);
        }
        self.recompute_sidebar_counts();
        self.rebuild_visible_paths(true)
    }

    pub fn set_scope(&mut self, scope: LibraryScope) -> GridDiff {
        let was_manual = matches!(self.scope, LibraryScope::ManualAlbum { .. });
        let is_manual = matches!(scope, LibraryScope::ManualAlbum { .. });
        if !was_manual && is_manual {
            if self.sort_order != CatalogSortOrder::CustomSequence {
                self.non_album_sort_order = self.sort_order;
            }
            self.sort_order = CatalogSortOrder::CustomSequence;
        } else if was_manual && !is_manual && self.sort_order == CatalogSortOrder::CustomSequence {
            self.sort_order = self.non_album_sort_order;
        }
        self.scope = scope;
        self.rebuild_visible_paths(true)
    }

    pub fn set_filter(&mut self, filter: LibraryFilter) -> GridDiff {
        let was_rejects = self.is_in_rejects_filter();
        self.filter = filter;
        if !was_rejects && self.is_in_rejects_filter() {
            // Entering Rejects requires fresh explicit selection before Trash is enabled.
            self.selected_paths.clear();
            self.is_bulk_selection_mode = false;
        }
        self.rebuild_visible_paths(true)
    }

    pub fn set_sort_order(&mut self, sort_order: CatalogSortOrder) -> GridDiff {
        self.sort_order = sort_order;
        if !matches!(self.scope, LibraryScope::ManualAlbum { .. })
            && sort_order != CatalogSortOrder::CustomSequence
        {
            self.non_album_sort_order = sort_order;
        }
        self.rebuild_visible_paths(true)
    }

    pub fn scope(&self) -> &LibraryScope {
        &self.scope
    }

    pub fn filter(&self) -> &LibraryFilter {
        &self.filter
    }

    pub fn sort_order(&self) -> CatalogSortOrder {
        self.sort_order
    }

    pub fn visible_paths(&self) -> &[String] {
        &self.visible_paths
    }

    pub fn all_items(&self) -> &[LibraryPhotoItem] {
        &self.all_items
    }

    /// Counts catalog items matching a smart album query regardless of active display filters.
    pub fn count_smart_album_matches(&self, query: &firstproof_engine::catalog::SmartAlbumQuery) -> u32 {
        let scope = LibraryScope::SmartAlbum { id: 0, name: String::new(), query: query.clone() };
        self.all_items.iter().filter(|item| matches_scope(&scope, item)).count() as u32
    }

    pub fn visible_items(&self) -> Vec<LibraryPhotoItem> {
        self.visible_paths
            .iter()
            .filter_map(|p| self.get_item(p).cloned())
            .collect()
    }

    pub fn get_item(&self, path: &str) -> Option<&LibraryPhotoItem> {
        self.path_to_index.get(path).map(|&idx| &self.all_items[idx])
    }

    pub fn sidebar_counts(&self) -> &SidebarCounts {
        &self.sidebar_counts
    }

    pub fn active_path(&self) -> Option<&str> {
        self.active_path.as_deref()
    }

    pub fn active_visible_index(&self) -> Option<u32> {
        let active = self.active_path.as_deref()?;
        self.visible_paths
            .iter()
            .position(|p| p == active)
            .map(|idx| idx as u32)
    }

    pub fn is_selected(&self, path: &str) -> bool {
        self.selected_paths.contains(path)
    }

    pub fn has_selection(&self) -> bool {
        !self.selected_paths.is_empty()
    }

    pub fn selected_paths(&self) -> Vec<String> {
        self.visible_paths
            .iter()
            .filter(|p| self.selected_paths.contains(p.as_str()))
            .cloned()
            .collect()
    }

    pub fn select_single(&mut self, path: &str) -> bool {
        if !self.path_to_index.contains_key(path) {
            return false;
        }
        self.selected_paths.clear();
        self.selected_paths.insert(path.to_string());
        self.active_path = Some(path.to_string());
        self.anchor_path = Some(path.to_string());
        true
    }

    pub fn toggle_select(&mut self, path: &str) -> bool {
        if !self.path_to_index.contains_key(path) {
            return false;
        }
        if self.selected_paths.contains(path) {
            self.selected_paths.remove(path);
            if self.active_path.as_deref() == Some(path) {
                self.active_path = self
                    .visible_paths
                    .iter()
                    .find(|p| self.selected_paths.contains(p.as_str()))
                    .cloned();
            }
        } else {
            self.selected_paths.insert(path.to_string());
            self.active_path = Some(path.to_string());
            self.anchor_path = Some(path.to_string());
        }
        true
    }

    pub fn select_range_to(&mut self, target_path: &str) -> bool {
        let Some(target_idx) = self.visible_paths.iter().position(|p| p == target_path) else {
            return false;
        };
        let anchor_idx = self
            .anchor_path
            .as_deref()
            .or(self.active_path.as_deref())
            .and_then(|a| self.visible_paths.iter().position(|p| p == a))
            .unwrap_or(0);
        let (lo, hi) = if anchor_idx <= target_idx {
            (anchor_idx, target_idx)
        } else {
            (target_idx, anchor_idx)
        };
        self.selected_paths.clear();
        for p in &self.visible_paths[lo..=hi] {
            self.selected_paths.insert(p.clone());
        }
        self.active_path = Some(target_path.to_string());
        true
    }

    pub fn select_all(&mut self) {
        self.selected_paths = self.visible_paths.iter().cloned().collect();
        if self.active_path.is_none() {
            self.active_path = self.visible_paths.first().cloned();
            self.anchor_path = self.active_path.clone();
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_paths.clear();
        self.active_path = None;
        self.anchor_path = None;
        self.is_bulk_selection_mode = false;
    }

    /// Moves selection in a virtualized contact sheet grid with column awareness.
    pub fn move_selection(
        &mut self,
        dir: GridDirection,
        columns: usize,
        extend: bool,
    ) -> Option<String> {
        if self.visible_paths.is_empty() {
            return None;
        }
        let cols = columns.max(1);
        let len = self.visible_paths.len();
        let current_idx = self
            .active_path
            .as_deref()
            .and_then(|a| self.visible_paths.iter().position(|p| p == a));

        let next_idx = match current_idx {
            None => 0,
            Some(idx) => match dir {
                GridDirection::Left => idx.saturating_sub(1),
                GridDirection::Right => (idx + 1).min(len - 1),
                GridDirection::Up => idx.saturating_sub(cols),
                GridDirection::Down => (idx + cols).min(len - 1),
            },
        };

        let target = self.visible_paths[next_idx].clone();
        if extend {
            self.select_range_to(&target);
        } else if self.is_bulk_selection_mode {
            self.active_path = Some(target.clone());
            self.anchor_path = Some(target.clone());
        } else {
            self.select_single(&target);
        }
        Some(target)
    }

    pub fn apply_batch_rating(&mut self, rating: i32) -> BatchCullOutcome {
        let clamped = rating.clamp(0, 5);
        let targets = self.mutation_targets();
        if targets.is_empty() {
            return BatchCullOutcome {
                affected_paths: Vec::new(),
                dirty_indices: Vec::new(),
                effects: Vec::new(),
            };
        }
        let mut transitions = Vec::new();
        for path in &targets {
            if let Some(&idx) = self.path_to_index.get(path) {
                let old = self.all_items[idx].rating;
                if old != clamped {
                    transitions.push(RatingTransition { path: path.clone(), old_rating: old, new_rating: clamped });
                }
                self.all_items[idx].rating = clamped;
            }
        }
        self.record_rating_undo(&targets, clamped, transitions);
        self.recompute_sidebar_counts();
        let dirty_indices = self.indices_for_paths(&targets);
        let mut effects = vec![AppEffect::PersistBatchRating {
            photo_ids: targets.clone(),
            rating: clamped,
        }];
        for path in &targets {
            effects.push(AppEffect::InvalidateThumbnail {
                photo_id: path.clone(),
            });
            effects.push(AppEffect::ScheduleXmpSave {
                photo_id: path.clone(),
            });
        }
        BatchCullOutcome {
            affected_paths: targets,
            dirty_indices,
            effects,
        }
    }

    pub fn apply_batch_status(&mut self, status: &str) -> BatchCullOutcome {
        let normalized = normalize_catalog_status(status).to_string();
        let targets = self.mutation_targets();
        if targets.is_empty() {
            return BatchCullOutcome {
                affected_paths: Vec::new(),
                dirty_indices: Vec::new(),
                effects: Vec::new(),
            };
        }
        let mut transitions = Vec::new();
        for path in &targets {
            if let Some(&idx) = self.path_to_index.get(path) {
                let old = normalize_catalog_status(&self.all_items[idx].status).to_string();
                if old != normalized {
                    transitions.push(StatusTransition { path: path.clone(), old_status: old, new_status: normalized.clone() });
                }
                self.all_items[idx].status = normalized.clone();
            }
        }
        self.record_status_undo(&targets, &normalized, transitions);
        self.recompute_sidebar_counts();
        let dirty_indices = self.indices_for_paths(&targets);
        let mut effects = vec![AppEffect::PersistBatchStatus {
            photo_ids: targets.clone(),
            status: normalized,
        }];
        for path in &targets {
            effects.push(AppEffect::InvalidateThumbnail {
                photo_id: path.clone(),
            });
            effects.push(AppEffect::ScheduleXmpSave {
                photo_id: path.clone(),
            });
        }
        BatchCullOutcome {
            affected_paths: targets,
            dirty_indices,
            effects,
        }
    }

    /// Returns adjacent photo IDs around `active_path` ordered forward-first (`+1, -1, +2, -2, ...`)
    /// for 10–15 ms 2×2 Bayer-binned lookahead prefetching.
    pub fn lookahead_prefetch_paths(&self, radius: usize) -> Vec<String> {
        let Some(active) = self.active_path.as_deref() else {
            return Vec::new();
        };
        let Some(center) = self.visible_paths.iter().position(|p| p == active) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for offset in 1..=radius {
            if let Some(next) = self.visible_paths.get(center + offset) {
                out.push(next.clone());
            }
            if offset <= center {
                if let Some(prev) = self.visible_paths.get(center - offset) {
                    out.push(prev.clone());
                }
            }
        }
        out
    }

    /// Computes a 1000-step custom album sequence after dragging `moving_paths` to `insertion_index`,
    /// updates in-memory memberships, and returns a persistence effect.
    pub fn reorder_manual_album_selection(
        &mut self,
        album_name: &str,
        moving_paths: &[String],
        insertion_index: usize,
    ) -> (Vec<AlbumPositionEntry>, AppEffect) {
        let current_order = self.album_ordered_paths(album_name);
        let reordered = reorder_sequence_paths(&current_order, moving_paths, insertion_index);
        let entries: Vec<AlbumPositionEntry> = reordered
            .iter()
            .enumerate()
            .map(|(idx, path)| AlbumPositionEntry {
                photo_id: path.clone(),
                position: ((idx + 1) * 1000) as u32,
            })
            .collect();

        for entry in &entries {
            if let Some(&idx) = self.path_to_index.get(&entry.photo_id) {
                if let Some(m) = self.all_items[idx]
                    .album_memberships
                    .iter_mut()
                    .find(|m| m.album_name == album_name)
                {
                    m.position = entry.position;
                } else {
                    self.all_items[idx]
                        .album_memberships
                        .push(CollectionMembership {
                            album_name: album_name.to_string(),
                            position: entry.position,
                        });
                }
            }
        }
        if matches!(&self.scope, LibraryScope::ManualAlbum { name } if name == album_name)
            && self.sort_order == CatalogSortOrder::CustomSequence
        {
            self.rebuild_visible_paths(false);
        }
        let effect = AppEffect::PersistAlbumSequence {
            album_name: album_name.to_string(),
            ordered_positions: entries.clone(),
        };
        (entries, effect)
    }

    /// Appends `album_name` membership in-memory to each item in `paths` if not already present.
    pub fn add_album_membership(&mut self, paths: &[String], album_name: &str) {
        let mut next_pos = ((self.album_ordered_paths(album_name).len() + 1) * 1000) as u32;
        for path in paths {
            if let Some(&idx) = self.path_to_index.get(path) {
                let memberships = &mut self.all_items[idx].album_memberships;
                if !memberships.iter().any(|m| m.album_name == album_name) {
                    memberships.push(CollectionMembership {
                        album_name: album_name.to_string(),
                        position: next_pos,
                    });
                    next_pos += 1000;
                }
            }
        }
        if matches!(&self.scope, LibraryScope::ManualAlbum { name } if name == album_name) {
            self.rebuild_visible_paths(false);
        }
    }

    /// Removes `album_name` membership in-memory from each item in `paths`.
    pub fn remove_album_membership(&mut self, paths: &[String], album_name: &str) {
        for path in paths {
            if let Some(&idx) = self.path_to_index.get(path) {
                self.all_items[idx]
                    .album_memberships
                    .retain(|m| m.album_name != album_name);
            }
        }
        if matches!(&self.scope, LibraryScope::ManualAlbum { name } if name == album_name) {
            self.rebuild_visible_paths(true);
        }
    }

    /// Renames `old_name` album membership in-memory to `new_name` across all items.
    pub fn rename_album_membership(&mut self, old_name: &str, new_name: &str) {
        for item in &mut self.all_items {
            for m in &mut item.album_memberships {
                if m.album_name == old_name {
                    m.album_name = new_name.to_string();
                }
            }
        }
        if matches!(&self.scope, LibraryScope::ManualAlbum { name } if name == old_name) {
            self.scope = LibraryScope::ManualAlbum {
                name: new_name.to_string(),
            };
            self.rebuild_visible_paths(false);
        }
    }

    /// Updates custom sequence positions for `album_name` from an ordered path slice.
    pub fn apply_album_sequence_order(&mut self, album_name: &str, ordered_paths: &[String]) {
        for (pos_idx, path) in ordered_paths.iter().enumerate() {
            if let Some(&idx) = self.path_to_index.get(path) {
                if let Some(m) = self.all_items[idx]
                    .album_memberships
                    .iter_mut()
                    .find(|m| m.album_name == album_name)
                {
                    m.position = ((pos_idx + 1) * 1000) as u32;
                }
            }
        }
        if matches!(&self.scope, LibraryScope::ManualAlbum { name } if name == album_name) {
            self.rebuild_visible_paths(false);
        }
    }

    /// Updates a photo's `has_edits` flag and refreshes smart-album membership if active.
    pub fn set_photo_has_edits(&mut self, path: &str, has_edits: bool) {
        if let Some(&idx) = self.path_to_index.get(path) {
            if self.all_items[idx].has_edits != has_edits {
                self.all_items[idx].has_edits = has_edits;
                if matches!(self.scope, LibraryScope::SmartAlbum { .. }) {
                    self.rebuild_visible_paths(true);
                }
            }
        }
    }

    /// Updates a photo's in-memory keywords metadata and refreshes search/smart-album views.
    pub fn set_photo_keywords(&mut self, path: &str, keywords: Option<String>) {
        if let Some(&idx) = self.path_to_index.get(path) {
            if self.all_items[idx].keywords != keywords {
                self.all_items[idx].keywords = keywords;
                if !self.filter.search_query.trim().is_empty()
                    || matches!(self.scope, LibraryScope::SmartAlbum { .. })
                {
                    self.rebuild_visible_paths(false);
                }
            }
        }
    }

    /// Reorders Story 5.8 interleaved essay blocks (`Photo` and `TextParagraph`) deterministically.
    pub fn reorder_sequence_blocks(
        blocks: &[SequenceBlock],
        from_index: usize,
        to_index: usize,
    ) -> Vec<SequenceBlock> {
        if blocks.is_empty() || from_index >= blocks.len() {
            return blocks.to_vec();
        }
        let mut next = blocks.to_vec();
        let block = next.remove(from_index);
        let clamped = to_index.min(next.len());
        next.insert(clamped, block);
        next
    }

    fn mutation_targets(&self) -> Vec<String> {
        let selected = self.selected_paths();
        if !selected.is_empty() {
            return selected;
        }
        self.active_path.iter().cloned().collect()
    }

    fn indices_for_paths(&self, paths: &[String]) -> Vec<u32> {
        let set: HashSet<&str> = paths.iter().map(String::as_str).collect();
        self.visible_paths
            .iter()
            .enumerate()
            .filter_map(|(idx, p)| set.contains(p.as_str()).then_some(idx as u32))
            .collect()
    }

    fn album_ordered_paths(&self, album_name: &str) -> Vec<String> {
        let mut pairs: Vec<(u32, &str)> = self
            .all_items
            .iter()
            .filter_map(|item| {
                item.album_memberships
                    .iter()
                    .find(|m| m.album_name == album_name)
                    .map(|m| (m.position, item.path.as_str()))
            })
            .collect();
        pairs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        pairs.into_iter().map(|(_, p)| p.to_string()).collect()
    }

    fn recompute_sidebar_counts(&mut self) {
        self.sidebar_counts = compute_sidebar_counts(&self.all_items);
    }

    fn rebuild_visible_paths(&mut self, full_reset: bool) -> GridDiff {
        let raw_stems: HashSet<(String, String)> = if self.filter.hide_derivatives {
            self.all_items
                .iter()
                .filter(|i| i.is_raw)
                .map(|i| {
                    (
                        parent_folder(&i.path).to_string(),
                        normalize_stem(file_stem(&i.file_name)),
                    )
                })
                .collect()
        } else {
            HashSet::new()
        };

        let search = self.filter.search_query.trim().to_ascii_lowercase();
        let status_req = self
            .filter
            .status_filter
            .as_deref()
            .map(normalize_catalog_status);

        let mut matched: Vec<&LibraryPhotoItem> = self
            .all_items
            .iter()
            .filter(|item| {
                if self.filter.hide_derivatives && !item.is_raw {
                    let stem = item
                        .derivative_stem
                        .clone()
                        .unwrap_or_else(|| normalize_stem(file_stem(&item.file_name)));
                    if raw_stems.contains(&(parent_folder(&item.path).to_string(), stem)) {
                        return false;
                    }
                }
                if !matches_scope(&self.scope, item) {
                    return false;
                }
                if self.filter.raw_only && !item.is_raw {
                    return false;
                }
                if item.rating < self.filter.min_rating {
                    return false;
                }
                if let Some(exact) = self.filter.exact_rating {
                    if item.rating != exact {
                        return false;
                    }
                }
                if let Some(req) = status_req {
                    if normalize_catalog_status(&item.status) != req {
                        return false;
                    }
                }
                if let Some(cam) = self
                    .filter
                    .camera_filter
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let formatted = firstproof_engine::format_camera_display_name(
                        item.camera_make.as_deref(),
                        item.camera_model.as_deref(),
                    );
                    if !formatted
                        .as_deref()
                        .is_some_and(|f| f.eq_ignore_ascii_case(cam))
                    {
                        return false;
                    }
                }
                search.is_empty() || matches_search(item, &search)
            })
            .collect();

        sort_items(&mut matched, &self.scope, self.sort_order);
        self.visible_paths = matched.into_iter().map(|i| i.path.clone()).collect();

        let visible_set: HashSet<&str> =
            self.visible_paths.iter().map(String::as_str).collect();
        self.selected_paths
            .retain(|p| visible_set.contains(p.as_str()));
        if let Some(active) = &self.active_path {
            if !visible_set.contains(active.as_str()) {
                self.active_path = None;
            }
        }
        if let Some(anchor) = &self.anchor_path {
            if !visible_set.contains(anchor.as_str()) {
                self.anchor_path = None;
            }
        }

        GridDiff {
            visible_count: self.visible_paths.len() as u32,
            dirty_indices: Vec::new(),
            full_reset,
        }
    }
}
