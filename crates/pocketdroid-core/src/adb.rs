// SPDX-License-Identifier: GPL-3.0-or-later
//! Android platform-tools (adb/fastboot) discovery and on-demand download.

use crate::backend::{ProgressEvent, ProgressSink};
use crate::config::Store;
use crate::download::{sha1_file, sha256_file, DownloadSpec};
use crate::error::{PdError, Result};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const REPO_XML_URL: &str = "https://dl.google.com/android/repository/repository2-3.xml";
const REPO_BASE_URL: &str = "https://dl.google.com/android/repository/";

#[derive(Debug, Clone)]
pub struct PlatformToolsArchive {
    pub url: String,
    pub filename: String,
    pub size: u64,
    /// `sha1` or `sha256`
    pub checksum_type: String,
    pub checksum: String,
}

fn host_os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macosx"
    } else {
        "linux"
    }
}

/// Parse Google's repository XML and pick the platform-tools archive for this OS.
pub fn parse_platform_tools_xml(xml: &str, host_os: &str) -> Result<PlatformToolsArchive> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| {
        PdError::new("download_failed", "The Android tools list could not be read.").with_details(e.to_string())
    })?;
    for pkg in doc
        .descendants()
        .filter(|n| n.has_tag_name("remotePackage") && n.attribute("path") == Some("platform-tools"))
    {
        for archive in pkg.descendants().filter(|n| n.has_tag_name("archive")) {
            let os = archive
                .children()
                .find(|n| n.has_tag_name("host-os"))
                .and_then(|n| n.text())
                .unwrap_or("");
            if os != host_os {
                continue;
            }
            let complete = match archive.children().find(|n| n.has_tag_name("complete")) {
                Some(c) => c,
                None => continue,
            };
            let url = complete
                .children()
                .find(|n| n.has_tag_name("url"))
                .and_then(|n| n.text())
                .unwrap_or("");
            let checksum_node = complete.children().find(|n| n.has_tag_name("checksum"));
            let checksum = checksum_node.and_then(|n| n.text()).unwrap_or("");
            let checksum_type = checksum_node
                .and_then(|n| n.attribute("type"))
                .unwrap_or("sha1");
            let size = complete
                .children()
                .find(|n| n.has_tag_name("size"))
                .and_then(|n| n.text())
                .and_then(|t| t.trim().parse::<u64>().ok())
                .unwrap_or(0);
            if url.is_empty() || checksum.is_empty() {
                continue;
            }
            return Ok(PlatformToolsArchive {
                url: format!("{REPO_BASE_URL}{url}"),
                filename: url.to_string(),
                size,
                checksum_type: checksum_type.to_string(),
                checksum: checksum.to_ascii_lowercase(),
            });
        }
    }
    Err(PdError::new(
        "download_failed",
        format!("No Android tools download was found for this system ({host_os})."),
    ))
}

