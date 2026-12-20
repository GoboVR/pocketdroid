// SPDX-License-Identifier: GPL-3.0-or-later
//! Command definitions.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "pocketdroid",
    version,
    about = "Pocketdroid: free, open-source LineageOS Android virtual machines",
    long_about = "Pocketdroid makes it easy to run LineageOS (Android) in a virtual machine on Windows, Linux and macOS.\n\nStart with `pocketdroid doctor`, then `pocketdroid create \"My Android\"`, then `pocketdroid start \"My Android\"`."
)]
pub struct Cli {
    /// Print machine-readable JSON (for scripts)
    #[arg(long, global = true)]
    pub json: bool,

    /// Answer yes to confirmation questions
    #[arg(long, short = 'y', global = true)]
    pub yes: bool,

    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
    /// List your Android instances
    List,

    /// Show the LineageOS versions Pocketdroid can run
    Versions,

    /// Create a new Android instance (downloads the LineageOS image on first use)
    Create {
        /// Name for the new instance
        name: String,
        /// LineageOS version id (see `pocketdroid versions`)
        #[arg(long, default_value = "lineage-24.0")]
        version: String,
        /// Guest architecture: x86_64 or arm64 (default: this PC)
        #[arg(long)]
        arch: Option<String>,
        /// CPU cores (default: 2)
        #[arg(long)]
        cpus: Option<u32>,
        /// Memory in MB (default: 3072)
        #[arg(long)]
        ram: Option<u32>,
        /// Storage in GB (default: 16)
        #[arg(long)]
        storage: Option<u32>,
        /// GPU mode: auto, hardware or software
        #[arg(long)]
        gpu: Option<String>,
        /// Language, for example en-US
        #[arg(long)]
        language: Option<String>,
        /// Theme: dark or light (default: dark)
        #[arg(long)]
        theme: Option<String>,
        /// Time zone name, for example Europe/Berlin (default: this PC's time zone)
        #[arg(long)]
        timezone: Option<String>,
        /// Screen shape: desktop (wide), phone, tablet, or WIDTHxHEIGHT@DPI
        #[arg(long, default_value = "desktop")]
        display: String,
        /// Skip the automatic first-run setup (finish the Android welcome screen yourself)
        #[arg(long)]
        no_setup: bool,
    },

    /// Finish the automatic first-run setup of an instance (welcome screen, USB debugging, Allow)
    Setup { instance: String },

    /// Start an Android instance
    Start {
        /// Instance name (or id)
        instance: String,
        /// Run without showing the Android window (background mode)
        #[arg(long)]
        headless: bool,
        /// Serve the screen on localhost for the Pocketdroid device frame (used by the GUI)
        #[arg(long)]
        framed: bool,
    },

    /// Stop an Android instance (asks Android to shut down, then stops it)
    Stop { instance: String },

    /// Stop and start an Android instance again
    Restart {
        instance: String,
        #[arg(long)]
        headless: bool,
        #[arg(long)]
        framed: bool,
    },

    /// Pause a running instance (freezes it for now)
    Pause { instance: String },

    /// Resume a paused instance
    Resume { instance: String },

    /// Show an instance's state, or the state of all instances
    Status { instance: Option<String> },

    /// Delete an instance and all its data
    Delete {
        instance: String,
        /// Do not ask for confirmation (dangerous)
        #[arg(long)]
        force: bool,
    },

    /// Copy an instance (must be stopped)
    Clone {
        instance: String,
        new_name: String,
    },

    /// Give an instance a new name
    Rename {
        instance: String,
        new_name: String,
    },

    /// Open a shell inside Android
    Shell {
        instance: String,
        #[arg(last = true, trailing_var_arg = true)]
        args: Vec<String>,
    },

    /// Run any adb command against an instance, for example: pocketdroid adb MyAndroid -- devices -l
    Adb {
        instance: String,
        #[arg(last = true, trailing_var_arg = true)]
        args: Vec<String>,
    },

    /// Install an .apk file into an instance
    Install {
        instance: String,
        file: PathBuf,
    },

    /// List the user apps installed on a running Android instance
    Apps { instance: String },

    /// Open an installed app on a running Android instance
    Launch {
        instance: String,
        /// App package name, for example org.fdroid.fdroid
        package: String,
    },

    /// Open an installed app in its own scrcpy window on this PC
    AppWindow {
        instance: String,
        /// App package name, for example org.fdroid.fdroid
        package: String,
    },

    /// Uninstall an app from a running Android instance
    Uninstall {
        instance: String,
        /// App package name, for example org.fdroid.fdroid
        package: String,
    },

    /// Show the state of GApps, microG, Magisk and SuperSU on a running Android instance
    Addons { instance: String },

    /// Show the manual install or remove steps for an add-on after you confirm
    Addon {
        instance: String,
        /// Add-on id: gapps, microg, magisk or supersu
        addon: String,
        /// What to show: install or remove
        action: String,
    },

    /// Copy a file or folder into Android
    Push {
        instance: String,
        local: PathBuf,
        remote: String,
    },

    /// Copy a file or folder out of Android
    Pull {
        instance: String,
        remote: String,
        local: PathBuf,
    },

    /// Save a screenshot of the Android screen to a PNG file
    Screenshot {
        instance: String,
        out: PathBuf,
    },

    /// Show the Android log (logcat)
    Logcat {
        instance: String,
        #[arg(last = true, trailing_var_arg = true)]
        args: Vec<String>,
    },

    /// Control Pocketdroid Link on a running Android instance
    Link {
        /// Instance name (or id)
        instance: String,
        /// Action: install, start, status, notifications or foreground
        #[arg(default_value = "status")]
        action: String,
        /// Maximum number of notifications to list (1-100)
        #[arg(long)]
        limit: Option<u32>,
        /// Path to the Pocketdroid Link APK for install
        #[arg(long)]
        apk: Option<PathBuf>,
    },

    /// Check this PC and explain what is missing in plain words
    Doctor,

    /// Install QEMU and the missing virtual-machine parts for this PC (asks for your password on Linux)
    InstallQemu {
        /// Only show the install command; do not run it
        #[arg(long)]
        dry_run: bool,
    },

    /// Show where Pocketdroid keeps its files
    Info,
}
