# Phase 0 research

Research done on 2026-12-16 by Freebuff. Facts were checked against the web on that date. Where a fact comes from
a secondary source or could not be verified, it is marked **(unverified)**.

This file answers: what to **reuse**, what to **avoid**, and the **license** of each thing studied.

> **Update 2026-12-16 (after user decisions):** **Waydroid (section 1) and KernelSU-Next (section 4) were
dropped from the project** (D-016, D-017). Their sections stay as the research record of why. All other sections
still apply. Sections 3 and 6 (Androidbox, WSA-Next) remain UX/host-integration references only.

---

## 1. Waydroid (Linux container backend)

Source: <https://github.com/waydroid/waydroid>, <https://docs.waydro.id/>, ArchWiki "Waydroid",
Arch/CachyOS package pages, Debian package tracker.

### Facts
- **Latest release: 1.6.3 (2026-05-28)**. License: **GPL-3.0-or-later** (dual-licensed with a commercial option from
  Navotpala Tech; the GPL option fits Pocketdroid). Android-side components are Apache-2.0/GPL-3.0; the GAPPS image
  includes proprietary Google parts and is not redistributable by us.
- **Official runtime image is LineageOS 20 / Android 13** (`lineage-20.0-…-waydroid_x86_64-system.zip`).
  1.6.3 added "initial support for Android 16 images", but there is **no official newer OTA image** (issue #2229 is
  open). Latest OTA entries checked: system VANILLA `lineage-20.0-20260927` 808 MB, GAPPS `lineage-20.0-20260927`
  1136 MB, vendor MAINLINE `lineage-20.0-20261022`. OTA metadata:
  `https://ota.waydro.id/system/lineage/waydroid_x86_64/{VANILLA,GAPPS}.json`.
- **Packages:** Arch/CachyOS `waydroid` 1.6.3-1 in `extra`; AUR/cachyos repo also has `waydroid-image` (image
  pre-download). Debian 13 (trixie): `waydroid 1.6.3+ds-3~bpo13+1` in **backports**.
- **CLI:** `waydroid status|log|init|upgrade|session|container|app|prop|show-full-ui|shell|logcat`.
  `waydroid init -s VANILLA|GAPPS -c <system channel> -v <vendor channel> -r lineage`; `waydroid app install`;
  `waydroid app launch <pkg>`; `sudo waydroid shell` gives an Android root shell; `waydroid upgrade -o` applies
  config/prop changes.
- **Config / paths:** `/var/lib/waydroid/waydroid.cfg` (keys: `arch`, `images_path`, `vendor_type`,
  `system_datetime`, `vendor_datetime`, `suspend_action`, `mount_overlays`, `auto_adb`), channels in
  `/usr/share/waydroid-extra/channels.cfg` (`system_channel`, `vendor_channel`, `rom_type`, `system_type`).
  Images: `/var/lib/waydroid/images/{system.img,vendor.img}`, mounted read-only on `/var/lib/waydroid/rootfs`
  with an **overlayfs** on top: `/var/lib/waydroid/overlay` (lower additions), `overlay_rw` (writes),
  `overlay_work`. Per-user data: `~/.local/share/waydroid`. Container daemon: `waydroid-container.service`
  (systemd + D-Bus, root); the session runs as the normal user (`waydroid session start`).
- **Adding files / the companion app:** documented FAQ method, no root inside Android needed:
  `sudo install -vpD App.apk /var/lib/waydroid/overlay/system/priv-app/App/App.apk && sudo systemctl restart waydroid-container`.
  Normal installs: `waydroid app install x.apk` or `adb install` after `adb connect <ip>:5555`.
  ADB IP is handed out by dnsmasq on bridge `waydroid0` (usually `192.168.240.x:5555`, dynamic); `auto_adb = True`
  makes Waydroid call `adb connect` itself using the lease file `/var/lib/misc/dnsmasq.waydroid0.leases`.
- **Multi-window mode:** `waydroid prop set persist.waydroid.multi_windows true`, then
  `waydroid session stop` and start again. Still "own oddities" (maintainer). Related props:
  `persist.waydroid.height_padding`, `persist.waydroid.width_padding`, `persist.waydroid.width/height`,
  `waydroid.cursor_on_subsurface`, `persist.waydroid.reverse_scrolling`, `persist.waydroid.suspend`.
