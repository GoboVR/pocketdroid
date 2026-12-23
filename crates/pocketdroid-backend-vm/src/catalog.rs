// SPDX-License-Identifier: GPL-3.0-or-later
//! Pinned Android image catalog (downloaded on demand, SHA-256 verified).
//!
//! Two image families are in the catalog (D-033, D-035):
//! - LineageOS `virtio_*` VM images (jqssun, GPL-3.0): UEFI + virtio disks, automatic setup.
//! - Android-x86 / CM-x86 ISOs (archive.org copies of the Android-x86 project releases,
//!   Apache-2.0): legacy BIOS + ISO install, manual setup.
//! - LineageOS TV x86 (GPL-3.0): legacy BIOS ISO with the BlissOS graphical installer,
//!   manual install in the window.

use pocketdroid_core::backend::VersionInfo;

/// Where the prebuilt LineageOS VM images come from (GPL-3.0, GitHub-attested releases).
pub const IMAGE_REPO: &str = "https://github.com/jqssun/android-lineage-qemu";
pub const IMAGE_LICENSE: &str = "GPL-3.0";

/// Archive copy of the official Android-x86 ISO releases.
pub const ANDROID_X86_REPO: &str = "https://archive.org/details/android-x86-some-releases";
pub const ANDROID_X86_LICENSE: &str = "Apache-2.0";

/// Android-x86 releases hosted on SourceForge.
pub const ANDROID_X86_SOURCEFORGE_REPO: &str = "https://sourceforge.net/projects/android-x86/files/";
/// Archive copies of the CM-x86 ISO releases.
pub const CM_X86_REPO: &str = "https://archive.org/details/sjarb_cm14.1r5";
pub const CM_X86_LICENSE: &str = "Apache-2.0";

/// Bliss OS FOSS Generic ISO releases hosted on SourceForge.
pub const BLISS_OS_REPO: &str = "https://sourceforge.net/projects/blissos-x86/files/";
pub const BLISS_OS_LICENSE: &str = "GPL-3.0";

/// LineageOS TV x86 ISO releases hosted on SourceForge.
pub const LINEAGE_TV_REPO: &str = "https://sourceforge.net/projects/lineageos-tv-x86/files/";
pub const LINEAGE_TV_LICENSE: &str = "GPL-3.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    /// UEFI boot, two virtio qcow2 disks and UEFI variables inside a ZIP.
    UefiQcow2Zip,
    /// Legacy BIOS boot of an ISO; Android-x86 installs itself onto one qcow2 disk.
    LegacyIso,
}

#[derive(Debug, Clone, Copy)]
pub struct ImageAsset {
    pub version_id: &'static str,
    /// Product family shown to the user: `LineageOS`, `LineageOS TV`, `Bliss OS`, `Android-x86` or `CM-x86`.
    pub family: &'static str,
    /// Release name inside the family, for example `24.0`, `4.4-r5` or `14.1-r5`.
    pub lineage: &'static str,
    pub android: &'static str,
    /// Guest architecture: `x86_64` or `arm64`. Old 32-bit x86 ISOs use `x86_64` on x86 PCs.
    pub arch: &'static str,
    pub release_tag: &'static str,
    pub released: &'static str,
    pub file_name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    /// Exact size in bytes.
    pub size: u64,
    pub recommended: bool,
    /// Shown with an Experimental label (very old builds, not fully tested).
    pub experimental: bool,
    pub kind: ImageKind,
    pub notes: &'static [&'static str],
}