/// Look for adb: `POCKETDROID_ADB`, the Pocketdroid cache, then PATH.
pub fn find_adb(store: &Store) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("POCKETDROID_ADB") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    // Pocketdroid cache: cache/platform-tools/<something>/platform-tools/adb
    let pt_root = store.platform_tools_dir();
    if let Ok(entries) = std::fs::read_dir(&pt_root) {
        let mut dirs: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        dirs.sort();
        for dir in dirs.into_iter().rev() {
            let candidate = dir.join("platform-tools").join(adb_filename());
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(adb_filename());
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn adb_filename() -> &'static str {
    if cfg!(windows) {
        "adb.exe"
    } else {
        "adb"
    }
}

/// Return adb, downloading platform-tools from Google (after SHA check) if it is missing.
pub fn ensure_adb(store: &Store, progress: ProgressSink) -> Result<PathBuf> {
    if let Some(adb) = find_adb(store) {
        return Ok(adb);
    }
    progress(ProgressEvent::Step("Android tools (adb) are not on this PC yet. Downloading them from Google…".into()));
    let xml = fetch_text(REPO_XML_URL)?;
    let archive = parse_platform_tools_xml(&xml, host_os_name())?;
    let pt_root = store.platform_tools_dir();
    std::fs::create_dir_all(&pt_root)?;
    let zip_path = pt_root.join(&archive.filename);
    if !zip_path.is_file() {
        let spec = DownloadSpec {
            label: "Android platform-tools".to_string(),
            url: archive.url.clone(),
            mirrors: vec![],
            sha256: String::new(), // checked below with the checksum type from Google's XML
            size: archive.size,
        };
        // Download without the built-in SHA-256 check, then verify with Google's checksum.
        download_unverified(&spec, &zip_path, progress)?;
    }
    verify_google_checksum(&zip_path, &archive)?;
    let extract_dir = pt_root.join(format!("{}", archive.filename.replace(".zip", "")));
    if !extract_dir.join("platform-tools").join(adb_filename()).is_file() {
        crate::archive::extract_zip_safely(&zip_path, &extract_dir, 512 * 1024 * 1024)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for bin in ["adb", "fastboot"] {
            let p = extract_dir.join("platform-tools").join(bin);
            if p.is_file() {
                let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
            }
        }
    }
    let adb = extract_dir.join("platform-tools").join(adb_filename());
    if !adb.is_file() {
        return Err(PdError::new(
            "adb_missing",
            "Android tools were downloaded, but adb was not inside the archive.",
        ));
    }
    Ok(adb)
}

fn verify_google_checksum(zip_path: &Path, archive: &PlatformToolsArchive) -> Result<()> {
    let got = match archive.checksum_type.as_str() {
        "sha256" => sha256_file(zip_path)?,
        _ => sha1_file(zip_path)?,
    };
    if got.eq_ignore_ascii_case(&archive.checksum) {
        Ok(())
    } else {
        let _ = std::fs::remove_file(zip_path);
        Err(PdError::new(
            "checksum_mismatch",
            "The Android tools download did not match Google's checksum, so it was removed.",
        )
        .with_fix("Try the command again to download it fresh.")
        .with_details(format!(
            "{} mismatch: got {got}, expected {}",
            archive.checksum_type, archive.checksum
        )))
    }
}

fn fetch_text(url: &str) -> Result<String> {
    let curl = crate::download::find_curl().ok_or_else(|| {
        PdError::new("download_failed", "Pocketdroid needs `curl` to download files, but it was not found.")
    })?;
    let out = Command::new(curl)
        .arg("--fail")
        .arg("--silent")
        .arg("--show-error")
        .arg("--location")
        .arg("--proto")
        .arg("=https")
        .arg("--proto-redir")
        .arg("=https")
        .arg("--max-time")
        .arg("60")
        .arg(url)
        .output()
        .map_err(|e| {
            PdError::new("download_failed", "The Android tools list could not be downloaded.")
                .with_details(e.to_string())
        })?;
    if !out.status.success() {
        return Err(PdError::new(
            "download_failed",
            "The Android tools list could not be downloaded.",
        )
        .with_details(String::from_utf8_lossy(&out.stderr).to_string()));
    }
    String::from_utf8(out.stdout).map_err(|e| {
        PdError::new("download_failed", "The Android tools list was not readable text.")
            .with_details(e.to_string())
    })
}

/// Download using a spec whose SHA-256 is empty (verification happens with the caller's checksum).
fn download_unverified(spec: &DownloadSpec, dest: &Path, progress: ProgressSink) -> Result<()> {
    // Reuse the main downloader by computing a one-off spec after the file arrives.
    // Simpler: download to `.part`, verify with the Google checksum, then rename.
    let curl = crate::download::find_curl().ok_or_else(|| {
        PdError::new("download_failed", "Pocketdroid needs `curl` to download files, but it was not found.")
    })?;
    let part = crate::download::part_path(dest);
    progress(ProgressEvent::Bytes { label: spec.label.clone(), done: 0, total: spec.size, speed: 0 });
    let status = Command::new(curl)
        .arg("--fail")
        .arg("--location")
        .arg("--silent")
        .arg("--show-error")
        .arg("--retry")
        .arg("3")
        .arg("--proto")
        .arg("=https")
        .arg("--proto-redir")
        .arg("=https")
        .arg("--continue-at")
        .arg("-")
        .arg("--output")
        .arg(&part)
        .arg(&spec.url)
        .status()
        .map_err(|e| {
            PdError::new("download_failed", "The download program could not start.").with_details(e.to_string())
        })?;
    if !status.success() {
        return Err(PdError::new(
            "download_failed",
            format!("{} could not be downloaded.", spec.label),
        )
        .with_fix("Check your internet connection and try again.")
        .with_details(format!("curl exit {:?}", status.code())));
    }
    std::fs::rename(&part, dest)?;
    progress(ProgressEvent::Done);
    Ok(())
}

/// Parse `pm list packages` output (one `package:<name>` per line) into sorted, safe package names.
pub fn parse_pm_list_packages(output: &str) -> Vec<String> {
    let mut names: Vec<String> = output
        .lines()
        .filter_map(|line| line.trim().strip_prefix("package:"))
        .map(|s| s.trim().to_string())
        .filter(|s| valid_package_name(s))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// True for a normal Android package name (letters, digits, `_` and `.`), with no shell characters.
pub fn valid_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

/// Run an adb command for a device serial, inheriting the terminal.
pub fn adb_run(adb: &Path, serial: &str, args: &[String]) -> Result<i32> {
    let mut cmd = adb_command(adb, serial, args);
    let mut child = crate::process::spawn_isolated(&mut cmd).map_err(|e| {
        PdError::new("adb_error", "adb could not start.").with_details(e.to_string())
    })?;
    let status = child.wait().map_err(|e| {
        PdError::new("adb_error", "adb could not be checked.").with_details(e.to_string())
    })?;
    Ok(status.code().unwrap_or(1))
}

const DEFAULT_ADB_TIMEOUT: Duration = Duration::from_secs(120);

/// Run an adb command and capture its output.
pub fn adb_output(adb: &Path, serial: &str, args: &[String]) -> Result<(bool, String, String)> {
    adb_output_timeout(adb, serial, args, DEFAULT_ADB_TIMEOUT)
}

/// Like `adb_output`, but stops the adb call after `timeout` (a frozen VM must not hang the CLI).
pub fn adb_output_timeout(
    adb: &Path,
    serial: &str,
    args: &[String],
    timeout: Duration,
) -> Result<(bool, String, String)> {
    let mut cmd = adb_command(adb, serial, args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = crate::process::spawn_isolated(&mut cmd)
        .map_err(|e| PdError::new("adb_error", "adb could not start.").with_details(e.to_string()))?;
    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();
    let out_t = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = out_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let err_t = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = err_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(PdError::new("adb_error", "adb could not be checked.").with_details(e.to_string()));
            }
        }
    };
    let out = out_t.join().unwrap_or_default();
    let err = err_t.join().unwrap_or_default();
    let out_s = String::from_utf8_lossy(&out).to_string();
    let err_s = String::from_utf8_lossy(&err).to_string();
    match status {
        Some(st) => Ok((st.success(), out_s, err_s)),
        None => Ok((false, out_s, "error: timed out".to_string())),
    }
}