- **Known bugs found in issues (Dec 2026):**
  - #2470: resizing an app window resizes the whole Android display; on-screen keyboard opens as its own host
    window and can crash SurfaceFlinger when tiled.
  - #2426: invisible `GoogleDiscoverWindow` steals keyboard focus at session start.
  - #2436: hotplug/flicker regression in vendor `20260927` with `multi_windows=true` (workaround: keep vendor
    `20260428`; full-UI mode is fine).
  - #2204 / #1939 / #1624: Android draws its own freeform caption bar (Back / Minimize / Maximize / Close) over
    the app content; the title bar can be transparent; no official way to hide it except fullscreen.
  - #1114: multi-monitor boundary bug; workaround set `persist.waydroid.width/height` to the full desktop size.
  - #1255: host input methods (IME) are not supported; #789: disable the on-screen keyboard for physical
    keyboards (Settings > System > Languages & input > Physical keyboard).
  - Physical keyboard sometimes dead until Left Alt is pressed (ArchWiki/docs).
- **Notifications and clipboard** are forwarded by the Waydroid session itself (no `persist.waydroid.*` key for
  either; clipboard is handled by the `waydroidclipboard` daemon in recent releases).
- **Multiple instances:** **not supported upstream** (issues #566, #385, #1073: one user, one instance). Open PRs
  #1990 and #2501 exist; third-party forks exist but are not stable upstream features.
- **Root:** `sudo waydroid shell` is a root shell for the host user, but Android apps get **no `su`** (`adb root` is
  blocked in the vendor image). Community projects add Magisk/Kitsune via overlay (`nitanmarcel/waydroid-magisk`,
  `casualsnek/waydroid_script`, `pagkly/MagiskOnWaydroid`). **No KernelSU/KernelSU-Next support** because Waydroid
  uses the host Linux kernel, not an Android GKI kernel.

### Reuse
- `waydroid init`/OTA channel model; `waydroid prop set` + session restart for multi-window; overlay-based
  priv-app install for Pocketdroid Link; the CLI (`status`, `app install/launch`, `shell`, `logcat`) wrapped by
  our backend; `adb connect` on the bridge IP for shell/logcat/port-forward.

### Avoid
- Expecting more than one Waydroid instance at once, or Android versions other than 13 (show the required notice
  and offer the VM route).
- Relying on the Android-drawn freeform caption bar looking like a native title bar; hide/dodge issues must be
  handled and documented as experimental.
- Promising KernelSU-Next on Waydroid.

---

## 2. Androidbox (UX reference)

Source: <https://github.com/Wolklaw/Androidbox>. **MIT**. Latest **v1.20.2 (2026-12-12)**, ~125 stars.

- Python (PySide6/Qt) GUI + gRPC into a **headless Google Android Emulator**, SDL for controllers, PyAV/scrcpy
  for phone mirroring. Packaged with PyInstaller + **Inno Setup 6**; Windows installer is code-signed (Azure
  Artifact Signing since 1.19.0).
- Runs the **Android Emulator + adb + Android 16 system image** downloaded from `dl.google.com` (or a user mirror)
  on first run, checksum-verified, into `%LOCALAPPDATA%\Androidbox`. Android 11 image optional for 32-bit ARM games.
- Features worth copying in UX: instance tiles with live preview, start-all, input mirroring, backup to one file,
  tray/background mode + start with Windows, boss key, always-on-top, mute; CLI (`list|start|stop|install|launch|
  shell|screenshot|record|macro play`); desktop shortcuts pass `--instance X --launch pkg`; `.apk/.apks/.xapk`
  drag-and-drop with progress, retry and integrity check; file browser both ways; macro recording with edits;
  key mapping with starter layouts and gamepad support; per-instance proxy (HTTP/SOCKS5) and network shaping;
  AdGuard-DNS ad blocking; one-button diagnostics zip; GitHub-release update checker with checksum and a
  "Restart and update" button; mirror setting.
- Limits: **no root by design**; only Android 16 / 11; Linux needs Python and `/dev/kvm`.

**Reuse:** the feature list and UX patterns (tray behaviour, diagnostics zip with a plain summary, update flow,
drag-and-drop install with verification, install-dir layout, first-run download screen).
**Avoid:** Python/Qt stack and gRPC/shared-memory emulator embedding (we are Rust + Flutter + QEMU/Waydroid).

---

## 3. WSA-Next (host-integration reference)

Source: <https://github.com/wesmar/wsa-next>. **MIT**. Latest app release 0.4.2; Android 15 build
15.0.20261212.2 (~402 stars). Windows-only: replaces `system`/`system_ext`/`product` of Microsoft's WSA Hyper-V
VM while keeping Microsoft's vendor image and kernel (Linux 6.18 LTS).

- **Installer:** single native C++23 exe (Direct2D UI, same functions on CLI) that reads a release manifest and
  downloads only changed components, verifies, unpacks, registers; an `.msi` wizard in 20 languages; portable zip;
  Certum code-signed; on WinGet. Pinned "official catalog" check gates privileged host bridges.
- **Host integration:** Android notifications as Windows toasts; root modes as reversible toggles (uid-0 root
  confirmed with Windows Hello, `su` symlink, **Magisk** fetched from upstream with SHA-256; **KernelSU-Next**
  support in release notes with an auto-disable safety net); file sharing via virtiofs at `/sdcard/Windows`;
  clipboard Windows→Android; kernel-level keymapper over Hyper-V socket + Direct2D overlay with per-package JSON
  profiles; double-click `.apk/.apks/.xapk/.apkm` installs without developer mode or adb (named pipe → host →
  vsock → `adb install-multiple`-equivalent, OBBs moved to `Android/obb/<pkg>`); backup/restore copies `userdata`
  + `metadata` with `backup.json`; Start-menu folder controls; GPU experiments (ANGLE Vulkan, Mesa Dozen).

**Reuse:** manifest + delta component downloads, reversible root toggles with clear state, APK association flow
(`Open with Pocketdroid`), backup manifest format, Start-menu folder management, safety net that disables a root
mode that breaks two boots in a row, per-package keymap profile format idea.
**Avoid:** depending on Hyper-V/WSA (we target Windows 11 Home and Pro without WSA), and copying its code.

---

## 4. Magisk and KernelSU-Next (root add-ons)

Sources: <https://github.com/topjohnwu/Magisk>, <https://github.com/KernelSU-Next/KernelSU-Next>, kernelsu.org,
community AVD KernelSU projects.

### Magisk
- Latest **v31.1 (2026-10-25)**; **GPL-3.0-or-later**; supports Android 7.0+. Manager app merged into the Magisk
  app (`Magisk-v31.1.apk`, ~10 MB).
- Install = patch a ramdisk-bearing image (`boot.img`, `init_boot.img`, `vendor_boot.img`, or `recovery.img`);
  `boot_patch.sh` + `magiskboot` add `overlay.d/sbin/{magisk.xz,init-ld.xz}`, replace `init` with `magiskinit`,
  keep verity/force-encrypt flags; then flash the patched image (`fastboot flash boot …`).
- Modules: folder `/data/adb/modules/<id>/` with `module.prop` (`id`, `name`, `version`, `versionCode`, `author`,
  `description`), `system/`, `zygisk/` (`x86_64.so`, `arm64-v8a.so`), scripts (`post-fs-data.sh`, `service.sh`,
  `uninstall.sh`), `system.prop`, `sepolicy.rule`, flags `disable`/`remove`.

### KernelSU-Next
- Latest **v3.4.2 (2026-10-13)**; **GPL-2.0**; kernels 4.4–6.18; **arm64-v8a and x86_64**; GKI 2.0 (5.10+) uses
  the `.ko` LKM (prebuilt per KMI: android12-5.10 … android17-6.18) — ready-made GKI boot images are discontinued
  upstream; non-GKI needs the driver built into the kernel (`setup.sh legacy`). x86_64 kernels with hardened
  syscall tables need `KSU_X86_PATCH_SYSCALL_DISPATCHER` or the kernel source patch.
- Upstream docs: "Emulator, WSA, Waydroid, and other GKI-image users need to build and integrate KernelSU into an
  appropriate kernel themselves." Community x86_64 AVD projects patch the **ramdisk** to load `kernelsu.ko` in
  LKM mode (`avd-kernelsu-x86_64`, `avd-kernelsu-x86_64-MultiSU` with KernelSU-Next 3.4.2) for AVD kernels
  5.15–6.12; KernelSU-Next's SUSFS LKM was ported to x86_64 and tested on an Android 16 emulator image via
  `ksud insmod`.

### What our VM kernel needs
- A Linux kernel inside the VM with the KernelSU-Next driver (built-in or as an LKM matching the exact kernel)
  **or** a ramdisk we can patch. Our VM image (jqssun `virtio_x86_64`) ships a prebuilt kernel; no KernelSU-Next
  patched boot/ramdisk exists for it today. Magisk is the documented, working root path for this image.

### Reuse / avoid
- **Reuse:** Magisk's documented patching flow on the VM image (patch `boot_x86_64.img`, flash in fastbootd);
  KernelSU-Next LKM approach later if we can match the VM kernel.
- **Avoid:** claiming KernelSU-Next works where it does not; installing both. One root add-on at a time.

---

## 5. DroidNest (Rust reference)

Source: <https://github.com/sayyidlan/DroidNest>. README says **MIT**; GitHub detects the license as
`NOASSERTION` (unverified). Latest **v1.1.0 (2026-12-13)**, Rust + egui native exe (formerly WinDroid/Electron
lineage). ~2 stars, very new (created 2026-12-06).

- Uses **Google Android Emulator + platform-tools + Android 14 Play Store image** (downloaded from `dl.google.com`
  on Linux/macOS; a ~1.4 GB `runtime.zip` on Windows). Resumable `.part` downloads with exact size/SHA-256
  verification, ext4 magic check, repair state instead of crash loops.
- **Window handling:** it does *not* embed the emulator; the emulator's own window is the Android screen. On
  Windows a Win32 sweep every 300 ms strips `WS_EX_TOPMOST` and clamps the window into the monitor. Per-app
  windows are roadmap only (called the main known limit).
- Useful ideas in its code: GPU fallback chain verified against `dumpsys SurfaceFlinger` (host → angle_indirect →
  swangle → software → swiftshader); host-side APK binary-manifest + `resources.arsc` parsing for real app icons;
  `dumpsys package` label harvesting; minimal ext4 userdata seed; zip-slip and HTTP-downgrade hardening;
  single-instance and "never kill emulators we did not start" ownership checks; crash-loop auto-repair.
- Packaging: Windows exe + runtime zip; Linux `.deb`/`.tar.gz`/`.AppImage`; macOS universal `.app` zip, ad-hoc
  signed, not notarized.

**Reuse:** ideas only (we have no code from it). **Avoid:** its name/branding and its egui UI choice; we use
Flutter for the desktop GUI as requested.

---

## 6. LineageOS versions, x86_64 and emulator targets

Sources: <https://wiki.lineageos.org/emulator>, <https://wiki.lineageos.org/libvirt-qemu>,
<https://lineageos.org/Changelog-32>, download.lineageos.org API, jqssun release data, CapivaOS.

- **Currently supported branches (Dec 2026):** LineageOS **24.0 (Android 17, released 2026-10-11)**,
  **23.2 (Android 16)**, **22.2 (Android 15)**. Older branches (incl. 20 / Android 13) ended support.
- **Official downloads only cover per-device phone/tablet builds** (ARM/ARM64 and a few x86 tablets). LineageOS
  Changelog 32: emulator/GSI generic targets exist but "We won't be providing official builds for these targets".
  The download API returns HTTP 400 for device `x86_64`. So there are **no official x86_64 PC builds**.
- **Emulator target (`sdk_phone_x86_64` / AOSP `sdk_phone64_x86_64`, `mka emu_img_zip`, tag `lineage`):** can be
  built from source. Needs **64 GB RAM and 400 GB disk for 21+** and hours of build time. Not feasible on our
  server or on free GitHub-hosted runners (4 vCPU / 16 GB RAM / 14 GB guaranteed disk, 6 h job limit). Paid larger
  runners (16-core/600 GB ≈ $0.042/min) could do it (~$8–10 per build).
- **Virtual-machine target (`virtio_x86_64`, `virtio_arm64only`)** is an official LineageOS build target
  documented at <https://wiki.lineageos.org/libvirt-qemu> (also warns: not built by LineageOS servers, no OTA).
  **Prebuilt, GPL-3.0, GitHub-attested images exist at <https://github.com/jqssun/android-lineage-qemu>**
  (396 stars, latest `v2026.11.29`):
  - LineageOS **24.0** (Android 17): `UTM-VM-lineage-24.0-20261129-jqssun-virtio_x86_64.zip` **1.15 GB**,
    `…virtio_arm64only.zip` 1.07 GB, `lineage_virtio_x86_64-ota.zip` 1.05 GB, `boot_x86_64.img` 28 MB,
    `recovery_x86_64{,-userdebug}.img` 43 MB.
  - LineageOS **23.2** (Android 16): last `v2026.10.20` / `v2026.10.18` (x86_64 and arm64only).
  - Runs on **plain `qemu-system-x86_64` on Windows, Linux and macOS** (q35 + OVMF UEFI, KVM/HVF/TCG; WHPX on
    Windows per QEMU docs) and on UTM. ADB over TCP (ports 5554/5555 forwarded) or virtio-vsock. Magisk install
    documented (patch `boot_x86_64.img`, flash in fastbootd). GApps: must install right after factory reset;
    x86_64 needs `product` partition resize (`fastboot resize-logical-partition product 1610612736` + `resize2fs`).
    Also boots GSIs from a third virtio disk.
- **Community PC ports:** **CapivaOS** (unofficial LineageOS 24.0 for x86_64 PCs, SourceForge ISOs: microG 2.8 GB,
  GApps 3.0 GB; runs in QEMU/KVM with `virtio-vga-gl`; virgl can freeze video; GApps edition copies Google apps
  without a clear license grant). **Bliss OS** public images paused since Aug 2026 (and its GApps builds are
  license-restricted). **Android-x86** dormant at 9.0-r2 (Android 9). **GSIs:** LineageOS-based GSIs are ARM64
  only; x86_64 GSIs come from Google and cannot be redistributed.
- **Root on `virtio_x86_64`:** Magisk via boot image patch (documented). KernelSU-Next would need kernel work.
  **Phase 1 test finding:** the prebuilt images are `user` builds (`ro.build.type=user`), not userdebug. On first
  boot, LineageOS 24.0's ADB Trade-In Mode restricts adbd (only `adb shell tradeinmode ...` works; other commands
  give `error: closed`) until the Android welcome screen is completed (or Wi-Fi is connected). See DECISIONS D-024.

