// SPDX-License-Identifier: GPL-3.0-or-later
//! Built-in add-ons: GApps, microG, Magisk and SuperSU.
//!
//! GApps and microG are creation-only choices (D-020). Magisk is the recommended root add-on
//! (D-016) for Android 7.0 and newer. SuperSU is a legacy root option for Android 2.3 to 7.1
//! (D-039). State comes from a running Android through adb; install and remove steps are manual in
//! this version and are always shown only after a confirmation dialog.

use serde::Serialize;
use std::collections::BTreeSet;

pub struct AddonDef {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub warning: &'static str,
    pub creation_only: bool,
    pub install_steps: &'static [&'static str],
    pub remove_steps: &'static [&'static str],
}

pub const ADDONS: &[AddonDef] = &[
    AddonDef {
        id: "gapps",
        name: "GApps",
        summary: "Google Play services and the Play Store.",
        warning: "This uses a community x86_64 GApps build, not an official Google build. Play Store certification is not guaranteed. Recommended unless you know what you are doing.",
        creation_only: true,
        install_steps: &[
            "GApps can only be chosen when you create an Android. They cannot be added to this existing Android.",
            "Pocketdroid does not include the GApps creation option yet. There is nothing to install on this Android now.",
            "Do not install a GApps package by hand unless you know what you are doing. Play Store certification is not guaranteed.",
        ],
        remove_steps: &[
            "GApps are part of the Android image and cannot be removed safely from inside Android.",
            "Back up your files and app data first.",
            "Delete this Android and create a new one without GApps. The new Android starts clean.",
        ],
    },
    AddonDef {
        id: "microg",
        name: "microG",
        summary: "microG, F-Droid and Aurora Store: the open-source Google-compatible option.",
        warning: "This is the open-source option for people who know what they are doing. It is a creation-time choice.",
        creation_only: true,
        install_steps: &[
            "microG can only be chosen when you create an Android. It cannot be added to this existing Android.",
            "Pocketdroid does not include the microG creation option yet. There is nothing to install on this Android now.",
            "When the option is added, a new Android gets microG, F-Droid and Aurora Store together.",
        ],
        remove_steps: &[
            "microG is part of the Android image and cannot be removed safely from inside Android.",
            "Back up your files and app data first.",
            "Delete this Android and create a new one without microG. The new Android starts clean.",
        ],
    },
    AddonDef {
        id: "magisk",
        name: "Magisk",
        summary: "Root access with Magisk. One root choice, removable and reversible.",
        warning: "Root gives apps full control of Android. Most people do not need it. Back up important data first. KernelSU is not supported.",
        creation_only: false,
        install_steps: &[
            "Magisk needs Android 7.0 or newer.",
            "Download Magisk v31.1 (Magisk-v31.1.apk) from the official Magisk GitHub release and check its SHA-256.",
            "Stop the Android. Patch its boot image (boot_x86_64.img) with the Magisk app or boot_patch.sh and magiskboot.",
            "Flash the patched boot image with fastboot flash boot (fastbootd), then start the Android.",
            "Open the Magisk app in Android, allow this PC when asked, and press Refresh on this page.",
        ],
        remove_steps: &[
            "Back up important data first.",
            "Open the Magisk app in Android and use Complete Uninstall, or flash the original unpatched boot image.",
            "Start the Android again and press Refresh on this page.",
        ],
    },
    AddonDef {
        id: "supersu",
        name: "SuperSU",
        summary: "Root access with SuperSU, the older root option for Android 2.3 to 7.1.",
        warning: "Root gives apps full control of Android. Most people do not need it. Back up important data first. SuperSU v2.82 is old and no longer maintained.",
        creation_only: false,
        install_steps: &[
            "Download SuperSU v2.82 (SuperSU-v2.82-201705271822.zip) from https://supersuroot.org/downloads/SuperSU-v2.82-201705271822.zip and check its SHA-256.",
            "Stop the Android. Start it into a custom recovery (TWRP or CWM) that matches this Android. Pocketdroid does not include a custom recovery yet.",
            "In recovery, turn on ADB sideload and run: adb sideload SuperSU-v2.82-201705271822.zip",
            "Start the Android again, open the SuperSU app, allow this PC when asked, and press Refresh on this page.",
        ],
        remove_steps: &[
            "Back up important data first.",
            "Open the SuperSU app in Android and use Full unroot. Or flash the original unpatched boot image.",
            "Start the Android again and press Refresh on this page.",
        ],
    },
];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AddonStatus {
    pub id: &'static str,
    pub name: String,
    pub summary: &'static str,
    pub warning: String,
    pub installed: bool,
    pub state: &'static str,
    pub detail: &'static str,
    pub creation_only: bool,
    pub supported: bool,
    pub support_note: String,
    pub install_steps: Vec<&'static str>,
    pub remove_steps: Vec<&'static str>,
}

