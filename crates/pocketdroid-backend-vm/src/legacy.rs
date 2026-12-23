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
//! Android-x86 1.6 to 9.0, CM-x86 14.1 and Bliss OS 14 to 16 flows are tested on the DELL (see
//! docs/STATUS.md). Any other old image can be installed by hand in the window when this flow does
//! not match.

use crate::presetup::Screen;
use crate::qmp::Qmp;
use pocketdroid_core::backend::{ProgressEvent, ProgressSink};
use pocketdroid_core::error::Result;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

fn capture_on(qmp: &mut Qmp, path: &Path, device: Option<&str>) -> Option<Screen> {
    qmp.screendump_ppm_device(path, device).ok()?;
    let bytes = fs::read(path).ok()?;
    Screen::parse_ppm(&bytes).ok()
}

/// Count lit and total pixels in a sparse sample of the screen.
fn sampled_lit(s: &Screen) -> (u32, u32) {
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
    (lit, total)
}

/// Bliss OS VMs have two GPUs: `-vga std` (SeaBIOS, GRUB, installer text console) and
/// `virtio-gpu-pci,id=gpu0` (Android graphics). The default QMP screendump is black while Android
/// draws on gpu0, so capture the screen and the gpu0 screen and keep the one with more light.
fn capture_bliss(qmp: &mut Qmp, path: &Path) -> Option<Screen> {
    let a = capture_on(qmp, path, None);
    let gpu_path = path.with_file_name(format!(
        "{}-gpu0.ppm",
        path.file_stem().and_then(|s| s.to_str()).unwrap_or("shot")
    ));
    let b = capture_on(qmp, &gpu_path, Some("gpu0"));
    let _ = fs::remove_file(&gpu_path);
    match (a, b) {
        (Some(a), Some(b)) if sampled_lit(&b).0 > sampled_lit(&a).0 => Some(b),
        (Some(a), _) => Some(a),
        (None, b) => b,
    }
}

fn capture(qmp: &mut Qmp, path: &Path, bliss: bool) -> Option<Screen> {
    if bliss {
        capture_bliss(qmp, path)
    } else {
        capture_on(qmp, path, None)
    }
}

