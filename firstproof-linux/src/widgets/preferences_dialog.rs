use std::path::PathBuf;
use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

pub struct CacheClearSummary {
    pub removed: usize,
    pub failed: usize,
    pub first_error: Option<String>,
}

pub struct PreferencesCallbacks {
    pub on_choose_library: Box<dyn Fn()>,
    pub on_filters_changed: Box<dyn Fn(bool, bool)>,
    pub on_cache_cleared: Box<dyn Fn(Result<CacheClearSummary, String>)>,
}

/// Presents the native libadwaita Preferences dialog for library, filter defaults, and cache.
pub fn present_preferences_dialog(
    window: &adw::ApplicationWindow,
    main_library_path: &str,
    raw_only: bool,
    hide_derivatives: bool,
    cache_dir: Option<PathBuf>,
    callbacks: PreferencesCallbacks,
) {
    let dialog = adw::PreferencesDialog::builder()
        .title("Preferences")
        .build();

    let page = adw::PreferencesPage::new();

    // Library group
    let library_group = adw::PreferencesGroup::builder()
        .title("Library")
        .description("Default catalog location for imported photos.")
        .build();
    let library_row = adw::ActionRow::builder()
        .title("Main Library Folder")
        .subtitle(main_library_path)
        .subtitle_selectable(true)
        .use_markup(false)
        .build();
    let choose_btn = gtk4::Button::builder()
        .label("Choose…")
        .valign(gtk4::Align::Center)
        .build();
    let weak_dialog_choose = dialog.downgrade();
    let on_choose = callbacks.on_choose_library;
    choose_btn.connect_clicked(move |_| {
        if let Some(d) = weak_dialog_choose.upgrade() {
            d.close();
        }
        on_choose();
    });
    library_row.add_suffix(&choose_btn);
    library_row.set_activatable_widget(Some(&choose_btn));
    library_group.add(&library_row);
    page.add(&library_group);

    // Catalog defaults group
    let defaults_group = adw::PreferencesGroup::builder()
        .title("Catalog Defaults")
        .description("Initial visibility filters applied to your library grid.")
        .build();
    let raw_row = adw::SwitchRow::builder()
        .title("Show RAW Originals Only")
        .subtitle("Filter out standalone JPEG, PNG, TIFF, and WebP files.")
        .active(raw_only)
        .build();
    let deriv_row = adw::SwitchRow::builder()
        .title("Hide Derivative JPEGs")
        .subtitle("Stack camera JPEG companions behind matching RAW captures.")
        .active(hide_derivatives)
        .build();

    let on_filters = Rc::new(callbacks.on_filters_changed);
    {
        let on_f = Rc::clone(&on_filters);
        let other = deriv_row.downgrade();
        raw_row.connect_active_notify(move |row| {
            let hide = other.upgrade().map(|d| d.is_active()).unwrap_or(true);
            on_f(row.is_active(), hide);
        });
    }
    {
        let on_f = Rc::clone(&on_filters);
        let other = raw_row.downgrade();
        deriv_row.connect_active_notify(move |row| {
            let raw = other.upgrade().map(|r| r.is_active()).unwrap_or(false);
            on_f(raw, row.is_active());
        });
    }
    defaults_group.add(&raw_row);
    defaults_group.add(&deriv_row);
    page.add(&defaults_group);

    // Storage & Cache group
    let cache_group = adw::PreferencesGroup::builder()
        .title("Storage &amp; Cache")
        .build();
    let cache_subtitle = cache_dir
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "In-memory only".to_string());
    let cache_row = adw::ActionRow::builder()
        .title("Thumbnail Cache")
        .subtitle(&cache_subtitle)
        .use_markup(false)
        .build();
    let clear_btn = gtk4::Button::builder()
        .label("Clear")
        .valign(gtk4::Align::Center)
        .css_classes(["destructive-action"])
        .build();
    let on_cleared = Rc::new(callbacks.on_cache_cleared);
    clear_btn.connect_clicked(move |btn| {
        btn.set_sensitive(false);
        btn.set_label("Clearing…");
        let dir = cache_dir.clone();
        let cb = Rc::clone(&on_cleared);
        let weak_btn = btn.downgrade();
        crate::dialogs::spawn_cancellable_worker(
            || true,
            move || clear_disk_cache_dir(dir.as_deref()),
            move |res| {
                if let Some(b) = weak_btn.upgrade() {
                    b.set_label("Clear");
                    b.set_sensitive(true);
                }
                cb(res);
            },
        );
    });
    cache_row.add_suffix(&clear_btn);
    cache_group.add(&cache_row);
    page.add(&cache_group);

    dialog.add(&page);
    dialog.present(Some(window));
}

fn clear_disk_cache_dir(dir: Option<&std::path::Path>) -> Result<CacheClearSummary, String> {
    let Some(dir) = dir else {
        return Ok(CacheClearSummary {
            removed: 0,
            failed: 0,
            first_error: None,
        });
    };
    if !dir.exists() {
        return Ok(CacheClearSummary {
            removed: 0,
            failed: 0,
            first_error: None,
        });
    }
    let mut removed = 0usize;
    let mut failed = 0usize;
    let mut first_error: Option<String> = None;
    let mut record_err = |msg: String| {
        failed += 1;
        if first_error.is_none() {
            first_error = Some(msg);
        }
    };
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("Failed reading cache dir '{}': {e}", dir.display()))?;
    for entry_res in entries {
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                record_err(format!("Failed reading entry: {e}"));
                continue;
            }
        };
        let path = entry.path();
        if path.is_file() {
            match std::fs::remove_file(&path) {
                Ok(()) => removed += 1,
                Err(e) => record_err(format!("Failed removing '{}': {e}", path.display())),
            }
        } else if path.is_dir() {
            match std::fs::remove_dir_all(&path) {
                Ok(()) => removed += 1,
                Err(e) => record_err(format!("Failed removing '{}': {e}", path.display())),
            }
        }
    }
    if removed == 0 && failed > 0 {
        return Err(first_error.unwrap_or_else(|| "Failed clearing cache entries.".to_string()));
    }
    Ok(CacheClearSummary {
        removed,
        failed,
        first_error,
    })
}

/// Presents the native libadwaita About dialog for First Proof.
pub fn present_about_dialog(window: &adw::ApplicationWindow) {
    let about = adw::AboutDialog::builder()
        .application_name("First Proof")
        .application_icon("photo.firstproof.App")
        .version(env!("CARGO_PKG_VERSION"))
        .comments("Pure capture. Honest color. Zero digital plastic.")
        .website("https://firstproof.photo")
        .issue_url("https://github.com/blikkie/firstproof/issues")
        .developer_name("First Proof Contributors")
        .license_type(gtk4::License::MitX11)
        .build();
    about.present(Some(window));
}