/// Android API level for each catalog version, used when adb cannot report it.
pub fn android_sdk_for_version(version_id: &str) -> Option<(u32, &'static str)> {
    match version_id {
        "android-x86-1.6" => Some((4, "1.6")),
        "android-x86-2.2" => Some((8, "2.2")),
        "android-x86-3.2" => Some((13, "3.2")),
        "android-x86-4.0" => Some((14, "4.0")),
        "android-x86-4.3" => Some((18, "4.3")),
        "android-x86-4.4" => Some((19, "4.4")),
        "android-x86-5.1" => Some((22, "5.1")),
        "android-x86-6.0" => Some((23, "6.0")),
        "android-x86-7.1" | "cm-x86-14.1" => Some((25, "7.1")),
        "android-x86-8.1" => Some((27, "8.1")),
        "android-x86-9.0" => Some((28, "9.0")),
        "lineage-23.2" => Some((36, "16")),
        "lineage-24.0" => Some((37, "17")),
        _ => None,
    }
}

fn gapps_build(sdk: Option<u32>) -> Option<&'static str> {
    match sdk {
        Some(19..=30) => Some("OpenGApps"),
        Some(36..=37) => Some("MindTheGapps"),
        _ => None,
    }
}

fn runs_android(sdk: Option<u32>, release: &str) -> String {
    let r = release.trim();
    if !r.is_empty() {
        format!("Android {r}")
    } else if let Some(s) = sdk {
        format!("Android API level {s}")
    } else {
        "an unknown Android version".to_string()
    }
}

/// Display name with the GApps build in parentheses, for example `GApps (OpenGApps)`.
pub fn display_name(def: &AddonDef, sdk: Option<u32>) -> String {
    if def.id == "gapps" {
        match gapps_build(sdk) {
            Some(build) => format!("GApps ({build})"),
            None => "GApps".to_string(),
        }
    } else {
        def.name.to_string()
    }
}

/// Warning text for one add-on on the given Android version.
pub fn warning_for(def: &AddonDef, sdk: Option<u32>) -> String {
    match def.id {
        "gapps" => match gapps_build(sdk) {
            Some(build) => format!(
                "This uses the community x86_64 {build} build, not an official Google build. Play Store certification is not guaranteed. Recommended unless you know what you are doing."
            ),
            None => def.warning.to_string(),
        },
        "supersu" => {
            let mut text = def.warning.to_string();
            if matches!(sdk, Some(24..=25)) {
                text.push_str(
                    " Not recommended for this Android version: Magisk is still maintained and supports it.",
                );
            }
            text
        }
        _ => def.warning.to_string(),
    }
}

fn support_note_for(def: &AddonDef, sdk: Option<u32>, release: &str) -> String {
    let Some(sdk) = sdk else {
        return "Pocketdroid could not read the Android version, so it cannot check this add-on."
            .to_string();
    };
    let runs = runs_android(Some(sdk), release);
    match def.id {
        "gapps" if sdk < 19 => format!(
            "No GApps build is available for this Android version. OpenGApps starts at Android 4.4. This Android runs {runs}."
        ),
        "gapps" => format!(
            "No GApps build is verified for this Android version. This Android runs {runs}."
        ),
        "microg" => format!("microG needs Android 4.4 or newer. This Android runs {runs}."),
        "magisk" => format!("Magisk needs Android 7.0 or newer. This Android runs {runs}."),
        "supersu" => format!(
            "SuperSU v2.82 supports Android 2.3 to 7.1. This Android runs {runs}."
        ),
        _ => String::new(),
    }
}