fn mostly_black(s: &Screen) -> bool {
    let (lit, total) = sampled_lit(s);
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

/// A grey dialog box on the middle row that is narrower than 80% of the screen. List screens fill
/// the screen width, and the formatting progress screen has no grey box (question dialogs are 61
/// columns or fewer; the 70-column progress dialog is excluded by the width check).
fn narrow_gray_box(s: &Screen) -> bool {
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

/// A short question dialog (GRUB, EFI GRUB, read-write). The formatting progress dialog also has a
/// blue frame and a grey center, but it is 70 columns wide.
fn question_dialog(s: &Screen) -> bool {
    blue_frame(s) && gray_dialog(s) && narrow_gray_box(s)
}

/// Bliss OS dialogs (drive name, format confirm, OTA, GRUB2) are narrow grey boxes on the blue
/// screen. Some have text on the middle row, so do not require a grey centre pixel.
fn bliss_dialog(s: &Screen) -> bool {
    blue_frame(s) && narrow_gray_box(s)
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
    bliss: bool,
    timeout: Duration,
    mut check: F,
) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if let Some(s) = capture(q, shot, bliss) {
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
    /// Bliss OS has its own boot menu and installer screens (D-046).
    bliss: bool,
}

/// Name of the boot menu shown to the user for a legacy ISO.
pub fn menu_name(version_id: &str) -> &'static str {
    if version_id.starts_with("bliss-") {
        "BlissOS"
    } else if version_id.starts_with("lineage-tv-") {
        "LineageOS TV"
    } else {
        "Android-x86"
    }
}

fn flow_for(version_id: &str) -> Flow {
    if version_id.starts_with("bliss-") {
        return Flow {
            choose_down: false,
            gpt_question: false,
            format_default_yes: false,
            efi_question: false,
            read_write_question: false,
            read_write_default_yes: false,
            grub_default_yes: false,
            bliss: true,
        };
    }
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
            bliss: false,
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
            bliss: false,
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
            bliss: false,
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
            bliss: false,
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
            bliss: false,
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
    let bliss = flow.bliss;
    let product = if bliss { "BlissOS" } else { "Android-x86" };
    progress(ProgressEvent::Step(format!(
        "Booting the {product} installer (legacy BIOS)…"
    )));

    // 1. Wait for the graphical boot menu, then select "Installation".
    // Android-x86 marks the Installation entry with the hotkey ^I. Bliss OS has no hotkey:
    // Installation is the fourth entry (below Live CD, PC-Mode and PC-Mode w/ FFMPEG).
    if !wait_until(qmp, shot, bliss, Duration::from_secs(45), |s| !mostly_black(s)) {
        return Ok(false);
    }
    // SeaBIOS screens are also non-black. Give the menu time to appear and become interactive.
    std::thread::sleep(Duration::from_millis(4000));
    if bliss {
        for _ in 0..3 {
            key(qmp, "down")?;
        }
    } else {
        key(qmp, "i")?;
    }
    key(qmp, "ret")?;

    // 2. Wait for the blue installer dialog ("Choose Partition").
    if !wait_until(qmp, shot, bliss, Duration::from_secs(90), blue_frame) {
        return Ok(false);
    }
    std::thread::sleep(Duration::from_millis(1500));
    progress(ProgressEvent::Step(format!("Partitioning the {product} disk…")));

    if bliss {
        // Bliss OS: the cursor starts on "Restart the installer"; hotkey `c` opens
        // "Create/Modify partitions". Then "switch to gdisk?" -> No (default), and cfdisk asks
        // for the label type with gpt first: choose dos (MBR) for SeaBIOS.
        key(qmp, "c")?;
        key(qmp, "ret")?;
        std::thread::sleep(Duration::from_millis(2000));
        key(qmp, "ret")?;
        std::thread::sleep(Duration::from_millis(1500));
        key(qmp, "down")?;
        key(qmp, "ret")?;
        std::thread::sleep(Duration::from_millis(2000));
    } else {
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
    }
    // Wait for cfdisk (black text screen).
    if !wait_until(qmp, shot, bliss, Duration::from_secs(30), |s| !blue_frame(s)) {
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
    if !wait_until(qmp, shot, bliss, Duration::from_secs(8), blue_frame) {
        key(qmp, "q")?;
        if !wait_until(qmp, shot, bliss, Duration::from_secs(30), blue_frame) {
            return Ok(false);
        }
    }
    if bliss {
        // After cfdisk Bliss shows a "Please Wait - Restarting the installer" dialog. Dismiss
        // it with Enter and wait for the full-width "Choose Partition" list with sda1.
        for _ in 0..3 {
            if let Some(s) = capture(qmp, shot, bliss) {
                if blue_frame(&s) && !bliss_dialog(&s) {
                    break;
                }
            }
            key(qmp, "ret")?;
            std::thread::sleep(Duration::from_millis(2000));
        }
        if !wait_until(qmp, shot, bliss, Duration::from_secs(30), |s| {
            blue_frame(s) && !bliss_dialog(s)
        }) {
            return Ok(false);
        }
    }

    // 3. Back at "Choose Partition" with sda1 selected.
    std::thread::sleep(Duration::from_millis(if bliss { 1500 } else { 1000 }));
    let before = if bliss {
        capture(qmp, shot, bliss).map(|s| screen_sig(&s))
    } else {
        None
    };
    key(qmp, "ret")?; // OK on sda1.
    if bliss {
        // Wait for the "Choose filesystem" screen to appear before sending keys; if Down is
        // sent during the transition it is lost and Enter picks "Do not re-format".
        if !wait_until(qmp, shot, bliss, Duration::from_secs(15), |s| {
            blue_frame(s) && Some(screen_sig(s)) != before
        }) {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(1000));
    } else {
        std::thread::sleep(Duration::from_millis(2500));
    }

    progress(ProgressEvent::Step(format!(
        "Formatting and installing {product}…"
    )));
    // "Choose filesystem": Do not format -> first real filesystem (ext3/ext4).
    key(qmp, "down")?;
    key(qmp, "ret")?;
    std::thread::sleep(Duration::from_millis(if bliss { 3000 } else { 2500 }));
    if bliss {
        // All Bliss versions ask "Would you like to customize the formatted drive name?"
        // before the format confirmation (default BlissOS/BlissOS_, Enter skips).
        if !wait_until(qmp, shot, bliss, Duration::from_secs(30), bliss_dialog) {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(500));
        key(qmp, "ret")?;
        std::thread::sleep(Duration::from_millis(2500));
        // "Are you sure to format sda1?" -> No selected, left + Enter for Yes.
        if !wait_until(qmp, shot, bliss, Duration::from_secs(30), bliss_dialog) {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(500));
        key(qmp, "left")?;
        key(qmp, "ret")?;
        std::thread::sleep(Duration::from_millis(2500));
        // Formatting takes a few seconds. Wait for the OTA question, not the progress screen.
        if !wait_until(qmp, shot, bliss, Duration::from_secs(90), bliss_dialog) {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(500));
        // "prepare for OTA update? This operation will double the system size!" -> No
        // (default Yes, so right + Enter).
        key(qmp, "right")?;
        key(qmp, "ret")?;
        std::thread::sleep(Duration::from_millis(2500));
        // "install Grub2 bootloader?" -> Yes (default Skip, so left + Enter).
        key(qmp, "left")?;
        key(qmp, "ret")?;
        std::thread::sleep(Duration::from_millis(2500));
    } else {
        // "Are you sure to format sda1?" Newer 4.4+ have No selected (left -> Yes); older
        // 1.6-4.3 have Yes selected.
        if !flow.format_default_yes {
            key(qmp, "left")?;
        }
        key(qmp, "ret")?;
        // Formatting takes a few seconds, longer on bigger disks. Wait for the GRUB question
        // dialog, not the wide formatting progress bar.
        std::thread::sleep(Duration::from_millis(2000));
        if !wait_until(qmp, shot, bliss, Duration::from_secs(90), question_dialog) {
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
    }

    // 4. Wait for the final "Congratulations" dialog with a written disk. The installing progress
    // dialog has a blue frame and grey box too, so check the taller dialog box and require the
    // screen and disk to stay unchanged for several seconds.
    let start = Instant::now();
    let mut last: Option<(u64, u64, Instant)> = None;
    while start.elapsed() < Duration::from_secs(300) {
        let disk_bytes = fs::metadata(disk).map(|m| m.len()).unwrap_or(0);
        if disk_bytes > 50 * 1024 * 1024 {
            if let Some(s) = capture(qmp, shot, bliss) {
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
