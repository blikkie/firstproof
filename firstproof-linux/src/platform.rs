use firstproof_app_core::{
    resolve_storage_paths, AppEffect, DisplayColorInfo, PlatformHost, StorageEnv, StoragePaths,
    TargetOs,
};

/// Native Linux host implementation backed by XDG Base Directories and GDK/ICC color state.
#[derive(Debug, Clone)]
pub struct LinuxPlatformHost {
    storage: StoragePaths,
    color_info: DisplayColorInfo,
    recorded_effects: Vec<AppEffect>,
}

impl Default for LinuxPlatformHost {
    fn default() -> Self {
        Self::from_env()
    }
}

impl LinuxPlatformHost {
    /// Resolves Linux XDG storage paths from the process environment, defaulting display state to SDR.
    pub fn from_env() -> Self {
        let env = StorageEnv {
            home: std::env::var("HOME").ok(),
            xdg_config_home: std::env::var("XDG_CONFIG_HOME").ok(),
            xdg_data_home: std::env::var("XDG_DATA_HOME").ok(),
            xdg_cache_home: std::env::var("XDG_CACHE_HOME").ok(),
            appdata: None,
            local_appdata: None,
        };
        Self::with_storage_env(&env)
    }

    /// Resolves Linux XDG storage paths from an explicit `StorageEnv` (for deterministic tests).
    pub fn with_storage_env(env: &StorageEnv) -> Self {
        Self {
            storage: resolve_storage_paths(TargetOs::Linux, env),
            color_info: DisplayColorInfo::default(),
            recorded_effects: Vec::new(),
        }
    }

    pub fn set_display_color_info(&mut self, info: DisplayColorInfo) {
        self.color_info = info;
    }

    pub fn drain_effects(&mut self) -> Vec<AppEffect> {
        std::mem::take(&mut self.recorded_effects)
    }
}

impl PlatformHost for LinuxPlatformHost {
    fn storage_paths(&self) -> StoragePaths {
        self.storage.clone()
    }

    fn display_color_info(&self) -> DisplayColorInfo {
        self.color_info.clone()
    }

    fn handle_effects(&mut self, effects: &[AppEffect]) {
        self.recorded_effects.extend_from_slice(effects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_host_uses_xdg_dirs_and_sdr_default() {
        let host = LinuxPlatformHost::with_storage_env(&StorageEnv {
            home: Some("/home/tester".to_string()),
            xdg_config_home: Some("/tmp/cfg".to_string()),
            xdg_data_home: Some("/tmp/data".to_string()),
            xdg_cache_home: Some("/tmp/cache".to_string()),
            appdata: None,
            local_appdata: None,
        });
        let paths = host.storage_paths();
        assert_eq!(paths.config_dir, "/tmp/cfg/firstproof");
        assert_eq!(paths.data_dir, "/tmp/data/firstproof");
        assert_eq!(paths.cache_dir, "/tmp/cache/firstproof");

        let color = host.display_color_info();
        assert!(!color.is_hdr_capable);
        assert_eq!(color.edr_headroom, 1.0);
    }
}
