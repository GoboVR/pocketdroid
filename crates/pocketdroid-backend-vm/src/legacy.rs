// SPDX-License-Identifier: GPL-3.0-or-later
//! Automatic installer for old Android-x86 ISOs (D-035).
//!
//! The legacy BIOS installer is a text dialog UI. This module presses the same keys a person
//! would press: boot menu -> Installation -> Create/Modify partitions -> MBR -> one primary,
//! bootable partition -> first real filesystem (ext3 on 4.4, ext4 on 9.0) -> GRUB -> skip EFI
//! GRUB -> read-write system. It then waits until the installer shows the final "Congratulations"
//! dialog and the disk is written.
//!
//! The Android-x86 4.4-r5 and 9.0-r2 flows are tested on the DELL (see docs/STATUS.md). Other old
//! images can be installed by hand in the window when this flow does not match.

use crate::presetup::Screen;
use crate::qmp::Qmp;
use pocketdroid_core::backend::{ProgressEvent, ProgressSink};
use pocketdroid_core::error::{PdError, Result};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

fn capture(qmp: &mut Qmp, path: &Path) -> Option<Screen> {
    qmp.screendump_ppm(path).ok()?;
    let bytes = fs::read(path).ok()?;
    Screen::parse_ppm(&bytes).ok()
}

fn mostly_black(s: &Screen) -> bool {
    let mut lit = 0u32;
    let mut total = 0u32;
    let step = 16.max(s.width / 40);
    for y in (0..s.height).step_by(step as usize) {
        for x in (0..s.width).step_by(step as usize) {
            let p = s.pixel(x, y);
            if p.0 as u32 + p.1 as u32 + p.2 as u32 > 90 {
                lit += 1;
            }
            total += 1;
        }
    }
    total > 0 && lit * 20 < total
}

/// The Android-x86 installer dialogs use a deep blue background. Some dialogs (for example the
/// newer "Choose Partition" screen) reach the left edge, so check the top-left corner instead of
/// the middle of the left edge. The boot menu has a lighter blue there and does not match.
fn blue_frame(s: &Screen) -> bool {
    let (r, g, b) = s.pixel(3, 3);
    r < 20 && g < 20 && b > 120
}

fn is_gray(p: (u8, u8, u8)) -> bool {
    let max = p.0.max(p.1).max(p.2) as i32;
    let min = p.0.min(p.1).min(p.2) as i32;
    max >= 120 && max <= 220 && max - min < 30
}

fn gray_dialog(s: &Screen) -> bool {
    is_gray(s.pixel(s.width / 2, s.height / 2))
}

/// The "Congratulations!" dialog is taller than the question dialogs: its grey box starts in the
/// top quarter of the screen, while GRUB/EFI/read-write/format questions start below it.
fn congrats(s: &Screen) -> bool {
    blue_frame(s) && gray_dialog(s) && is_gray(s.pixel(s.width / 2, s.height / 4))
}

fn key(q: &mut Qmp, code: &str) -> Result<()> {
    q.send_key(code)?;
    std::thread::sleep(Duration::from_millis(400));
    Ok(())
}

fn combo(q: &mut Qmp, codes: &[&str]) -> Result<()> {
    q.send_keys(codes)?;
    std::thread::sleep(Duration::from_millis(400));
    Ok(())
}

