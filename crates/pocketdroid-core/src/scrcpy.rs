// SPDX-License-Identifier: GPL-3.0-or-later
//! scrcpy helper for per-app windows.
//!
//! On Android 13+ scrcpy can create a virtual display and start one app in it.
//! On older Android versions scrcpy mirrors the main display; the caller opens
//! the app first. Pocketdroid only finds and starts scrcpy; the scrcpy window
//! stays open on its own and closing it does not stop the Android VM.

use crate::error::{PdError, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn scrcpy_filename() -> &'static str {
    if cfg!(windows) {
        "scrcpy.exe"
    } else {
        "scrcpy"
    }
}

fn find_candidate(
    env_override: Option<&Path>,
    exe_dirs: &[PathBuf],
    path_dirs: &[PathBuf],
) -> Option<PathBuf> {
    if let Some(p) = env_override {
        if p.is_file() {
            return Some(p.to_path_buf());
        }
    }
    for dir in exe_dirs {
        let candidate = dir.join(scrcpy_filename());
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    for dir in path_dirs {
        let candidate = dir.join(scrcpy_filename());
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Look for scrcpy: `POCKETDROID_SCRCPY`, next to this program (and one folder
/// above it), then `PATH`.
pub fn find_scrcpy() -> Option<PathBuf> {
    let env_override = std::env::var_os("POCKETDROID_SCRCPY").map(PathBuf::from);
    let mut exe_dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            exe_dirs.push(dir.to_path_buf());
            if let Some(parent) = dir.parent() {
                exe_dirs.push(parent.to_path_buf());
            }
        }
    }
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).collect())
        .unwrap_or_default();
    find_candidate(env_override.as_deref(), &exe_dirs, &path_dirs)
}

/// Return scrcpy or a plain error that tells the user how to install it.
pub fn find_scrcpy_or_error() -> Result<PathBuf> {
    find_scrcpy().ok_or_else(|| {
        PdError::new(
            "scrcpy_missing",
            "Pocketdroid needs scrcpy to open an app in its own window, but scrcpy was not found.",
        )
        .with_fix(
            "Install scrcpy (version 3 or newer), or set POCKETDROID_SCRCPY to its full path.",
        )
    })
}

fn validate_serial(serial: &str) -> Result<()> {
    let serial = serial.trim();
    let valid = !serial.is_empty()
        && serial.len() <= 128
        && !serial.starts_with('-')
        && serial.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b':' | b'-' | b'_' | b'[' | b']')
        });
    if !valid {
        return Err(PdError::new(
            "invalid_serial",
            "The Android connection address is not valid.",
        ));
    }
    Ok(())
}

fn validate_window_title(window_title: &str) -> Result<String> {
    let title = window_title.trim();
    if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
        return Err(PdError::new(
            "invalid_title",
            "The app window title is not valid.",
        ));
    }
    Ok(title.to_string())
}

fn validate_display(width: u32, height: u32, dpi: u32) -> Result<()> {
    if !(120..=7680).contains(&width)
        || !(120..=7680).contains(&height)
        || !(60..=960).contains(&dpi)
    {
        return Err(PdError::new(
            "invalid_display",
            "The app window size is not valid.",
        ));
    }
    Ok(())
}

/// Build scrcpy arguments for one app window.
///
/// `virtual_display` should be true on Android 13+ (SDK 33+): scrcpy creates a
/// virtual display and starts `package` in it. On older Android the caller
/// starts the app on the main display first; scrcpy mirrors that display.
pub fn build_args(
    serial: &str,
    package: &str,
    window_title: &str,
    width: u32,
    height: u32,
    dpi: u32,
    virtual_display: bool,
) -> Result<Vec<String>> {
    validate_serial(serial)?;
    if !crate::adb::valid_package_name(package) {
        return Err(PdError::new(
            "invalid_package",
            "That is not a valid Android package name.",
        ));
    }
    let title = validate_window_title(window_title)?;
    validate_display(width, height, dpi)?;

    let mut args = vec![
        "-s".to_string(),
        serial.trim().to_string(),
        "--no-audio".to_string(),
        format!("--window-title={title}"),
    ];
    if virtual_display {
        args.push(format!("--new-display={width}x{height}/{dpi}"));
        args.push(format!("--start-app={package}"));
        args.push("--no-vd-system-decorations".to_string());
    }
    Ok(args)
}