pub const IMAGES: &[ImageAsset] = &[
    ImageAsset {
        version_id: "lineage-24.0",
        family: "LineageOS",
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
        experimental: false,
        kind: ImageKind::UefiQcow2Zip,
        notes: &[
            "Recommended: newest LineageOS branch with security updates",
            "Runs x86_64 apps. ARM apps (32-bit and 64-bit) do not run: this build has no ARM translator",
            "First boot takes a few minutes",
        ],
    },
    ImageAsset {
        version_id: "lineage-24.0",
        family: "LineageOS",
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
        experimental: false,
        kind: ImageKind::UefiQcow2Zip,
        notes: &[
            "Recommended on Apple Silicon and other ARM64 computers",
            "First boot takes a few minutes",
        ],
    },
    ImageAsset {
        version_id: "lineage-23.2",
        family: "LineageOS",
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
        experimental: false,
        kind: ImageKind::UefiQcow2Zip,
        notes: &[
            "Older LineageOS branch (Android 16)",
            "Try this if an app does not work on Android 17",
            "Runs x86_64 apps. ARM apps (32-bit and 64-bit) do not run: this build has no ARM translator",
        ],
    },
    ImageAsset {
        version_id: "lineage-23.2",
        family: "LineageOS",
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
        experimental: false,
        kind: ImageKind::UefiQcow2Zip,
        notes: &[
            "Older LineageOS branch (Android 16)",
            "Try this if an app does not work on Android 17",
        ],
    },
    ImageAsset {
        version_id: "bliss-16",
        family: "Bliss OS",
        lineage: "16.9.7",
        android: "13",
        arch: "x86_64",
        release_tag: "BlissOS16 FOSS Generic",
        released: "2024-10-11",
        file_name: "Bliss-v16.9.7-x86_64-OFFICIAL-foss-20241011.iso",
        url: "https://sourceforge.net/projects/blissos-x86/files/Official/BlissOS16/FOSS/Generic/Bliss-v16.9.7-x86_64-OFFICIAL-foss-20241011.iso/download",
        sha256: "735cb962ec6bd92b62eb82a812831a38d79a0dfdf12b7973d2d0f7ab001ba68e",
        size: 2_342_518_784,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Bliss OS 16.9.7 (Android 13), 64-bit FOSS build",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "Android graphics use a virtio GPU at 1280x800 (the default screen shape)",
            "No automatic setup: choose a home app on the first screen in the window; adb works after boot",
            "No Google apps; archived image, no updates",
        ],
    },
    ImageAsset {
        version_id: "bliss-15",
        family: "Bliss OS",
        lineage: "15.9.2",
        android: "12L",
        arch: "x86_64",
        release_tag: "BlissOS15 FOSS Generic",
        released: "2024-10-11",
        file_name: "Bliss-v15.9.2-x86_64-OFFICIAL-foss-20241011.iso",
        url: "https://sourceforge.net/projects/blissos-x86/files/Official/BlissOS15/FOSS/Generic/Bliss-v15.9.2-x86_64-OFFICIAL-foss-20241011.iso/download",
        sha256: "686d53f5f270ac2924430a88f9fb94085936a45fcff849044fade792fa39739b",
        size: 2_019_557_376,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Bliss OS 15.9.2 (Android 12L), 64-bit FOSS build",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "Android graphics use a virtio GPU at 1280x800 (the default screen shape)",
            "No automatic setup: choose a home app on the first screen in the window; adb works after boot",
            "No Google apps; archived image, no updates",
        ],
    },
    ImageAsset {
        version_id: "bliss-14",
        family: "Bliss OS",
        lineage: "14.10.3",
        android: "11",
        arch: "x86_64",
        release_tag: "BlissOS14 FOSS Generic",
        released: "2024-10-12",
        file_name: "Bliss-v14.10.3-x86_64-OFFICIAL-foss-20241012.iso",
        url: "https://sourceforge.net/projects/blissos-x86/files/Official/BlissOS14/FOSS/Generic/Bliss-v14.10.3-x86_64-OFFICIAL-foss-20241012.iso/download",
        sha256: "44e4144a3d31f8233a5826b6a5079c4514589286a2f9b59bdf8d303d10e8f577",
        size: 2_040_528_896,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Bliss OS 14.10.3 (Android 11), 64-bit FOSS build",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "Android graphics use a virtio GPU at 1280x800 (the default screen shape)",
            "No automatic setup: Android boots to the lock screen; USB debugging is off by default",
            "No Google apps; archived image, no updates",
        ],
    },
    ImageAsset {
        version_id: "lineage-tv-21.0",
        family: "LineageOS TV",
        lineage: "21.0",
        android: "14",
        arch: "x86_64",
        release_tag: "20260331-01-alpha",
        released: "2026-03-31",
        file_name: "lineage-21.0-20260331-UNOFFICIAL-x86_64_tv-signed.iso",
        url: "https://sourceforge.net/projects/lineageos-tv-x86/files/lineage-21.0/x86_64_tv/lineage-21.0-20260331-UNOFFICIAL-x86_64_tv-signed.iso/download",
        sha256: "29c44bb7bb0cb6531a11e3778377c985c4c96b881b2666fba3901e4c21d67bc2",
        size: 2_630_580_224,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "LineageOS TV 21.0 (Android 14) with the Android TV interface, 64-bit",
            "Alpha community build; Google apps are not included",
            "Installs by hand: start it in a window, pick Install LineageOS 21.0, open Install BlissOS, choose GRUB and Erase disk, then Install and Finish",
            "After the install, start it again; Pocketdroid boots the installed disk",
            "No automatic setup: turn on USB debugging by hand if you want adb",
        ],
    },
    ImageAsset {
        version_id: "android-x86-4.4",
        family: "Android-x86",
        lineage: "4.4-r5",
        android: "4.4",
        arch: "x86_64",
        release_tag: "4.4-r5",
        released: "2016-02-06",
        file_name: "android-x86-4.4-r5.iso",
        url: "https://sourceforge.net/projects/android-x86/files/Release%204.4/android-x86-4.4-r5.iso/download",
        sha256: "d481150d8de1161e1a1d6f270e535b55fc2ecd94c43d9459c9cfe913e000f7c1",
        size: 462_422_016,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Old Android 4.4 (KitKat), 32-bit Android-x86 image",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "No automatic setup: finish the Android welcome screen in the window",
            "Uses 800x600 graphics; the screen shape options do not change this old image",
            "No Google apps; old Android may not run modern apps",
        ],
    },
    ImageAsset {
        version_id: "android-x86-5.1",
        family: "Android-x86",
        lineage: "5.1-rc1",
        android: "5.1",
        arch: "x86_64",
        release_tag: "5.1-rc1",
        released: "2015-08-05",
        file_name: "android-x86-5.1-rc1.iso",
        url: "https://sourceforge.net/projects/android-x86/files/Release%205.1/android-x86-5.1-rc1.iso/download",
        sha256: "b0d5470b88a030ebc7715a3bdabb9ca7c5dad8b476430a98f3c0fb668e041a6d",
        size: 375_390_208,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Old Android 5.1 (Lollipop), 32-bit Android-x86 image",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "No automatic setup: finish the Android welcome screen in the window",
            "Uses 800x600 graphics; the screen shape options do not change this old image",
            "No Google apps; old Android may not run modern apps",
        ],
    },
    ImageAsset {
        version_id: "android-x86-6.0",
        family: "Android-x86",
        lineage: "6.0-r3",
        android: "6.0",
        arch: "x86_64",
        release_tag: "6.0-r3",
        released: "2017-11-15",
        file_name: "android-x86_64-6.0-r3.iso",
        url: "https://archive.org/download/android-x86-some-releases/android-x86_64-6.0-r3.iso",
        sha256: "625e98339f0f05da4d5bd095fc5d4f781dbc86de8967427cd4d8e803a74f78fe",
        size: 709_885_952,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Old Android 6.0 (Marshmallow), 64-bit Android-x86 image",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "No automatic setup: finish the Android welcome screen in the window",
            "Uses 800x600 graphics; the screen shape options do not change this old image",
            "No Google apps; old Android may not run modern apps",
        ],
    },
    ImageAsset {
        version_id: "android-x86-7.1",
        family: "Android-x86",
        lineage: "7.1-r5",
        android: "7.1",
        arch: "x86_64",
        release_tag: "7.1-r5",
        released: "2021-02-14",
        file_name: "android-x86_64-7.1-r5.iso",
        url: "https://sourceforge.net/projects/android-x86/files/Release%207.1/android-x86_64-7.1-r5.iso/download",
        sha256: "43ef7d7a44c2765bd35e2ed9c441fceda43741f152bb6384bcec16edce0eaa25",
        size: 921_698_304,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Android 7.1 (Nougat), 64-bit Android-x86 image",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "No automatic setup: finish the Android welcome screen in the window",
            "Uses 800x600 graphics; the screen shape options do not change this old image",
            "No Google apps; old Android may not run modern apps",
        ],
    },
    ImageAsset {
        version_id: "android-x86-8.1",
        family: "Android-x86",
        lineage: "8.1-r6",
        android: "8.1",
        arch: "x86_64",
        release_tag: "8.1-r6",
        released: "2021-06-23",
        file_name: "android-x86_64-8.1-r6.iso",
        url: "https://sourceforge.net/projects/android-x86/files/Release%208.1/android-x86_64-8.1-r6.iso/download",
        sha256: "f9f374d3c09fa3f28d9f7902df21a9226839fbc7acf2b099c58059cb63d129d6",
        size: 888_143_872,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Android 8.1 (Oreo), 64-bit Android-x86 image",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "No automatic setup: finish the Android welcome screen in the window",
            "Uses 800x600 graphics; the screen shape options do not change this old image",
            "No Google apps; old Android may not run modern apps",
        ],
    },
    ImageAsset {
        version_id: "android-x86-9.0",
        family: "Android-x86",
        lineage: "9.0-r2",
        android: "9.0",
        arch: "x86_64",
        release_tag: "9.0-r2",
        released: "2022-03-25",
        file_name: "android-x86_64-9.0-r2.iso",
        url: "https://sourceforge.net/projects/android-x86/files/Release%209.0/android-x86_64-9.0-r2.iso/download",
        sha256: "f7eb8fc56f29ad5432335dc054183acf086c539f3990f0b6e9ff58bd6df4604e",
        size: 965_738_496,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Last Android-x86 release (Android 9 Pie), 64-bit",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "No automatic setup: finish the Android welcome screen in the window",
            "Uses 800x600 graphics; the screen shape options do not change this old image",
            "No Google apps; old Android may not run modern apps",
        ],
    },
    ImageAsset {
        version_id: "cm-x86-14.1",
        family: "CM-x86",
        lineage: "14.1-r5",
        android: "7.1",
        arch: "x86_64",
        release_tag: "14.1-r5",
        released: "2021-02-15",
        file_name: "cm-x86_64-14.1-r5.iso",
        url: "https://archive.org/download/sjarb_cm14.1r5/cm-x86_64-14.1-r5.iso",
        sha256: "6f5e19fac76bc7f95e1e3086db35a44c8e1c872e349f251ae16f0b99855cf471",
        size: 728_760_320,
        recommended: false,
        experimental: false,
        kind: ImageKind::LegacyIso,
        notes: &[
            "CyanogenMod 14.1 (Android 7.1) for PC, 64-bit",
            "Installs to the instance disk with the legacy BIOS installer when you create it",
            "No automatic setup: finish the Android welcome screen in the window",
            "Uses 800x600 graphics; the screen shape options do not change this old image",
        ],
    },
    ImageAsset {
        version_id: "android-x86-4.3",
        family: "Android-x86",
        lineage: "4.3",
        android: "4.3",
        arch: "x86_64",
        release_tag: "4.3-20130725",
        released: "2013-07-25",
        file_name: "android-x86-4.3-20130725.iso",
        url: "https://archive.org/download/android-x86-some-releases/android-x86-4.3-20130725.iso",
        sha256: "596b8c4dfd9207b632042cad907e4f87d9256f0747bd10e01a952a0dad2ff983",
        size: 208_666_624,
        recommended: false,
        experimental: true,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Experimental: very old Android 4.3 build",
            "May not boot, may be unstable, and has no usable app store",
            "Legacy BIOS install; no automatic setup",
        ],
    },
    ImageAsset {
        version_id: "android-x86-4.0",
        family: "Android-x86",
        lineage: "4.0-RC2",
        android: "4.0",
        arch: "x86_64",
        release_tag: "4.0-RC2",
        released: "2012-07-15",
        file_name: "android-x86-4.0-RC2-eeepc.iso",
        url: "https://archive.org/download/android-x86-some-releases/android-x86-4.0-RC2-eeepc.iso",
        sha256: "9ee0c8ed35ce8bd3a1ed56dc14dea809f99852f747976c919fb46dea6355a4a0",
        size: 187_695_104,
        recommended: false,
        experimental: true,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Experimental: very old Android 4.0 build (eeepc image)",
            "May not boot, may be unstable, and has no usable app store",
            "Legacy BIOS install; no automatic setup",
        ],
    },
    ImageAsset {
        version_id: "android-x86-3.2",
        family: "Android-x86",
        lineage: "3.2-RC2",
        android: "3.2",
        arch: "x86_64",
        release_tag: "3.2-RC2",
        released: "2011",
        file_name: "android-x86-3.2-RC2-eeepc.iso",
        url: "https://archive.org/download/android-x86-some-releases/android-x86-3.2-RC2-eeepc.iso",
        sha256: "0b2cc0e2d9db2dbc72db72506d11e376a4a9aae4fe50c7a22322e5bcaa1562be",
        size: 164_763_648,
        recommended: false,
        experimental: true,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Experimental: very old Android 3.2 build (eeepc image)",
            "May not boot, may be unstable, and has no usable app store",
            "Legacy BIOS install; no automatic setup",
        ],
    },
    ImageAsset {
        version_id: "android-x86-2.2",
        family: "Android-x86",
        lineage: "2.2-r2",
        android: "2.2",
        arch: "x86_64",
        release_tag: "2.2-r2",
        released: "2011",
        file_name: "android-x86-2.2-r2-eeepc.iso",
        url: "https://archive.org/download/android-x86-some-releases/android-x86-2.2-r2-eeepc.iso",
        sha256: "0ca41989ad93b738e027d5e54283f3ee3dc6e6eb1a17dd5613d52d63ab3f12ac",
        size: 74_461_184,
        recommended: false,
        experimental: true,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Experimental: very old Android 2.2 build (eeepc image)",
            "May not boot, may be unstable, and has no usable app store",
            "Legacy BIOS install; no automatic setup",
        ],
    },
    ImageAsset {
        version_id: "android-x86-1.6",
        family: "Android-x86",
        lineage: "1.6-r2",
        android: "1.6",
        arch: "x86_64",
        release_tag: "1.6-r2",
        released: "2010",
        file_name: "android-x86-1.6-r2.iso",
        url: "https://archive.org/download/android-x86-some-releases/android-x86-1.6-r2.iso",
        sha256: "04bd0f0d1962e5e3cc8138a004f67757eec76f7327d3d09f7534e2e16308c48f",
        size: 54_661_120,
        recommended: false,
        experimental: true,
        kind: ImageKind::LegacyIso,
        notes: &[
            "Experimental: very old Android 1.6 build",
            "May not boot, may be unstable, and has no usable app store",
            "Legacy BIOS install; no automatic setup",
        ],
    },
];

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

