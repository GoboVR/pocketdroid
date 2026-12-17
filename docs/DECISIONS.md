# Decisions

Format: `D-nnn` | date | decision | why | alternatives | consequences. New decisions are added at the end.
A later decision can supersede an earlier one; the old entry stays for history.

---

## D-001 — Phase 0 has no code; docs only
**2026-12-16.** Phase 0 writes research, architecture and decisions only. **Why:** the brief says research first
and report before writing code. **Consequence:** the repo has only documentation and the license at this point.

## D-002 — License GPL-3.0-or-later for everything we write
**2026-12-16.** **Why:** required by the brief. **Consequence:** LICENSE is GPL-3.0 text; source files get SPDX
headers when code starts; third-party components are tracked in `THIRD_PARTY_LICENSES.md`.

## D-003 — VM stack: QEMU + LineageOS official `virtio_x86_64` / `virtio_arm64only` images
**2026-12-16.**
- **Engine:** upstream QEMU (GPL-2.0) — q35 machine, OVMF UEFI, virtio-blk/net/tablet/keyboard/gpu.
- **Guest image:** LineageOS official VM target `virtio_x86_64` (and `virtio_arm64only` on Apple Silicon),
  prebuilt from `github.com/jqssun/android-lineage-qemu` releases (GPL-3.0, GitHub-attested). Currently LineageOS
  24.0 (Android 17, latest `v2026.11.29`) and 23.2 (Android 16, `v2026.10.20`). Confirmed by the user (D-019).
- **Acceleration:** KVM (Linux), WHPX (Windows), HVF (macOS, same arch); software TCG only as last resort.
- **Why:**
  1. It is a real LineageOS build (no Google blobs, GPL-3.0), and prebuilt images exist for x86_64 and arm64.
  2. QEMU may be bundled or downloaded freely; Google Android Emulator cannot be redistributed (Android SDK
     License 3.4) and its license limits use to app development.
  3. There are no official LineageOS emulator images; building them needs 64 GB RAM / 400 GB disk, not possible
     on our server or free CI. The Android Emulator only helps if we have emulator-format images, which we don't.
  4. The `virtio_*` images document adb over TCP, Magisk via boot image patch, OTA sideload and GApps install
     (with product partition resize on x86_64), and support GSIs from a third disk.
  5. QEMU gives QMP control: pause, snapshots (qcow2), headless background instances.
- **Fallbacks (in order):** virgl GPU → 2D virtio-vga with software rendering in the guest → TCG if no
  hardware acceleration. **Rejected:** WSA/WSA-Next (Hyper-V/WSA dependency, Windows only, vendor image),
  Android Emulator (license + no official LineageOS images), CapivaOS GApps ISO (unclear GApps licensing;
  microG edition is a possible extra image source later), Bliss OS (paused, license restricted), Android-x86
  (Android 9 only).
