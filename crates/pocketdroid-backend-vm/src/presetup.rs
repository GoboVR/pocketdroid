// SPDX-License-Identifier: GPL-3.0-or-later
//! Creation-time pre-setup (D-026): drive Android's welcome screen through QMP,
//! turn on USB debugging, tap Allow, apply language/theme/time zone and shut down.

use crate::qmp::Qmp;
use pocketdroid_core::adb::{adb_connect, adb_output_timeout};
use pocketdroid_core::backend::ProgressEvent;
use pocketdroid_core::error::{PdError, Result};
use pocketdroid_core::instance::InstanceConfig;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A screen capture in RGB (from a PPM P6 image).
#[derive(Debug, Clone)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    /// 3 bytes (R, G, B) per pixel, row by row.
    pub rgb: Vec<u8>,
}

impl Screen {
    /// Parse a binary PPM (P6, max value 255) image.
    pub fn parse_ppm(bytes: &[u8]) -> Result<Screen> {
        let mut pos = 0usize;
        let mut tokens: Vec<String> = Vec::new();
        while tokens.len() < 4 {
            loop {
                while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                    pos += 1;
                }
                if pos < bytes.len() && bytes[pos] == b'#' {
                    while pos < bytes.len() && bytes[pos] != b'\n' {
                        pos += 1;
                    }
                    continue;
                }
                break;
            }
            let start = pos;
            while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'#' {
                pos += 1;
            }
            if start == pos {
                return Err(PdError::new("vm_error", "The Android screen image was not readable."));
            }
            tokens.push(String::from_utf8_lossy(&bytes[start..pos]).to_string());
        }
        if tokens[0] != "P6" {
            return Err(PdError::new("vm_error", "The Android screen image is not a PPM image."));
        }
        let width: u32 = tokens[1].parse().map_err(|_| {
            PdError::new("vm_error", "The Android screen image has a bad width.")
        })?;
        let height: u32 = tokens[2].parse().map_err(|_| {
            PdError::new("vm_error", "The Android screen image has a bad height.")
        })?;
        let maxval: u32 = tokens[3].parse().map_err(|_| {
            PdError::new("vm_error", "The Android screen image has a bad color depth.")
        })?;
        if maxval != 255 || width == 0 || height == 0 || width > 4096 || height > 4096 {
            return Err(PdError::new("vm_error", "The Android screen image has an unsupported size."));
        }
        // Exactly one whitespace character separates the header from the pixels.
        if pos < bytes.len() && bytes[pos] == b'\r' {
            pos += 1;
        }
        if pos < bytes.len() && bytes[pos] == b'\n' {
            pos += 1;
        } else if pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let need = width as usize * height as usize * 3;
        if bytes.len() < pos + need {
            return Err(PdError::new("vm_error", "The Android screen image is incomplete."));
        }
        Ok(Screen {
            width,
            height,
            rgb: bytes[pos..pos + need].to_vec(),
        })
    }

    pub fn pixel(&self, x: u32, y: u32) -> (u8, u8, u8) {
        if x >= self.width || y >= self.height {
            return (0, 0, 0);
        }
        let i = ((y * self.width + x) * 3) as usize;
        (self.rgb[i], self.rgb[i + 1], self.rgb[i + 2])
    }
}

/// The wizard and Settings layout of a tested LineageOS image (1280x800).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLayout {
    /// LineageOS 24.0: wide layout with Start/Next at the bottom right.
    Wide,
    /// LineageOS 23.2: classic centered wizard layout with gold accents.
    Classic,
}

impl UiLayout {
    /// Pick the layout for a pinned image version id.
    pub fn for_version(version_id: &str) -> Self {
        if version_id.starts_with("lineage-23.2") {
            UiLayout::Classic
        } else {
            UiLayout::Wide
        }
    }
}

/// The screens the pre-setup knows how to recognize (1280x800).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenKind {
    Welcome,
    Language,
    DateTime,
    Restore,
    Location,
    Lineage,
    Protect,
    SkipLockDialog,
    Theme,
    Navigation,
    Finishing,
    Home,
    LockScreen,
    Settings,
    DevOptions,
    AllowDialog,
    AnrDialog,
    Unknown,
}

fn sum(p: (u8, u8, u8)) -> i32 {
    p.0 as i32 + p.1 as i32 + p.2 as i32
}

fn bright(p: (u8, u8, u8)) -> bool {
    sum(p) > 350
}

fn dark(p: (u8, u8, u8)) -> bool {
    sum(p) < 100
}

fn near_black(p: (u8, u8, u8)) -> bool {
    sum(p) < 20
}

fn card(p: (u8, u8, u8)) -> bool {
    let s = sum(p);
    let max = p.0.max(p.1).max(p.2) as i32;
    let min = p.0.min(p.1).min(p.2) as i32;
    (100..=180).contains(&s) && max - min < 25
}

fn tealish(p: (u8, u8, u8)) -> bool {
    let (r, g, b) = (p.0 as i32, p.1 as i32, p.2 as i32);
    g > r + 20 && b > r + 20 && g > 60
}

/// LineageOS 23.2 uses a gold accent for ON switches, checked boxes and highlighted rows.
fn goldish(p: (u8, u8, u8)) -> bool {
    let (r, g, b) = (p.0 as i32, p.1 as i32, p.2 as i32);
    r >= 60 && g >= 55 && r >= g - 12 && g > b + 25
}

fn has_bright_region(s: &Screen, x1: u32, y1: u32, x2: u32, y2: u32) -> bool {
    for y in y1..=y2 {
        for x in x1..=x2 {
            if bright(s.pixel(x, y)) {
                return true;
            }
        }
    }
    false
}

/// The kernel boot console is pure greyscale (black background, grey text). All Android UI
/// screens, including the dimmed dialogs, have some colored pixels (background tint, gold accent
/// or wallpaper).
fn has_ui_colors(s: &Screen) -> bool {
    let mut colored = 0;
    let mut total = 0;
    for y in (0..s.height).step_by(16) {
        for x in (0..s.width).step_by(16) {
            let (r, g, b) = s.pixel(x, y);
            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            if max - min >= 4 {
                colored += 1;
            }
            total += 1;
        }
    }
    colored * 20 >= total
}

fn bright_count(s: &Screen, x1: u32, y1: u32, x2: u32, y2: u32) -> u32 {
    let mut count = 0;
    for y in (y1..=y2).step_by(2) {
        for x in (x1..=x2).step_by(2) {
            if bright(s.pixel(x, y)) {
                count += 1;
            }
        }
    }
    count
}

/// Android's swipe lock screen (no PIN): status bar hidden, date label at the top left,
/// large clock on the left and the unlock hint at the bottom center. Home has the status
/// bar clock at the top left and no large clock or unlock hint.
fn is_lock_screen(s: &Screen) -> bool {
    has_ui_colors(s)
        && !has_bright_region(s, 20, 4, 90, 25)
        && bright_count(s, 40, 70, 180, 110) >= 10
        && bright_count(s, 200, 280, 440, 590) >= 200
        && bright_count(s, 380, 736, 900, 766) >= 50
}

/// The classic Home screen has a yellow/gold wallpaper around the center; the kernel boot
/// console is black with grey text and must not look like Home.
fn gold_wallpaper(s: &Screen) -> bool {
    let mut hits = 0;
    let mut total = 0;
    for y in (370..=430).step_by(4) {
        for x in (580..=700).step_by(4) {
            let (r, g, b) = s.pixel(x, y);
            let (r, g, b) = (r as i32, g as i32, b as i32);
            if r > 110 && g > 100 && b < 100 && r > b + 40 && g > b + 30 {
                hits += 1;
            }
            total += 1;
        }
    }
    hits * 2 > total
}

