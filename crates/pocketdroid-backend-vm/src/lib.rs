// SPDX-License-Identifier: GPL-3.0-or-later
//! QEMU virtual-machine backend for Pocketdroid.

pub mod backend;
pub mod catalog;
pub mod legacy;
pub mod presetup;
pub mod qemu;
pub mod qmp;
pub mod ready_image;
pub mod runtime;

pub use backend::VmBackend;