---

## 7. GApps: NikGapps and MindTheGapps

- **NikGapps** (<https://nikgapps.com>, SourceForge `nikgapps/files/Releases/`): variants **Core** (smallest with
  Play Store), Basic, Omni, Stock, Full, plus Go/CoreGo. Android 10–17. **All current builds are arm/arm64
  only**; there are **no x86_64 builds**. Installed only from a custom recovery (not a Magisk module); config via
  `nikgapps.config`; adb sideload supported. Play Store needs Google certification.
- **MindTheGapps**: LineageOS's recommended package; one per Android version; **ARM/ARM64 only** since Android 14
  (x86 only in old 8.1/9.0). Installed by recovery/adb sideload before first boot. Forks add x86_64:
  `tling0001/MindTheGappsBuilds-for-x86_64` (Android 16/17) and SourceForge `wsa-mtg` (Android 14/15 x86_64).
- **LiteGapps** publishes x86_64 zips for SDK 31/34/35/36/37 (latest 2026-12-04, basic 149 MB), as Magisk/KernelSU
  module, recovery zip or adb sideload; APK provenance not documented.
- **microG** (GmsCore, Apache-2.0, x86_64 builds, ~108 MB) + Aurora Store is the only cleanly redistributable
  "Google-compatible" path. LineageOS 24.0 allows signature spoofing for microG on userdebug builds.
