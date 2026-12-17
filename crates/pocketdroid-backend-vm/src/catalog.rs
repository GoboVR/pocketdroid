// SPDX-License-Identifier: GPL-3.0-or-later
//! Pinned LineageOS image catalog (downloaded on demand, SHA-256 verified).

use pocketdroid_core::backend::VersionInfo;

/// Where the prebuilt LineageOS VM images come from (GPL-3.0, GitHub-attested releases).
pub const IMAGE_REPO: &str = "https://github.com/jqssun/android-lineage-qemu";
pub const IMAGE_LICENSE: &str = "GPL-3.0";

#[derive(Debug, Clone, Copy)]
pub struct ImageAsset {
    pub version_id: &'static str,
    pub lineage: &'static str,
    pub android: &'static str,
    /// `x86_64` or `arm64`
    pub arch: &'static str,
    pub release_tag: &'static str,
    pub released: &'static str,
    pub file_name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    /// Exact size in bytes.
    pub size: u64,
    pub recommended: bool,
    pub notes: &'static [&'static str],
}

const GH: &str = "https://github.com/jqssun/android-lineage-qemu/releases/download";

pub const IMAGES: &[ImageAsset] = &[
    ImageAsset {
        version_id: "lineage-24.0",
        lineage: "24.0",
        android: "17",
        arch: "x86_64",
        release_tag: "v2026.11.29",
        released: "2026-11-29",
        file_name: "UTM-VM-lineage-24.0-20261129-jqssun-virtio_x86_64.zip",
        url: "https://github.com/jqssun/android-lineage-qemu/releases/download/v2026.11.29/UTM-VM-lineage-24.0-20261129-jqssun-virtio_x86_64.zip",
        sha256: "bb0450881e04fce211a26508009a997d0b6cefed7ac28cca17356f933798f398",
        size: 1_204_068_903,
        recommended: true,
        notes: &[
            "Recommended: newest LineageOS branch with security updates",
            "Runs x86_64 apps. ARM apps (32-bit and 64-bit) do not run: this build has no ARM translator",
            "First boot takes a few minutes",
        ],
    },
    ImageAsset {
        version_id: "lineage-24.0",
        lineage: "24.0",
        android: "17",
        arch: "arm64",
        release_tag: "v2026.11.29",
        released: "2026-11-29",
        file_name: "UTM-VM-lineage-24.0-20261129-jqssun-virtio_arm64only.zip",
        url: "https://github.com/jqssun/android-lineage-qemu/releases/download/v2026.11.29/UTM-VM-lineage-24.0-20261129-jqssun-virtio_arm64only.zip",
        sha256: "a3f70a6fb2b354fe15a18daeaaeae55617d0436c5e4a1e40b710adf51fcc2480",
        size: 1_122_574_226,
        recommended: true,
        notes: &[
            "Recommended on Apple Silicon and other ARM64 computers",
            "First boot takes a few minutes",
        ],
    },
    ImageAsset {
        version_id: "lineage-23.2",
        lineage: "23.2",
        android: "16",
        arch: "x86_64",
        release_tag: "v2026.10.18",
        released: "2026-10-19",
        file_name: "UTM-VM-lineage-23.2-20261019-jqssun-virtio_x86_64.zip",
        url: "https://github.com/jqssun/android-lineage-qemu/releases/download/v2026.10.18/UTM-VM-lineage-23.2-20261019-jqssun-virtio_x86_64.zip",
        sha256: "ec30d2131862137ec7eab047cb8b9a03ae6c14e9be43bfef188c2f8763042b7b",
        size: 1_194_082_582,
        recommended: false,
        notes: &[
            "Older LineageOS branch (Android 16)",
            "Try this if an app does not work on Android 17",
            "Runs x86_64 apps. ARM apps (32-bit and 64-bit) do not run: this build has no ARM translator",
        ],
    },
    ImageAsset {
        version_id: "lineage-23.2",
        lineage: "23.2",
        android: "16",
        arch: "arm64",
        release_tag: "v2026.10.18",
        released: "2026-10-19",
        file_name: "UTM-VM-lineage-23.2-20261019-jqssun-virtio_arm64only.zip",
        url: "https://github.com/jqssun/android-lineage-qemu/releases/download/v2026.10.18/UTM-VM-lineage-23.2-20261019-jqssun-virtio_arm64only.zip",
        sha256: "171c0d215899d68f070fd45aea05ddb25737cf4ff16a25468e7cafbc65f4d8c9",
        size: 1_121_501_784,
        recommended: false,
        notes: &[
            "Older LineageOS branch (Android 16)",
            "Try this if an app does not work on Android 17",
        ],
    },
];

#[allow(dead_code)]
const _: &str = GH;

/// The guest architecture for this host.
pub fn host_guest_arch() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    {
        "arm64"
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        "x86_64"
    }
}

pub fn find_image(version_id: &str, arch: &str) -> Option<&'static ImageAsset> {
    IMAGES
        .iter()
        .find(|a| a.version_id == version_id && a.arch == arch)
}

/// All versions available for a guest architecture, recommended first.
pub fn versions_for_arch(arch: &str) -> Vec<VersionInfo> {
    let mut out: Vec<VersionInfo> = IMAGES
        .iter()
        .filter(|a| a.arch == arch)
        .map(|a| VersionInfo {
            id: a.version_id.to_string(),
            lineage: a.lineage.to_string(),
            android: a.android.to_string(),
            arch: a.arch.to_string(),
            label: format!("LineageOS {} (Android {})", a.lineage, a.android),
            recommended: a.recommended,
            notes: a.notes.iter().map(|s| s.to_string()).collect(),
            size_mb: a.size / 1_000_000,
            source: format!("{IMAGE_REPO} ({}, {})", a.release_tag, a.released),
            license: IMAGE_LICENSE.to_string(),
        })
        .collect();
    out.sort_by(|a, b| {
        b.recommended
            .cmp(&a.recommended)
            .then_with(|| b.lineage.cmp(&a.lineage))
    });
    out
}

pub fn recommended_image(arch: &str) -> Option<&'static ImageAsset> {
    IMAGES.iter().find(|a| a.arch == arch && a.recommended)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_complete_and_pinned() {
        for a in IMAGES {
            assert!(!a.version_id.is_empty());
            assert!(a.url.starts_with("https://"), "image url must be https");
            assert_eq!(a.sha256.len(), 64, "sha256 for {} {}", a.version_id, a.arch);
            assert!(a.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(a.size > 0);
            assert!(a.recommended || !a.notes.is_empty());
        }
        let v = versions_for_arch("x86_64");
        assert!(v.len() >= 2);
        assert!(v[0].recommended);
        assert_eq!(v[0].id, "lineage-24.0");
        assert!(find_image("lineage-24.0", "arm64").is_some());
        assert!(find_image("nope", "x86_64").is_none());
    }
}
