// SPDX-License-Identifier: GPL-3.0-or-later
//! Backend interface shared by the CLI and (later) the GUI.

use crate::error::Result;
use serde::{Deserialize, Serialize};

/// One Android version offered by a backend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionInfo {
    pub id: String,
    /// Product family: `LineageOS`, `Android-x86` or `CM-x86`.
    #[serde(default = "default_family")]
    pub family: String,
    pub lineage: String,
    pub android: String,
    pub arch: String,
    pub label: String,
    pub recommended: bool,
    /// Very old builds that may not boot or run well.
    #[serde(default)]
    pub experimental: bool,
    pub notes: Vec<String>,
    /// Download size in MB (the image is downloaded when first needed).
    pub size_mb: u64,
    pub source: String,
    pub license: String,
    /// `disk` (UEFI VM image) or `iso` (legacy BIOS ISO install).
    #[serde(default = "default_disk_kind")]
    pub kind: String,
    /// True when Pocketdroid can finish Android's first-run setup for this image.
    #[serde(default)]
    pub automatic_setup: bool,
}

fn default_family() -> String {
    "LineageOS".to_string()
}

fn default_disk_kind() -> String {
    "disk".to_string()
}

/// Result of one host check (for `doctor` and the GUI check page).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostCheck {
    pub id: String,
    pub title: String,
    pub ok: bool,
    pub detail: String,
    pub fix: Option<String>,
    /// True when no instance can run until this is fixed.
    pub fatal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRequest {
    pub name: String,
    pub version_id: String,
    /// `x86_64` or `arm64`. Empty means "host default".
    pub arch: String,
    pub cpus: u32,
    pub ram_mb: u32,
    pub storage_gb: u32,
    /// `auto`, `hardware` or `software`.
    pub gpu_mode: String,
    pub language: String,
    /// `dark` or `light`.
    pub theme: String,
    /// IANA time zone name, for example `Europe/Berlin`.
    pub timezone: String,
    /// Screen width in pixels (see `display`).
    pub width: u32,
    /// Screen height in pixels.
    pub height: u32,
    /// Screen density in dpi.
    pub dpi: u32,
}

impl Default for CreateRequest {
    fn default() -> Self {
        Self {
            name: String::new(),
            version_id: "lineage-24.0".to_string(),
            arch: String::new(),
            cpus: 2,
            ram_mb: 3072,
            storage_gb: 16,
            gpu_mode: "auto".to_string(),
            language: "en-US".to_string(),
            theme: "dark".to_string(),
            timezone: "UTC".to_string(),
            width: crate::display::DEFAULT_WIDTH,
            height: crate::display::DEFAULT_HEIGHT,
            dpi: crate::display::DEFAULT_DPI,
        }
    }
}

/// Result of the automatic first-run setup (D-026).
pub struct SetupOutcome {
    /// True when Android is set up and adb works.
    pub done: bool,
    /// Plain-language result for the user.
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum StartMode {
    /// Show the Android screen in a window (default when a desktop is present).
    Window,
    /// No window; run in the background (tray/daemon or server use).
    Headless,
    /// No native QEMU window; serve the Android screen on localhost for the GUI device frame.
    Framed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartOptions {
    pub mode: StartMode,
    /// Optional guest screen size for this start (automatic setup runs at 1280x800).
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

impl Default for StartOptions {
    fn default() -> Self {
        Self {
            mode: StartMode::Window,
            width: None,
            height: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceState {
    pub running: bool,
    /// True when the machine is frozen with `pause` (Android does not run until `resume`).
    pub paused: bool,
    pub pid: Option<u32>,
    pub adb_port: Option<u16>,
    pub qmp_port: Option<u16>,
    pub headless: Option<bool>,
    /// Accelerator in use (`kvm`, `whpx`, `hvf`, `tcg`).
    pub accel: Option<String>,
    /// Localhost port of the screen stream in framed mode.
    pub vnc_port: Option<u16>,
}

impl InstanceState {
    pub fn stopped() -> Self {
        Self {
            running: false,
            paused: false,
            pid: None,
            adb_port: None,
            qmp_port: None,
            headless: None,
            accel: None,
            vnc_port: None,
        }
    }
}

/// Progress events for long steps (downloads, image extraction).
#[derive(Debug, Clone)]
pub enum ProgressEvent {
    Step(String),
    Bytes {
        label: String,
        done: u64,
        total: u64,
        /// Bytes per second (0 when unknown).
        speed: u64,
    },
    Done,
}

pub type ProgressSink<'a> = &'a mut dyn FnMut(ProgressEvent);

/// The interface a VM/container backend implements. Phase 1 has one backend (QEMU).
pub trait Backend {
    fn name(&self) -> &'static str;

    /// Versions this backend can run on this host.
    fn versions(&self) -> Vec<VersionInfo>;

    /// Check the PC and report what is missing, in plain words.
    fn host_checks(&self) -> Vec<HostCheck>;

    fn create_instance(&self, req: &CreateRequest, progress: ProgressSink) -> Result<crate::instance::InstanceConfig>;
    fn start_instance(&self, id: &str, opts: &StartOptions) -> Result<InstanceState>;
    fn stop_instance(&self, id: &str) -> Result<()>;
    fn pause_instance(&self, id: &str) -> Result<()>;
    fn resume_instance(&self, id: &str) -> Result<()>;
    fn instance_state(&self, id: &str) -> Result<InstanceState>;
    fn clone_instance(&self, id: &str, new_name: &str) -> Result<crate::instance::InstanceConfig>;
    fn rename_instance(&self, id: &str, new_name: &str) -> Result<crate::instance::InstanceConfig>;
    fn delete_instance(&self, id: &str) -> Result<()>;

    /// The adb serial (`127.0.0.1:<port>`) of a running instance, or `None` when stopped.
    fn adb_serial(&self, id: &str) -> Result<Option<String>>;

    /// Finish Android's first-run setup automatically (D-026): start the instance headless,
    /// drive the welcome screen through QMP, turn on USB debugging, tap Allow, apply the
    /// chosen language/theme/time zone, then shut down. Returns `done: false` with a plain
    /// message when the screen flow did not match (the user can finish it in a window).
    fn first_run_setup(&self, id: &str, progress: ProgressSink) -> Result<SetupOutcome>;
}