- **Waydroid GAPPS channel** exists for LineageOS 20 (official Waydroid OTA).

**Conclusion:** the requirement "NikGapps with variants" cannot be met on the x86_64 VM backend because NikGapps
does not build for x86_64. See DECISIONS.md D-004 for the fallback (chosen at creation time only, same warning).

---

## 8. Virtualization and GPU

- **Acceleration:** QEMU `-accel kvm` (Linux), `-accel whpx` (Windows; needs the "Windows Hypervisor Platform"
  feature, `DISM /online /Enable-Feature /FeatureName:HypervisorPlatform /All`; works on Windows 11 Home too;
  `kernel-irqchip=off` recommended), `-accel hvf` (macOS, same-architecture guests only: x86_64 images on Intel,
  arm64 images on Apple Silicon). Software TCG is the last-resort fallback (very slow, still usable).
  Google Android Emulator uses KVM / WHPX or AEHD / HVF with gfxstream GPU; Windows AEHD when Hyper-V is off.
- **GPU:** virtio-gpu with **virglrenderer** (`-device virtio-vga-gl -display sdl,gl=on` on Linux; documented
  working for CapivaOS and Bliss on KVM; "video can freeze with virgl" is a known issue, so a software fallback is
  required). Windows: stock QEMU builds have no virgl; a virgl-enabled community build exists
  (`qemu-virgl-whpx`, ANGLE-based) — unverified on our ROG. Fallback: 2D virtio-vga + SwiftShader/software
  rendering inside LineageOS. macOS: upstream QEMU has 2D cocoa only; UTM's QEMU has virgl (ANGLE→Metal) and
  Venus; for our macOS build we plan UTM-style patched QEMU or software rendering. virtio-gpu also supports
  Venus (native Vulkan) and rutabaga/gfxstream (used by Cuttlefish and the Android Emulator).