/// A switch is ON when its track is teal (24.0) or gold (23.2), OFF when it is grey.
pub fn toggle_state(p: (u8, u8, u8)) -> Option<bool> {
    if tealish(p) || goldish(p) {
        return Some(true);
    }
    let s = sum(p);
    let max = p.0.max(p.1).max(p.2) as i32;
    let min = p.0.min(p.1).min(p.2) as i32;
    if (170..=380).contains(&s) && max - min < 30 {
        Some(false)
    } else {
        None
    }
}

/// Read a switch in the right pane at vertical position `y` (the switch is near x=1195..1245).
pub fn toggle_at(s: &Screen, y: u32) -> Option<bool> {
    let mut off = false;
    for x in (1195..=1245).step_by(5) {
        for dy in [0i32, -5, 5] {
            let yy = (y as i32 + dy).max(0) as u32;
            if let Some(state) = toggle_state(s.pixel(x, yy)) {
                if state {
                    return Some(true);
                }
                off = true;
            }
        }
    }
    if off {
        Some(false)
    } else {
        None
    }
}

/// Recognize the current Android screen from a few stable pixel probes.
pub fn classify(s: &Screen) -> ScreenKind {
    if s.width != 1280 || s.height != 800 {
        return ScreenKind::Unknown;
    }
    if is_lock_screen(s) {
        return ScreenKind::LockScreen;
    }
    let p = |x: u32, y: u32| s.pixel(x, y);
    let bg = p(100, 100);

    // Home screen: teal wallpaper with a bright center.
    let center = p(640, 400);
    if center.1 > 100 && center.2 > 100 && center.0 < 120 && bg.1 > 25 {
        return ScreenKind::Home;
    }
    // Settings screens: black background, bright icon in the left pane.
    if near_black(bg) && bright(p(60, 400)) {
        // Developer options has the teal header and a back arrow at the top left.
        if bright(p(510, 60)) && (tealish(p(800, 143)) || tealish(p(1220, 143))) {
            return ScreenKind::DevOptions;
        }
        return ScreenKind::Settings;
    }
    // Welcome: bright Start button, dark center.
    if bright(p(1130, 688)) && dark(center) {
        return ScreenKind::Welcome;
    }
    // Language list: light text in the first row at two points, dark title area.
    if bright(p(800, 137)) && bright(p(200, 137)) && dark(p(300, 137)) && dark(bg) {
        return ScreenKind::Language;
    }
    // Date & time: time zone card at y=390, dark top area.
    if card(p(800, 390)) && dark(p(800, 137)) && dark(bg) {
        return ScreenKind::DateTime;
    }
    // Restore apps & data: bright Skip text, no Next button.
    if bright(p(810, 733)) && dark(p(955, 733)) && dark(p(800, 137)) {
        return ScreenKind::Restore;
    }
    // Location services: card at top, dark rows below.
    if card(p(800, 137)) && dark(p(800, 390)) && dark(p(720, 302)) {
        return ScreenKind::Location;
    }
    // LineageOS features: bright title text at top left.
    if bright(p(300, 137)) && !bright(p(800, 137)) && dark(bg) {
        return ScreenKind::Lineage;
    }
    // Protect your phone: empty part of the "Not now" card is at x=1100, no Next button.
    if sum(bg) >= 40 && card(p(1100, 302)) && dark(p(955, 733)) && dark(bg) {
        return ScreenKind::Protect;
    }
    // "Skip screen lock?" dialog: dimmed background and bright "Skip anyway".
    if sum(bg) < 60 && bright(p(843, 448)) {
        return ScreenKind::SkipLockDialog;
    }
    // Theme: both Dark and Light cards are bright.
    if bright(p(710, 508)) && bright(p(1095, 508)) && dark(p(300, 137)) {
        return ScreenKind::Theme;
    }
    // Navigation: Dark card bright, 3-button card dark.
    if bright(p(710, 508)) && !bright(p(1095, 508)) && dark(p(300, 137)) {
        return ScreenKind::Navigation;
    }
    // Finishing setup: bright swipe hint at the bottom.
    if bright(p(640, 720)) && dark(center) {
        return ScreenKind::Finishing;
    }
    // "Allow USB debugging?" dialog: bright checkbox/text over a dark panel.
    if bright(p(500, 407)) && bright(p(390, 407)) && dark(p(640, 300)) {
        return ScreenKind::AllowDialog;
    }
    ScreenKind::Unknown
}

/// Recognize the current screen on LineageOS 23.2 (classic layout, gold accent).
pub fn classify_classic(s: &Screen) -> ScreenKind {
    if s.width != 1280 || s.height != 800 || !has_ui_colors(s) {
        return ScreenKind::Unknown;
    }
    if is_lock_screen(s) {
        return ScreenKind::LockScreen;
    }
    let p = |x: u32, y: u32| s.pixel(x, y);
    let bg = p(100, 100);

    // Settings screens: two panes with a black search bar at top left and a colored icon in the left pane.
    if near_black(bg) && bright(p(60, 400)) {
        // Developer options has the gold "Use developer options" bar at the top (or pinned at y=143).
        if goldish(p(800, 143)) || goldish(p(640, 258)) {
            return ScreenKind::DevOptions;
        }
        return ScreenKind::Settings;
    }
    // "Allow USB debugging?" adb key dialog (checkbox + Allow button).
    if bright(p(500, 407)) && bright(p(390, 407)) && dark(p(640, 300)) {
        return ScreenKind::AllowDialog;
    }
    // "System UI isn't responding" dialog: dimmed screen and bright "Close app" row.
    if sum(bg) < 60 && bright(p(398, 383)) {
        return ScreenKind::AnrDialog;
    }
    // "Skip screen lock?" dialog: dimmed screen and bright "Go back" button.
    if sum(bg) < 60 && bright(p(758, 438)) {
        return ScreenKind::SkipLockDialog;
    }
    // Home has the status bar clock at the top left and gold wallpaper in the center;
    // the welcome wizard is full screen and the kernel boot console is black with grey text.
    if sum(bg) > 40 && has_bright_region(s, 20, 4, 90, 25) && gold_wallpaper(s) {
        return ScreenKind::Home;
    }
    // Welcome: gold Start button in the lower center.
    if bright(p(600, 694)) {
        return ScreenKind::Welcome;
    }
    // Finishing: gold Start button in the lower right corner.
    if bright(p(1166, 686)) {
        return ScreenKind::Finishing;
    }
    // Wizard screens with the gold Next button at the bottom right.
    if bright(p(1205, 706)) {
        // Language list: "English (United States)" row.
        if bright(p(904, 365)) {
            return ScreenKind::Language;
        }
        // Date & time: time zone drop-down arrow.
        if bright(p(1220, 110)) {
            return ScreenKind::DateTime;
        }
        // Restore apps & data: "Skip" text.
        if bright(p(698, 699)) {
            return ScreenKind::Restore;
        }
        // Location: both checkboxes are on.
        if bright(p(714, 99)) && bright(p(714, 203)) {
            return ScreenKind::Location;
        }
        // LineageOS features: title text (also matches after the telemetry box is off).
        if bright(p(783, 89)) {
            return ScreenKind::Lineage;
        }
        // Theme: Dark radio selected.
        if bright(p(688, 77)) {
            return ScreenKind::Theme;
        }
        // Navigation: Gesture radio selected.
        if bright(p(688, 377)) && dark(p(688, 77)) {
            return ScreenKind::Navigation;
        }
    }
    // Protect your phone: "Not now" row, no Next button.
    if bright(p(735, 252)) && dark(p(1205, 706)) {
        return ScreenKind::Protect;
    }
    ScreenKind::Unknown
}

/// Recognize the current screen for the given tested image layout.
pub fn classify_for(s: &Screen, layout: UiLayout) -> ScreenKind {
    match layout {
        UiLayout::Wide => classify(s),
        UiLayout::Classic => classify_classic(s),
    }
}

