// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe zip extraction with zip-slip, symlink and size protection.

use crate::error::{PdError, Result};
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

/// Reject unsafe archive entry names: absolute paths, drive letters, `..`, empty components.
pub fn entry_is_safe(name: &str) -> bool {
    if name.is_empty() || name.starts_with('/') || name.starts_with('\\') {
        return false;
    }
    if name.contains('\0') {
        return false;
    }
    // Windows drive letter or UNC path.
    let bytes = name.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return false;
    }
    let normalized = name.replace('\\', "/");
    for part in normalized.split('/') {
        if part == ".." {
            return false;
        }
    }
    true
}

fn is_symlink_mode(mode: u32) -> bool {
    (mode & 0o170000) == 0o120000
}

/// Extract every entry of a zip into `dest`, refusing unsafe entries.
/// Returns the list of extracted files. `max_total` caps the total uncompressed size.
pub fn extract_zip_safely(zip_path: &Path, dest: &Path, max_total: u64) -> Result<Vec<PathBuf>> {
    let file = File::open(zip_path).map_err(|e| {
        PdError::new("io", format!("Could not open the archive: {}", zip_path.display()))
            .with_details(e.to_string())
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        PdError::new("archive_bad", "The downloaded archive is damaged or not a zip file.")
            .with_fix("Delete the cached image and let Pocketdroid download it again.")
            .with_details(e.to_string())
    })?;
    fs::create_dir_all(dest)?;
    let dest_root = dest.canonicalize().unwrap_or_else(|_| dest.to_path_buf());
    let mut total: u64 = 0;
    let mut files = Vec::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| {
            PdError::new("archive_bad", "The downloaded archive is damaged.").with_details(e.to_string())
        })?;
        let raw_name = entry.name().to_string();
        if !entry_is_safe(&raw_name) {
            return Err(PdError::new(
                "archive_unsafe",
                "The archive contains an unsafe file path, so Pocketdroid stopped for your safety.",
            )
            .with_details(format!("refused entry: {raw_name}")));
        }
        if let Some(mode) = entry.unix_mode() {
            if is_symlink_mode(mode) {
                return Err(PdError::new(
                    "archive_unsafe",
                    "The archive contains a link, so Pocketdroid stopped for your safety.",
                )
                .with_details(format!("refused symlink: {raw_name}")));
            }
        }
        // Build the target path from safe components only.
        let normalized = raw_name.replace('\\', "/");
        let rel = Path::new(&normalized);
        let mut target = dest_root.clone();
        for comp in rel.components() {
            match comp {
                Component::Normal(c) => target.push(c),
                Component::CurDir => {}
                _ => {
                    return Err(PdError::new(
                        "archive_unsafe",
                        "The archive contains an unsafe file path, so Pocketdroid stopped for your safety.",
                    )
                    .with_details(format!("refused entry: {raw_name}")));
                }
            }
        }
        if !target.starts_with(&dest_root) {
            return Err(PdError::new(
                "archive_unsafe",
                "The archive tries to write outside its folder, so Pocketdroid stopped for your safety.",
            ));
        }
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        let size = entry.size();
        total = total.saturating_add(size);
        if max_total > 0 && total > max_total {
            return Err(PdError::new(
                "archive_unsafe",
                "The archive is much bigger than expected, so Pocketdroid stopped.",
            )
            .with_details(format!("total uncompressed size passed {max_total} bytes")));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&target)?;
        io::copy(&mut entry, &mut out).map_err(|e| {
            PdError::new("archive_bad", "The archive could not be unpacked.").with_details(e.to_string())
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(mode) = entry.unix_mode() {
                let perms = mode & 0o777;
                if perms != 0 {
                    let _ = fs::set_permissions(&target, fs::Permissions::from_mode(perms));
                }
            }
        }
        files.push(target);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        for (name, data) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn unsafe_names_are_rejected() {
        assert!(entry_is_safe("LineageOS_on_x86_64.utm/Data/vda.qcow2"));
        assert!(!entry_is_safe("../evil.txt"));
        assert!(!entry_is_safe("a/../../evil.txt"));
        assert!(!entry_is_safe("/etc/passwd"));
        assert!(!entry_is_safe("C:\\Windows\\evil"));
        assert!(!entry_is_safe("a\\..\\..\\evil"));
        assert!(!entry_is_safe(""));
    }

    #[test]
    fn extracts_regular_entries() {
        let dir = std::env::temp_dir().join(format!("pd-zip-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("ok.zip");
        make_zip(&zip_path, &[("a/b/c.txt", b"hello"), ("top.txt", b"world")]);
        let out = dir.join("out");
        let files = extract_zip_safely(&zip_path, &out, 1024).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(fs::read(out.join("a/b/c.txt")).unwrap(), b"hello");
        assert_eq!(fs::read(out.join("top.txt")).unwrap(), b"world");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_zip_slip() {
        let dir = std::env::temp_dir().join(format!("pd-zip-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("evil.zip");
        make_zip(&zip_path, &[("../outside.txt", b"bad")]);
        let out = dir.join("out");
        let err = extract_zip_safely(&zip_path, &out, 1024).unwrap_err();
        assert_eq!(err.code, "archive_unsafe");
        assert!(!dir.join("outside.txt").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_oversized_archives() {
        let dir = std::env::temp_dir().join(format!("pd-zip-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("big.zip");
        let big = vec![0u8; 4096];
        make_zip(&zip_path, &[("file.bin", &big)]);
        let out = dir.join("out");
        let err = extract_zip_safely(&zip_path, &out, 100).unwrap_err();
        assert_eq!(err.code, "archive_unsafe");
        let _ = fs::remove_dir_all(dir);
    }
}
