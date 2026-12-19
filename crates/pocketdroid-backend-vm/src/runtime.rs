// SPDX-License-Identifier: GPL-3.0-or-later
//! Runtime state of a running instance (PID, ports).

use pocketdroid_core::config::Store;
use pocketdroid_core::error::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeInfo {
    pub pid: u32,
    pub marker: String,
    pub adb_port: u16,
    pub fastboot_port: u16,
    pub qmp_port: u16,
    pub headless: bool,
    pub started_at: u64,
    #[serde(default)]
    pub accel: String,
    #[serde(default)]
    pub vnc_port: Option<u16>,
}

pub fn runtime_path(store: &Store, id: &str) -> PathBuf {
    store.instance_dir(id).join("runtime.json")
}

pub fn read_runtime(store: &Store, id: &str) -> Option<RuntimeInfo> {
    let text = fs::read_to_string(runtime_path(store, id)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write_runtime(store: &Store, id: &str, info: &RuntimeInfo) -> Result<()> {
    let path = runtime_path(store, id);
    let text = serde_json::to_string_pretty(info).unwrap_or_default();
    fs::write(path, text)?;
    Ok(())
}

pub fn clear_runtime(store: &Store, id: &str) {
    let _ = fs::remove_file(runtime_path(store, id));
}