/// Input and screen capture used by the pre-setup state machine (mockable in tests).
pub trait UiDriver {
    fn capture(&mut self) -> Result<Screen>;
    fn click(&mut self, x: u32, y: u32) -> Result<()>;
    fn drag(&mut self, x1: u32, y1: u32, x2: u32, y2: u32) -> Result<()>;
    /// Move slowly without a fling, so the list moves by the same amount each time.
    fn slow_drag(&mut self, x1: u32, y1: u32, x2: u32, y2: u32) -> Result<()>;
    fn scroll(&mut self, x: u32, y: u32, ticks: i32) -> Result<()>;
    /// Press and release one QEMU key by qcode name (for example `power`).
    fn key(&mut self, qcode: &str) -> Result<()>;
    fn sleep_ms(&mut self, ms: u64);
}

/// QMP implementation of `UiDriver` for a running instance.
pub struct QmpUi {
    pub qmp: Qmp,
    pub width: u32,
    pub height: u32,
    pub shot_path: PathBuf,
    shot_dir: Option<PathBuf>,
    shot_count: u32,
}

impl QmpUi {
    pub fn new(qmp: Qmp, width: u32, height: u32, shot_path: PathBuf) -> Self {
        let shot_dir = std::env::var_os("POCKETDROID_SETUP_SHOTS").map(PathBuf::from);
        if let Some(d) = &shot_dir {
            let _ = std::fs::create_dir_all(d);
        }
        Self {
            qmp,
            width,
            height,
            shot_path,
            shot_dir,
            shot_count: 0,
        }
    }
}

