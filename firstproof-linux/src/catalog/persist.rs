use std::path::PathBuf;

use firstproof_app_core::AlbumPositionEntry;
pub use firstproof_core::persist_queue::{
    enqueue_album_sequence_db, enqueue_batch_rating_xmp as spawn_batch_rating_xmp_writes,
    enqueue_batch_status_xmp as spawn_batch_status_xmp_writes,
    enqueue_gps_edit_xmp as spawn_gps_edit_xmp, enqueue_xmp_edits_save as spawn_xmp_edits_save,
    persist_batch_rating, persist_batch_rating_db, persist_batch_status, persist_batch_status_db,
};
use firstproof_core::persist_queue::IptcUpdatePayload;
use firstproof_engine::catalog::AlbumRecord;

use crate::widgets::MetadataEditPayload;

/// Enqueues an ordered IPTC metadata update to the adjacent `.xmp` sidecar.
pub fn spawn_metadata_edit_xmp(path: String, payload: MetadataEditPayload) {
    firstproof_core::persist_queue::enqueue_metadata_edit_xmp(
        path,
        IptcUpdatePayload {
            title: payload.title,
            description: payload.description,
            creator: payload.creator,
            copyright: payload.copyright,
            keywords: payload.keywords,
        },
    );
}

pub fn spawn_persist_album_sequence(
    folder_root: PathBuf,
    portable: bool,
    albums: Vec<AlbumRecord>,
    album_name: String,
    ordered_entries: Vec<AlbumPositionEntry>,
) {
    let Some(album_id) = albums.iter().find(|a| a.name == album_name).map(|a| a.id) else {
        return;
    };
    let ordered_paths: Vec<String> = ordered_entries.into_iter().map(|e| e.photo_id).collect();
    enqueue_album_sequence_db(folder_root, portable, album_id, ordered_paths);
}