fn is_supported(def: &AddonDef, sdk: Option<u32>) -> bool {
    match def.id {
        "gapps" => gapps_build(sdk).is_some(),
        "microg" => matches!(sdk, Some(s) if s >= 19),
        "magisk" => matches!(sdk, Some(s) if s >= 24),
        "supersu" => matches!(sdk, Some(9..=25)),
        _ => true,
    }
}

/// Find an add-on definition by its short id or its display name.
pub fn find_addon(query: &str) -> Option<&'static AddonDef> {
    let q = query.trim().to_ascii_lowercase();
    let base = q.split(" (").next().unwrap_or(q.as_str());
    ADDONS.iter().find(|a| {
        let name = a.name.to_ascii_lowercase();
        a.id == q || name == q || name == base
    })
}

/// Build the add-on states from the package lists, the optional `magisk -v` output and the
/// Android version. Unsupported add-ons stay in the list with `supported = false`.
pub fn statuses(
    all_packages: &BTreeSet<String>,
    system_packages: &BTreeSet<String>,
    magisk_probe: Option<&str>,
    android_sdk: Option<u32>,
    android_release: &str,
) -> Vec<AddonStatus> {
    let system_gms = system_packages.contains("com.google.android.gms");
    let system_play = system_packages.contains("com.android.vending");
    let gapps = system_gms || system_play;
    let microg = !gapps && all_packages.contains("com.google.android.gms");
    let magisk = all_packages.contains("com.topjohnwu.magisk")
        || magisk_probe
            .map(|v| v.to_ascii_lowercase().contains(":magisk"))
            .unwrap_or(false);
    let supersu = all_packages.contains("eu.chainfire.supersu");

    ADDONS
        .iter()
        .map(|def| {
            let (installed, detail) = match def.id {
                "gapps" => (
                    gapps,
                    if gapps {
                        "Google Play services or the Play Store is present."
                    } else {
                        "No Google apps were found on this Android."
                    },
                ),
                "microg" => (
                    microg,
                    if microg {
                        "microG services are present."
                    } else {
                        "No microG services were found on this Android."
                    },
                ),
                "magisk" => (
                    magisk,
                    if magisk {
                        "Magisk is present on this Android."
                    } else {
                        "Magisk is not installed on this Android."
                    },
                ),
                "supersu" => (
                    supersu,
                    if supersu {
                        "SuperSU is present on this Android."
                    } else {
                        "SuperSU is not installed on this Android."
                    },
                ),
                _ => (false, "No state data."),
            };
            let supported = is_supported(def, android_sdk);
            AddonStatus {
                id: def.id,
                name: display_name(def, android_sdk),
                summary: def.summary,
                warning: warning_for(def, android_sdk),
                installed,
                state: if installed { "installed" } else { "not_installed" },
                detail,
                creation_only: def.creation_only,
                supported,
                support_note: if supported {
                    String::new()
                } else {
                    support_note_for(def, android_sdk, android_release)
                },
                install_steps: def.install_steps.to_vec(),
                remove_steps: def.remove_steps.to_vec(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn detects_no_addons_on_plain_android() {
        let list = statuses(&set(&["org.fdroid.fdroid"]), &set(&["android"]), None, Some(37), "17");
        assert_eq!(list.len(), 4);
        assert!(list.iter().all(|a| !a.installed));
        assert!(list.iter().all(|a| a.state == "not_installed"));
        assert!(list.iter().any(|a| a.id == "gapps" && a.creation_only));
        assert!(list.iter().any(|a| a.id == "magisk" && !a.creation_only));
        assert!(list.iter().any(|a| a.id == "supersu" && !a.creation_only));
        let gapps = list.iter().find(|a| a.id == "gapps").unwrap();
        assert_eq!(gapps.name, "GApps (MindTheGapps)");
        assert!(list.iter().filter(|a| a.id != "supersu").all(|a| a.supported));
        assert!(!list.iter().find(|a| a.id == "supersu").unwrap().supported);
    }

    #[test]
    fn detects_gapps_from_system_packages() {
        let all = set(&["com.google.android.gms", "com.android.vending"]);
        let system = set(&["com.google.android.gms", "com.android.vending"]);
        let list = statuses(&all, &system, None, Some(19), "4.4");
        let gapps = list.iter().find(|a| a.id == "gapps").unwrap();
        let microg = list.iter().find(|a| a.id == "microg").unwrap();
        assert!(gapps.installed);
        assert_eq!(gapps.state, "installed");
        assert_eq!(gapps.name, "GApps (OpenGApps)");
        assert!(!microg.installed);
    }

    #[test]
    fn detects_microg_as_user_package() {
        let all = set(&[
            "com.google.android.gms",
            "org.fdroid.fdroid",
            "com.aurora.store",
        ]);
        let system = set(&["android"]);
        let list = statuses(&all, &system, None, Some(37), "17");
        let gapps = list.iter().find(|a| a.id == "gapps").unwrap();
        let microg = list.iter().find(|a| a.id == "microg").unwrap();
        assert!(!gapps.installed);
        assert!(microg.installed);
    }

    #[test]
    fn detects_magisk_from_package_or_version_probe() {
        let magisk_only = set(&["com.topjohnwu.magisk"]);
        let list = statuses(&magisk_only, &set(&[]), None, Some(37), "17");
        assert!(list.iter().find(|a| a.id == "magisk").unwrap().installed);

        let probe = statuses(&set(&[]), &set(&[]), Some("31.1:MAGISKSU"), Some(37), "17");
        assert!(probe.iter().find(|a| a.id == "magisk").unwrap().installed);

        let hidden = statuses(&set(&[]), &set(&[]), Some("nothing here"), Some(37), "17");
        assert!(!hidden.iter().find(|a| a.id == "magisk").unwrap().installed);

        let not_found = statuses(
            &set(&[]),
            &set(&[]),
            Some("/system/bin/sh: magisk: not found"),
            Some(37),
            "17",
        );
        assert!(!not_found.iter().find(|a| a.id == "magisk").unwrap().installed);
    }

    #[test]
    fn detects_supersu_from_package() {
        let all = set(&["eu.chainfire.supersu"]);
        let list = statuses(&all, &set(&["android"]), None, Some(19), "4.4");
        let supersu = list.iter().find(|a| a.id == "supersu").unwrap();
        assert!(supersu.installed);
        assert_eq!(supersu.state, "installed");
    }

    #[test]
    fn compatibility_follows_the_android_version() {
        // Android 4.4: GApps (OpenGApps), microG and SuperSU supported; Magisk unsupported.
        let old = statuses(&set(&[]), &set(&[]), None, Some(19), "4.4");
        let old_find = |id: &str| old.iter().find(|a| a.id == id).unwrap();
        assert!(old_find("gapps").supported);
        assert_eq!(old_find("gapps").name, "GApps (OpenGApps)");
        assert!(old_find("microg").supported);
        assert!(old_find("supersu").supported);
        assert!(!old_find("magisk").supported);
        assert!(old_find("magisk").support_note.contains("Magisk needs Android 7.0"));
        assert!(old_find("magisk").support_note.contains("Android 4.4"));
        assert!(!old_find("supersu").warning.contains("Not recommended"));

        // Android 7.1: Magisk and SuperSU are both supported; SuperSU gets the warning.
        let nougat = statuses(&set(&[]), &set(&[]), None, Some(25), "7.1");
        let nougat_find = |id: &str| nougat.iter().find(|a| a.id == id).unwrap();
        assert!(nougat_find("magisk").supported);
        assert!(nougat_find("supersu").supported);
        assert!(nougat_find("supersu").warning.contains("Not recommended"));
        assert!(nougat_find("supersu").warning.contains("Magisk is still maintained"));

        // Android 6.0: Magisk unsupported, so SuperSU has no not-recommended warning.
        let marsh = statuses(&set(&[]), &set(&[]), None, Some(23), "6.0");
        let marsh_find = |id: &str| marsh.iter().find(|a| a.id == id).unwrap();
        assert!(!marsh_find("magisk").supported);
        assert!(marsh_find("supersu").supported);
        assert!(!marsh_find("supersu").warning.contains("Not recommended"));

        // Android 8.1 and newer: SuperSU unsupported.
        for (sdk, release) in [(27, "8.1"), (28, "9.0"), (37, "17")] {
            let list = statuses(&set(&[]), &set(&[]), None, Some(sdk), release);
            let supersu = list.iter().find(|a| a.id == "supersu").unwrap();
            assert!(!supersu.supported);
            assert!(supersu.support_note.contains("Android 2.3 to 7.1"));
            assert!(list.iter().find(|a| a.id == "magisk").unwrap().supported);
        }

        // Android 4.3: GApps and microG unsupported, SuperSU still supported.
        let old43 = statuses(&set(&[]), &set(&[]), None, Some(18), "4.3");
        let old43_find = |id: &str| old43.iter().find(|a| a.id == id).unwrap();
        assert!(!old43_find("gapps").supported);
        assert_eq!(old43_find("gapps").name, "GApps");
        assert!(old43_find("gapps").support_note.contains("OpenGApps starts at Android 4.4"));
        assert!(!old43_find("microg").supported);
        assert!(old43_find("supersu").supported);

        // Android 1.6: all add-ons are unsupported.
        let ancient = statuses(&set(&[]), &set(&[]), None, Some(4), "1.6");
        assert!(ancient.iter().all(|a| !a.supported));

        // Unknown Android version: nothing can be checked, so all add-ons are unsupported.
        let unknown = statuses(&set(&[]), &set(&[]), None, None, "");
        assert!(unknown.iter().all(|a| !a.supported));
        assert!(
            unknown
                .iter()
                .all(|a| a.support_note.contains("could not read the Android version"))
        );
    }

    #[test]
    fn android_version_fallback_covers_catalog() {
        assert_eq!(android_sdk_for_version("android-x86-4.4"), Some((19, "4.4")));
        assert_eq!(android_sdk_for_version("android-x86-7.1"), Some((25, "7.1")));
        assert_eq!(android_sdk_for_version("cm-x86-14.1"), Some((25, "7.1")));
        assert_eq!(android_sdk_for_version("lineage-23.2"), Some((36, "16")));
        assert_eq!(android_sdk_for_version("lineage-24.0"), Some((37, "17")));
        assert!(android_sdk_for_version("unknown").is_none());
    }

    #[test]
    fn every_addon_has_install_and_remove_steps() {
        let list = statuses(&set(&[]), &set(&[]), None, Some(37), "17");
        for a in list {
            assert!(!a.install_steps.is_empty(), "{} needs install steps", a.id);
            assert!(!a.remove_steps.is_empty(), "{} needs remove steps", a.id);
            assert!(!a.warning.is_empty(), "{} needs a warning", a.id);
            assert!(find_addon(a.id).is_some());
        }
        assert!(find_addon("unknown").is_none());
        assert_eq!(find_addon("GApps").unwrap().id, "gapps");
        assert_eq!(find_addon("GApps (OpenGApps)").unwrap().id, "gapps");
        assert_eq!(find_addon("Magisk").unwrap().id, "magisk");
        assert_eq!(find_addon("SuperSU").unwrap().id, "supersu");
        let supersu = find_addon("supersu").unwrap();
        assert!(supersu.install_steps.iter().any(|s| s.contains("supersuroot.org/downloads/SuperSU-v2.82-201705271822.zip")));
        assert!(supersu.install_steps.iter().any(|s| s.contains("adb sideload")));
    }
}
