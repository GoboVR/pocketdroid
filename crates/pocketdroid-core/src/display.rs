// SPDX-License-Identifier: GPL-3.0-or-later
//! Android screen shapes (phone, tablet, desktop) and their checks.
//!
//! The screen size is fixed when an Android instance is created. It is part of the ready-image
//! key (D-032), so an instance only reuses a clean image with the same screen size.

use crate::error::{PdError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayPreset {
    /// Id used on the command line and in the GUI.
    pub id: &'static str,
    /// Plain name shown to the user.
    pub label: &'static str,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    /// `phone`, `tablet` or `desktop` (the device frame style in the GUI).
    pub kind: &'static str,
}

pub const DEFAULT_WIDTH: u32 = 1280;
pub const DEFAULT_HEIGHT: u32 = 800;
pub const DEFAULT_DPI: u32 = 240;

pub const PRESETS: &[DisplayPreset] = &[
    DisplayPreset {
        id: "desktop",
        label: "Desktop (wide)",
        width: DEFAULT_WIDTH,
        height: DEFAULT_HEIGHT,
        dpi: DEFAULT_DPI,
        kind: "desktop",
    },
    DisplayPreset {
        id: "phone",
        label: "Phone",
        width: 720,
        height: 1560,
        dpi: 320,
        kind: "phone",
    },
    DisplayPreset {
        id: "tablet",
        label: "Tablet",
        width: 1200,
        height: 1920,
        dpi: 240,
        kind: "tablet",
    },
];

pub fn preset(id: &str) -> Option<&'static DisplayPreset> {
    let id = id.trim().to_ascii_lowercase();
    PRESETS.iter().find(|p| p.id == id)
}

pub fn kind_for(width: u32, height: u32) -> &'static str {
    if height > width {
        if width <= 900 {
            "phone"
        } else {
            "tablet"
        }
    } else {
        "desktop"
    }
}

pub fn is_default(width: u32, height: u32, dpi: u32) -> bool {
    width == DEFAULT_WIDTH && height == DEFAULT_HEIGHT && dpi == DEFAULT_DPI
}

/// Check that a screen size is usable in the VM and readable on the desktop.
pub fn validate_display(width: u32, height: u32, dpi: u32) -> Result<()> {
    if !(320..=2560).contains(&width) || !(320..=2560).contains(&height) {
        return Err(PdError::new(
            "invalid_config",
            "Choose a screen size between 320 and 2560 pixels wide and high.",
        ));
    }
    if u64::from(width) * u64::from(height) > 4_200_000 {
        return Err(PdError::new(
            "invalid_config",
            "That screen size is too large for software graphics. Choose a smaller screen size.",
        ));
    }
    if !(96..=640).contains(&dpi) {
        return Err(PdError::new(
            "invalid_config",
            "Choose a screen density between 96 and 640 dpi.",
        ));
    }
    Ok(())
}

/// Read a preset id (`desktop`, `phone`, `tablet`) or a custom `WIDTHxHEIGHT@DPI` value.
pub fn resolve(spec: &str) -> Result<(u32, u32, u32)> {
    let text = spec.trim().to_ascii_lowercase();
    if let Some(p) = preset(&text) {
        return Ok((p.width, p.height, p.dpi));
    }
    let bad = || {
        PdError::new(
            "invalid_config",
            format!("Unknown screen shape \"{spec}\"."),
        )
        .with_fix("Use desktop, phone or tablet, or a size like 720x1560@320.")
    };
    let (size, dpi) = text.split_once('@').ok_or_else(bad)?;
    let (w, h) = size.split_once('x').ok_or_else(bad)?;
    let width: u32 = w.parse().map_err(|_| bad())?;
    let height: u32 = h.parse().map_err(|_| bad())?;
    let dpi: u32 = dpi.parse().map_err(|_| bad())?;
    validate_display(width, height, dpi)?;
    Ok((width, height, dpi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid_and_resolvable() {
        for p in PRESETS {
            validate_display(p.width, p.height, p.dpi).unwrap();
            assert_eq!(resolve(p.id).unwrap(), (p.width, p.height, p.dpi));
            assert_eq!(kind_for(p.width, p.height), p.kind);
        }
        assert_eq!(resolve("phone").unwrap(), (720, 1560, 320));
        assert_eq!(resolve("tablet").unwrap(), (1200, 1920, 240));
        assert_eq!(resolve("desktop").unwrap(), (1280, 800, 240));
        assert_eq!(resolve("1080x1920@320").unwrap(), (1080, 1920, 320));
        assert_eq!(kind_for(1280, 800), "desktop");
        assert_eq!(kind_for(720, 1560), "phone");
        assert_eq!(kind_for(1200, 1920), "tablet");
    }

    #[test]
    fn bad_screen_shapes_are_rejected() {
        assert!(resolve("watch").is_err());
        assert!(resolve("100x100@240").is_err());
        assert!(resolve("720x1560").is_err());
        assert!(resolve("2560x2560@240").is_err());
        assert!(resolve("1280x800@9999").is_err());
        assert!(validate_display(1280, 800, 0).is_err());
    }
}