impl UiDriver for QmpUi {
    fn capture(&mut self) -> Result<Screen> {
        let mut last_err = None;
        for _ in 0..3 {
            let _ = std::fs::remove_file(&self.shot_path);
            if let Err(e) = self.qmp.screendump_ppm(&self.shot_path) {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            match std::fs::read(&self.shot_path) {
                Ok(bytes) => {
                    let _ = std::fs::remove_file(&self.shot_path);
                    if let Some(dir) = &self.shot_dir {
                        self.shot_count += 1;
                        let _ = std::fs::write(
                            dir.join(format!("setup-{:03}.ppm", self.shot_count)),
                            &bytes,
                        );
                    }
                    return Screen::parse_ppm(&bytes);
                }
                Err(e) => {
                    last_err = Some(
                        PdError::new("vm_error", "Pocketdroid could not read the Android screen.")
                            .with_details(e.to_string()),
                    );
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        }
        let _ = std::fs::remove_file(&self.shot_path);
        Err(last_err.unwrap_or_else(|| {
            PdError::new("vm_error", "Pocketdroid could not read the Android screen.")
        }))
    }

    fn click(&mut self, x: u32, y: u32) -> Result<()> {
        self.qmp.click_abs(x, y, self.width, self.height)
    }

    fn drag(&mut self, x1: u32, y1: u32, x2: u32, y2: u32) -> Result<()> {
        self.qmp
            .drag_abs(x1, y1, x2, y2, self.width, self.height, 12)
    }

    fn slow_drag(&mut self, x1: u32, y1: u32, x2: u32, y2: u32) -> Result<()> {
        self.qmp
            .slow_drag_abs(x1, y1, x2, y2, self.width, self.height)
    }

    fn scroll(&mut self, x: u32, y: u32, ticks: i32) -> Result<()> {
        self.qmp.scroll_abs(x, y, self.width, self.height, ticks)
    }

    fn key(&mut self, qcode: &str) -> Result<()> {
        self.qmp.send_key(qcode)
    }

    fn sleep_ms(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

fn debug_log(msg: &str) {
    if std::env::var_os("POCKETDROID_SETUP_DEBUG").is_some() {
        eprintln!("[setup] {msg}");
    }
}

fn scroll_pane_to_bottom(ui: &mut dyn UiDriver, x: u32) -> Result<()> {
    for _ in 0..4 {
        ui.slow_drag(x, 650, x, 350)?;
        ui.sleep_ms(400);
    }
    ui.sleep_ms(600);
    Ok(())
}

fn click_until_kind(
    ui: &mut dyn UiDriver,
    x: u32,
    y: u32,
    want: ScreenKind,
    tries: u32,
    layout: UiLayout,
) -> Result<bool> {
    for _ in 0..tries {
        ui.click(x, y)?;
        ui.sleep_ms(600);
        if wait_for_kind(ui, want, Duration::from_secs(8), layout)? == want {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Tap Wait on Android's "System UI isn't responding" dialog (seen on slow first boots).
fn dismiss_anr(ui: &mut dyn UiDriver, kind: ScreenKind) -> Result<bool> {
    if kind == ScreenKind::AnrDialog {
        debug_log("tap Wait on the System UI dialog");
        ui.click(470, 437)?;
        ui.sleep_ms(1200);
        return Ok(true);
    }
    Ok(false)
}

fn wait_for_kind(
    ui: &mut dyn UiDriver,
    want: ScreenKind,
    timeout: Duration,
    layout: UiLayout,
) -> Result<ScreenKind> {
    let start = Instant::now();
    let mut last = ScreenKind::Unknown;
    loop {
        let s = ui.capture()?;
        let k = classify_for(&s, layout);
        if k != last {
            debug_log(&format!("waiting for {want:?}: screen is {k:?}"));
            last = k;
        }
        if dismiss_anr(ui, k)? {
            if start.elapsed() >= timeout {
                return Ok(k);
            }
            continue;
        }
        if k == want || start.elapsed() >= timeout {
            return Ok(k);
        }
        ui.sleep_ms(800);
    }
}

/// A completely black frame means the display is off (or still in early firmware boot).
/// The kernel boot console has grey text and is not blank.
fn is_blank_screen(s: &Screen) -> bool {
    s.rgb.iter().all(|&v| v <= 8)
}

fn wait_for_welcome(
    ui: &mut dyn UiDriver,
    timeout: Duration,
    layout: UiLayout,
    progress: &mut dyn FnMut(ProgressEvent),
) -> Result<ScreenKind> {
    let start = Instant::now();
    let mut last_note = Instant::now();
    let mut last = ScreenKind::Unknown;
    let mut blank_since: Option<Instant> = None;
    loop {
        let s = ui.capture()?;
        let k = classify_for(&s, layout);
        if k != last {
            debug_log(&format!("boot screen: {k:?}"));
            last = k;
        }
        if k == ScreenKind::Unknown && is_blank_screen(&s) {
            let since = *blank_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_secs(10) {
                if start.elapsed() >= timeout {
                    return Ok(k);
                }
                // After a reboot Android can keep the display off. The power key wakes it
                // to the lock screen; a touch or the wakeup key does not wake this image.
                debug_log("screen is off; press power to wake");
                ui.key("power")?;
                blank_since = None;
                ui.sleep_ms(1500);
                continue;
            }
        } else {
            blank_since = None;
        }
        if dismiss_anr(ui, k)? {
            continue;
        }
        if k == ScreenKind::LockScreen {
            if start.elapsed() >= timeout {
                return Ok(k);
            }
            // No secure lock is set by the setup flow, so a swipe up unlocks to Home.
            debug_log("swipe up on lock screen");
            ui.drag(640, 740, 640, 200)?;
            ui.sleep_ms(1500);
            continue;
        }
        if matches!(
            k,
            ScreenKind::Welcome
                | ScreenKind::Home
                | ScreenKind::Settings
                | ScreenKind::DevOptions
        ) {
            return Ok(k);
        }
        if start.elapsed() >= timeout {
            return Ok(k);
        }
        if last_note.elapsed() >= Duration::from_secs(30) {
            progress(ProgressEvent::Step(
                "Still waiting for Android to start (first boot can take a few minutes)…".into(),
            ));
            last_note = Instant::now();
        }
        ui.sleep_ms(2000);
    }
}

/// Drive the LineageOS welcome wizard to the home screen. Returns false when a screen
/// does not match the tested flow (the caller then asks the user to finish it manually).
/// A home or lock screen means the welcome wizard is already finished, so the caller can
/// go on with the Settings steps (for example after the user finished it by hand).
pub fn run_wizard(
    ui: &mut dyn UiDriver,
    progress: &mut dyn FnMut(ProgressEvent),
    boot_timeout: Duration,
    layout: UiLayout,
) -> Result<bool> {
    let first = wait_for_welcome(ui, boot_timeout, layout, progress)?;
    debug_log(&format!("first screen: {first:?}"));
    if matches!(
        first,
        ScreenKind::Home | ScreenKind::Settings | ScreenKind::DevOptions
    ) {
        progress(ProgressEvent::Step(
            "Android's welcome screen is already finished.".into(),
        ));
        return Ok(true);
    }
    if first != ScreenKind::Welcome {
        return Ok(false);
    }
    progress(ProgressEvent::Step("Finishing the Android welcome screen…".into()));
    if layout == UiLayout::Classic {
        return run_wizard_classic(ui);
    }

    // Welcome -> Start
    debug_log("click Start");
    if !click_until_kind(ui, 1130, 688, ScreenKind::Language, 3, layout)? {
        return Ok(false);
    }
    // Language -> English (United States) (first row)
    debug_log("click English (US)");
    if !click_until_kind(ui, 800, 137, ScreenKind::DateTime, 3, layout)? {
        return Ok(false);
    }
    // Date & time -> Next (time zone is applied later with adb)
    debug_log("click Next on Date & time");
    if !click_until_kind(ui, 955, 733, ScreenKind::Restore, 3, layout)? {
        return Ok(false);
    }
    // Restore apps & data -> Skip
    debug_log("click Skip on Restore");
    if !click_until_kind(ui, 810, 733, ScreenKind::Location, 3, layout)? {
        return Ok(false);
    }
    // Location services -> Next
    debug_log("click Next on Location");
    if !click_until_kind(ui, 955, 733, ScreenKind::Lineage, 3, layout)? {
        return Ok(false);
    }
    // LineageOS features -> turn off "Contribute diagnostic data". Wait for the transition
    // from the previous screen to finish before reading the switch.
    ui.sleep_ms(1000);
    let mut telemetry_off = false;
    for _ in 0..4 {
        let s = ui.capture()?;
        if classify_for(&s, layout) != ScreenKind::Lineage {
            break;
        }
        if !tealish(s.pixel(1195, 172)) {
            telemetry_off = true;
            break;
        }
        ui.click(1195, 172)?;
        ui.sleep_ms(700);
    }
    if !telemetry_off {
        let s = ui.capture()?;
        telemetry_off = classify_for(&s, layout) == ScreenKind::Lineage
            && !tealish(s.pixel(1195, 172));
    }
    if !telemetry_off {
        return Ok(false);
    }
    // Next can need a second tap after the toggle, and the transition can briefly dim the
    // screen, so wait for Protect instead of stopping on a temporary mismatch.
    let mut advanced = false;
    for _ in 0..3 {
        ui.click(955, 733)?;
        let start = Instant::now();
        loop {
            ui.sleep_ms(800);
            let s = ui.capture()?;
            if classify_for(&s, layout) == ScreenKind::Protect {
                advanced = true;
                break;
            }
            if start.elapsed() >= Duration::from_secs(6) {
                break;
            }
        }
        if advanced {
            break;
        }
    }
    if !advanced {
        return Ok(false);
    }
    // Protect your phone -> Not now -> Skip anyway
    debug_log("click Not now on Protect");
    if !click_until_kind(ui, 720, 302, ScreenKind::SkipLockDialog, 3, layout)? {
        return Ok(false);
    }
    debug_log("click Skip anyway");
    if !click_until_kind(ui, 843, 448, ScreenKind::Theme, 3, layout)? {
        return Ok(false);
    }
    // Theme -> Next (keep the dark default for now; the chosen theme is applied with adb)
    debug_log("click Next on Theme");
    if !click_until_kind(ui, 955, 733, ScreenKind::Navigation, 3, layout)? {
        return Ok(false);
    }
    // Navigation -> Finish
    debug_log("click Finish on Navigation");
    if !click_until_kind(ui, 955, 733, ScreenKind::Finishing, 3, layout)? {
        return Ok(false);
    }
    // Finishing setup -> swipe up to the home screen
    for _ in 0..3 {
        debug_log("swipe up on Finishing");
        ui.drag(640, 700, 640, 200)?;
        ui.sleep_ms(1500);
        let s = ui.capture()?;
        match classify_for(&s, layout) {
            ScreenKind::Home => return Ok(true),
            ScreenKind::Finishing => continue,
            _ => break,
        }
    }
    Ok(false)
}

/// The classic LineageOS 23.2 welcome wizard (centered layout, gold accent).
fn run_wizard_classic(ui: &mut dyn UiDriver) -> Result<bool> {
    let layout = UiLayout::Classic;
    // Welcome -> Start (button in the lower center)
    debug_log("click Start");
    if !click_until_kind(ui, 640, 694, ScreenKind::Language, 3, layout)? {
        return Ok(false);
    }
    // Language -> English (United States) row, then Next
    debug_log("click English (US) and Next");
    ui.click(960, 369)?;
    ui.sleep_ms(700);
    if !click_until_kind(ui, 1205, 706, ScreenKind::DateTime, 3, layout)? {
        return Ok(false);
    }
    // Date & time -> Next (time zone is applied later with adb)
    debug_log("click Next on Date & time");
    if !click_until_kind(ui, 1205, 706, ScreenKind::Restore, 3, layout)? {
        return Ok(false);
    }
    // Restore apps & data -> Skip
    debug_log("click Skip on Restore");
    if !click_until_kind(ui, 706, 705, ScreenKind::Location, 3, layout)? {
        return Ok(false);
    }
    // Location services -> Next
    debug_log("click Next on Location");
    if !click_until_kind(ui, 1205, 706, ScreenKind::Lineage, 3, layout)? {
        return Ok(false);
    }
    // LineageOS features -> turn off "Contribute diagnostic data". Wait for the transition
    // from the previous screen to finish before reading the switch.
    ui.sleep_ms(1000);
    let mut telemetry_off = false;
    for _ in 0..4 {
        let s = ui.capture()?;
        if classify_classic(&s) != ScreenKind::Lineage {
            break;
        }
        if !goldish(s.pixel(714, 99)) {
            telemetry_off = true;
            break;
        }
        ui.click(714, 99)?;
        ui.sleep_ms(700);
    }
    if !telemetry_off {
        let s = ui.capture()?;
        telemetry_off =
            classify_classic(&s) == ScreenKind::Lineage && !goldish(s.pixel(714, 99));
    }
    if !telemetry_off {
        return Ok(false);
    }
    if !click_until_kind(ui, 1205, 706, ScreenKind::Protect, 4, layout)? {
        return Ok(false);
    }
    // Protect your phone -> Not now -> Skip anyway
    debug_log("click Not now on Protect");
    if !click_until_kind(ui, 735, 252, ScreenKind::SkipLockDialog, 3, layout)? {
        return Ok(false);
    }
    debug_log("click Skip anyway");
    if !click_until_kind(ui, 849, 438, ScreenKind::Theme, 3, layout)? {
        return Ok(false);
    }
    // Theme -> Next (keep the dark default; the chosen theme is applied with adb)
    debug_log("click Next on Theme");
    if !click_until_kind(ui, 1205, 706, ScreenKind::Navigation, 3, layout)? {
        return Ok(false);
    }
    // Navigation -> Next
    debug_log("click Next on Navigation");
    if !click_until_kind(ui, 1205, 706, ScreenKind::Finishing, 3, layout)? {
        return Ok(false);
    }
    // Finishing -> Start (lower right) -> Home
    debug_log("click Start on Finishing");
    if click_until_kind(ui, 1188, 705, ScreenKind::Home, 3, layout)? {
        return Ok(true);
    }
    Ok(false)
}

fn is_master_dialog(s: &Screen) -> bool {
    bright(s.pixel(1096, 460)) && dark(s.pixel(640, 300)) && !bright(s.pixel(60, 400))
}

/// Open Settings, enable Developer options and USB debugging. Returns false on a mismatch.
pub fn run_settings(
    ui: &mut dyn UiDriver,
    progress: &mut dyn FnMut(ProgressEvent),
    layout: UiLayout,
) -> Result<bool> {
    progress(ProgressEvent::Step("Turning on USB debugging in Android…".into()));
    // Home -> app drawer -> Settings. Settings can take several seconds to open the first time.
    let mut opened = false;
    for attempt in 0..3 {
        let s = ui.capture()?;
        let k = classify_for(&s, layout);
        if matches!(k, ScreenKind::Settings | ScreenKind::DevOptions) {
            opened = true;
            break;
        }
        if k == ScreenKind::Home || attempt == 0 {
            debug_log("open app drawer and Settings");
            ui.drag(640, 740, 640, 200)?;
            ui.sleep_ms(1500);
        }
        ui.click(845, 343)?;
        for _ in 0..15 {
            ui.sleep_ms(1000);
            let s = ui.capture()?;
            let k = classify_for(&s, layout);
            debug_log(&format!("after Settings click: {k:?}"));
            if matches!(k, ScreenKind::Settings | ScreenKind::DevOptions) {
                opened = true;
                break;
            }
            if k == ScreenKind::AnrDialog {
                dismiss_anr(ui, k)?;
                continue;
            }
            if k == ScreenKind::Home {
                break;
            }
        }
        if opened {
            break;
        }
    }
    if !opened {
        return Ok(false);
    }
    // The first time Settings opens, a "Swipe up slowly to show the Taskbar" hint pops up.
    // Tap the gap in the left pane to close it.
    ui.click(200, 200)?;
    ui.sleep_ms(1000);
    // Left pane to the bottom -> About phone
    debug_log("scroll left pane and open About phone");
    scroll_pane_to_bottom(ui, 180)?;
    let about_y = if layout == UiLayout::Classic { 296 } else { 225 };
    ui.click(200, about_y)?;
    ui.sleep_ms(2000);
    // About phone opens at the top; scroll the right pane to the bottom (Build number).
    scroll_pane_to_bottom(ui, 860)?;
    // Tap Build number 8 times to unlock Developer options
    debug_log("tap Build number 8 times");
    for _ in 0..8 {
        ui.click(860, 725)?;
        ui.sleep_ms(400);
    }
    ui.sleep_ms(1000);
    // System -> scroll right pane -> Developer options
    debug_log("open System and Developer options");
    let system_y = if layout == UiLayout::Classic { 220 } else { 143 };
    ui.click(150, system_y)?;
    ui.sleep_ms(1500);
    // Slow drags avoid a fling that can stop one row short of the bottom. The list clamps at
    // the bottom, so extra drags keep the Developer options row at a stable position.
    scroll_pane_to_bottom(ui, 860)?;
    let dev_y = if layout == UiLayout::Classic { 582 } else { 526 };
    let mut dev = false;
    for attempt in 0..3 {
        if attempt > 0 {
            // Reopen System from the left pane and scroll to the bottom again. This also
            // recovers when the previous tap opened a different subpage.
            ui.click(150, system_y)?;
            ui.sleep_ms(1500);
            scroll_pane_to_bottom(ui, 860)?;
        }
        ui.click(870, dev_y)?;
        ui.sleep_ms(2000);
        let s = ui.capture()?;
        let k = classify_for(&s, layout);
        debug_log(&format!("after Developer options click: {k:?}"));
        if k == ScreenKind::DevOptions {
            dev = true;
            break;
        }
    }
    if !dev {
        return Ok(false);
    }
    // Make sure "Use developer options" is ON (it asks "Allow development settings?").
    if layout == UiLayout::Classic {
        let s = ui.capture()?;
        let master_y = if toggle_at(&s, 258).is_some() { 258 } else { 143 };
        debug_log(&format!(
            "master toggle classic at y={master_y}: {:?}",
            toggle_at(&s, master_y)
        ));
        if toggle_at(&s, master_y) != Some(true) {
            ui.click(1220, master_y)?;
            ui.sleep_ms(1500);
            let s = ui.capture()?;
            if bright(s.pixel(1096, 465)) {
                ui.click(1096, 465)?;
                ui.sleep_ms(2000);
            }
        }
    } else {
        let s = ui.capture()?;
        debug_log(&format!("master toggle teal: {}", tealish(s.pixel(1220, 143))));
        if !tealish(s.pixel(1220, 143)) {
            ui.click(1220, 143)?;
            ui.sleep_ms(1500);
            let s = ui.capture()?;
            if is_master_dialog(&s) {
                ui.click(1096, 460)?;
                ui.sleep_ms(2000);
            }
        }
    }
    let mut usb_y = 0u32;
    if layout == UiLayout::Classic {
        // Four slow drags from the top put USB debugging at y=673 on LineageOS 23.2.
        debug_log("scroll to USB debugging");
        for _ in 0..4 {
            ui.slow_drag(860, 650, 860, 350)?;
            ui.sleep_ms(600);
        }
        ui.sleep_ms(1000);
        let s = ui.capture()?;
        // The sticky "Use developer options" master switch stays near the top. The first
        // switch below it is USB debugging; its exact y depends on the scroll position.
        let mut first = None;
        let mut last = None;
        for y in 230..=760 {
            if toggle_at(&s, y).is_some() {
                if first.is_none() {
                    first = Some(y);
                }
                last = Some(y);
            } else if first.is_some() {
                break;
            }
        }
        if let (Some(a), Some(b)) = (first, last) {
            let mid = (a + b) / 2;
            if toggle_at(&s, mid).is_some() {
                usb_y = mid;
            }
        }
    } else {
        // Scroll down with slow drags: USB debugging lands at y=732 (or y=450 after one more).
        debug_log("scroll to USB debugging");
        ui.slow_drag(860, 650, 860, 350)?;
        ui.sleep_ms(600);
        ui.slow_drag(860, 650, 860, 350)?;
        ui.sleep_ms(1000);
        let s = ui.capture()?;
        if toggle_at(&s, 732).is_some() {
            usb_y = 732;
        } else {
            ui.slow_drag(860, 650, 860, 350)?;
            ui.sleep_ms(1000);
            let s2 = ui.capture()?;
            if toggle_at(&s2, 450).is_some() {
                usb_y = 450;
            }
        }
    }
    if usb_y == 0 {
        return Ok(false);
    }
    let s = ui.capture()?;
    if toggle_at(&s, usb_y) == Some(true) {
        return Ok(true);
    }
    debug_log(&format!("click USB debugging toggle at y={usb_y}"));
    ui.click(1220, usb_y)?;
    ui.sleep_ms(1200);
    let s2 = ui.capture()?;
    if bright(s2.pixel(1096, 466)) {
        // "Allow USB debugging?" -> OK
        ui.click(1096, 466)?;
        ui.sleep_ms(1500);
    }
    for _ in 0..6 {
        let s3 = ui.capture()?;
        if toggle_at(&s3, usb_y) == Some(true) {
            return Ok(true);
        }
        // adb may already ask to allow this PC (RSA key dialog); allow_adb handles it.
        if classify_for(&s3, layout) == ScreenKind::AllowDialog {
            return Ok(true);
        }
        ui.sleep_ms(700);
    }
    Ok(false)
}

fn adb_shell(adb: &Path, serial: &str, args: &[&str]) -> Result<(bool, String, String)> {
    let v: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    adb_output_timeout(adb, serial, &v, Duration::from_secs(10))
}

/// True when adb already works (USB debugging is on and this PC is allowed).
pub fn adb_ready(adb: &Path, serial: &str) -> bool {
    adb_connect(adb, serial);
    matches!(
        adb_shell(adb, serial, &["shell", "echo", "ok"]),
        Ok((true, out, _)) if out.trim() == "ok"
    )
}

/// Wait until adb works, tapping "Always allow from this computer" + Allow when Android asks.
pub fn allow_adb(
    ui: &mut dyn UiDriver,
    adb: &Path,
    serial: &str,
    progress: &mut dyn FnMut(ProgressEvent),
    layout: UiLayout,
) -> Result<bool> {
    adb_connect(adb, serial);
    let mut asked = false;
    for _ in 0..45 {
        let (ok, out, err) = adb_shell(adb, serial, &["shell", "echo", "ok"])?;
        if ok && out.trim() == "ok" {
            debug_log("adb shell works");
            return Ok(true);
        }
        debug_log(&format!("adb shell not ready: {}", err.trim()));
        let e = err.to_ascii_lowercase();
        if e.contains("unauthorized") || e.contains("closed") || e.contains("offline") || e.contains("not found") {
            if let Ok(s) = ui.capture() {
                match classify_for(&s, layout) {
                    ScreenKind::AllowDialog => {
                        if !asked {
                            progress(ProgressEvent::Step("Allowing this PC in Android…".into()));
                            asked = true;
                        }
                        ui.click(397, 407)?;
                        ui.sleep_ms(400);
                        ui.click(871, 470)?;
                        ui.sleep_ms(1500);
                        continue;
                    }
                    ScreenKind::AnrDialog => {
                        dismiss_anr(ui, ScreenKind::AnrDialog)?;
                        continue;
                    }
                    _ => {}
                }
            }
        }
        ui.sleep_ms(1000);
    }
    Ok(false)
}

/// Apply the chosen language, time zone and theme with adb, then check that they stuck.
pub fn apply_settings(adb: &Path, serial: &str, cfg: &InstanceConfig) -> Result<bool> {
    // Language
    let lang = cfg.language.trim();
    if !lang.is_empty() {
        let _ = adb_shell(adb, serial, &["shell", "cmd", "locale", "set-device-locale", lang])?;
        let (ok, out, _) = adb_shell(adb, serial, &["shell", "cmd", "locale", "get-device-locale"])?;
        if !ok || !out.trim().eq_ignore_ascii_case(lang) {
            let _ = adb_shell(adb, serial, &["shell", "cmd", "locale", "set-device-locale", lang])?;
            let (ok2, out2, _) =
                adb_shell(adb, serial, &["shell", "cmd", "locale", "get-device-locale"])?;
            if !ok2 || !out2.trim().eq_ignore_ascii_case(lang) {
                return Ok(false);
            }
        }
    }
    // Time zone
    let tz = cfg.timezone.trim();
    if !tz.is_empty() {
        let _ = adb_shell(adb, serial, &["shell", "cmd", "alarm", "set-timezone", tz])?;
        let (ok, out, _) = adb_shell(adb, serial, &["shell", "getprop", "persist.sys.timezone"])?;
        if !ok || out.trim() != tz {
            return Ok(false);
        }
    }
    // Theme
    let night = match cfg.theme.as_str() {
        "light" => "no",
        _ => "yes",
    };
    let _ = adb_shell(adb, serial, &["shell", "cmd", "uimode", "night", night])?;
    let (ok, out, _) = adb_shell(adb, serial, &["shell", "cmd", "uimode", "night"])?;
    let want = format!("night mode: {night}");
    if !ok || !out.to_ascii_lowercase().contains(&want) {
        return Ok(false);
    }
    // Screen shape and density. Rounded to the chosen phone/tablet shape; the default
    // 1280x800 screen needs no override.
    if !pocketdroid_core::display::is_default(cfg.width, cfg.height, cfg.dpi) {
        let size = format!("{}x{}", cfg.width, cfg.height);
        let _ = adb_shell(adb, serial, &["shell", "wm", "size", &size])?;
        let (ok_size, out_size, _) = adb_shell(adb, serial, &["shell", "wm", "size"])?;
        if !ok_size || !out_size.contains(&size) {
            return Ok(false);
        }
        let dpi = cfg.dpi.to_string();
        let _ = adb_shell(adb, serial, &["shell", "wm", "density", &dpi])?;
        let (ok_dpi, out_dpi, _) = adb_shell(adb, serial, &["shell", "wm", "density"])?;
        if !ok_dpi || !out_dpi.contains(&dpi) {
            return Ok(false);
        }
    }
    // Welcome screen finished?
    let (ok1, out1, _) = adb_shell(
        adb,
        serial,
        &["shell", "settings", "get", "secure", "user_setup_complete"],
    )?;
    let (ok2, out2, _) = adb_shell(
        adb,
        serial,
        &["shell", "settings", "get", "global", "device_provisioned"],
    )?;
    if !ok1 || out1.trim() != "1" || !ok2 || out2.trim() != "1" {
        return Ok(false);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(s: &mut Screen, x: u32, y: u32, c: (u8, u8, u8)) {
        let i = ((y * s.width + x) * 3) as usize;
        s.rgb[i] = c.0;
        s.rgb[i + 1] = c.1;
        s.rgb[i + 2] = c.2;
    }

    fn fill(bg: (u8, u8, u8)) -> Screen {
        let mut rgb = Vec::with_capacity(1280 * 800 * 3);
        for _ in 0..1280 * 800 {
            rgb.extend_from_slice(&[bg.0, bg.1, bg.2]);
        }
        Screen {
            width: 1280,
            height: 800,
            rgb,
        }
    }

    fn paint_lock(s: &mut Screen, bg: (u8, u8, u8)) {
        *s = fill(bg);
        let white = (240, 240, 240);
        for x in (40..=180).step_by(2) {
            set(s, x, 80, white);
        }
        for x in (280..=400).step_by(2) {
            for y in (300..=340).step_by(2) {
                set(s, x, y, white);
            }
        }
        for x in (380..=900).step_by(2) {
            set(s, x, 748, white);
        }
    }

    fn test_screen(kind: ScreenKind) -> Screen {
        let mut s = fill((0x13, 0x1b, 0x1c));
        match kind {
            ScreenKind::Welcome => {
                set(&mut s, 1130, 688, (0x9c, 0xcf, 0xd7));
            }
            ScreenKind::Language => {
                set(&mut s, 200, 137, (0xdd, 0xe7, 0xe9));
                set(&mut s, 800, 137, (0xdd, 0xe7, 0xe9));
                set(&mut s, 800, 150, (0x24, 0x2e, 0x2f));
            }
            ScreenKind::DateTime => {
                set(&mut s, 800, 390, (0x24, 0x2e, 0x2f));
                set(&mut s, 800, 137, (0x11, 0x18, 0x19));
                set(&mut s, 955, 733, (0x0d, 0x47, 0x4e));
            }
            ScreenKind::Restore => {
                set(&mut s, 810, 733, (0x9c, 0xcf, 0xd7));
                set(&mut s, 955, 733, (0x11, 0x18, 0x19));
            }
            ScreenKind::Location => {
                set(&mut s, 800, 137, (0x24, 0x2e, 0x2f));
                set(&mut s, 955, 733, (0x0d, 0x47, 0x4e));
            }
            ScreenKind::Lineage => {
                set(&mut s, 300, 137, (0xdd, 0xe7, 0xe9));
                set(&mut s, 800, 137, (0x4d, 0x57, 0x59));
                set(&mut s, 800, 170, (0x24, 0x2e, 0x2f));
                set(&mut s, 1195, 172, (0x58, 0x8f, 0x97));
            }
            ScreenKind::Protect => {
                set(&mut s, 800, 137, (0xd3, 0xdc, 0xde));
                set(&mut s, 800, 150, (0x24, 0x2e, 0x2f));
                set(&mut s, 1100, 302, (0x24, 0x2e, 0x2f));
                set(&mut s, 955, 733, (0x11, 0x18, 0x19));
            }
            ScreenKind::SkipLockDialog => {
                s = fill((0x0d, 0x12, 0x13));
                set(&mut s, 843, 448, (0x6f, 0x94, 0x99));
            }
            ScreenKind::Theme => {
                set(&mut s, 710, 508, (0xb1, 0xcb, 0xd0));
                set(&mut s, 1095, 508, (0x9f, 0xb9, 0xbd));
            }
            ScreenKind::Navigation => {
                set(&mut s, 710, 508, (0xb1, 0xcb, 0xd0));
                set(&mut s, 1095, 508, (0x27, 0x3f, 0x43));
            }
            ScreenKind::Finishing => {
                set(&mut s, 640, 720, (0xca, 0xd4, 0xd6));
            }
            ScreenKind::Home => {
                s = fill((0x1a, 0x2d, 0x31));
                set(&mut s, 640, 400, (0x41, 0x96, 0x9c));
            }
            ScreenKind::LockScreen => paint_lock(&mut s, (0x14, 0x36, 0x37)),
            ScreenKind::Settings => {
                s = fill((0, 0, 0));
                set(&mut s, 60, 400, (0x60, 0xd5, 0xf3));
            }
            ScreenKind::DevOptions => {
                s = fill((0, 0, 0));
                set(&mut s, 60, 400, (0x60, 0xd5, 0xf3));
                set(&mut s, 510, 60, (0xa2, 0xad, 0xaf));
                set(&mut s, 800, 143, (0x26, 0x5a, 0x61));
                set(&mut s, 1220, 143, (0x0d, 0x47, 0x4e));
            }
            ScreenKind::AllowDialog => {
                s = fill((0, 0, 0));
                set(&mut s, 60, 400, (0x26, 0x55, 0x61));
                set(&mut s, 500, 407, (0xe4, 0xe5, 0xe5));
                set(&mut s, 390, 407, (0xa2, 0xad, 0xaf));
                set(&mut s, 640, 300, (0x13, 0x1b, 0x1c));
            }
            ScreenKind::AnrDialog => {}
            ScreenKind::Unknown => {}
        }
        s
    }

    fn test_classic_screen(kind: ScreenKind) -> Screen {
        let mut s = fill((29, 28, 24));
        let gold = (188, 179, 129);
        let bright = (230, 230, 230);
        match kind {
            ScreenKind::Welcome => set(&mut s, 600, 694, (187, 178, 128)),
            ScreenKind::Language => {
                set(&mut s, 904, 365, bright);
                set(&mut s, 1205, 706, gold);
            }
            ScreenKind::DateTime => {
                set(&mut s, 1220, 110, bright);
                set(&mut s, 1205, 706, gold);
            }
            ScreenKind::Restore => {
                set(&mut s, 698, 699, bright);
                set(&mut s, 1205, 706, gold);
            }
            ScreenKind::Location => {
                set(&mut s, 714, 99, gold);
                set(&mut s, 714, 203, gold);
                set(&mut s, 1205, 706, gold);
            }
            ScreenKind::Lineage => {
                set(&mut s, 783, 89, bright);
                set(&mut s, 1205, 706, gold);
            }
            ScreenKind::Protect => {
                set(&mut s, 735, 252, bright);
            }
            ScreenKind::SkipLockDialog => {
                s = fill((13, 12, 6));
                set(&mut s, 758, 438, (244, 235, 184));
            }
            ScreenKind::Theme => {
                set(&mut s, 688, 77, gold);
                set(&mut s, 1205, 706, gold);
            }
            ScreenKind::Navigation => {
                set(&mut s, 688, 377, gold);
                set(&mut s, 1205, 706, gold);
            }
            ScreenKind::Finishing => set(&mut s, 1166, 686, gold),
            ScreenKind::Home => {
                set(&mut s, 45, 8, bright);
                for y in (360..=440).step_by(2) {
                    for x in (570..=710).step_by(2) {
                        set(&mut s, x, y, (156, 150, 65));
                    }
                }
            }
            ScreenKind::LockScreen => paint_lock(&mut s, (70, 60, 20)),
            ScreenKind::Settings => {
                s = fill((47, 46, 36));
                set(&mut s, 100, 100, (0, 0, 0));
                set(&mut s, 60, 400, (228, 174, 255));
            }
            ScreenKind::DevOptions => {
                s = fill((47, 46, 36));
                set(&mut s, 100, 100, (0, 0, 0));
                set(&mut s, 60, 400, (228, 174, 255));
                set(&mut s, 800, 143, (97, 89, 38));
            }
            ScreenKind::AllowDialog => {
                s = fill((13, 12, 6));
                set(&mut s, 500, 407, bright);
                set(&mut s, 390, 407, bright);
            }
            ScreenKind::AnrDialog => {
                s = fill((13, 12, 6));
                set(&mut s, 398, 383, bright);
            }
            ScreenKind::Unknown => {}
        }
        s
    }

    #[test]
    fn parses_ppm_images() {
        let ppm = b"P6\n# comment\n2 2\n255\n\xff\x00\x00\x00\xff\x00\x00\x00\xff\x01\x02\x03";
        let s = Screen::parse_ppm(ppm).unwrap();
        assert_eq!((s.width, s.height), (2, 2));
        assert_eq!(s.pixel(0, 0), (255, 0, 0));
        assert_eq!(s.pixel(1, 0), (0, 255, 0));
        assert_eq!(s.pixel(0, 1), (0, 0, 255));
        assert_eq!(s.pixel(1, 1), (1, 2, 3));
        assert!(Screen::parse_ppm(b"P3\n2 2\n255\n").is_err());
        assert!(Screen::parse_ppm(b"P6\n2 2\n255\n\x00").is_err());
    }

    #[test]
    fn classifies_all_known_screens() {
        for kind in [
            ScreenKind::Welcome,
            ScreenKind::Language,
            ScreenKind::DateTime,
            ScreenKind::Restore,
            ScreenKind::Location,
            ScreenKind::Lineage,
            ScreenKind::Protect,
            ScreenKind::SkipLockDialog,
            ScreenKind::Theme,
            ScreenKind::Navigation,
            ScreenKind::Finishing,
            ScreenKind::Home,
            ScreenKind::LockScreen,
            ScreenKind::Settings,
            ScreenKind::DevOptions,
            ScreenKind::AllowDialog,
            ScreenKind::Unknown,
        ] {
            assert_eq!(classify(&test_screen(kind)), kind, "screen {kind:?}");
        }
    }

    #[test]
    fn classic_screens_are_classified() {
        for kind in [
            ScreenKind::Welcome,
            ScreenKind::Language,
            ScreenKind::DateTime,
            ScreenKind::Restore,
            ScreenKind::Location,
            ScreenKind::Lineage,
            ScreenKind::Protect,
            ScreenKind::SkipLockDialog,
            ScreenKind::Theme,
            ScreenKind::Navigation,
            ScreenKind::Finishing,
            ScreenKind::Home,
            ScreenKind::LockScreen,
            ScreenKind::Settings,
            ScreenKind::DevOptions,
            ScreenKind::AllowDialog,
            ScreenKind::AnrDialog,
            ScreenKind::Unknown,
        ] {
            assert_eq!(
                classify_for(&test_classic_screen(kind), UiLayout::Classic),
                kind,
                "classic screen {kind:?}"
            );
        }
    }

    #[test]
    fn layout_follows_image_version() {
        assert_eq!(UiLayout::for_version("lineage-24.0"), UiLayout::Wide);
        assert_eq!(UiLayout::for_version("lineage-23.2"), UiLayout::Classic);
    }

    #[test]
    fn switch_states_are_recognized() {
        assert_eq!(toggle_state((0x30, 0x69, 0x70)), Some(true));
        assert_eq!(toggle_state((0x0d, 0x47, 0x4e)), Some(true));
        assert_eq!(toggle_state((0xd7, 0xcf, 0x9c)), Some(true));
        assert_eq!(toggle_state((0x3f, 0x49, 0x4b)), Some(false));
        assert_eq!(toggle_state((0x79, 0x77, 0x6d)), Some(false));
        assert_eq!(toggle_state((0x24, 0x2e, 0x2f)), None);
    }

    struct MockUi {
        kind: ScreenKind,
        app_drawer: bool,
        left_scrolled: bool,
        about_open: bool,
        build_taps: u32,
        system_open: bool,
        right_scrolled: bool,
        master_on: bool,
        dev_scrolls: u32,
        usb_on: bool,
        telemetry_on: bool,
    }

    impl MockUi {
        fn new(kind: ScreenKind) -> Self {
            Self {
                kind,
                app_drawer: false,
                left_scrolled: false,
                about_open: false,
                build_taps: 0,
                system_open: false,
                right_scrolled: false,
                master_on: false,
                dev_scrolls: 0,
                usb_on: false,
                telemetry_on: true,
            }
        }
    }

    impl UiDriver for MockUi {
        fn capture(&mut self) -> Result<Screen> {
            let mut s = test_screen(self.kind);
            match self.kind {
                ScreenKind::Lineage => {
                    if !self.telemetry_on {
                        set(&mut s, 1195, 172, (0x3f, 0x49, 0x4b));
                    }
                }
                ScreenKind::DevOptions => {
                    if !self.master_on {
                        set(&mut s, 1220, 143, (0x3f, 0x49, 0x4b));
                    }
                    if self.dev_scrolls >= 2 {
                        let c = if self.usb_on {
                            (0x30, 0x69, 0x70)
                        } else {
                            (0x3f, 0x49, 0x4b)
                        };
                        set(&mut s, 1220, 732, c);
                    } else {
                        set(&mut s, 1220, 732, (0x24, 0x2e, 0x2f));
                    }
                }
                _ => {}
            }
            Ok(s)
        }

        fn click(&mut self, x: u32, y: u32) -> Result<()> {
            match self.kind {
                ScreenKind::Welcome if (x, y) == (1130, 688) => self.kind = ScreenKind::Language,
                ScreenKind::Language if (x, y) == (800, 137) => self.kind = ScreenKind::DateTime,
                ScreenKind::DateTime if (x, y) == (955, 733) => self.kind = ScreenKind::Restore,
                ScreenKind::Restore if (x, y) == (810, 733) => self.kind = ScreenKind::Location,
                ScreenKind::Location if (x, y) == (955, 733) => self.kind = ScreenKind::Lineage,
                ScreenKind::Lineage if (x, y) == (1195, 172) => {
                    self.telemetry_on = !self.telemetry_on
                }
                ScreenKind::Lineage if (x, y) == (955, 733) && !self.telemetry_on => {
                    self.kind = ScreenKind::Protect
                }
                ScreenKind::Protect if (x, y) == (720, 302) => {
                    self.kind = ScreenKind::SkipLockDialog
                }
                ScreenKind::SkipLockDialog if (x, y) == (843, 448) => self.kind = ScreenKind::Theme,
                ScreenKind::Theme if (x, y) == (955, 733) => self.kind = ScreenKind::Navigation,
                ScreenKind::Navigation if (x, y) == (955, 733) => self.kind = ScreenKind::Finishing,
                ScreenKind::Home if self.app_drawer && (x, y) == (845, 343) => {
                    self.kind = ScreenKind::Settings;
                    self.app_drawer = false;
                }
                ScreenKind::Settings => {
                    if self.left_scrolled && !self.about_open && (x, y) == (200, 225) {
                        self.about_open = true;
                    } else if self.about_open && (x, y) == (860, 725) {
                        self.build_taps += 1;
                    } else if self.about_open && (x, y) == (150, 143) {
                        self.system_open = true;
                    } else if self.system_open && self.right_scrolled && (x, y) == (870, 526) {
                        self.kind = ScreenKind::DevOptions;
                    }
                }
                ScreenKind::DevOptions => {
                    if (x, y) == (1220, 143) {
                        self.master_on = true;
                    } else if (x, y) == (1096, 460) {
                        // "Allow development settings?" OK
                    } else if self.dev_scrolls >= 2 && (x, y) == (1220, 732) {
                        self.usb_on = true;
                    } else if (x, y) == (1096, 466) {
                        // "Turn on USB debugging?" OK
                    }
                }
                _ => {}
            }
            Ok(())
        }

        fn drag(&mut self, x1: u32, y1: u32, _x2: u32, _y2: u32) -> Result<()> {
            match self.kind {
                ScreenKind::Finishing | ScreenKind::LockScreen => self.kind = ScreenKind::Home,
                ScreenKind::Home => self.app_drawer = true,
                ScreenKind::Settings => {
                    if x1 == 180 {
                        self.left_scrolled = true;
                    } else if x1 == 860 {
                        self.right_scrolled = true;
                    }
                }
                _ => {}
            }
            let _ = (y1, self.build_taps);
            Ok(())
        }

        fn slow_drag(&mut self, x1: u32, _y1: u32, _x2: u32, _y2: u32) -> Result<()> {
            if self.kind == ScreenKind::Settings && x1 == 180 {
                self.left_scrolled = true;
            } else if self.kind == ScreenKind::Settings && x1 == 860 {
                self.right_scrolled = true;
            } else if self.kind == ScreenKind::DevOptions {
                self.dev_scrolls += 1;
            }
            Ok(())
        }

        fn scroll(&mut self, _x: u32, _y: u32, _ticks: i32) -> Result<()> {
            Ok(())
        }

        fn key(&mut self, _qcode: &str) -> Result<()> {
            Ok(())
        }

        fn sleep_ms(&mut self, _ms: u64) {}
    }

    #[test]
    fn wizard_and_settings_state_machine() {
        let mut ui = MockUi::new(ScreenKind::Welcome);
        let mut progress = |_ev: ProgressEvent| {};
        assert!(run_wizard(
            &mut ui,
            &mut progress,
            Duration::from_millis(100),
            UiLayout::Wide
        )
        .unwrap());
        assert_eq!(ui.kind, ScreenKind::Home);
        assert!(!ui.telemetry_on);
        assert!(run_settings(&mut ui, &mut progress, UiLayout::Wide).unwrap());
        assert_eq!(ui.kind, ScreenKind::DevOptions);
        assert!(ui.master_on);
        assert!(ui.usb_on);
        assert!(ui.build_taps >= 7);
    }

    #[test]
    fn wizard_accepts_finished_home_screen() {
        let mut ui = MockUi::new(ScreenKind::Home);
        let mut progress = |_ev: ProgressEvent| {};
        assert!(run_wizard(
            &mut ui,
            &mut progress,
            Duration::from_millis(50),
            UiLayout::Wide
        )
        .unwrap());
        assert_eq!(ui.kind, ScreenKind::Home);
    }

    #[test]
    fn wizard_unlocks_reused_lock_screen() {
        let mut ui = MockUi::new(ScreenKind::LockScreen);
        let mut progress = |_ev: ProgressEvent| {};
        assert!(run_wizard(
            &mut ui,
            &mut progress,
            Duration::from_secs(2),
            UiLayout::Wide
        )
        .unwrap());
        assert_eq!(ui.kind, ScreenKind::Home);
    }

    #[test]
    fn wizard_accepts_resumed_settings() {
        let mut ui = MockUi::new(ScreenKind::Settings);
        let mut progress = |_ev: ProgressEvent| {};
        assert!(run_wizard(
            &mut ui,
            &mut progress,
            Duration::from_millis(100),
            UiLayout::Wide
        )
        .unwrap());
        assert_eq!(ui.kind, ScreenKind::Settings);
    }

    #[test]
    fn wizard_gives_up_on_unknown_screen() {
        let mut ui = MockUi::new(ScreenKind::Unknown);
        let mut progress = |_ev: ProgressEvent| {};
        assert!(!run_wizard(
            &mut ui,
            &mut progress,
            Duration::from_millis(50),
            UiLayout::Wide
        )
        .unwrap());
    }
}