- **Windows QEMU builds:** upstream project, GPL-2.0; Windows installers at <https://qemu.weilnetz.de/w64/>
  (latest `qemu-w64-setup-20261213.exe`). Linux: distro packages or our own bundle. macOS: QEMU via Homebrew for
  users or bundled.
- **Snapshots:** qcow2 internal snapshots (`savevm`/`loadvm` via QMP) or external overlay snapshots give
  rollback and fast resume for the VM backend.

---

## 9. scrcpy (display streaming, per-app windows)

Source: <https://github.com/Genymobile/scrcpy>. **Apache-2.0**. Latest **v5.1 (2026-12-11)**.

- Server: Java dex pushed to `/data/local/tmp/scrcpy-server.jar`, run as `shell` via `app_process`; client and
  server must be the exact same version. Client shells out to an external `adb` (`ADB` env var, then PATH, then
  bundled adb for portable builds).
- **Virtual display:** `--new-display=WxH[/DPI]`, `--flex-display`, `--start-app=<pkg>`, `--no-vd-system-decorations`,
  `--display-ime-policy`, `--vd-name` (5.1). Needs Android 12L/13+ for a trusted virtual display.
- **Window:** `--window-title`, `--window-x/-y/-width/-height`, `--always-on-top`, `--fullscreen`,
  `--borderless`. **No `--window-icon` flag**; icon comes from the `SCRCPY_ICON_DIR` env var.
  `--no-window --record=file.mp4` records headlessly. Multiple displays = multiple scrcpy processes
  (each random SCID).