pub fn adb_command(adb: &Path, serial: &str, args: &[String]) -> Command {
    let mut cmd = Command::new(adb);
    cmd.arg("-s").arg(serial);
    cmd.args(args);
    cmd
}

/// Ask adb to connect to a TCP device. Failure is ignored (the next adb call reports the real state).
pub fn adb_connect(adb: &Path, serial: &str) {
    let mut cmd = Command::new(adb);
    cmd.arg("connect")
        .arg(serial)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = crate::process::spawn_isolated(&mut cmd) else {
        return;
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() >= Duration::from_secs(6) => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0"?>
<rss><channel><remotePackage path="platform-tools">
  <revision><major>37</major><minor>0</minor><micro>4</micro></revision>
  <archives>
    <archive><complete><size>9562182</size><checksum type="sha1">ea47cb02c83c6194957d618fe62c3d68bccd7f38</checksum><url>platform-tools_r37.0.4-linux.zip</url></complete><host-os>linux</host-os></archive>
    <archive><complete><size>8186951</size><checksum type="sha1">1f41bf0a29e264e62226a9800c7e5b7c0f2b39e8</checksum><url>platform-tools_r37.0.4-win.zip</url></complete><host-os>windows</host-os></archive>
  </archives>
</remotePackage></channel></rss>"#;

    #[test]
    fn parses_package_list_and_checks_package_names() {
        let out = "package:org.example.zeta\r\npackage:com.android.chrome\npackage:bad;rm -rf /\nrandom line\npackage:com.android.chrome\n";
        assert_eq!(
            parse_pm_list_packages(out),
            vec!["com.android.chrome".to_string(), "org.example.zeta".to_string()]
        );
        assert!(valid_package_name("org.fdroid.fdroid"));
        assert!(valid_package_name("com.example.my_app2"));
        assert!(!valid_package_name(""));
        assert!(!valid_package_name(".hidden"));
        assert!(!valid_package_name("bad;rm"));
        assert!(!valid_package_name("com..example"));
    }

    #[test]
    fn parses_google_repository_xml() {
        let linux = parse_platform_tools_xml(SAMPLE, "linux").unwrap();
        assert_eq!(linux.filename, "platform-tools_r37.0.4-linux.zip");
        assert_eq!(linux.size, 9562182);
        assert_eq!(linux.checksum_type, "sha1");
        assert_eq!(linux.url, "https://dl.google.com/android/repository/platform-tools_r37.0.4-linux.zip");
        let win = parse_platform_tools_xml(SAMPLE, "windows").unwrap();
        assert_eq!(win.filename, "platform-tools_r37.0.4-win.zip");
        assert!(parse_platform_tools_xml(SAMPLE, "macosx").is_err());
    }
}
