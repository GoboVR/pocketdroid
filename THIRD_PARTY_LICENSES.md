# Third-party licenses and components

Pocketdroid itself is GPL-3.0-or-later. This file tracks every third-party component that is either bundled,
downloaded at runtime, or wrapped by Pocketdroid. It is updated as components are added (Phase 0 lists what the
architecture plans to use; nothing is bundled yet).

| Component | Used for | License | How we get it | Notes |
|---|---|---|---|---|
| QEMU | VM backend | GPL-2.0 | Bundled or downloaded (TBD in Phase 3) | Source available from qemu.org |
| LineageOS `virtio_x86_64` / `virtio_arm64only` images (jqssun/android-lineage-qemu releases) | Guest Android | GPL-3.0 (image may include other FOSS components) | Downloaded at instance creation, SHA-256 pinned | Third-party prebuilt official LineageOS VM target (user approved, D-019) |
| Bliss OS 14/15/16 FOSS Generic ISOs (BlissLabs, SourceForge) | Guest Android (legacy BIOS) | GPL-3.0 (includes Apache-2.0 parts) | Downloaded at instance creation, SHA-256 pinned | Archived x86_64 images without Google apps |
| LineageOS TV x86 21.0 ISO (LineageOS-TV-x86, SourceForge) | Guest Android TV (legacy BIOS) | GPL-3.0 (image may include other FOSS components) | Downloaded at instance creation, SHA-256 pinned | Alpha x86_64 Android 14 image without Google apps; manual install in the window |
| Android SDK Platform-Tools (adb, fastboot) | ADB, fastboot, sideload | Android SDK License Agreement (proprietary) | Downloaded at runtime from dl.google.com, SHA-256 pinned | Not redistributable; not bundled |
| scrcpy (client + server jar) | Per-app windows / streaming / recording | Apache-2.0 | Bundled or downloaded | Copyright Genymobile / Romain Vimont |
| Magisk | Root add-on | GPL-3.0-or-later | Downloaded from GitHub releases, SHA-256 pinned | Optional add-on only |
| microG (GmsCore, GsfProxy, FakeStore) | microG add-on | Apache-2.0 | Downloaded per add-on manifest, SHA-256 pinned | Optional, creation-only add-on |
| F-Droid (client) | microG add-on | GPL-3.0-or-later | Downloaded per add-on manifest, SHA-256 pinned | Preinstalled with microG option |
| Aurora Store | microG add-on | GPL-3.0 | Downloaded per add-on manifest, SHA-256 pinned | Preinstalled with microG option |
| Community x86_64 GApps (MindTheGapps fork / LiteGapps) | Optional GApps add-on | Various (see manifest) | Downloaded per add-on manifest, SHA-256 pinned | Labeled community port; not official NikGapps |
| Rust crates | Core, CLI, daemon | Various (MIT/Apache-2.0 etc.) | cargo | Listed with `cargo-about` in Phase 1 |
| flutter_rust_bridge | Flutter ↔ Rust bridge | MIT | cargo/pub | |
| Flutter / Dart | GUI framework | BSD-3-Clause | SDK | |
| material_ui (standalone Flutter Material widgets) | GUI widgets on Flutter 3.50+ | BSD-3-Clause | flutter pub (`material_ui` ^1.1.0, resolved 1.14.0) | Used because Flutter 3.50.2 deprecates `package:flutter/material.dart` |
| Inno Setup | Windows installer | Inno Setup License | Build tool only | Not shipped as a component |
| dmgbuild | macOS dmg tool | MIT | Build tool only | Not shipped as a component |
| Noto Sans font (if needed for large text / i18n) | GUI font | OFL-1.1 | Bundled TBD | Only if used |