- **No embedding API** — embedding requires forking the client or using the server `raw_stream=true` with our own
  decoder. Plan: spawn scrcpy per app window with its own title (stretch goal), fall back to one VM window.

---

## 10. ADB and platform-tools

- **Platform-tools 37.0.3 stable (Nov 2026)**, 37.0.4 canary (Dec 2026). Download URLs:
  `https://dl.google.com/android/repository/platform-tools-latest-{windows,linux,darwin}.zip`.
  Governed by the **Android SDK License Agreement** (not an open-source license).
- **Rust crates:** `adb_client` 4.0.0 (MIT, active, blocking API, server-proxy and direct modes; 3.2.3 was Aug
  2026); `mozdevice` 0.5.5 (MPL-2.0, server only); `rsadb` 0.1.1 (MIT/Apache-2.0, new, pure Rust); `adb_rs`
  abandoned. For fastboot/sideload and scrcpy we still need the real `adb`/`fastboot` binaries.
- **Plan:** download platform-tools on demand (never bundle), verify SHA-256 against Google's repository XML, allow
  a user-provided adb path. Pocketdroid allocates its own host ports per instance (e.g. 5560–5599) and connects
  with `adb -s 127.0.0.1:<port>`.

---

## 11. Flutter desktop and Rust bridge

- **Flutter stable 3.50.x** (3.50.0 on 2026-11-11, 3.50.1, 3.50.2/3 reported; use 3.50.1+ to avoid 3.50.0
  regressions). Dart 3.14. Desktop (Windows/macOS/Linux) stable; multi-window APIs experimental.
- **Packages:** `tray_manager` 0.9.2 (active; requires Flutter 3.50), `window_manager` 0.7.2 (same suite),
  `flutter_local_notifications` 23.0.4 (supports Windows, macOS, Linux), `system_tray` 2.0.3 (stale) and
  `local_notifier` 0.1.6 (stale; avoid).