fn wait_until<F: FnMut(&Screen) -> bool>(
    q: &mut Qmp,
    shot: &Path,
    timeout: Duration,
    mut check: F,
) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if let Some(s) = capture(q, shot) {
            if check(&s) {
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

fn screen_sig(s: &Screen) -> u64 {
    let mut h: u64 = 1469598103934665603;
    let step = 16.max(s.width / 32);
    for y in (0..s.height).step_by(step as usize) {
        for x in (0..s.width).step_by(step as usize) {
            let p = s.pixel(x, y);
            for b in [p.0, p.1, p.2] {
                h ^= b as u64;
                h = h.wrapping_mul(1099511628211);
            }
        }
    }
    h
}

/// Run the Android-x86 installer on the booted ISO until it reports success.
/// Returns `Ok(false)` when the screens did not appear as expected within the time limit.
pub fn auto_install(
    qmp: &mut Qmp,
    disk: &Path,
    shot: &Path,
    progress: ProgressSink,
) -> Result<bool> {
    progress(ProgressEvent::Step(
        "Booting the Android-x86 installer (legacy BIOS)…".into(),
    ));

    // 1. Wait for the graphical boot menu, then use the menu hotkey for "Installation".
    // The menu layout differs between versions (4.4 has a VESA entry, 9.0 has Advanced options),
    // but every release marks the Installation entry with the hotkey ^I.
    if !wait_until(qmp, shot, Duration::from_secs(45), |s| !mostly_black(s)) {
        return Ok(false);
    }
    // SeaBIOS screens are also non-black. Give the menu time to appear and become interactive.
    std::thread::sleep(Duration::from_millis(4000));
    key(qmp, "i")?;
    key(qmp, "ret")?;

    // 2. Wait for the blue installer dialog ("Choose Partition").
    if !wait_until(qmp, shot, Duration::from_secs(90), blue_frame) {
        return Ok(false);
    }
    std::thread::sleep(Duration::from_millis(1500));
    progress(ProgressEvent::Step("Partitioning the Android disk…".into()));

    // sda is selected: go to "Create/Modify partitions" and open it.
    key(qmp, "down")?;
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(2000));
    // "Do you want to use GPT?" -> No (default).
    key(qmp, "ret")?;
    // Wait for cfdisk (black text screen).
    if !wait_until(qmp, shot, Duration::from_secs(30), |s| !blue_frame(s)) {
        return Ok(false);
    }
    std::thread::sleep(Duration::from_millis(1000));

    // cfdisk: New -> Primary -> full size -> Bootable -> Write -> yes -> Quit.
    key(qmp, "n")?;
    key(qmp, "ret")?;
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(500));
    key(qmp, "b")?;
    combo(qmp, &["shift", "w"])?;
    std::thread::sleep(Duration::from_millis(600));
    key(qmp, "y")?;
    key(qmp, "e")?;
    key(qmp, "s")?;
    key(qmp, "ret")?;
    // Writing the partition table takes longer on newer ISOs. If "q" arrives while cfdisk is
    // still writing, it is lost; send it again when the blue Choose Partition screen is late.
    std::thread::sleep(Duration::from_millis(5000));
    key(qmp, "q")?;
    if !wait_until(qmp, shot, Duration::from_secs(8), blue_frame) {
        key(qmp, "q")?;
        if !wait_until(qmp, shot, Duration::from_secs(30), blue_frame) {
            return Ok(false);
        }
    }

    // 3. Back at "Choose Partition" with sda1 selected.
    std::thread::sleep(Duration::from_millis(1000));
    key(qmp, "ret")?; // OK on sda1.
    std::thread::sleep(Duration::from_millis(2500));

    progress(ProgressEvent::Step(
        "Formatting and installing Android-x86…".into(),
    ));
    // "Choose filesystem": Do not format -> first real filesystem (ext3 on 4.4, ext4 on 9.0).
    key(qmp, "down")?;
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(2500));
    // "Are you sure to format sda1?" -> No is selected; left -> Yes.
    key(qmp, "left")?;
    key(qmp, "ret")?;
    // Formatting takes a few seconds, longer on bigger disks. Wait for the GRUB question dialog.
    std::thread::sleep(Duration::from_millis(4000));
    if !wait_until(qmp, shot, Duration::from_secs(60), |s| {
        blue_frame(s) && gray_dialog(s)
    }) {
        return Ok(false);
    }
    std::thread::sleep(Duration::from_millis(500));
    // "Do you want to install boot loader GRUB?" -> Skip is selected; left -> Yes.
    key(qmp, "left")?;
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(2500));
    // "Do you want to install EFI GRUB?" -> Skip (default).
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(2500));
    // "Install /system as read-write?" -> Yes (default) starts the copy.
    key(qmp, "ret")?;

    // 4. Wait for the final "Congratulations" dialog with a written disk. The installing progress
    // dialog has a blue frame and grey box too, so check the taller dialog box and require the
    // screen and disk to stay unchanged for several seconds.
    let start = Instant::now();
    let mut last: Option<(u64, u64, Instant)> = None;
    while start.elapsed() < Duration::from_secs(300) {
        let disk_bytes = fs::metadata(disk).map(|m| m.len()).unwrap_or(0);
        if disk_bytes > 50 * 1024 * 1024 {
            if let Some(s) = capture(qmp, shot) {
                if congrats(&s) {
                    let sig = screen_sig(&s);
                    match last {
                        Some((d, h, when))
                            if d == disk_bytes
                                && h == sig
                                && when.elapsed() >= Duration::from_secs(3) =>
                        {
                            std::thread::sleep(Duration::from_millis(500));
                            return Ok(true);
                        }
                        Some((d, h, when)) if d == disk_bytes && h == sig => {
                            let _ = when;
                        }
                        _ => last = Some((disk_bytes, sig, Instant::now())),
                    }
                } else {
                    last = None;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = PdError::new(
        "vm_error",
        "The old Android installer did not finish in time.",
    );
    Ok(false)
}
