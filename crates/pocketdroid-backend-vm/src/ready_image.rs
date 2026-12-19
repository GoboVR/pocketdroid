// SPDX-License-Identifier: GPL-3.0-or-later
//! Reusable clean "ready" image: after the automatic setup of an instance finishes, Pocketdroid keeps a
//! copy of the clean, set-up disks. New instances with the same version, image checksum and creation
//! settings copy that image instead of booting Android and running the automatic setup again.
//!
//! The cached image holds only the result of the automatic setup (welcome screen finished, USB debugging
//! on, this PC's adb key allowed, language/theme/time zone applied). It lives in the local image cache
//! and is never uploaded or shared.

use crate::catalog::ImageAsset;
use pocketdroid_core::instance::InstanceConfig;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The instance disk files that make up a ready image (the same names as in `instances/<id>/`).
pub const READY_FILES: [&str; 3] = ["system.qcow2", "userdata.qcow2", "efi_vars.fd"];
const META_FILE: &str = "ready.json";
const FORMAT_VERSION: u32 = 1;

/// Metadata stored next to a cached ready image. Two instances can share a ready image only when
/// all of these values match (the key is a hash over them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadyImage {
    pub format: u32,
    pub key: String,
    pub base_sha256: String,
    pub version_id: String,
    pub arch: String,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub language: String,
    pub theme: String,
    pub timezone: String,
    pub storage_gb: u32,
}

impl ReadyImage {
    /// Describe the ready image that fits this instance configuration.
    pub fn for_instance(asset: &ImageAsset, cfg: &InstanceConfig) -> Self {
        let mut meta = Self {
            format: FORMAT_VERSION,
            key: String::new(),
            base_sha256: asset.sha256.to_string(),
            version_id: asset.version_id.to_string(),
            arch: asset.arch.to_string(),
            width: cfg.width,
            height: cfg.height,
            dpi: cfg.dpi,
            language: cfg.language.clone(),
            theme: cfg.theme.clone(),
            timezone: cfg.timezone.clone(),
            storage_gb: cfg.storage_gb,
        };
        meta.key = meta.compute_key();
        meta
    }

    fn compute_key(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"pocketdroid-ready-v1\n");
        h.update(self.base_sha256.as_bytes());
        h.update(b"\n");
        h.update(self.version_id.as_bytes());
        h.update(b"\n");
        h.update(self.arch.as_bytes());
        h.update(b"\n");
        h.update(format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}\n",
            self.width,
            self.height,
            self.dpi,
            self.language,
            self.theme,
            self.timezone,
            self.storage_gb
        ));
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// Folder that holds the cached ready image for this key, inside `<base image>/ready/<key>`.
pub fn ready_dir(base_dir: &Path, key: &str) -> PathBuf {
    base_dir.join("ready").join(key)
}

/// Return the cached ready image folder when it exists and matches `expected` exactly.
pub fn find(base_dir: &Path, expected: &ReadyImage) -> Option<PathBuf> {
    let dir = ready_dir(base_dir, &expected.key);
    let text = fs::read_to_string(dir.join(META_FILE)).ok()?;
    let stored: ReadyImage = serde_json::from_str(&text).ok()?;
    if stored != *expected {
        return None;
    }
    if !READY_FILES.iter().all(|name| dir.join(name).is_file()) {
        return None;
    }
    Some(dir)
}

/// Copy the cached ready image into a new instance folder. Returns `Ok(false)` when no valid ready
/// image exists (the caller then creates fresh disks and runs the normal setup).
pub fn install(
    base_dir: &Path,
    instance_dir: &Path,
    expected: &ReadyImage,
) -> io::Result<bool> {
    let Some(dir) = find(base_dir, expected) else {
        return Ok(false);
    };
    fs::create_dir_all(instance_dir)?;
    for name in READY_FILES {
        fs::copy(dir.join(name), instance_dir.join(name))?;
    }
    Ok(true)
}

