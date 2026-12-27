use std::path::PathBuf;

use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;

fn build_photo_filters() -> gio::ListStore {
    let filter = gtk4::FileFilter::new();
    filter.set_name(Some("Photos (RAW, DNG, JPEG, PNG, TIFF, WebP)"));
    for ext in [
        "dng", "arw", "cr2", "cr3", "nef", "nrw", "raf", "orf", "rw2", "pef", "srw", "iiq", "3fr",
        "jpg", "jpeg", "png", "tif", "tiff", "webp", "heic",
    ] {
        filter.add_suffix(ext);
        filter.add_suffix(&ext.to_uppercase());
    }
    let filters = gio::ListStore::new::<gtk4::FileFilter>();
    filters.append(&filter);
    filters
}

pub(crate) fn handle_dialog_result(
    res: Result<gio::File, gtk4::glib::Error>,
    on_selected: impl FnOnce(PathBuf),
    on_error: impl FnOnce(String),
) {
    match res {
        Ok(file) => {
            if let Some(path) = file.path() {
                on_selected(path);
            } else {
                let msg = format!(
                    "Selected location '{}' is not a local filesystem path.",
                    file.uri()
                );
                eprintln!("firstproof-linux: {msg}");
                on_error(msg);
            }
        }
        Err(err) => {
            if !err.matches(gtk4::DialogError::Dismissed) {
                let msg = format!("File chooser failed: {err}");
                eprintln!("firstproof-linux: {msg}");
                on_error(msg);
            }
        }
    }
}

/// Opens the native XDG portal file chooser for a single RAW or raster image file.
pub fn open_photo_dialog(
    window: &adw::ApplicationWindow,
    on_selected: impl FnOnce(PathBuf) + 'static,
    on_error: impl FnOnce(String) + 'static,
) {
    let filters = build_photo_filters();
    let dialog = gtk4::FileDialog::builder()
        .title("Open RAW or Image File")
        .modal(true)
        .accept_label("Open")
        .filters(&filters)
        .build();

    dialog.open(Some(window), gio::Cancellable::NONE, move |res| {
        handle_dialog_result(res, on_selected, on_error);
    });
}

/// Opens the native XDG portal folder chooser (Dolphin / Nautilus) with explicit error reporting.
pub fn open_folder_dialog(
    window: &adw::ApplicationWindow,
    on_selected: impl FnOnce(PathBuf) + 'static,
    on_error: impl FnOnce(String) + 'static,
) {
    let dialog = gtk4::FileDialog::builder()
        .title("Open Photo Folder")
        .modal(true)
        .accept_label("Open")
        .build();

    dialog.select_folder(Some(window), gio::Cancellable::NONE, move |res| {
        handle_dialog_result(res, on_selected, on_error);
    });
}

/// Runs a blocking worker off the GTK main thread and polls on an 8ms timer until it resolves
/// or `is_current()` turns false (request superseded/cancelled).
pub fn spawn_cancellable_worker<T: Send + 'static>(
    is_current: impl Fn() -> bool + 'static,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
    on_done: impl FnOnce(Result<T, String>) + 'static,
) {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<T, String>>(1);
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });

    let mut on_done_opt = Some(on_done);
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(8), move || {
        if !is_current() {
            return gtk4::glib::ControlFlow::Break;
        }
        match rx.try_recv() {
            Ok(result) => {
                if let Some(cb) = on_done_opt.take() {
                    cb(result);
                }
                gtk4::glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => gtk4::glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => gtk4::glib::ControlFlow::Break,
        }
    });
}

/// Runs a streaming worker off the GTK main thread, draining emitted events every 16ms until
/// `is_current()` turns false or the sender disconnects.
pub fn spawn_cancellable_stream<T: Send + 'static>(
    is_current: impl Fn() -> bool + 'static,
    work: impl FnOnce(std::sync::mpsc::Sender<T>) + Send + 'static,
    mut on_event: impl FnMut(T) + 'static,
) {
    let (tx, rx) = std::sync::mpsc::channel::<T>();
    std::thread::spawn(move || {
        work(tx);
    });

    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
        if !is_current() {
            return gtk4::glib::ControlFlow::Break;
        }
        loop {
            match rx.try_recv() {
                Ok(event) => {
                    on_event(event);
                    if !is_current() {
                        return gtk4::glib::ControlFlow::Break;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    return gtk4::glib::ControlFlow::Continue;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return gtk4::glib::ControlFlow::Break;
                }
            }
        }
    });
}
