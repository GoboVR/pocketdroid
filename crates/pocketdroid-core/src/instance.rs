// SPDX-License-Identifier: GPL-3.0-or-later
//! Instance settings and storage helpers.

use crate::config::{write_atomic, Store};
use crate::error::{PdError, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Per-instance settings, stored in `instances/<id>/instance.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstanceConfig {
    pub id: String,
    pub name: String,
    /// Version id from the catalog, for example `lineage-24.0`.
    pub version_id: String,
    /// Guest architecture: `x86_64` or `arm64`.
    pub arch: String,
    pub cpus: u32,
    pub ram_mb: u32,
    pub storage_gb: u32,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    /// `auto`, `hardware` or `software`.
    pub gpu_mode: String,
    pub language: String,
    /// `dark` or `light` (applied during the creation-time pre-setup).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// IANA time zone name, for example `Europe/Berlin`.
    #[serde(default = "default_timezone")]
    pub timezone: String,
    /// True after the automatic first-run setup finished (or for older instances that were set up by hand).
    #[serde(default = "default_true")]
    pub pre_setup_done: bool,
    /// `disk` for UEFI VM images, `iso` for legacy BIOS ISO images (old Android).
    #[serde(default = "default_media")]
    pub media: String,
    /// Random per-instance key for Pocketdroid Link (hex). Never logged.
    pub link_secret: String,
    pub created_at: u64,
    pub updated_at: u64,
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_timezone() -> String {
    "UTC".to_string()
}

fn default_true() -> bool {
    true
}

fn default_media() -> String {
    "disk".to_string()
}

impl InstanceConfig {
    /// True for old Android images that boot from a legacy BIOS ISO and install to one disk.
    pub fn is_legacy_iso(&self) -> bool {
        self.media == "iso"
    }

    pub fn new(
        name: &str,
        version_id: &str,
        arch: &str,
        cpus: u32,
        ram_mb: u32,
        storage_gb: u32,
    ) -> Result<Self> {
        validate_name(name)?;
        let now = now_unix();
        let a = uuid::Uuid::new_v4();
        let b = uuid::Uuid::new_v4();
        let mut secret = Vec::with_capacity(32);
        secret.extend_from_slice(a.as_bytes());
        secret.extend_from_slice(b.as_bytes());
        let link_secret: String = secret.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.trim().to_string(),
            version_id: version_id.to_string(),
            arch: arch.to_string(),
            cpus,
            ram_mb,
            storage_gb,
            width: 1280,
            height: 800,
            dpi: 240,
            gpu_mode: "auto".to_string(),
            language: "en-US".to_string(),
            theme: "dark".to_string(),
            timezone: "UTC".to_string(),
            pre_setup_done: false,
            media: default_media(),
            link_secret,
            created_at: now,
            updated_at: now,
        })
    }
}

/// Theme choices: `dark` or `light`.
pub fn normalize_theme(theme: &str) -> String {
    theme.trim().to_ascii_lowercase()
}

pub fn validate_theme(theme: &str) -> Result<()> {
    match normalize_theme(theme).as_str() {
        "dark" | "light" => Ok(()),
        _ => Err(PdError::new(
            "invalid_config",
            "Choose the theme dark or light.",
        )),
    }
}

/// Language tags such as `en-US`, `de-DE` or `pt-BR`.
pub fn normalize_language(language: &str) -> String {
    language.trim().replace('_', "-")
}

pub fn validate_language(language: &str) -> Result<()> {
    let lang = normalize_language(language);
    if lang.len() < 2 || lang.len() > 16 {
        return Err(PdError::new(
            "invalid_config",
            "Use a language tag such as en-US or de-DE.",
        ));
    }
    let ok = lang
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !ok || lang.starts_with('-') || lang.ends_with('-') || lang.contains("--") {
        return Err(PdError::new(
            "invalid_config",
            "Use a language tag such as en-US or de-DE.",
        ));
    }
    Ok(())
}

/// IANA time zone names such as `Europe/Berlin`, `UTC` or `America/New_York`.
pub fn validate_timezone(timezone: &str) -> Result<()> {
    let tz = timezone.trim();
    if tz.is_empty() || tz.len() > 64 {
        return Err(PdError::new(
            "invalid_config",
            "Use a time zone name such as Europe/Berlin or UTC.",
        ));
    }
    let ok = tz
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'));
    if !ok || tz.starts_with('/') || tz.ends_with('/') || tz.contains("//") {
        return Err(PdError::new(
            "invalid_config",
            "Use a time zone name such as Europe/Berlin or UTC.",
        ));
    }
    Ok(())
}

/// Instance names are shown in the UI and used as folder-free identifiers.
pub fn validate_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(PdError::new("invalid_name", "Give the Android a name first."));
    }
    if trimmed.chars().count() > 40 {
        return Err(PdError::new(
            "invalid_name",
            "That name is too long. Use 40 characters or fewer.",
        ));
    }
    if trimmed == "." || trimmed == ".." {
        return Err(PdError::new("invalid_name", "That name is not allowed."));
    }
    let ok = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')'));
    if !ok {
        return Err(PdError::new(
            "invalid_name",
            "Use only letters, numbers, spaces, dashes, underscores, dots and brackets in the name.",
        ));
    }
    Ok(())
}

fn instance_toml_path(store: &Store, id: &str) -> std::path::PathBuf {
    store.instance_dir(id).join("instance.toml")
}

pub fn load_instance_by_id(store: &Store, id: &str) -> Result<InstanceConfig> {
    let path = instance_toml_path(store, id);
    let text = fs::read_to_string(&path).map_err(|_| {
        PdError::new("not_found", format!("No Android instance has the id {id}."))
    })?;
    toml::from_str(&text).map_err(|e| {
        PdError::new("invalid_config", "An instance settings file is damaged.").with_details(e.to_string())
    })
}

pub fn save_instance(store: &Store, cfg: &InstanceConfig) -> Result<()> {
    fs::create_dir_all(store.instance_dir(&cfg.id))?;
    let text = toml::to_string_pretty(cfg).map_err(|e| {
        PdError::new("invalid_config", "The instance settings could not be saved.").with_details(e.to_string())
    })?;
    write_atomic(&instance_toml_path(store, &cfg.id), text.as_bytes())
}

pub fn list_instances(store: &Store) -> Result<Vec<InstanceConfig>> {
    let mut out = Vec::new();
    let dir = store.instances_dir();
    if !dir.is_dir() {
        return Ok(out);
    }
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path().join("instance.toml");
        if !path.is_file() {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(cfg) = toml::from_str::<InstanceConfig>(&text) {
                out.push(cfg);
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

/// Find an instance by exact name (case-insensitive), by id, or by unique id prefix.
pub fn find_instance(store: &Store, query: &str) -> Result<InstanceConfig> {
    let all = list_instances(store)?;
    let q = query.trim().to_lowercase();
    if let Some(cfg) = all.iter().find(|c| c.name.to_lowercase() == q) {
        return Ok(cfg.clone());
    }
    if let Some(cfg) = all.iter().find(|c| c.id.to_lowercase() == q) {
        return Ok(cfg.clone());
    }
    let matches: Vec<&InstanceConfig> = all
        .iter()
        .filter(|c| c.id.to_lowercase().starts_with(&q) && q.len() >= 4)
        .collect();
    match matches.len() {
        1 => Ok(matches[0].clone()),
        0 => Err(PdError::new(
            "not_found",
            format!("No Android instance is called \"{query}\"."),
        )
        .with_fix("Run `pocketdroid list` to see the instance names.")),
        _ => Err(PdError::new(
            "not_found",
            format!("More than one instance starts with \"{query}\"."),
        )
        .with_fix("Type the full name.")),
    }
}

pub fn ensure_name_free(store: &Store, name: &str, except_id: Option<&str>) -> Result<()> {
    validate_name(name)?;
    let wanted = name.trim().to_lowercase();
    for cfg in list_instances(store)? {
        if Some(cfg.id.as_str()) == except_id {
            continue;
        }
        if cfg.name.to_lowercase() == wanted {
            return Err(PdError::new(
                "already_exists",
                format!("An instance called \"{}\" already exists.", name.trim()),
            )
            .with_fix("Pick a different name."));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_validated() {
        assert!(validate_name("My Android").is_ok());
        assert!(validate_name("test-1_2 (x)").is_ok());
        assert!(validate_name("").is_err());
        assert!(validate_name("   ").is_err());
        assert!(validate_name("bad/name").is_err());
        assert!(validate_name("..").is_err());
        assert!(validate_name(&"a".repeat(41)).is_err());
    }

    #[test]
    fn theme_language_timezone_are_validated() {
        assert!(validate_theme("dark").is_ok());
        assert!(validate_theme("Light").is_ok());
        assert!(validate_theme("blue").is_err());
        assert!(validate_language("en-US").is_ok());
        assert!(validate_language("de_DE").is_ok());
        assert_eq!(normalize_language("de_DE"), "de-DE");
        assert!(validate_language("x").is_err());
        assert!(validate_language("en US").is_err());
        assert!(validate_timezone("Europe/Berlin").is_ok());
        assert!(validate_timezone("UTC").is_ok());
        assert!(validate_timezone("America/Argentina/Buenos_Aires").is_ok());
        assert!(validate_timezone("Etc/GMT+5").is_ok());
        assert!(validate_timezone("").is_err());
        assert!(validate_timezone("Europe Berlin").is_err());
        assert!(validate_timezone("/Europe/Berlin").is_err());
    }

    #[test]
    fn old_instance_files_get_new_defaults() {
        let old = r#"
id = "11111111-1111-1111-1111-111111111111"
name = "Old"
version_id = "lineage-24.0"
arch = "x86_64"
cpus = 2
ram_mb = 3072
storage_gb = 16
width = 1280
height = 800
dpi = 240
gpu_mode = "auto"
language = "en-US"
link_secret = "abc"
created_at = 1
updated_at = 1
"#;
        let cfg: InstanceConfig = toml::from_str(old).unwrap();
        assert_eq!(cfg.theme, "dark");
        assert_eq!(cfg.timezone, "UTC");
        assert!(cfg.pre_setup_done);
        assert_eq!(cfg.media, "disk");
    }

    #[test]
    fn instance_roundtrip_and_find() {
        let dir = std::env::temp_dir().join(format!("pd-inst-test-{}", uuid::Uuid::new_v4()));
        let store = Store::open_at(dir.clone()).unwrap();
        let cfg = InstanceConfig::new("Everyday", "lineage-24.0", "x86_64", 2, 3072, 16).unwrap();
        assert_eq!(cfg.link_secret.len(), 64);
        save_instance(&store, &cfg).unwrap();
        let list = list_instances(&store).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Everyday");
        let found = find_instance(&store, "everyday").unwrap();
        assert_eq!(found.id, cfg.id);
        let found2 = find_instance(&store, &cfg.id[..8]).unwrap();
        assert_eq!(found2.id, cfg.id);
        assert!(ensure_name_free(&store, "everyday", None).is_err());
        assert!(ensure_name_free(&store, "everyday", Some(&cfg.id)).is_ok());
        let _ = fs::remove_dir_all(dir);
    }
}