- **Consequences / risks to prototype in Phase 1–2:** WHPX + virgl on Windows (need a virgl-enabled QEMU build or
  accept software rendering), HVF + GPU on macOS (UTM's QEMU or software), boot time and stability of the
  `virtio_x86_64` image under plain QEMU on Windows. If QEMU on Windows cannot boot the image acceptably, the
  fallback is the Android Emulator route (with the license and image problems noted above) and it will be
  recorded here with prototype data. The image source is third-party prebuilt LineageOS builds; we pin exact
  releases by SHA-256 and record the dependency.

## D-004 — GApps: creation-only; no official x86_64 NikGapps exists → honest fallback
**2026-12-16.** (Extended by D-020.)
- **Fact:** NikGapps builds arm/arm64 only; MindTheGapps official builds arm/arm64 only (A14+). The VM images are
  x86_64 (arm64 on Apple Silicon).
- **Decision:**
  - Keep the requirement's rule: GApps can **only** be chosen at creation, with the exact warning text.
  - Offer "Google apps" using a **community x86_64 GApps package** (MindTheGapps x86_64 fork for Android 16/17,
    or LiteGapps x86_64) only if its checksum is pinned in our manifest; label it clearly as a community port,
    not official NikGapps, with a "Learn more" note. If neither is verified for a chosen version, the option is
    disabled with that reason shown — never silently skipped.
  - Play Store certification is not guaranteed (device may need GSF ID registration); say so in the UI.
- **Why:** shipping real GApps from Google images has no license grant; pretending NikGapps x86_64 works would be
  dishonest. The add-on manifest format stays NikGapps-compatible so official builds are used automatically if
  they ever publish x86_64.

## D-005 — Root: one choice; KernelSU-Next preferred, Magisk where KernelSU-Next cannot work
~~Superseded by D-016 (KernelSU-Next dropped).~~

## D-006 — Waydroid limits are shown, not hidden
~~Superseded by D-017 (Waydroid dropped).~~

## D-007 — Image source is downloaded on demand, pinned by checksum; never bundled in the installer
**2026-12-16.** Installer stays small. First instance creation downloads the chosen image. Every image entry
pins URL + SHA-256 + size + source repo + license. Cache can be cleared in Settings.

## D-008 — Platform-tools and QEMU: download or bundle?
**2026-12-16.**
- **platform-tools (adb/fastboot):** download at runtime from Google (Android SDK License, not redistributable);
  verify SHA-256 from Google's repository XML; allow a user-chosen adb path. Do not bundle.
- **QEMU:** GPL-2.0, may be bundled. Plan: bundle on Windows and Linux (smaller wait); on macOS decide in
  Phase 7. Final choice after measuring installer size in Phase 3/7.

## D-009 — Data folder and per-instance layout
**2026-12-16.** Standard per-OS data dirs (`%LOCALAPPDATA%\Pocketdroid`, `~/.local/share/pocketdroid`,
`~/Library/Application Support/Pocketdroid`), movable in Settings. Each instance: `instance.toml`, `disk.qcow2`,
`snapshots/`, `shortcuts.json`, link secret `0600`. Shared cache under `<data>/cache/`.

## D-010 — Recommended LineageOS version in the picker
**2026-12-16.** **LineageOS 24.0 (Android 17)** is recommended because it is the newest supported LineageOS branch
with a current prebuilt `virtio_*` image (2026-11-29) and gets security updates. LineageOS 23.2 (Android 16) is
listed under "See all" with a note. Every version entry shows notes (arch, 32-bit ARM not supported on x86_64,
experimental flags).

## D-011 — GUI stack: Flutter 3.50.x + flutter_rust_bridge 2.13.x
**2026-12-16.** Rust core is the single source of truth; Flutter connects via FRB (MIT) with Cargokit; fallback if
FRB integration proves unstable on Flutter 3.50: a local JSON-RPC IPC to `pocketdroid-daemon`. Tray via
`tray_manager` 0.9.x, window via `window_manager` 0.7.x, notifications via `flutter_local_notifications` 23.x.
The GUI is built for Windows, Linux and macOS. (Linux is now a GUI target too: D-018.)

## D-012 — Installer tools
**2026-12-16.** Windows: Inno Setup 7.1.1 (unsigned; README explains SmartScreen "More info → Run anyway" —
confirmed by the user, D-021). macOS: `dmgbuild` (MIT, CI-friendly) with a `.dmg` labelled experimental; README
explains macOS 15+ "Open Anyway". Linux: `install.sh` one-liner (D-018) that installs to `~/.local/bin`, never
silent sudo, SHA-256 verify, distro detection, uninstall receipt; `.deb` and AUR `-bin` package later.

## D-013 — Project name stays "Pocketdroid"
**2026-12-16.** No registry conflict on crates.io/npm/PyPI. Existing conflicts noted: inactive GitHub user
`@PocketDroid`, `pocketdroid.net` review site, `egorpy3d/pocketdroid-iphone` (recent, adjacent). Repo will be
`GoboVR/pocketdroid`. Trademark search is unverified; do a proper check before paid distribution.

## D-014 — Repository location
~~Superseded by D-022 (GitHub repo created).~~

## D-015 — The `.exe` "Open with Pocketdroid" association and Start-menu shortcuts
**2026-12-16.** Planned as opt-in installer options plus a runtime toggle (per requirement 6.7 the Start-menu
shortcuts checkbox is off by default). Details in Phase 3/5.

## D-016 — KernelSU-Next dropped; root is Magisk only
**2026-12-16. User instruction.** Remove KernelSU-Next from the project completely (docs, add-ons, UI, fallbacks).
Root add-on = **Magisk only** (v31.1, GPL-3.0), one choice, removable and reversible. The UI still explains in
plain words what root is and that most people do not need it. **Why:** user's decision; KernelSU-Next needs its
driver built into or loaded by the kernel, which the VM image does not provide. **Consequence:** no KernelSU-Next
research or code anywhere in the product.

## D-017 — Waydroid backend dropped; QEMU VM is the only backend
**2026-12-16. User instruction.** Remove the Waydroid backend completely. Reasons given by the user: root is
only community-supported there, it is buggy, it supports Wayland only, and it is limited to LineageOS 20.
**Consequences:**
- Linux uses the same QEMU/KVM VM backend as Windows and macOS. No Waydroid install, no Waydroid notice, no
  multi-window props, no overlay priv-app path.
- The `Backend` trait stays (one implementation), so a backend can be added later if wanted.
- The research file keeps the Waydroid notes only as a record of why it was dropped.
- Linux installer/doctor checks KVM instead of Waydroid.

## D-018 — Linux release: GUI app + one-line shell installer
**2026-12-16. User instruction.** Linux is **not** CLI-first. The Linux release is the Flutter GUI app (same as
Windows/macOS) plus the CLI binary, installed by a **one-line installer script** run in a terminal
(`curl … | sh` style, safe pattern: HTTPS, SHA-256 verified, no silent sudo, installs under `~/.local/bin` and
`~/.local/share`). Both GUI and CLI work on Linux. The CLI is also on every platform for scripts (`--json`).
**Consequence:** Linux GUI needs testing on CachyOS (DELL) and Debian 13.

## D-019 — Image source confirmed: jqssun GPL-3.0 LineageOS virtio builds
**2026-12-16. User answer 1 = yes.** Pocketdroid downloads pinned releases of
`jqssun/android-lineage-qemu` (GPL-3.0, GitHub-attested) and verifies size + SHA-256. The About/Help page
credits the image source and shows its license.

## D-020 — GApps and microG options at instance creation
**2026-12-16. User answer 2.**
- **Google apps (GApps)**: community x86_64 package, creation-only, with the required warning. UI text says
  **"Recommended unless you know what you are doing."**
- **microG**: a separate creation-only choice that installs **microG + F-Droid + Aurora Store preinstalled**
  (like LineageOS for microG, plus Aurora Store). UI labels it as the open-source option for people who know what
  they are doing.
- **None**: plain LineageOS.
- All three are creation-time choices only. GApps cannot be added later.

## D-021 — Windows installer is unsigned; SmartScreen warning in README
**2026-12-16. User answer 4.** No code signing certificate. The README and the download page show the
"Windows protected your PC → More info → Run anyway" steps in plain words. No SmartScreen bypass tricks.

## D-022 — GitHub repo created and initial commit pushed
**2026-12-16. User answer 5 = yes.** Public repo `GoboVR/pocketdroid` under the GoboVR account, repo-local
identity `113143929+GoboVR@users.noreply.github.com`. New repo rule: one squashed commit before the first push.

## D-023 — Builds on the DELL laptop
**2026-12-16. User answer 6 = yes.** Builds and tests run on the DELL (CachyOS, KVM) over SSH; jarvis is only
for editing, git and planning.

## D-024 — ADB Trade-In Mode on the LineageOS 24.0 user build (found in Phase 1 testing)
**2026-12-16.** Tested the jqssun image on the DELL: it boots to `sys.boot_completed=1` under QEMU/KVM with the
recommended devices (`qemu-base` on CachyOS was missing `virtio-gpu-pci`, so `doctor` must detect that and ask for
`qemu-desktop`). The image is a `user` build (`ro.build.type=user`), not userdebug. On first boot, before the
Android welcome screen (Setup Wizard) is finished, LineageOS puts adbd in ADB Trade-In Mode: the device shows as
`device`, but only `adb shell tradeinmode getstatus|evaluate` is allowed and every other adb command fails with
`error: closed` (SELinux domain `adbd_tradeinmode`, `persist.adb.tradeinmode=1`).
- **Consequence:** adb tools (shell, install, push/pull, screenshot, companion install) do not work until the user
  finishes the Android welcome screen once in the window, or the device is provisioned/connected to Wi-Fi (a VM has
  Ethernet, not Wi-Fi). `adb shell tradeinmode evaluate` unlocks normal adb, but forces a factory reset on the next
  boot, so Pocketdroid does not use it.
- **What Pocketdroid does:** detect the closed/blocked shell and show plain text: finish the Android welcome screen
  once in the window; after that adb works. `status` reports `setup_required`. The GUI wizard and first-run notes
  will point to this. Headless-only machines (no screen, no GUI) cannot finish Android setup — documented honestly.
- **Phase 5 impact:** the companion app install must wait for setup to be done, or we need a different system image
  (userdebug build or a tiny image patch). Recorded as an open design item for Phase 5.
- **What is proven:** QEMU/KVM boot to `sys.boot_completed=1`; normal adb works after `tradeinmode evaluate`
  (LineageOS `24.0-20261129-jqssun-virtio_x86_64`, Android 17, shell uid 2000).
