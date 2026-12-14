use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetOs {
    MacOs,
    Linux,
    Windows,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageEnv {
    pub home: Option<String>,
    pub xdg_config_home: Option<String>,
    pub xdg_data_home: Option<String>,
    pub xdg_cache_home: Option<String>,
    pub appdata: Option<String>,
    pub local_appdata: Option<String>,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoragePaths {
    pub config_dir: String,
    pub data_dir: String,
    pub cache_dir: String,
}

fn non_empty(val: &Option<String>) -> Option<&str> {
    val.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn join_unix(base: &str, suffix: &str) -> String {
    let trimmed = base.trim_end_matches('/');
    if trimmed.is_empty() {
        format!("/{}", suffix)
    } else {
        format!("{}/{}", trimmed, suffix)
    }
}

fn join_windows(base: &str, suffix: &str) -> String {
    let trimmed = base.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        suffix.to_string()
    } else {
        format!("{}\\{}", trimmed, suffix)
    }
}

/// Resolves OS-native config, catalog data, and cache paths purely from explicit environment inputs.
pub fn resolve_storage_paths(os: TargetOs, env: &StorageEnv) -> StoragePaths {
    match os {
        TargetOs::MacOs => {
            let home = non_empty(&env.home).unwrap_or("");
            let app_support = join_unix(home, "Library/Application Support/FirstProof");
            let cache_dir = join_unix(home, "Library/Caches/photo.firstproof.app");
            StoragePaths {
                config_dir: app_support.clone(),
                data_dir: app_support,
                cache_dir,
            }
        }
        TargetOs::Linux => {
            let home = non_empty(&env.home).unwrap_or("");
            let config_base = non_empty(&env.xdg_config_home)
                .map(str::to_string)
                .unwrap_or_else(|| join_unix(home, ".config"));
            let data_base = non_empty(&env.xdg_data_home)
                .map(str::to_string)
                .unwrap_or_else(|| join_unix(home, ".local/share"));
            let cache_base = non_empty(&env.xdg_cache_home)
                .map(str::to_string)
                .unwrap_or_else(|| join_unix(home, ".cache"));
            StoragePaths {
                config_dir: join_unix(&config_base, "firstproof"),
                data_dir: join_unix(&data_base, "firstproof"),
                cache_dir: join_unix(&cache_base, "firstproof"),
            }
        }
        TargetOs::Windows => {
            let appdata = non_empty(&env.appdata).unwrap_or("");
            let local_appdata = non_empty(&env.local_appdata)
                .or_else(|| non_empty(&env.appdata))
                .unwrap_or("");
            let data_dir = join_windows(local_appdata, "FirstProof");
            StoragePaths {
                config_dir: join_windows(appdata, "FirstProof"),
                cache_dir: join_windows(&data_dir, "Cache"),
                data_dir,
            }
        }
    }
}

/// Resolves the portable catalog database path on a removable volume (`<volume>/.firstproof/catalog.db`).
pub fn portable_catalog_path(volume_root: &str, os: TargetOs) -> String {
    match os {
        TargetOs::Windows => {
            let trimmed = volume_root.trim_end_matches(['\\', '/']);
            if trimmed.is_empty() {
                ".firstproof\\catalog.db".to_string()
            } else {
                format!("{}\\.firstproof\\catalog.db", trimmed)
            }
        }
        TargetOs::MacOs | TargetOs::Linux => join_unix(volume_root, ".firstproof/catalog.db"),
    }
}
