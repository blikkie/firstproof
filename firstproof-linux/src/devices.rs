use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gtk4::gio;
use gtk4::prelude::*;

/// Removable volume / camera card discovered via `gio::VolumeMonitor` (`udisks2` / GVfs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedDevice {
    pub name: String,
    pub mount_path: PathBuf,
    pub open_target: PathBuf,
    pub has_dcim: bool,
    pub has_portable_catalog: bool,
}

/// Inspects a mount root for a camera `DCIM/` directory or an existing `.firstproof/catalog.db`.
pub fn inspect_mount_dir(mount_path: &Path) -> (bool, bool, PathBuf) {
    let dcim = mount_path.join("DCIM");
    let has_dcim = dcim.is_dir();
    let has_portable = mount_path.join(".firstproof").join("catalog.db").is_file();
    let target = if has_dcim && !has_portable {
        dcim
    } else {
        mount_path.to_path_buf()
    };
    (has_dcim, has_portable, target)
}

/// Lists mounted removable drives and camera cards currently visible to `udisks2` / GVfs.
pub fn enumerate_removable_devices(monitor: &gio::VolumeMonitor) -> Vec<DetectedDevice> {
    let mut seen = HashSet::new();
    let mut devices = Vec::new();

    for mount in monitor.mounts() {
        let Some(root_path) = mount.root().path() else {
            continue;
        };
        let path_str = root_path.to_string_lossy();
        let is_user_media = path_str.starts_with("/media/") || path_str.starts_with("/run/media/");
        if !(mount.can_unmount() || mount.can_eject() || is_user_media) {
            continue;
        }
        if !seen.insert(root_path.clone()) {
            continue;
        }

        let (has_dcim, has_portable_catalog, open_target) = inspect_mount_dir(&root_path);
        let name = mount.name().to_string();
        devices.push(DetectedDevice {
            name,
            mount_path: root_path,
            open_target,
            has_dcim,
            has_portable_catalog,
        });
    }

    devices.sort_by_key(|a| a.name.to_lowercase());
    devices
}

/// Subscribes to `udisks2` / GVfs mount events and invokes `on_changed` initially and on changes.
pub fn watch_removable_devices(
    on_changed: impl Fn(Vec<DetectedDevice>) + 'static,
) -> gio::VolumeMonitor {
    let monitor = gio::VolumeMonitor::get();
    on_changed(enumerate_removable_devices(&monitor));

    let cb = std::rc::Rc::new(on_changed);
    let cb_add = std::rc::Rc::clone(&cb);
    monitor.connect_mount_added(move |mon, _mount| {
        cb_add(enumerate_removable_devices(mon));
    });
    let cb_rem = std::rc::Rc::clone(&cb);
    monitor.connect_mount_removed(move |mon, _mount| {
        cb_rem(enumerate_removable_devices(mon));
    });
    let cb_chg = std::rc::Rc::clone(&cb);
    monitor.connect_mount_changed(move |mon, _mount| {
        cb_chg(enumerate_removable_devices(mon));
    });

    monitor
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn detects_dcim_camera_cards_and_portable_catalogs() {
        let base = std::env::temp_dir().join(format!(
            "firstproof_linux_devices_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);

        let card = base.join("SD_CARD");
        fs::create_dir_all(card.join("DCIM/100MSDCF")).unwrap();
        let (has_dcim, has_cat, target) = inspect_mount_dir(&card);
        assert!(has_dcim);
        assert!(!has_cat);
        assert_eq!(target, card.join("DCIM"));

        // Once a portable catalog exists at mount root, open the root rather than DCIM alone
        fs::create_dir_all(card.join(".firstproof")).unwrap();
        fs::write(card.join(".firstproof/catalog.db"), b"sqlite").unwrap();
        let (has_dcim2, has_cat2, target2) = inspect_mount_dir(&card);
        assert!(has_dcim2);
        assert!(has_cat2);
        assert_eq!(target2, card);

        let _ = fs::remove_dir_all(&base);
    }
}