fn android_rank(android: &str) -> f32 {
    android.parse::<f32>().unwrap_or(0.0)
}

/// All versions available for a guest architecture, recommended first, then newest stable
/// Android version first, experimental builds last.
pub fn versions_for_arch(arch: &str) -> Vec<VersionInfo> {
    let mut assets: Vec<&ImageAsset> = IMAGES.iter().filter(|a| a.arch == arch).collect();
    assets.sort_by(|a, b| {
        b.recommended
            .cmp(&a.recommended)
            .then_with(|| a.experimental.cmp(&b.experimental))
            .then_with(|| {
                android_rank(b.android)
                    .partial_cmp(&android_rank(a.android))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.family.cmp(b.family))
    });
    assets
        .into_iter()
        .map(|a| {
            let repo = match a.kind {
                ImageKind::UefiQcow2Zip => IMAGE_REPO,
                ImageKind::LegacyIso if a.family == "Bliss OS" => BLISS_OS_REPO,
                ImageKind::LegacyIso if a.family == "LineageOS TV" => LINEAGE_TV_REPO,
                ImageKind::LegacyIso if a.family == "CM-x86" => CM_X86_REPO,
                ImageKind::LegacyIso if a.url.starts_with("https://sourceforge.net/") => {
                    ANDROID_X86_SOURCEFORGE_REPO
                }
                ImageKind::LegacyIso => ANDROID_X86_REPO,
            };
            let license = match a.kind {
                ImageKind::UefiQcow2Zip => IMAGE_LICENSE,
                ImageKind::LegacyIso if a.family == "Bliss OS" => BLISS_OS_LICENSE,
                ImageKind::LegacyIso if a.family == "LineageOS TV" => LINEAGE_TV_LICENSE,
                ImageKind::LegacyIso if a.family == "CM-x86" => CM_X86_LICENSE,
                ImageKind::LegacyIso => ANDROID_X86_LICENSE,
            };
            VersionInfo {
                id: a.version_id.to_string(),
                family: a.family.to_string(),
                lineage: a.lineage.to_string(),
                android: a.android.to_string(),
                arch: a.arch.to_string(),
                label: format!("{} {} (Android {})", a.family, a.lineage, a.android),
                recommended: a.recommended,
                experimental: a.experimental,
                notes: a.notes.iter().map(|s| s.to_string()).collect(),
                size_mb: a.size / 1_000_000,
                source: format!("{repo} ({}, {})", a.release_tag, a.released),
                license: license.to_string(),
                kind: match a.kind {
                    ImageKind::UefiQcow2Zip => "disk".to_string(),
                    ImageKind::LegacyIso => "iso".to_string(),
                },
                automatic_setup: a.kind == ImageKind::UefiQcow2Zip,
            }
        })
        .collect()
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

    #[test]
    fn old_images_are_listed_after_recommended_and_experimental_last() {
        let v = versions_for_arch("x86_64");
        let pos = |id: &str| v.iter().position(|v| v.id == id).unwrap();
        assert!(pos("lineage-24.0") < pos("android-x86-9.0"));
        assert!(pos("android-x86-9.0") < pos("android-x86-4.4"));
        assert!(pos("android-x86-4.3") < pos("android-x86-1.6"));
        assert!(pos("android-x86-4.4") < pos("android-x86-4.3"));
        let ax = v.iter().find(|v| v.id == "android-x86-4.4").unwrap();
        assert_eq!(ax.kind, "iso");
        assert!(!ax.automatic_setup);
        assert_eq!(ax.family, "Android-x86");
        let old = v.iter().find(|v| v.id == "android-x86-1.6").unwrap();
        assert!(old.experimental);
        let lin = v.iter().find(|v| v.id == "lineage-24.0").unwrap();
        assert_eq!(lin.kind, "disk");
        assert!(lin.automatic_setup);
    }

    #[test]
    fn lineageos_tv_entry_is_a_manual_legacy_iso() {
        let a = find_image("lineage-tv-21.0", "x86_64").unwrap();
        assert_eq!(a.family, "LineageOS TV");
        assert_eq!(a.android, "14");
        assert_eq!(a.kind, ImageKind::LegacyIso);
        assert!(a.url.starts_with("https://sourceforge.net/projects/lineageos-tv-x86/"));
        let v = versions_for_arch("x86_64");
        let tv = v.iter().find(|v| v.id == "lineage-tv-21.0").unwrap();
        assert_eq!(tv.label, "LineageOS TV 21.0 (Android 14)");
        assert_eq!(tv.kind, "iso");
        assert_eq!(tv.license, "GPL-3.0");
        assert!(tv.source.contains("LineageOS TV") || tv.source.contains("lineageos-tv-x86"));
        assert!(!tv.automatic_setup);
    }

    #[test]
    fn bliss_os_entries_are_legacy_isos() {
        for id in ["bliss-16", "bliss-15", "bliss-14"] {
            let a = find_image(id, "x86_64").unwrap_or_else(|| panic!("{id} missing"));
            assert_eq!(a.family, "Bliss OS");
            assert_eq!(a.kind, ImageKind::LegacyIso);
            assert!(a.url.starts_with("https://sourceforge.net/projects/blissos-x86/"));
        }
        let v = versions_for_arch("x86_64");
        let b = v.iter().find(|v| v.id == "bliss-16").unwrap();
        assert_eq!(b.label, "Bliss OS 16.9.7 (Android 13)");
        assert_eq!(b.kind, "iso");
        assert_eq!(b.license, "GPL-3.0");
        assert!(b.source.contains("BlissOS16 FOSS Generic"));
        assert!(!b.automatic_setup);
    }
}
