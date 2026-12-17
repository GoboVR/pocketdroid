// SPDX-License-Identifier: GPL-3.0-or-later
//! Process helpers that only ever touch processes Pocketdroid started itself.

use crate::error::{PdError, Result};

/// Start a child process without letting it inherit our own standard handles on Windows.
///
/// Windows `CreateProcess` passes every inheritable handle. A long-lived child (such as the adb
/// server or QEMU) can then keep the caller's output pipe open, so a piped command like
/// `pocketdroid status | Out-String` never sees the end of the output. Clearing the inherit flag
/// for the moment of the spawn stops that. `Command` still gives the child the standard handles
/// it asked for.
pub fn spawn_isolated(cmd: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(n_std_handle: u32) -> *mut std::ffi::c_void;
            fn GetHandleInformation(h: *mut std::ffi::c_void, flags: *mut u32) -> i32;
            fn SetHandleInformation(h: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
        }
        const HANDLE_FLAG_INHERIT: u32 = 1;
        let std_ids: [u32; 3] = [(-10i32) as u32, (-11i32) as u32, (-12i32) as u32];
        let mut saved: Vec<(*mut std::ffi::c_void, u32)> = Vec::new();
        for id in std_ids {
            let h = unsafe { GetStdHandle(id) };
            if h.is_null() || h == (-1isize as *mut std::ffi::c_void) {
                continue;
            }
            let mut flags = 0u32;
            if unsafe { GetHandleInformation(h, &mut flags) } != 0 && flags & HANDLE_FLAG_INHERIT != 0 {
                unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0) };
                saved.push((h, flags));
            }
        }
        let res = cmd.spawn();
        for (h, flags) in saved {
            unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, flags & HANDLE_FLAG_INHERIT) };
        }
        res
    }
    #[cfg(not(windows))]
    {
        cmd.spawn()
    }
}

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
        let out = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T"])
            .output()
            .map_err(|e| {
                PdError::new("vm_error", "Pocketdroid could not stop the virtual machine.")
                    .with_details(e.to_string())
            })?;
        if out.status.success() {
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
        let out = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output()
            .map_err(|e| {
                PdError::new("vm_error", "Pocketdroid could not stop the virtual machine.")
                    .with_details(e.to_string())
            })?;
        if out.status.success() {
            Ok(())
        } else {
            Err(PdError::new("vm_error", "Pocketdroid could not stop the virtual machine."))
        }
    }
}
