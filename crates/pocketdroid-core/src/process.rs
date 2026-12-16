// SPDX-License-Identifier: GPL-3.0-or-later
//! Process helpers that only ever touch processes Pocketdroid started itself.

use crate::error::{PdError, Result};

/// True when `pid` is alive and its command line contains our instance marker.
/// This stops Pocketdroid from ever signalling a process it did not start.
pub fn is_our_process(pid: u32, marker: &str) -> bool {
    if pid == 0 || !process_alive(pid) {
        return false;
    }
    match process_cmdline(pid) {
        Some(cmd) => cmd.contains("qemu-system") && cmd.contains(marker),
        None => false,
    }
}

pub fn process_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new(&format!("/proc/{pid}")).is_dir()
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        // kill(pid, 0) checks existence without sending a signal.
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    }
    #[cfg(windows)]
    {
        use std::process::{Command, Stdio};
        let out = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()),
            Err(_) => false,
        }
    }
}

pub fn process_cmdline(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        let text = String::from_utf8_lossy(&raw).replace('\0', " ");
        Some(text)
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let out = std::process::Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "command="])
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    }
    #[cfg(windows)]
    {
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-CimInstance Win32_Process -Filter \"ProcessId={pid}\").CommandLine"),
            ])
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    }
}

/// Send SIGTERM, only if the process is ours.
pub fn terminate_ours(pid: u32, marker: &str) -> Result<()> {
    if !is_our_process(pid, marker) {
        return Err(PdError::new(
            "process_not_ours",
            "Pocketdroid did not stop this process because it was not started by Pocketdroid.",
        ));
    }
    #[cfg(unix)]
    {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let status = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T"])
            .status()
            .map_err(|e| {
                PdError::new("vm_error", "Pocketdroid could not stop the virtual machine.")
                    .with_details(e.to_string())
            })?;
        if status.success() {
            Ok(())
        } else {
            Err(PdError::new("vm_error", "Pocketdroid could not stop the virtual machine."))
        }
    }
}

/// Send SIGKILL, only if the process is ours.
pub fn kill_ours(pid: u32, marker: &str) -> Result<()> {
    if !is_our_process(pid, marker) {
        return Err(PdError::new(
            "process_not_ours",
            "Pocketdroid did not stop this process because it was not started by Pocketdroid.",
        ));
    }
    #[cfg(unix)]
    {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGKILL);
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let status = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .status()
            .map_err(|e| {
                PdError::new("vm_error", "Pocketdroid could not stop the virtual machine.")
                    .with_details(e.to_string())
            })?;
        if status.success() {
            Ok(())
        } else {
            Err(PdError::new("vm_error", "Pocketdroid could not stop the virtual machine."))
        }
    }
}
