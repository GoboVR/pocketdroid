// SPDX-License-Identifier: GPL-3.0-or-later
//! Global settings and data folder resolution.

use crate::error::{PdError, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{env, fs};

/// Default data folder for this OS (before the user moves it in Settings).
pub fn default_data_dir() -> PathBuf {
    if let Some(dir) = env::var_os("POCKETDROID_HOME") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(dir) = env::var_os("LOCALAPPDATA") {
            return PathBuf::from(dir).join("Pocketdroid");
        }
        if let Some(profile) = env::var_os("USERPROFILE") {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("Pocketdroid");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Pocketdroid");
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = env::var_os("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("pocketdroid");
            }
        }
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("pocketdroid");
        }
    }
    PathBuf::from(".pocketdroid")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Mirror {
    /// Optional download mirror base URL for images / add-ons.
    pub url: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalConfig {
    /// Actual data folder. `None` means the default folder for this OS.
    #[serde(default)]
    pub data_dir: Option<PathBuf>,
    #[serde(default)]
    pub simple_mode: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub mirrors: Vec<Mirror>,
    /// Pass Android notifications to the host OS (off by default).
    #[serde(default)]
    pub notifications: bool,
    /// Opt-in update check (off by default).
    #[serde(default)]
    pub update_check: bool,
    /// Remembered answer to "keep running in the background?".
    #[serde(default)]
    pub close_to_background: Option<bool>,
}

fn default_theme() -> String {
    "system".to_string()
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            data_dir: None,
            simple_mode: false,
            theme: default_theme(),
            mirrors: Vec::new(),
            notifications: false,
            update_check: false,
            close_to_background: None,
        }
    }
}

/// Data folders used by Pocketdroid.
#[derive(Debug, Clone)]
pub struct Store {
    /// Folder that holds `config.toml` (always the default folder).
    pub config_dir: PathBuf,
    /// Folder that holds instances, cache, logs (may be moved in Settings).
    pub root: PathBuf,
    pub config: GlobalConfig,
}

impl Store {
    /// Open the store for the current user. Creates folders if needed.
    pub fn open() -> Result<Store> {
        let config_dir = default_data_dir();
        Store::open_at(config_dir)
    }

    /// Open a store rooted at a given folder (used by tests and `POCKETDROID_HOME`).
    pub fn open_at(config_dir: PathBuf) -> Result<Store> {
        fs::create_dir_all(&config_dir).map_err(|e| {
            PdError::new(
                "io",
                format!("Pocketdroid could not create its data folder: {}", config_dir.display()),
            )
            .with_details(e.to_string())
        })?;
        let cfg_path = config_dir.join("config.toml");
        let config: GlobalConfig = if cfg_path.is_file() {
            let text = fs::read_to_string(&cfg_path)?;
            match toml::from_str(&text) {
                Ok(c) => c,
                Err(e) => {
                    return Err(PdError::new(
                        "invalid_config",
                        "The Pocketdroid settings file could not be read.",
                    )
                    .with_fix(format!(
                        "Fix or delete the settings file, then try again: {}",
                        cfg_path.display()
                    ))
                    .with_details(e.to_string()));
                }
            }
        } else {
            GlobalConfig::default()
        };
        let root = config
            .data_dir
            .clone()
            .unwrap_or_else(|| config_dir.clone());
        let store = Store {
            config_dir,
            root,
            config,
        };
        store.ensure_dirs()?;
        Ok(store)
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        for dir in [
            self.instances_dir(),
            self.cache_dir(),
            self.images_dir(),
            self.platform_tools_dir(),
            self.logs_dir(),
            self.exports_dir(),
        ] {
            fs::create_dir_all(&dir).map_err(|e| {
                PdError::new(
                    "io",
                    format!("Pocketdroid could not create the folder: {}", dir.display()),
                )
                .with_details(e.to_string())
            })?;
        }
        Ok(())
    }

    pub fn save_config(&self) -> Result<()> {
        let cfg_path = self.config_dir.join("config.toml");
        let text = toml::to_string_pretty(&self.config).map_err(|e| {
            PdError::new("invalid_config", "The settings could not be saved.").with_details(e.to_string())
        })?;
        write_atomic(&cfg_path, text.as_bytes())
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.root.join("instances")
    }
    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn images_dir(&self) -> PathBuf {
        self.cache_dir().join("images")
    }
    pub fn platform_tools_dir(&self) -> PathBuf {
        self.cache_dir().join("platform-tools")
    }
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn exports_dir(&self) -> PathBuf {
        self.root.join("exports")
    }
    pub fn instance_dir(&self, id: &str) -> PathBuf {
        self.instances_dir().join(id)
    }
}

/// Write a file through a temp file and rename, so a crash never leaves half a config.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id()
    ));
    fs::write(&tmp, bytes)?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_and_roundtrip() {
        let dir = env::temp_dir().join(format!("pd-cfg-test-{}", uuid::Uuid::new_v4()));
        let store = Store::open_at(dir.clone()).unwrap();
        assert_eq!(store.root, dir);
        assert!(!store.config.notifications);
        assert!(!store.config.update_check);
        let mut s2 = store.clone();
        s2.config.simple_mode = true;
        s2.config.theme = "dark".into();
        s2.save_config().unwrap();
        let again = Store::open_at(dir.clone()).unwrap();
        assert!(again.config.simple_mode);
        assert_eq!(again.config.theme, "dark");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn data_dir_can_be_moved() {
        let base = env::temp_dir().join(format!("pd-move-test-{}", uuid::Uuid::new_v4()));
        let store = Store::open_at(base.clone()).unwrap();
        let moved = base.join("other-drive");
        let mut s2 = store;
        s2.config.data_dir = Some(moved.clone());
        s2.save_config().unwrap();
        let again = Store::open_at(base.clone()).unwrap();
        assert_eq!(again.root, moved);
        assert!(again.instances_dir().is_dir());
        let _ = fs::remove_dir_all(base);
    }
}
