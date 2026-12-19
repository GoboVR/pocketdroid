// SPDX-License-Identifier: GPL-3.0-or-later
//! Install QEMU and the UEFI firmware with the system's own installer.
//!
//! Used by `pocketdroid install-qemu` and the installers. No download is done here: on Linux the
//! distribution package manager installs the full desktop QEMU (the split packages often miss the
//! display modules Pocketdroid needs), on Windows winget installs the official QEMU build, and on
//! macOS Homebrew does it. The user sees the exact command and is asked for a password by the
//! system tool, never by Pocketdroid.

use crate::error::{PdError, Result};
use std::path::PathBuf;
use std::process::Command;

/// One command that installs QEMU through the system's package tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallStep {
    pub program: String,
    pub args: Vec<String>,
}

impl InstallStep {
    pub fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
        }
    }

    /// The command as plain text for showing to the user and copying into a terminal.
    pub fn display(&self) -> String {
        let mut parts = vec![shell_quote(&self.program)];
        parts.extend(self.args.iter().map(|a| shell_quote(a)));
        parts.join(" ")
    }
}

fn shell_quote(s: &str) -> String {
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | '=' | '+' | ','));
    if plain {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

fn exe_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Find a program in PATH.
pub fn find_program(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    let name = exe_name(name);
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(&name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Pick the Linux package manager from the tools that are available (order is fixed).
pub fn linux_package_manager_from(available: &[String]) -> Option<&'static str> {
    for wanted in ["pacman", "apt-get", "dnf", "zypper"] {
        if available.iter().any(|a| a.eq_ignore_ascii_case(wanted)) {
            return Some(wanted);
        }
    }
    None
}

pub fn detect_linux_package_manager() -> Option<&'static str> {
    let available: Vec<String> = ["pacman", "apt-get", "dnf", "zypper"]
        .into_iter()
        .filter(|n| find_program(n).is_some())
        .map(|s| s.to_string())
        .collect();
    linux_package_manager_from(&available)
}

/// Program and arguments each Linux package manager needs for QEMU with its desktop modules and OVMF.
pub fn linux_qemu_packages(pm: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match pm {
        "pacman" => (
            "pacman",
            &["-S", "--needed", "--noconfirm", "qemu-desktop", "edk2-ovmf"],
        ),
        "apt-get" => (
            "apt-get",
            &["install", "-y", "qemu-system-x86", "qemu-utils", "ovmf"],
        ),
        "dnf" => (
            "dnf",
            &["install", "-y", "qemu-kvm", "qemu-ui-sdl", "qemu-img", "edk2-ovmf"],
        ),
        "zypper" => (
            "zypper",
            &["--non-interactive", "install", "qemu-x86", "qemu-tools", "ovmf"],
        ),
        _ => return None,
    })
}

/// Build the Linux install command. Adds `sudo` or `pkexec` when Pocketdroid is not run as root.
pub fn linux_qemu_step(pm: &str, is_root: bool, escalate: Option<&str>) -> Option<InstallStep> {
    let (program, args) = linux_qemu_packages(pm)?;
    let mut step = InstallStep {
        program: program.to_string(),
        args: args.iter().map(|a| a.to_string()).collect(),
    };
    if !is_root {
        let esc = escalate.unwrap_or("sudo");
        let mut full = vec![step.program];
        full.append(&mut step.args);
        step = InstallStep {
            program: esc.to_string(),
            args: full,
        };
    }
    Some(step)
}

/// Which program asks for admin rights on a Linux terminal-less run.
pub fn linux_escalation() -> &'static str {
    use std::io::IsTerminal;
    if std::io::stdin().is_terminal() {
        "sudo"
    } else if (std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some())
        && find_program("pkexec").is_some()
    {
        "pkexec"
    } else {
        "sudo"
    }
}

