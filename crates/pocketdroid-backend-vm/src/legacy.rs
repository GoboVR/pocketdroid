// SPDX-License-Identifier: GPL-3.0-or-later
//! Automatic installer for old Android-x86 ISOs (D-035).
//!
//! The legacy BIOS installer is a text dialog UI. This module presses the same keys a person
//! would press: boot menu -> Installation -> Create/Modify partitions -> (GPT no on 4.4+) -> one
//! primary, bootable partition -> first real filesystem (ext3/ext4) -> GRUB -> (EFI GRUB skip) ->
//! (read-write system). It then waits until the installer shows the final "Congratulations"
//! dialog and the disk is written.
//!
//! Installer menus differ between releases, so `Flow` maps each version to its real screens. The
//! Android-x86 1.6 to 9.0 and CM-x86 14.1 flows are tested on the DELL (see docs/STATUS.md). Any
//! other old image can be installed by hand in the window when this flow does not match.

use crate::presetup::Screen;
use crate::qmp::Qmp;
use pocketdroid_core::backend::{ProgressEvent, ProgressSink};
use pocketdroid_core::error::Result;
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

/// A short question dialog (GRUB, EFI GRUB, read-write). The formatting progress dialog also has a
/// blue frame and a grey center, but it is 70 columns wide; question dialogs are 61 columns or
/// fewer, so their grey span on the middle row is under 80% of the screen width.
fn question_dialog(s: &Screen) -> bool {
    if !blue_frame(s) || !gray_dialog(s) {
        return false;
    }
    let y = s.height / 2;
    let mut min = s.width;
    let mut max = 0u32;
    for x in 0..s.width {
        if is_gray(s.pixel(x, y)) {
            min = min.min(x);
            max = max.max(x);
        }
    }
    max > min && (max - min + 1) * 5 < s.width * 4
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

/// Screens that differ between installer releases (taken from their `scripts/1-install`).
struct Flow {
    /// Newer installers list the empty `/dev/sda` first, so the cursor must move down to
    /// "Create/Modify partitions". Older busybox fdisk lists only partitions, so "Create/Modify
    /// partitions" is already selected.
    choose_down: bool,
    gpt_question: bool,
    format_default_yes: bool,
    efi_question: bool,
    read_write_question: bool,
    read_write_default_yes: bool,
    grub_default_yes: bool,
}

fn flow_for(version_id: &str) -> Flow {
    match version_id {
        // 1.6: no GPT, no EFI, GRUB is Yes by default, no read-write question.
        "android-x86-1.6" => Flow {
            choose_down: false,
            gpt_question: false,
            format_default_yes: true,
            efi_question: false,
            read_write_question: false,
            read_write_default_yes: false,
            grub_default_yes: true,
        },
        // 2.2, 3.2, 4.0: no GPT, GRUB is Yes by default, read-write is No by default.
        "android-x86-2.2" | "android-x86-3.2" | "android-x86-4.0" => Flow {
            choose_down: false,
            gpt_question: false,
            format_default_yes: true,
            efi_question: false,
            read_write_question: true,
            read_write_default_yes: false,
            grub_default_yes: true,
        },
        // 4.3: no GPT, GRUB is No by default, read-write is Yes by default.
        "android-x86-4.3" => Flow {
            choose_down: false,
            gpt_question: false,
            format_default_yes: true,
            efi_question: false,
            read_write_question: true,
            read_write_default_yes: true,
            grub_default_yes: false,
        },
        // 6.0-r3: old partition list (Create/Modify is first), but a GPT question. SeaBIOS has no
        // EFI, so it asks GRUB (No by default) and then read-write (No by default).
        "android-x86-6.0" => Flow {
            choose_down: false,
            gpt_question: true,
            format_default_yes: false,
            efi_question: false,
            read_write_question: true,
            read_write_default_yes: false,
            grub_default_yes: false,
        },
        // 4.4, 5.1, 8.1, 9.0, CM-x86 14.1: newer partition list, GPT question, EFI GRUB question,
        // GRUB is No by default.
        _ => Flow {
            choose_down: true,
            gpt_question: true,
            format_default_yes: false,
            efi_question: true,
            read_write_question: true,
            read_write_default_yes: true,
            grub_default_yes: false,
        },
    }
}

/// Run the Android-x86 installer on the booted ISO until it reports success.
/// Returns `Ok(false)` when the screens did not appear as expected within the time limit.
pub fn auto_install(
    qmp: &mut Qmp,
    disk: &Path,
    shot: &Path,
    version_id: &str,
    progress: ProgressSink,
) -> Result<bool> {
    let flow = flow_for(version_id);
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

    // Go to "Create/Modify partitions" and open it.
    if flow.choose_down {
        key(qmp, "down")?;
    }
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(2000));
    if flow.gpt_question {
        // "Do you want to use GPT?" -> No (default).
        key(qmp, "ret")?;
    }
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
    // "Choose filesystem": Do not format -> first real filesystem (ext3/ext4).
    key(qmp, "down")?;
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(2500));
    // "Are you sure to format sda1?" Newer 4.4+ have No selected (left -> Yes); older
    // 1.6-4.3 have Yes selected.
    if !flow.format_default_yes {
        key(qmp, "left")?;
    }
    key(qmp, "ret")?;
    // Formatting takes a few seconds, longer on bigger disks. Wait for the GRUB question dialog,
    // not the wide formatting progress bar.
    std::thread::sleep(Duration::from_millis(2000));
    if !wait_until(qmp, shot, Duration::from_secs(90), question_dialog) {
        return Ok(false);
    }
    std::thread::sleep(Duration::from_millis(500));
    // "Do you want to install boot loader GRUB?" Older 1.6-4.0 have Yes selected; newer have
    // Skip selected, so left switches to Yes.
    if !flow.grub_default_yes {
        key(qmp, "left")?;
    }
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(2500));
    if flow.efi_question {
        // "Do you want to install EFI GRUB?" -> Skip (default).
        key(qmp, "ret")?;
        std::thread::sleep(Duration::from_millis(2500));
    }
    if flow.read_write_question {
        // "Install /system as read-write?" -> Yes starts the copy.
        if !flow.read_write_default_yes {
            key(qmp, "left")?;
        }
        key(qmp, "ret")?;
    }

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
    Ok(false)
}