/// Start scrcpy for one app window and return its process id.
///
/// The process is detached from Pocketdroid: Pocketdroid does not wait for it,
/// and closing the scrcpy window only closes that window. `ADB` is set to the
/// adb binary that Pocketdroid uses for this instance.
#[allow(clippy::too_many_arguments)]
pub fn spawn_app_window(
    scrcpy: &Path,
    adb: &Path,
    serial: &str,
    package: &str,
    window_title: &str,
    width: u32,
    height: u32,
    dpi: u32,
    virtual_display: bool,
) -> Result<u32> {
    let args = build_args(
        serial,
        package,
        window_title,
        width,
        height,
        dpi,
        virtual_display,
    )?;
    let mut cmd = Command::new(scrcpy);
    cmd.args(&args)
        .env("ADB", adb)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = crate::process::spawn_isolated(&mut cmd).map_err(|e| {
        PdError::new(
            "scrcpy_error",
            "Pocketdroid could not open the app window with scrcpy.",
        )
        .with_fix(
            "Install scrcpy (version 3 or newer), or set POCKETDROID_SCRCPY to its full path.",
        )
        .with_details(format!("{}: {e}", scrcpy.display()))
    })?;
    Ok(child.id())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pd-scrcpy-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn finds_scrcpy_from_env_exe_dir_and_path() {
        let base = temp_dir("find");
        let env_dir = base.join("env");
        let exe_dir = base.join("exe");
        let path_dir = base.join("path");
        for dir in [&env_dir, &exe_dir, &path_dir] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(scrcpy_filename()), b"fake").unwrap();
        }

        let from_env = find_candidate(Some(&env_dir.join(scrcpy_filename())), &[], &[]);
        assert_eq!(from_env, Some(env_dir.join(scrcpy_filename())));

        let from_exe = find_candidate(None, std::slice::from_ref(&exe_dir), &[path_dir.clone()]);
        assert_eq!(from_exe, Some(exe_dir.join(scrcpy_filename())));

        let from_path = find_candidate(None, &[], &[path_dir.clone()]);
        assert_eq!(from_path, Some(path_dir.join(scrcpy_filename())));

        let missing = base.join("missing");
        assert!(find_candidate(Some(&missing), &[], &[]).is_none());

        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn environment_override_wins() {
        let base = temp_dir("env");
        let fake = base.join(scrcpy_filename());
        std::fs::write(&fake, b"fake").unwrap();
        std::env::set_var("POCKETDROID_SCRCPY", &fake);
        let found = find_scrcpy();
        std::env::remove_var("POCKETDROID_SCRCPY");
        assert_eq!(found, Some(fake));
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn builds_virtual_display_args_for_android_13() {
        let args = build_args(
            "127.0.0.1:5555",
            "org.fdroid.fdroid",
            "F-Droid on Work",
            1280,
            800,
            240,
            true,
        )
        .unwrap();
        assert_eq!(
            args,
            vec![
                "-s".to_string(),
                "127.0.0.1:5555".to_string(),
                "--no-audio".to_string(),
                "--window-title=F-Droid on Work".to_string(),
                "--new-display=1280x800/240".to_string(),
                "--start-app=org.fdroid.fdroid".to_string(),
                "--no-vd-system-decorations".to_string(),
            ]
        );
    }

    #[test]
    fn builds_mirror_args_for_older_android() {
        let args = build_args(
            "127.0.0.1:5555",
            "org.fdroid.fdroid",
            "F-Droid on Work",
            720,
            1560,
            320,
            false,
        )
        .unwrap();
        assert_eq!(
            args,
            vec![
                "-s".to_string(),
                "127.0.0.1:5555".to_string(),
                "--no-audio".to_string(),
                "--window-title=F-Droid on Work".to_string(),
            ]
        );
    }

    #[test]
    fn rejects_bad_package_title_serial_and_display() {
        assert_eq!(
            build_args("127.0.0.1:5555", "bad;rm", "Title", 1280, 800, 240, true)
                .unwrap_err()
                .code,
            "invalid_package"
        );
        assert_eq!(
            build_args(
                "127.0.0.1:5555",
                "org.fdroid.fdroid",
                "two\nlines",
                1280,
                800,
                240,
                true
            )
            .unwrap_err()
            .code,
            "invalid_title"
        );
        assert_eq!(
            build_args("-bad", "org.fdroid.fdroid", "Title", 1280, 800, 240, true)
                .unwrap_err()
                .code,
            "invalid_serial"
        );
        assert_eq!(
            build_args(
                "127.0.0.1:5555",
                "org.fdroid.fdroid",
                "Title",
                0,
                800,
                240,
                true
            )
            .unwrap_err()
            .code,
            "invalid_display"
        );
    }

    #[test]
    fn missing_scrcpy_gives_a_plain_error() {
        let missing = std::env::temp_dir().join(format!("pd-no-scrcpy-{}", uuid::Uuid::new_v4()));
        let err = spawn_app_window(
            &missing,
            Path::new("/usr/bin/adb"),
            "127.0.0.1:5555",
            "org.fdroid.fdroid",
            "F-Droid",
            1280,
            800,
            240,
            true,
        )
        .unwrap_err();
        assert_eq!(err.code, "scrcpy_error");
        assert!(err.fix.unwrap().contains("scrcpy"));
    }

    #[cfg(unix)]
    #[test]
    fn spawn_sets_adb_env_and_passes_args() {
        use std::os::unix::fs::PermissionsExt;

        let base = temp_dir("spawn");
        let out = base.join("out.txt");
        let script = base.join("fake-scrcpy");
        std::fs::write(
            &script,
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$PD_TEST_OUT\"\nprintf 'ADB=%s\\n' \"$ADB\" >> \"$PD_TEST_OUT\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let adb = base.join("adb");
        std::env::set_var("PD_TEST_OUT", &out);
        let pid = spawn_app_window(
            &script,
            &adb,
            "127.0.0.1:5555",
            "org.fdroid.fdroid",
            "F-Droid",
            1280,
            800,
            240,
            true,
        )
        .unwrap();
        std::env::remove_var("PD_TEST_OUT");
        assert!(pid > 0);
        for _ in 0..100 {
            if out.is_file() && std::fs::read_to_string(&out).unwrap().ends_with('\n') {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("--new-display=1280x800/240"));
        assert!(text.contains("--start-app=org.fdroid.fdroid"));
        assert!(text.contains("--window-title=F-Droid"));
        assert!(text.contains(&format!("ADB={}", adb.display())));
        std::fs::remove_dir_all(&base).ok();
    }
}