/// Save the clean, set-up disks of an instance as a ready image (best effort, atomically).
pub fn save(base_dir: &Path, instance_dir: &Path, meta: &ReadyImage) -> io::Result<()> {
    if find(base_dir, meta).is_some() {
        return Ok(());
    }
    let ready_root = base_dir.join("ready");
    fs::create_dir_all(&ready_root)?;
    let tmp = ready_root.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&tmp)?;
    let result = (|| -> io::Result<()> {
        for name in READY_FILES {
            fs::copy(instance_dir.join(name), tmp.join(name))?;
        }
        let text = serde_json::to_string_pretty(meta)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        fs::write(tmp.join(META_FILE), text)?;
        let dir = ready_dir(base_dir, &meta.key);
        match fs::rename(&tmp, &dir) {
            Ok(()) => Ok(()),
            // Another process saved the same image at the same time: keep that one.
            Err(_) if find(base_dir, meta).is_some() => Ok(()),
            Err(e) => Err(e),
        }
    })();
    if result.is_err() || tmp.exists() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("pd-ready-{tag}-{}", uuid::Uuid::new_v4()))
    }

    fn sample_meta() -> (ReadyImage, &'static ImageAsset) {
        let asset = catalog::find_image("lineage-24.0", "x86_64").unwrap();
        let cfg = InstanceConfig::new("Ready", "lineage-24.0", "x86_64", 2, 3072, 16).unwrap();
        (ReadyImage::for_instance(asset, &cfg), asset)
    }

    fn write_fake_instance(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        for (i, name) in READY_FILES.iter().enumerate() {
            fs::write(dir.join(name), format!("disk-{i}")).unwrap();
        }
    }

    #[test]
    fn key_is_stable_and_changes_with_settings_and_image() {
        let (meta, asset) = sample_meta();
        let cfg = InstanceConfig::new("Ready", "lineage-24.0", "x86_64", 2, 3072, 16).unwrap();
        assert_eq!(meta.key.len(), 64);
        assert_eq!(meta, ReadyImage::for_instance(asset, &cfg));

        let mut other = cfg.clone();
        other.language = "de-DE".into();
        assert_ne!(ReadyImage::for_instance(asset, &other).key, meta.key);

        let mut other = cfg.clone();
        other.theme = "light".into();
        assert_ne!(ReadyImage::for_instance(asset, &other).key, meta.key);

        let mut other = cfg.clone();
        other.timezone = "Europe/Berlin".into();
        assert_ne!(ReadyImage::for_instance(asset, &other).key, meta.key);

        let mut other = cfg.clone();
        other.width = 1600;
        assert_ne!(ReadyImage::for_instance(asset, &other).key, meta.key);

        let mut other = cfg.clone();
        other.storage_gb = 32;
        assert_ne!(ReadyImage::for_instance(asset, &other).key, meta.key);

        // CPU count and memory do not change anything inside the disks.
        let mut other = cfg.clone();
        other.cpus = 4;
        other.ram_mb = 4096;
        assert_eq!(ReadyImage::for_instance(asset, &other).key, meta.key);

        let mut changed_image = meta.clone();
        changed_image.base_sha256 = "0".repeat(64);
        assert_ne!(changed_image.compute_key(), meta.key);
        let _ = asset;
    }

    #[test]
    fn save_and_install_copy_clean_disks() {
        let base = temp_dir("base");
        let src = temp_dir("src");
        let dst = temp_dir("dst");
        write_fake_instance(&src);
        let (meta, _) = sample_meta();

        assert!(find(&base, &meta).is_none());
        save(&base, &src, &meta).unwrap();
        let cached = find(&base, &meta).unwrap();
        assert!(cached.join("ready.json").is_file());
        assert!(cached.join("system.qcow2").is_file());

        assert!(install(&base, &dst, &meta).unwrap());
        for (i, name) in READY_FILES.iter().enumerate() {
            assert_eq!(fs::read_to_string(dst.join(name)).unwrap(), format!("disk-{i}"));
        }
        let leftover_tmp: Vec<_> = fs::read_dir(base.join("ready"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp-"))
            .collect();
        assert!(leftover_tmp.is_empty());

        // A different setting does not match the cached image.
        let asset = catalog::find_image("lineage-24.0", "x86_64").unwrap();
        let mut other = InstanceConfig::new("Ready", "lineage-24.0", "x86_64", 2, 3072, 16).unwrap();
        other.language = "de-DE".into();
        let other_meta = ReadyImage::for_instance(asset, &other);
        assert!(find(&base, &other_meta).is_none());
        assert!(!install(&base, &dst, &other_meta).unwrap());

        // A missing disk makes the cached image invalid, so it is not reused.
        fs::remove_file(cached.join("userdata.qcow2")).unwrap();
        assert!(find(&base, &meta).is_none());
        assert!(!install(&base, &dst, &meta).unwrap());

        let _ = fs::remove_dir_all(base);
        let _ = fs::remove_dir_all(src);
        let _ = fs::remove_dir_all(dst);
    }
}