#[cfg(unix)]
fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// The install command for this PC, or a plain error with manual steps.
pub fn qemu_install_step() -> Result<InstallStep> {
    #[cfg(target_os = "windows")]
    {
        if find_program("winget").is_some() {
            return Ok(InstallStep::new(
                "winget",
                &[
                    "install",
                    "--id",
                    "SoftwareFreedomConservancy.QEMU",
                    "-e",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                ],
            ));
        }
        Err(PdError::new(
            "qemu_install",
            "Pocketdroid could not find winget to install QEMU.",
        )
        .with_fix("Install QEMU for Windows from https://www.qemu.org/download/#windows with the desktop (GTK) parts, then run `pocketdroid doctor` again."))
    }
    #[cfg(target_os = "macos")]
    {
        if find_program("brew").is_some() {
            return Ok(InstallStep::new("brew", &["install", "qemu"]));
        }
        Err(PdError::new(
            "qemu_install",
            "Pocketdroid could not find Homebrew to install QEMU.",
        )
        .with_fix("Install QEMU with Homebrew (https://brew.sh), then run `pocketdroid doctor` again."))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let Some(pm) = detect_linux_package_manager() else {
            return Err(PdError::new(
                "qemu_install",
                "Pocketdroid does not know how to install QEMU on this Linux system.",
            )
            .with_fix("Install QEMU with its desktop modules and OVMF with your package manager, then run `pocketdroid doctor` again."));
        };
        let escalation = if is_root() { None } else { Some(linux_escalation()) };
        linux_qemu_step(pm, is_root(), escalation).ok_or_else(|| {
            PdError::new(
                "qemu_install",
                format!("Pocketdroid has no install command for the package manager {pm}."),
            )
            .with_fix("Install QEMU with its desktop modules and OVMF with your package manager, then run `pocketdroid doctor` again.")
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err(PdError::new(
            "qemu_install",
            "Pocketdroid does not know how to install QEMU on this system.",
        )
        .with_fix("Install QEMU with its desktop modules and OVMF, then run `pocketdroid doctor` again."))
    }
}

/// Run the install command. `show_output` lets terminal output pass through; when false (JSON mode)
/// the output is captured so it cannot mix with the JSON answer.
pub fn run_install_step(step: &InstallStep, show_output: bool) -> Result<()> {
    let mut cmd = Command::new(&step.program);
    cmd.args(&step.args);
    if show_output {
        let status = cmd.status().map_err(|e| {
            PdError::new(
                "qemu_install",
                "Pocketdroid could not start the package installer.",
            )
            .with_fix(format!("Run it yourself: {}", step.display()))
            .with_details(e.to_string())
        })?;
        if status.success() {
            return Ok(());
        }
        return Err(PdError::new(
            "qemu_install",
            format!("The package installer stopped with an error ({status})."),
        )
        .with_fix(format!("Run it yourself and read its messages: {}", step.display())));
    }
    let out = cmd.output().map_err(|e| {
        PdError::new(
            "qemu_install",
            "Pocketdroid could not start the package installer.",
        )
        .with_fix(format!("Run it yourself: {}", step.display()))
        .with_details(e.to_string())
    })?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let tail: String = stderr.lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    Err(PdError::new(
        "qemu_install",
        format!("The package installer stopped with an error ({}).", out.status),
    )
    .with_fix(format!("Run it yourself and read its messages: {}", step.display()))
    .with_details(tail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_steps_add_the_right_packages_and_escalation() {
        let pacman = linux_qemu_step("pacman", false, None).unwrap();
        assert_eq!(
            pacman.display(),
            "sudo pacman -S --needed --noconfirm qemu-desktop edk2-ovmf"
        );
        let root = linux_qemu_step("pacman", true, None).unwrap();
        assert_eq!(
            root.display(),
            "pacman -S --needed --noconfirm qemu-desktop edk2-ovmf"
        );
        let graphical = linux_qemu_step("apt-get", false, Some("pkexec")).unwrap();
        assert_eq!(
            graphical.display(),
            "pkexec apt-get install -y qemu-system-x86 qemu-utils ovmf"
        );
        let dnf = linux_qemu_step("dnf", true, None).unwrap();
        assert!(dnf.display().contains("qemu-ui-sdl"));
        let zypper = linux_qemu_step("zypper", true, None).unwrap();
        assert!(zypper.display().contains("ovmf"));
        assert!(linux_qemu_packages("unknown").is_none());
        assert!(linux_qemu_step("unknown", true, None).is_none());
    }

    #[test]
    fn package_manager_detection_has_a_fixed_order() {
        let both = vec!["apt-get".to_string(), "pacman".to_string()];
        assert_eq!(linux_package_manager_from(&both), Some("pacman"));
        let apt = vec!["apt-get".to_string(), "dnf".to_string()];
        assert_eq!(linux_package_manager_from(&apt), Some("apt-get"));
        let none: Vec<String> = Vec::new();
        assert_eq!(linux_package_manager_from(&none), None);
    }

    #[test]
    fn display_quotes_unsafe_arguments() {
        let step = InstallStep::new("tool", &["plain", "two words", "it's"]);
        assert_eq!(step.display(), "tool plain 'two words' 'it'\\''s'");
    }
}
