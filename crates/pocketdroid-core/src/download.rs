// SPDX-License-Identifier: GPL-3.0-or-later
//! Resumable downloads with progress, speed and SHA-256 verification.
//!
//! HTTPS transfers use the system `curl` program (present on Windows 11, macOS and Linux).
//! The download goes to a `.part` file; when it is complete and the checksum matches, it is renamed.

use crate::backend::{ProgressEvent, ProgressSink};
use crate::error::{PdError, Result};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct DownloadSpec {
    pub label: String,
    pub url: String,
    /// Extra mirrors to try if the first URL fails. Each must serve the same file.
    pub mirrors: Vec<String>,
    pub sha256: String,
    /// Expected size in bytes (0 = unknown).
    pub size: u64,
}

/// Compute the SHA-256 of a file as lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(|e| {
        PdError::new("io", format!("Could not open the file: {}", path.display()))
            .with_details(e.to_string())
    })?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

pub fn sha1_file(path: &Path) -> Result<String> {
    use sha1::Sha1;
    let mut file = File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

pub fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// True when `path` exists, has the expected size (if known) and the expected SHA-256.
pub fn verify_file(path: &Path, sha256: &str, expected_size: u64) -> bool {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(_) => return false,
    };
    if !meta.is_file() {
        return false;
    }
    if expected_size > 0 && meta.len() != expected_size {
        return false;
    }
    matches!(sha256_file(path), Ok(h) if h.eq_ignore_ascii_case(sha256))
}

/// Find `curl` (or `curl.exe` on Windows).
pub fn find_curl() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("POCKETDROID_CURL") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let name = if cfg!(windows) { "curl.exe" } else { "curl" };
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("curl");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Download `dest` from `spec`, resuming an earlier partial file when possible.
/// Returns `Ok(())` only after size + SHA-256 are verified.
pub fn download(spec: &DownloadSpec, dest: &Path, progress: ProgressSink) -> Result<()> {
    if dest.is_file() && verify_file(dest, &spec.sha256, spec.size) {
        progress(ProgressEvent::Step(format!("{} is already downloaded and verified.", spec.label)));
        return Ok(());
    }
    if dest.exists() && !verify_file(dest, &spec.sha256, spec.size) {
        // Corrupt or wrong file at the destination: remove so we can repair it.
        let _ = fs::remove_file(dest);
    }
    let curl = find_curl().ok_or_else(|| {
        PdError::new("download_failed", "Pocketdroid needs `curl` to download files, but it was not found.")
            .with_fix("Install curl (Windows 11, macOS and most Linux systems already have it).")
    })?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let part = part_path(dest);

    let mut urls = vec![spec.url.clone()];
    urls.extend(spec.mirrors.iter().cloned());
    let mut last_error = String::new();

    for (attempt_round, url) in (1..=2).flat_map(|round| urls.iter().cloned().map(move |u| (round, u))) {
        if attempt_round == 2 {
            let _ = fs::remove_file(&part);
        }
        progress(ProgressEvent::Step(format!("Downloading {}…", spec.label)));
        match run_curl(&curl, &url, &part, spec, progress) {
            Ok(()) => {}
            Err(e) => {
                last_error = e.technical();
                continue;
            }
        }
        // Verify.
        let size = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if spec.size > 0 && size != spec.size {
            last_error = format!("expected {} bytes, got {} bytes", spec.size, size);
            let _ = fs::remove_file(&part);
            continue;
        }
        let got = sha256_file(&part)?;
        if !got.eq_ignore_ascii_case(&spec.sha256) {
            last_error = format!("SHA-256 mismatch (got {got}, expected {})", spec.sha256);
            let _ = fs::remove_file(&part);
            continue;
        }
        fs::rename(&part, dest)?;
        progress(ProgressEvent::Done);
        return Ok(());
    }

    Err(PdError::new(
        "download_failed",
        format!("{} could not be downloaded.", spec.label),
    )
    .with_fix("Check your internet connection and try again. Pocketdroid will resume where it stopped.")
    .with_details(last_error))
}

pub fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".part");
    dest.with_file_name(name)
}

fn run_curl(
    curl: &Path,
    url: &str,
    part: &Path,
    spec: &DownloadSpec,
    progress: ProgressSink,
) -> Result<()> {
    // If the partial file is already bigger than expected, start over.
    if let Ok(meta) = fs::metadata(part) {
        if spec.size > 0 && meta.len() > spec.size {
            let _ = fs::remove_file(part);
        }
    }
    let mut cmd = Command::new(curl);
    cmd.arg("--fail")
        .arg("--location")
        .arg("--silent")
        .arg("--show-error")
        .arg("--retry")
        .arg("3")
        .arg("--retry-delay")
        .arg("2")
        .arg("--connect-timeout")
        .arg("30")
        .arg("--proto")
        .arg("=https")
        .arg("--proto-redir")
        .arg("=https")
        .arg("--continue-at")
        .arg("-")
        .arg("--output")
        .arg(part)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| {
        PdError::new("download_failed", "The download program could not start.").with_details(e.to_string())
    })?;

    let started = Instant::now();
    let mut last_report = Instant::now();
    let mut last_bytes = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stderr = child
                    .stderr
                    .take()
                    .map(|mut s| {
                        let mut text = String::new();
                        let _ = s.read_to_string(&mut text);
                        text
                    })
                    .unwrap_or_default();
                if status.success() {
                    return Ok(());
                }
                return Err(PdError::new("download_failed", format!("Download failed for {}", spec.label))
                    .with_details(format!("curl exit {:?}: {}", status.code(), stderr.trim())));
            }
            Ok(None) => {
                if last_report.elapsed() >= Duration::from_millis(400) {
                    let now_bytes = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
                    let elapsed = last_report.elapsed().as_secs_f64().max(0.001);
                    let speed = ((now_bytes.saturating_sub(last_bytes)) as f64 / elapsed) as u64;
                    let total = if spec.size > 0 { spec.size } else { now_bytes };
                    progress(ProgressEvent::Bytes {
                        label: spec.label.clone(),
                        done: now_bytes,
                        total,
                        speed,
                    });
                    last_report = Instant::now();
                    last_bytes = now_bytes;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(PdError::new("download_failed", "The download program stopped unexpectedly.")
                    .with_details(e.to_string()));
            }
        }
        let _ = started;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_detects_changed_file() {
        let dir = std::env::temp_dir().join(format!("pd-dl-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("data.bin");
        fs::write(&file, b"hello pocketdroid").unwrap();
        let hash = sha256_file(&file).unwrap();
        assert_eq!(hash.len(), 64);
        assert_eq!(b"hello pocketdroid".len(), 17);
        assert!(verify_file(&file, &hash, 17));
        assert!(!verify_file(&file, &hash, 16));
        fs::write(&file, b"tampered").unwrap();
        assert!(!verify_file(&file, &hash, 17));
        let _ = fs::remove_dir_all(dir);
    }
}
