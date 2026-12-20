// SPDX-License-Identifier: GPL-3.0-or-later
//! Pocketdroid core: shared by the CLI and the GUI.

pub mod adb;
pub mod addons;
pub mod archive;
pub mod backend;
pub mod config;
pub mod display;
pub mod download;
pub mod error;
pub mod instance;
pub mod process;
pub mod qemu_setup;
pub mod scrcpy;

pub use error::{PdError, Result};