- **flutter_rust_bridge 2.13.0 stable** (MIT; 2.14.0-beta.2 exists). Codegen `flutter_rust_bridge_codegen create`
  / `integrate` / `generate`; default bundling backend `cargokit` (FRB's own fork), alternative `native-assets`
  (build hooks). `rinf` 8.11 is in maintenance mode — avoid.
- **Windows packaging:** Flutter docs suggest MSIX (`msix` 3.18.0), but MSIX restricts spawning bundled exes;
  **Inno Setup** is the better fit (Androidbox, DroidNest-style). `flutter build macos --release` makes a
  universal binary by default (Intel support is being phased out in Flutter 3.50; CI warns).

---

## 12. Installers and CI

- **Inno Setup 7.1.1 (2026-10-28)** (6.7.4 for the 6.x line). License: permissive Inno Setup License (commercial
  use allowed; authors request a paid license above US$5,000/yr revenue). CLI `iscc`, GitHub Windows runners
  include an Inno Setup (6.7.1 reported, unverified); pin our own and use the absolute `ISCC.exe` path.
  Signing via `SignTool`; unsigned `setup.exe` shows "Windows protected your PC" → "More info" → "Run anyway".
  SmartScreen reputation builds over time; EV certs no longer skip it. Winget accepts Inno `.exe`.
- **WiX 7.0.1** (MS-RL + OSMF EULA, .NET SDK needed, Windows-only) and **NSIS 3.13** (zlib license) considered;
  Inno Setup chosen for a small, grandma-friendly installer.
- **macOS:** `create-dmg` 1.3.0 (MIT) or `dmgbuild` 2.0.0 (Python, MIT, no Finder scripting — more reliable on
  CI). macOS runners: `macos-14` retired 2026-11-02; use `macos-26` (arm64) / `macos-26-intel` (x64) / `macos-15`.
  macOS 15+ removed Control-click → Open; users need System Settings → Privacy & Security → Open Anyway, or
  `xattr -cr /Applications/Pocketdroid.app` for quarantined unsigned apps.
- **Linux:** shell installer installs to `$HOME/.local/bin` by default (never silent `sudo`), verifies SHA-256,
  detects `/etc/os-release` (`pacman` for Arch/CachyOS, `apt-get` for Debian), writes a receipt for clean
  uninstall; `.deb` and AUR/`-bin` package later. `curl --proto '=https' --tlsv1.2 -fsSL` pattern; pipe-safe body
  (function called on last line).
- **Actions versions:** checkout v7.0.1 (v7), setup-node v7.2.0, upload-artifact v7.0.2, download-artifact v8.0.2
  (both v4+ on Node 20+), softprops/action-gh-release v3.0.6, subosito/flutter-action v2.24.0,
  Swatinem/rust-cache v2.9.3 (put after toolchain), dtolnay/rust-toolchain@stable (pin commit SHA).
  Rust stable 1.100.1 (2026-11-27). Larger runners for heavy builds.

---

## 13. Name check: "Pocketdroid"

Checked 2026-12-16.
- **Package registries:** `pocketdroid` and `pocket-droid` return 404 on **crates.io, npm, PyPI** — free.
- **GitHub:** user/org `@PocketDroid` exists (id 21376810, 2016, 0 public repos, inactive since 2019). Several
  small repos named PocketDroid exist (unrelated: GTA VI phone tool, a PocketMine port, tutorials). The closest
  overlap is `egorpy3d/pocketdroid-iphone` (created 2026-12-12, "PocketDroid installation page for registered
  iPhones") — adjacent space, recent.
- **Web/brand:** `pocketdroid.net` is a London Android review/news site (founded 2010).
- **Trademark:** could not be confirmed (USPTO search is JS-gated); no live POCKETDROID US registration was
  surfaced. Treat as unverified.

**Verdict:** the name is usable for a GitHub repo `GoboVR/pocketdroid` and crates `pocketdroid-*`, with these
conflicts noted. A full trademark check before any paid distribution is still needed (D-013).

---

## 14. Questions from Phase 0 and the user's answers (2026-12-16)

- Image source (jqssun GPL-3.0 prebuilt `virtio_*` images): **yes** (D-019).
- GApps fallback: **yes**, community x86_64 package; plus a **microG + F-Droid + Aurora Store** option, with
  GApps shown as "recommended unless you know what you are doing" (D-020).
- KernelSU-Next: **dropped**. Root is Magisk only (D-016).
- Waydroid: **dropped** (buggy, community-only root, Wayland only, LineageOS 20 only). QEMU VM is the only
  backend, including on Linux (D-017).
- Linux release: **GUI app**, installed by a one-line shell script (D-018).
- Windows signing: **no**; SmartScreen warning in the README (D-021).
- GitHub repo `GoboVR/pocketdroid`: **yes**, create and push (D-022).
- Phase 1 builds on the DELL laptop: **yes** (D-023).
