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

## D-024 — ADB Trade-In Mode and first-run adb on the LineageOS 24.0 user build (verified in Phase 1)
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
- **What is proven (Phase 1 end-to-end test, 2026-12-17):** QEMU/KVM boot to `sys.boot_completed=1`. Finishing
  the LineageOS welcome screen (last page needs a swipe up) ends trade-in mode and sets `device_provisioned=1`,
  `user_setup_complete=1`. Android then **turns adb off**, so the user must turn on Developer options > USB
  debugging; the PC key must be allowed once in the "Allow USB debugging?" dialog (tick "Always allow"). After
  that adb (uid 2000) works across reboots and restarts. `tradeinmode evaluate` unlocks adb for that boot only
  and forces a factory reset on the next boot; Pocketdroid never calls it.
- **What Pocketdroid shows:** `status` reports `setup_required` while trade-in blocks adb, `adb_unauthorized`
  while the Allow dialog waits, and the CLI errors give the exact steps (README "First run").

## D-025 — ARM apps and arm64 images (user question, 2026-12-17)
**2026-12-17.** User asked: can we use an arm64 LineageOS image so ARM apps work, or add ARM emulation to the
x86_64 build?
- **arm64 image on x86_64 PC: no.** KVM/HVF/WHPX only run the same architecture at full speed; an arm64 guest on
  x86_64 runs in QEMU TCG software emulation (about 12x slower than hardware; Android boot takes ~6–17 minutes
  and the UI is not usable). Google's emulator team states arm64 system images are not supported on x86_64
  hosts for the same reason. The arm64 image is for ARM64 hosts (Apple Silicon with HVF, Windows on ARM, ARM64
  Linux with KVM) — Pocketdroid already offers `--arch arm64` there.
- **x86_64 image has no ARM translator.** The jqssun LineageOS 24 x86_64 build is pure x86_64: ARM apps fail
  with `INSTALL_FAILED_NO_MATCHING_ABIS` (jqssun issue #26 asks for libhoudini/libndk, no reply yet).
- **Adding a translator is possible but not clean.** Google's Android 11–17 x86_64 **emulator** images carry
  `libndk_translation` (arm64 only since Android 12); community projects extract it for Waydroid/redroid/Bliss
  and some LineageOS 24 PC ports. It is proprietary Google/Intel code (not redistributable, not GPL), needs a
  matching Android version and system image, has known hangs and license/expiry issues (Houdini), and gives
  about half native speed. We must not bundle it in a GPL project.
- **Decision:** keep the LineageOS images unmodified (no ARM bridge) for now. On x86_64 hosts, users get
  x86_64 apps. ARM64 hosts run the arm64 image natively. We can look at an optional, clearly-labeled
  "ARM app support (experimental)" download that the user fetches from Google's emulator image themselves in a
  later phase (needs a legal and technical check first; not part of Phase 2). Document the limit in
  `versions` and the GUI.

## D-026 — Pocketdroid's own setup at creation, instead of the Android welcome screen (user idea, 2026-12-17)
**2026-12-17.** User asked: could Pocketdroid show its own setup screen and ask questions at creation, so the
instance is pre-set-up? **Answer: yes, that is the plan.**
- At `create` (CLI and later the GUI wizard) Pocketdroid asks the few choices that matter: name, LineageOS
  version, language, theme/display size, and later Google/microG and root (D-020). It does not need the user to
  click through LineageOS's welcome screen.
- Pre-setup step, run once right after the first boot of a new instance: Pocketdroid starts the instance, waits
  for adb, finishes Android's welcome screen by sending input to the VM through QMP (screen capture, taps, swipe,
  the same steps proven in the Phase 1 test), turns on USB debugging, and taps Allow on the adb key dialog.
  Then it shuts the instance down and tells the user it is ready.
- **Why this works:** Phase 1 proved every step can be done headlessly with QMP `screendump` + `input-send-event`
  (used to finish the welcome screen, enable USB debugging, and allow the adb key on the DELL). It needs no
  root, no image patch and no image rebuild, and it persists in the instance's userdata.
- **Risks / fallback:** the screen flow can change in a future LineageOS version. The pre-setup step is pinned
  to the tested LineageOS image versions (24.0 and 23.2) and checks each screen before acting. If it does not
  match, Pocketdroid opens the window and asks the user to finish the screen once (current behavior).
- **Where:** the helper (`first_run_setup` in the VM backend) and `create --prep`/default pre-setup come with
  the GUI wizard (after Phase 2, once window mode on Windows is proven). Until then, the README explains the
  manual steps.

**Implementation (done 2026-12-17, after Phase 2):**
- `create` asks three options when stdin is a terminal (and not `--json`): language (default `en-US`), theme
  (`dark` or `light`, default `dark`) and time zone (IANA name, default `TZ` or `/etc/localtime` on Linux/macOS,
  otherwise `UTC`). Flags `--language`, `--theme` and `--timezone` skip the prompts; with no terminal and no
  flags the same defaults are used. `--no-setup` skips the automatic first-run setup.
- After `create` makes the disks it runs `first_run_setup` by default. It starts the instance headless, connects
  to QMP, waits for the first screen, and drives the pinned LineageOS 24.0 screens (1280x800) with screenshots
  and mouse input: Start, Language (English US), Date & time Next, Restore Skip, Location Next, LineageOS
  telemetry switch off, Protect "Not now" → "Skip anyway", Theme Next, Navigation Finish, swipe up. Then it
  opens the app drawer → Settings, closes the first-run Taskbar hint, opens About phone, scrolls to Build
  number and taps it 8 times, opens System → Developer options, turns the master switch on ("Allow development
  settings?" OK), scrolls to USB debugging, turns it on ("Allow USB debugging?" OK), ticks "Always allow from this
  computer" and taps Allow in the adb key dialog.
- The wizard is driven in English with the dark theme, then the chosen values are applied with adb and checked:
  `cmd locale set-device-locale <lang>` (checked with `cmd locale get-device-locale`), `cmd alarm set-timezone
  <tz>` (checked with `getprop persist.sys.timezone`), `cmd uimode night yes|no` (checked with `cmd uimode
  night`), plus `settings get secure user_setup_complete` = 1 and `settings get global device_provisioned` = 1.
- The instance is stopped after every attempt (success or not), and `pre_setup_done` is saved in
  `instance.toml`. `status` shows Language, Theme, Time zone and Setup (done / not finished); `start` prints the
  manual steps only while setup is not finished. On mismatch the command returns a plain message that tells the
  user to finish the Android welcome screen in a window and run `pocketdroid setup "<name>"`. The new `setup`
  command runs the same steps on a stopped instance; if Android is already at the home or lock screen, the
  welcome part is skipped, and if adb already works (USB debugging on, this PC allowed) the Settings steps are
  skipped too and only the saved options are applied. taskkill output is captured so a normal stop does not
  print harmless Windows errors.
- The screen checks are pixel probes for 1280x800. `UiLayout` comes from `version_id`: `lineage-24.0` uses the
  wide layout with teal accents and `lineage-23.2` uses the classic centered layout with gold accents.
- **23.2 and Linux/KVM update (2026-12-17):** tested fresh automatic `create` for both LineageOS 24.0 and 23.2
  x86_64 on the DELL (Linux/KVM) with `de-DE`, `light`, `Europe/Berlin`; both finished and fresh-start checks
  passed. 23.2 needed `classify_classic`, gold ON-switch checks, a greyscale boot-console reject,
  `gold_wallpaper` for Home, and a Wait tap for the rare `System UI isn't responding` dialog. 24.0 needed a
  wait before the telemetry read and a retry until Protect. In Settings, the System list now scrolls with slow
  drags to the bottom before clicking Developer options (fast drags could stop one row short and open Backup).
  A review then fixed `pocketdroid setup` on a reused 23.2 instance: the booted lock screen and black display-off
  frames were Unknown until the 600 s timeout. Added lock-screen checks for both layouts, swipe-up unlock,
  power-key wake after 10 s of a blank frame, resumed Home/Settings/DevOptions states, slow drags for the
  Settings left pane, and a System reopen in the Developer options retry.   Verified on the DELL: reused 23.2
  unlocked the lock screen and dismissed the System UI dialog; reused 24.0 woke a blank display with the power
  key; fresh 23.2 and 24.0 creates still passed. Re-tested on the ROG (Windows 11, WHPX, 24.0): fresh create,
  fresh-start values and reused setup (power-key wake on a blank display) all passed. Unit tests: 29 (12 core +
  17 backend-vm).
  Other images (arm64, other screen sizes, 23.2 on Windows) are not tested and may fall back to the manual steps.

## D-027 — Windows needs WHPX turned on; Pocketdroid probes it and falls back to slow TCG
**2026-12-17 (Phase 2).** On the ROG (Windows 11, QEMU 11.1.0 from `winget install
SoftwareFreedomConservancy.QEMU`) the QEMU binary lists `whpx` in `-accel help`, but starting fails with
`WHPX: No accelerator found` while the optional feature `HypervisorPlatform` is `Disabled`. Enabling it needs
administrator rights and a Windows restart, so Pocketdroid never turns it on silently.
- Pocketdroid probes WHPX by starting QEMU paused for up to 2.5 s with `-accel whpx` (a missing feature makes QEMU
exit at once with an error; a working one keeps running). `doctor` shows WARN and the exact steps (Windows
features dialog or `dism /online /enable-feature /featurename:HypervisorPlatform /all`, then restart) when WHPX
is off. `start` falls back to TCG and `status` says `Speed: slow` so the user is never surprised by a slow VM.
- QEMU, `qemu-img` and OVMF are also looked up in `C:\Program Files\qemu` (and the macOS app bundle), because
a fresh SSH/terminal session may not see the installer's PATH entry.
- **For the ROG:** enable `HypervisorPlatform` and restart Windows, then run the full Windows end-to-end test.
  Done 2026-12-17 with the user's OK: WHPX is on, `doctor` reports it ready, and the full ROG end-to-end test
  passed (see `docs/STATUS.md`).

## D-028 — GPU hardware mode stays opt-in; SDL OpenGL crashes on the ROG's AMD driver
**2026-12-17 (Phase 2).** `--gpu hardware` uses `virtio-gpu-gl-pci` with `-display sdl,gl=on`. On the ROG
(AMD Ryzen Z1, AMD graphics driver 32.0.31007.6002, QEMU 11.1.0 on Windows 11) QEMU starts, stays alive for a
few seconds, then crashes with an access violation in the AMD OpenGL driver `atio6axx.dll` (Windows Application
Error event 1000, exception `0xc0000005`). The same QEMU arguments with `-display sdl,gl=on` stay alive when
no guest is rendering, so the crash happens when the display path starts using OpenGL. With the default `auto`
(`virtio-gpu-pci`, `-display sdl,gl=off`) the window opens and shows Android normally (lock screen seen in a
desktop screenshot).
- **Decision:** keep `auto` = software rendering inside Android; keep `--gpu hardware` as an opt-in experiment
  and mark it experimental in the README. Do not try to detect or catch the crash after start; instead tell
  users to use the default unless they want to try it.
- **Later options:** QEMU with ANGLE/EGL or a different Windows display backend (GTK is now used for
  software window mode, D-030), or bundling software OpenGL (Mesa llvmpipe) with QEMU. Needs testing on
  Intel and NVIDIA too. GPU acceleration is not required for the VM to work.

**Re-test and fixes (2026-12-20, after Phase 6, QEMU 11.1 on both PCs, LineageOS 24.0 x86_64 image):**
- **ROG (AMD Radeon, QEMU 11.1.0, WHPX):** `virtio-gpu-gl-pci` + `sdl,gl=on` still crashes during boot
  (exit after 28 s); `gtk,gl=on` also crashes (exit after 19 s). `sdl,gl=es` (ANGLE/GLES) fails at start
  with `qemu_gl_create_compile_shader: compile vertex error` (tested with `virtio-gpu-gl-pci` and
  `virtio-vga-gl`); QEMU's GTK display does not support `gl=es` and crashes like `gl=on`. QEMU 11.1 keeps
  only the last `-display` option, so adding a second GL display did not create a window. `egl-headless,gl=on`
  does not crash: QEMU stays alive and Android reaches `sys.boot_completed=1` in about 130-143 s, but the
  VNC frame is black and QMP `screendump` returns `no surface`; QEMU logs repeated
  `virtio_gpu_virgl_process_cmd: ctrl 0x103, error 0x1203`.
- **DELL (Intel HD 520, Mesa 26.3.2, QEMU 11.1.4, KVM, qemu-base plus extracted virtio-gpu-gl/ui-sdl modules):**
  `virtio-gpu-gl-pci` + `sdl,gl=on` stays alive and Android reaches `sys.boot_completed=1` in 53 s, but the
  QEMU window shows `Display output is not active.` (the placeholder screen) and no usable Android UI; QMP
  `screendump` returns `no surface`. QEMU logs `vrend_renderer_transfer_internal: context error reported 7
  "android.display" IOV data size exceeds resource capacity`; guest serial shows RenderThread `udmabuf`
  denials and `llvmpipe` helper processes. This QEMU has no `egl-headless` display module. Software mode
  (`virtio-gpu-pci`, `-display none`) shows the kernel console in QMP normally.
- **Code fix:** hardware mode in headless or framed mode used `-display none`, which QEMU rejects with
  `The display backend does not have OpenGL support enabled`. `gpu_choice` now uses
  `-display egl-headless,gl=on` when the QEMU build has `egl-headless` (`qemu -display help`), and
  `backend.rs` probes QEMU only for hardware headless/framed and stops with error `gpu_unavailable` and a
  plain fix when the module is missing. Windowed hardware mode keeps `sdl,gl=on`. Backend-vm tests: 29
  passed (repeated after the fresh-eyes review).
- **Decision:** keep `auto` = software rendering; hardware GPU remains an opt-in experiment, not a 1.0
  blocker. The current QEMU/virglrenderer + image combination does not give a usable hardware display on
  either test PC yet. Do not bundle Mesa llvmpipe for this; revisit with a newer QEMU/virglrenderer or an
  ANGLE window backend.

## D-029 — Flutter GUI uses the `pocketdroid --json` CLI adapter for now (FRB deferred)
**2026-12-17 (Phase 3).** The initial Flutter GUI (`gui/`) calls the `pocketdroid` CLI with global `--json`
through a small subprocess adapter (`PocketdroidCli`, `POCKETDROID_CLI` or the binary next to the app/PATH)
instead of `flutter_rust_bridge`. **Why:** the CLI already exposes the shared Rust core, so the GUI and CLI
behave the same without adding FRB/Cargokit code generation to the first GUI build; it keeps the service layer
replaceable later. **Consequences:** the GUI needs the `pocketdroid` binary next to it; there are no live event
streams yet and each action starts a CLI process; callers see JSON output and exit codes only. FRB remains the
planned long-term bridge (D-011). The GUI also depends on the standalone `material_ui` 1.x package because
Flutter 3.50.2 deprecates `package:flutter/material.dart`.
**2026-12-20 review:** FRB stays deferred for 1.0. The CLI adapter now covers every GUI action (instances,
Add-ons, Apps, per-app windows, the Link card and status/notifications/foreground) with tested `--json`
output, and the desktop tray/notifications need native plugins anyway. Moving to FRB needs codegen,
Cargokit builds on Windows, Linux and macOS, new error mapping and new packaging; it gives no user-visible
feature until live event streams are needed. Revisit after 1.0 if streaming or lower per-action overhead
becomes a requirement.

## D-030 — Windows window mode uses QEMU's GTK display; SDL window freezes when covered
**2026-12-18 (Phase 3).** On the ROG (Windows 11, QEMU 11.1.0, WHPX) `-display sdl,gl=off` froze Android at
2.4-2.7 s of kernel boot (serial stopped at USB tablet/virtio init; QEMU CPU flat; window "(Not Responding)";
QMP stopped answering), while `--headless` worked. The SDL window had opened behind the maximized terminal
window. Bringing the SDL window to the foreground right after launch let the same VM boot; `-display sdl`
without `gl=off` froze the same way. `-display gtk` booted to the Android welcome screen with the window still
behind the terminal. The exact QEMU/SDL bug is not identified; the trigger is the SDL window not being in front.
- **Decision:** on Windows, window mode (default/auto/software GPU) runs `qemu -display help` and uses
  `-display gtk` if GTK is listed, otherwise `sdl,gl=off`. Headless mode does not probe. Linux and macOS keep
  `sdl,gl=off`. `--gpu hardware` keeps `sdl,gl=on` (still experimental, D-028).
- **Consequences:** Windows window mode needs GTK in the QEMU build unless the SDL fallback is used; the
  official QEMU 11.1.0 Windows build includes GTK. Linux window mode (SDL, KVM) was tested on the DELL desktop
  on 2026-12-19: `pocketdroid start` and the release GUI **Start** opened QEMU's SDL window with
  `-display sdl,gl=off`, and Android booted to the LineageOS welcome screen. macOS window mode is still
  untested.
  Re-tested from the release Flutter GUI on the ROG (2026-12-18): **Start** in window launched QEMU with
  `-display gtk` and Android booted to its lock screen. The SDL fallback path was not run on the ROG (its QEMU
  build lists GTK); the unit test covers it.

## D-031 — One-click installers and QEMU dependency handling (2026-12-19, Phase 4)
**User instruction.** Start the next stage with a one-click installer and QEMU dependency handling.
- **Linux:** `installers/linux/install.sh` is the one-line installer
  (`curl -fsSL https://raw.githubusercontent.com/GoboVR/pocketdroid/main/installers/linux/install.sh | sh`).
  It downloads `pocketdroid-linux-x86_64.tar.gz` and its `.sha256` from the latest GitHub release (or
  `--from <file-or-url>`), verifies SHA-256, installs the GUI bundle plus the CLI binary next to it in
  `~/.local/opt/pocketdroid`, adds `pocketdroid` and `pocketdroid-gui` to `~/.local/bin` and a
  `pocketdroid.desktop` app-menu entry. It checks QEMU (`virtio-gpu-pci`, `qemu-img`, OVMF) and, when full
  QEMU is missing, asks on the terminal before running the package manager with sudo (never silently; skips
  safely without a terminal). Options: `--no-qemu`, `--uninstall`, `--purge`, `--prefix`. `build-bundle.sh`
  builds the archive and checksum.
- **Windows:** `installers/windows/install.ps1` (double-click `install.cmd`) downloads
  `pocketdroid-windows-x64.zip` and its `.sha256` from the latest release (or `-From`), verifies SHA-256,
  installs per user to `%LOCALAPPDATA%\Programs\Pocketdroid`, adds the folder to the user PATH (unless
  `-NoPath`), checks QEMU and installs it with winget when missing (`-NoQemu` skips). Start Menu shortcut is
  opt-in (`-Shortcuts`, off by default per D-015). `installers/windows/pocketdroid.iss` is the unsigned
  Inno Setup 6 installer (D-021) `Pocketdroid-Setup.exe`: per-user install, Start Menu shortcut unchecked by
  default, adds the folder to PATH (and removes it on uninstall), and has a checked task that runs
  `pocketdroid.exe install-qemu` when QEMU is missing. `build-bundle.ps1` makes the ZIP plus `dist/windows/app`
  for the Inno compile.
- **QEMU dependency handling in the app:** `pocketdroid install-qemu [--dry-run]` checks QEMU, its desktop
  modules and OVMF; when something is missing it runs the right command for this PC: `winget` on Windows,
  `brew` on macOS, or on Linux the detected package manager (`pacman`: qemu-desktop + edk2-ovmf; `apt-get`:
  qemu-system-x86 + qemu-utils + ovmf; `dnf`: qemu-kvm + qemu-ui-sdl + qemu-img + edk2-ovmf; `zypper`:
  qemu-x86 + qemu-tools + ovmf), prefixed with sudo on a terminal or pkexec without one. It then re-checks and
  reports plain text. In `--json` mode installer output is captured so the JSON answer stays valid. Doctor
  fix steps now point to `pocketdroid install-qemu`.
- **Consequences:** the default download URLs need GitHub release assets with these exact names; no release
  is published yet. The Windows `.exe` is unsigned (D-021). Shortcut creation, the real PATH change and a
  real system QEMU install were not run with admin rights in the tests; dry-run, fake-sudo and installer
  local-install tests cover the scripts.

## D-032 — Reusable clean "ready" image (2026-12-19, Phase 4, user idea from the brainstorm)
After the automatic setup of an instance succeeds, Pocketdroid saves a copy of its clean disks (`system.qcow2`,
`userdata.qcow2`, `efi_vars.fd`) plus `ready.json` under
`cache/images/<version>/<arch>/base/ready/<key>/`. The key is a SHA-256 over the base image checksum, version,
architecture, screen width/height/DPI, language, theme, time zone and storage size (CPU count and memory do
not change the disks, so they may differ). `create` with a matching key copies the ready image, sets
`pre_setup_done = true` and skips the slow first boot and the automatic setup. A changed base image or any
changed setting misses the cache and runs normal creation plus setup once. Saving is best effort: a failure
never fails the setup. `--no-setup` instances and failed setups do not create a ready image. The ready image
stays in the local image cache, is never uploaded, and holds only the result of the automatic setup (welcome
screen finished, USB debugging on, this PC's adb key allowed); it contains no user apps or data.

## D-033 — Android version range plan (2026-12-19, user question)
**User goal:** cover as many Android versions as possible in one manager, including CyanogenMod, with
version-appropriate GApps.
- Official LineageOS starts at **13.0 (Android 6.0.1, 2017)** after CyanogenMod 13; newest is **24.0 (Android
  17, 2026)**. jqssun QEMU builds today: LineageOS 23.2 (Android 16) and 24.0 (Android 17), x86_64/arm64.
- CyanogenMod exists from CM 3 (Android 1.5) to CM 14.1 (Android 7.1), for phones. Generic PC builds are
  Android-x86's **CM-x86 13.0 (Android 6.0.1)** and **CM-x86 14.1 (Android 7.1, r5 2021)** ISOs.
- Android-x86 generic images exist for **Android 9.0, 8.1, 7.1, 6.0, 5.1, 4.4**; very old archived builds
  exist for 4.0, 3.2, 2.2 and 1.6 but are not practical today (no modern services, old graphics).
- GApps: OpenGApps covers Android 4.4–11; newer versions use MindTheGapps/BiTGApps/NikGapps. Android 1.x–2.x
  has no usable Play Store.
**Decision:** the realistic target list is **Android 4.4–17**: LineageOS/CM for 6.0+, Android-x86 stock or CM
for 4.4–9.0. Old images need non-virtio graphics, their own GApps choice and the manual setup fallback; they
are added later as tested catalog entries with their own notes, not in Phase 4.

**Status (2026-12-20):** old Android-x86 / CM-x86 entries are implemented in D-035; Android 10–15 images will be built by us from LineageOS virtio QEMU sources before 1.0 (D-040).

## D-034 — Screen shapes and device frame viewer (2026-12-19, user idea)
The user asked for different window sizes (desktop window, phone, tablet) and a phone/tablet border
around the screen like Android Studio.
- **Screen shape:** every instance stores `width`, `height` and `dpi` in `instance.toml`. Presets in
  `pocketdroid-core/src/display.rs`: `desktop` 1280×800 @ 240 dpi (default), `phone` 720×1560 @ 320 dpi,
  `tablet` 1200×1920 @ 240 dpi. CLI: `create ... --display phone|tablet|desktop` or a custom
  `WIDTHxHEIGHT@DPI`; GUI: **Screen shape** selector in the create wizard. The shape is part of the
  ready-image key (D-032), so a phone ready image is only reused for phone instances.
- **QEMU:** the default `virtio-gpu-pci` device gets `xres=W,yres=H` (and `virtio-gpu-gl-pci` in hardware
  mode). The guest Android reads that as its physical display size.
- **Automatic setup:** always runs at 1280×800 because the tested welcome-screen and Settings click
  positions are tied to that layout (`first_run_setup` starts the setup VM at 1280×800 and maps clicks
  with the same size). After the wizard and USB debugging are done, `apply_settings` sets the chosen
  shape with `adb shell wm size WxH` and `wm density DPI` (only when they differ from 1280×800 @ 240) and
  checks the reported values.
- **Framed mode:** `pocketdroid start <name> --framed` (also `restart --framed`; GUI: **Start with frame**)
  starts QEMU with no native window and `-vnc 127.0.0.1:<display>`. The display number is picked from
  1..=99 by binding localhost TCP port `5900 + n`; QEMU's VNC listens on 127.0.0.1 only, without a
  password. `runtime.json`, `status` and `--json` expose `vnc_port`. Normal **Start** keeps the native
  QEMU window (GTK on Windows, SDL on Linux) with the chosen screen shape.
- **GUI viewer:** the Flutter app draws a phone/tablet/desktop bezel (rounded body, side buttons, speaker,
  punch-hole camera) around the live screen in a separate viewer page. It uses a small built-in RFB 3.8
  client (`gui/lib/vnc.dart`) with Raw pixels, DesktopSize (QEMU starts at 640×480/1024×768 during boot
  and switches to the Android shape), pointer/tap/drag/scroll and keyboard events. Closing the viewer
  keeps the VM running; the instance card then shows **Show screen**.
- **Security:** VNC binds only to 127.0.0.1, needs no password, and exists only while the framed QEMU
  process runs. The client refuses non-RFB data and unsupported encodings with plain messages.
- **Limits:** frame viewer was verified against real QEMU with a live VNC frame at 720×1560 and unit
  tests for pointer/key/DesktopSize; clicking inside the framed viewer in a real desktop GUI was not
  done yet. Keyboard sends ASCII and a few special keys. No screen rotation or custom bezel styles.

## D-035 — Old Android images status and next slice (2026-12-19)
The user wants the range 4.4–17 plus experimental 1.6–4.0. This is **not implemented yet**; the catalog
still has LineageOS 23.2 and 24.0 only.
- No official QEMU-ready qcow2 exists for Android 4.4–9.0 or CyanogenMod/CM-x86. Those are ISOs
  (Android-x86 4.4-r5, 5.1, 6.0, 7.1, 8.1, 9.0; CM-x86 13.0/14.1; archived 1.6-r2, 2.2-r2, 3.2-RC2,
  4.0-RC2 on archive.org / fosshub, with SHA-256 lists on the old fosshub page). A third-party
  `giangnam0201/droidbox` release offers one `android-x86-7.1.qcow2` without a license; do not use it
  without a license check.
- Needed backend work for these entries: legacy BIOS boot (SeaBIOS, no OVMF), `-vga std` instead of
  virtio-gpu, IDE/SATA disks, an ISO plus writable data disk, a boot/install path (live or install to
  disk), manual setup fallback (no automatic welcome-screen automation), and version-specific GApps
  notes. Very old 1.6–4.0 builds are experimental and may not boot or run modern tools reliably.
- Next slice: add a catalog entry and checksum for one Android-x86 ISO, build the legacy boot path, test
  on DELL KVM, then expand the list with the same pattern; record which ones boot.

### Implemented (2026-12-19)
- **Catalog:** LineageOS 24.0/23.2 (recommended, UEFI qcow2 zip) plus old ISO entries: Android-x86 4.4-r5
  (32-bit), 5.1-rc1 (32-bit), 6.0-r3, 7.1-r5, 8.1-r6, 9.0-r2 (64-bit), CM-x86 14.1-r5 (Android 7.1), and
  experimental Android-x86 4.3-20130725, 4.0-RC2 (eeepc), 3.2-RC2 (eeepc), 2.2-r2 (eeepc), 1.6-r2. Every ISO
  has an archive.org or SourceForge URL, byte size and pinned SHA-256. Android-x86 4.4/5.1/7.1/8.1/9.0 use
  SourceForge downloads; 6.0, CM-x86 14.1 and the experimental ISOs use archive.org. CM-x86 13.0 is not listed
  because upstream publishes only SHA-1 for it. Android 10–15 have no prebuilt QEMU image, so the old-image
  range stops at Android 9.0 and the UEFI LineageOS entries are 16 and 17 today.
- **Legacy boot:** new `ImageKind::LegacyIso` and `media = "iso"` in `instance.toml`. Legacy instances use
  `-machine pc` (SeaBIOS, no OVMF), `-vga std`, IDE disk `userdata.qcow2`, IDE CD-ROM with the ISO,
  `-boot order=d`, e1000 NIC, USB tablet and USB keyboard. Screen text says `old image default (800x600 VGA)`.
- **ISO cache:** `create --version <old id>` downloads the ISO once into `cache/images/<version>/<arch>/`,
  verifies size and SHA-256 (marker `verified`), then creates the install disk.
- **Automatic install (`legacy.rs`):** QMP `send-key` drives the Android-x86 installer: boot menu hotkey
  `i`, Create/Modify partitions, MBR, cfdisk new primary + bootable + write, first real filesystem (ext3 on
  4.4, ext4 on 9.0), format confirm, GRUB yes, EFI GRUB skip, read-write yes; it waits for the
  "Congratulations" dialog and a static disk. If the screens do not match, `create` reports the manual steps
  and leaves the instance uninstalled; manual install in a window still works.
- **Installed state:** an `installed` marker plus an MBR probe (`qemu-img dd` of the first sector, boot flag
  and Linux partition check). `first_run_setup` / `setup` install on first use or report the installed state;
  `pre_setup_done` is set when installed. Old images have no welcome-screen automation.
- **CLI / GUI:** CLI instance JSON includes `media`, `versions` marks experimental entries and prints the
  Android version, `status` shows old-image Screen/Setup text. GUI: version label, Experimental chip,
  Installed/Not installed chip, `Install Android` button text, old-image screen text and version names for
  old ids.
- **Tests (2026-12-19):** Rust `cargo test --workspace` passed on jarvis and on DELL (17 core + 24 backend
  tests) and the release CLI built on DELL. On DELL KVM: `create OldKitKat --version android-x86-4.4`
  downloaded the 462,422,016-byte ISO from SourceForge, verified SHA-256 `d481150d…f7c1`, auto-installed to a
  ~1.16 GB disk; headless start booted Android 4.4.4 (`shell getprop ro.build.version.release` = `4.4.4`),
  framed start showed `Mode: frame window (screen stream)`, `setup` reported installed, `stop` worked.
  `create Pie7 --version android-x86-9.0` downloaded the 965,738,496-byte ISO, auto-installed to a ~1.3 GB
  disk and headless start from disk succeeded (adb was offline on first boot; no welcome screen setup yet).
  `create SevenOne --version android-x86-7.1` downloaded the 921,698,304-byte ISO from SourceForge,
  auto-installed to a ~1.33 GB disk and headless start from disk ran (adb was offline 45 s after first boot;
  welcome screen not finished). `clone` copied an ISO instance and `delete` removed it. Flutter
  `flutter analyze --no-pub` was clean and 20 tests passed (3 skipped) on DELL.
- **Review and completion (2026-12-19, later):** all 12 old catalog entries now auto-install on DELL KVM
  (Android-x86 1.6, 2.2, 3.2, 4.0, 4.3, 4.4, 5.1, 6.0, 7.1, 8.1, 9.0; CM-x86 14.1). The installer flow is
  selected by version (`Flow` in `legacy.rs`): old 1.6–4.3 have the Create/Modify entry selected first, no
  GPT/EFI question, Yes-by-default format and GRUB, and read-write default No on 2.2/3.2/4.0; 6.0 has the old
  partition list plus GPT, no EFI in SeaBIOS, and read-write default No; 4.4/5.1/8.1/9.0/CM use the newer
  partition list and questions. The GRUB wait ignores the 70-column formatting progress dialog
  (`question_dialog`). A failed install resets `userdata.qcow2`; installed detection requires GRUB boot code
  plus an ext superblock, not just a partition table. After an automatic install the installed disk is saved
  as a local prebuilt image (`prebuilt/<key>.qcow2`, keyed by ISO SHA-256/version/arch/storage in
  `ready_image.rs`); `setup` copies a matching prebuilt image and skips the installer. Generated prebuilt
  images for all 12 old catalog versions (Android-x86 1.6–9.0 and CM-x86 14.1) and verified a fresh
  Android-x86 4.3 instance copied it in under 1 s and reported installed. Headless boot checks: all ran
  from the installed disk; Android-x86 4.3 booted fully (`Android: 4.3`, `Booted: yes`), the others stayed
  `still starting` because adb is off until their manual welcome screen. GUI release on DELL (XWayland)
  showed Experimental, Not installed/Installed, Install Android and `Old image 800×600`; wizard/result/help
  wording updated, Experimental chip added to instance cards and 32-bit label for 4.4/5.1; Flutter analyze
  clean, 21 tests pass (3 skipped); Rust 27 backend + 17 core tests pass (new WHPX CPU-model test included).
- **Limits:** all old versions install automatically on Linux KVM; experimental 1.6–4.3 may still fail to
  finish boot or run modern apps, and welcome screens were not finished (adb stays offline). Prebuilt old
  images are local cache files, not hosted release assets yet.
  Old images use 800×600, have no Google apps and no automatic setup. Windows legacy boot/installer timing
  is covered by D-036; macOS is untested.

## D-036 — Legacy BIOS images on Windows WHPX use a host-matched CPU model (2026-12-19, updated 2026-12-22)
**Test finding.** On the ROG (Windows 11, QEMU 11.1.0, WHPX) the old Android-x86 installer kernel stopped
with `WHPX: Unexpected VP exit code 4` after the install menu when the legacy QEMU args used `-cpu host`
(and with `-cpu max`). QMP tests showed `-cpu qemu64`, `-cpu Westmere` and `-cpu Nehalem` stay up after the
install-menu key; the QEMU WHPX issue reports (#1043, #858) describe the same crash with `-cpu host`/`max`
and CPU-model workarounds.
- **Decision:** `build_legacy_args` keeps `-cpu max` for TCG and `-cpu host` for KVM/HVF, and uses
  `-cpu Westmere` when `accel = whpx`. Android-x86 4.4 and 1.6 automatic installs, a 4.4 prebuilt copy and a
  4.4 headless start then passed on the ROG. Modern UEFI args still use `-cpu host` (the ROG LineageOS WHPX
  tests pass with it).
- **Consequences:** old BIOS images work on Windows WHPX. Westmere lacks only very new CPU features these
  images do not use, and QEMU may print a harmless `arat` feature warning. macOS legacy timing is untested.
- **Update (2026-12-22, LineageOS TV):** On the AMD Ryzen ROG, `-cpu Westmere` lets the TV kernel boot but
  32-bit user processes crash with SIGSEGV (`boringssl_self_test32` → `reboot,boringssl-self-check-failed`;
  `zygote_secondary` crash loop). `-cpu EPYC` under WHPX fixes the 32-bit processes, and the installed
  LineageOS TV 21.0 disk boots to the Android TV setup screen (`Searching for accessories...`).
  `build_legacy_args` now uses `-cpu EPYC` when `PROCESSOR_IDENTIFIER` reports an AMD host
  (`AuthenticAMD`/`AMD64`) and keeps `-cpu Westmere` otherwise. TCG still uses `-cpu max`.

## D-037 — Keep the repository private; first public release is 1.0 (2026-12-19)
**User instruction.** Do not make Pocketdroid public yet. When the project is finished, publish the first
release as **1.0**.
- **Decision:** `GoboVR/pocketdroid` was changed from public to private on 2026-12-19. Development continues
  locally; commits are not pushed for now. The release version is set to 1.0.0 (CLI, GUI package version and
  installer defaults) at release time, and the GitHub release is named 1.0. The earlier `v0.1.0` release is
  hidden by the private repository and must be removed or replaced before 1.0 is published.
- **Consequences:** existing public links and release asset URLs stop working while the repo is private.
  The user decides when the repo becomes public again.
- **Update (2026-12-23):** by user instruction, `main` was pushed, release `v0.1.0` and its tag were
  deleted, the repo was made public, and release `v1.0.0` was published with the built Linux/Windows
  assets and the bundled signed Link APK.

## D-038 — Apps page uses adb and lists user apps by package name (2026-12-19, Phase 6 start)
**Start of the next GUI features.** The GUI gets an Apps page and the CLI gets matching commands.
- **CLI:** `pocketdroid apps <instance>` runs `adb shell pm list packages -3` and lists user apps as package
  names (sorted, validated). `pocketdroid launch <instance> <package>` opens the app with
  `adb shell monkey -p <package> -c android.intent.category.LAUNCHER 1` and checks `Events injected`.
  `pocketdroid uninstall <instance> <package>` asks first (or needs `--yes`/`--json --yes`) and runs
  `adb uninstall`. Package names must be valid Android package names, so no shell text reaches adb.
- **GUI:** new **Apps** section in the navigation rail/bar. Choose an Android from a dropdown (default: first
  running instance), see its user apps, **Open** an app, **Install APK** by typing the full path to an `.apk`
  on this PC, or **Uninstall** an app after a confirm dialog (removes app data). Stopped or paused instances
  show a plain message instead of the list. No app labels or icons yet: Android stores those in each app and
  reading them needs extra adb calls; package names are shown first so nothing is guessed.
- **Tests:** core unit test for package-list parsing and package-name validation; GUI service and widget tests
  for the Apps page added. `cargo test --workspace` passed on jarvis (27 backend + 18 core). Flutter
  `analyze --no-pub` was clean and `test --no-pub` passed 24 tests (3 skipped) on the laptop. The Apps page
  was not clicked through in a real desktop window yet.
- **Consequences:** the Apps page needs a running instance with adb working; old images without USB debugging
  show the adb setup hint. Installing an APK still uses a typed path until a file picker is added.

## D-039 — Add-ons page with manual steps; SuperSU for older Android versions (2026-12-20)
**User instructions.** (1) Add an Add-ons page for GApps, microG and Magisk: show the state for an instance
and add confirmed install and remove steps, test it in the real GUI on DELL, and commit locally when it
passes. (2) Add SuperSU as a root add-on with the official ZIP download
(`https://supersuroot.org/downloads/SuperSU-v2.82-201705271822.zip`); it is sideloaded in recovery. Magisk
needs Android 7.0 or newer, so SuperSU covers older versions. When both are supported, SuperSU must warn
that it is not recommended because Magisk is still maintained. When an add-on does not support the Android
version, gray it out at the bottom under **Unsupported on this Android Version**. (3) The GApps name must
show the GApps build in parentheses, for example `GApps (OpenGApps)`.
- **CLI:** `pocketdroid addons <instance>` reads package lists, `magisk -v`, and the Android SDK/release
  through adb (with the catalog mapping as fallback) and reports `supported` and `support_note` in JSON.
  `pocketdroid addon <instance> <gapps|microg|magisk|supersu> install|remove` asks first (or `--yes`),
  prints/copies the steps, and never changes Android. State detection: GApps if system
  `com.google.android.gms` or `com.android.vending`; microG if `com.google.android.gms` is a user package
  and GApps is absent; Magisk if `com.topjohnwu.magisk` or `magisk -v` contains `:MAGISK` (not the
  `not found` error text); SuperSU if `eu.chainfire.supersu`.
- **GUI:** new **Add-ons** section with the same child-panel pattern as the Apps page. Shows state chips and
  Install steps / Remove steps buttons; a confirm dialog shows the warning and numbered steps with Cancel and
  Copy steps (copies to the clipboard). Stopped/paused instances show a plain message. Supported add-ons are
  shown first; unsupported ones are grayed out (55% opacity, disabled buttons, reason note) in a section
  titled **Unsupported on this Android Version** at the bottom.
- **Compatibility (fixed in code):** GApps is creation-only (D-020) and named `GApps (OpenGApps)` on Android
  4.4–11 (SDK 19–30) and `GApps (MindTheGapps)` on Android 16–17 (SDK 36–37, community x86_64 build); it is
  unsupported elsewhere. microG is creation-only and supported on SDK 19+ (Android 4.4+, current GmsCore
  minSdk 19). Magisk is supported on SDK 24+ (Android 7.0+). SuperSU v2.82 is supported on SDK 9–25
  (Android 2.3–7.1); its steps give the official ZIP URL and `adb sideload` in a custom recovery. This
  extends D-016: Magisk stays the recommended root option; SuperSU is the legacy option for older Android.
- **SuperSU warning:** on Android 7.0–7.1 (SDK 24–25) both root options are supported, so the SuperSU warning
  adds: "Not recommended for this Android version: Magisk is still maintained and supports it." On Android
  4.4–6.0 the warning does not include that sentence. Android 8.1+ moves SuperSU to the unsupported section.
- **Tests:** core add-on tests (27 backend + 26 core Rust tests passed on jarvis/DELL, including compatibility
  ranges, SuperSU detection and warning). Flutter `analyze --no-pub` was clean and `test --no-pub` passed 28
  tests (3 skipped) on the DELL. The real DELL Linux release GUI test used the Android-x86 4.4.4 prebuilt
  image (built-in GApps): it showed `GApps (OpenGApps)` installed, microG not installed, SuperSU supported at
  the top, and Magisk grayed out under **Unsupported on this Android Version** with the Android 7.0 note. The
  SuperSU install dialog showed the download URL and sideload steps; Copy steps put the steps on the KDE
  clipboard. After Stop and refresh, the page showed the stopped message and disabled Refresh. The both-
  supported warning on Android 7.0/7.1 was covered by unit/widget tests, not the real GUI.
- **Consequences:** add-ons need a running instance with adb; the page only shows states and manual steps in
  this version. SuperSU install needs a custom recovery that Pocketdroid does not provide yet. Compatibility
  ranges and builds are constants in `pocketdroid-core/src/addons.rs`; update them when a catalog version or
  GApps build changes. The old 4.4 image had GApps already installed; no add-on was installed or removed.

## D-040 — 1.0 scope includes companion app, Android 10–15 images and macOS bundling; build own LineageOS QEMU images (2026-12-20)
**User instructions.** Do all remaining items before 1.0 releases: the companion app (Pocketdroid Link),
Android 10–15 images, the macOS QEMU bundling decision, and the current Phase 6 work. For Android 10–15,
make our own images like `jqssun/android-lineage-qemu` and the LineageOS libvirt-QEMU guide; the user noted
a LineageOS 22 (Android 15) build exists on jqssun.
- **Findings:** jqssun's main releases today build only LineageOS 24.0 and 23.2 (x86_64 + arm64only). Its old
  `v2025.10.11` release has LineageOS 22.2 (Android 15) but only `virtio_arm64only` (no x86_64); the older
  `jqssun/android-ci` lineage-22.2 release is also arm64only and includes GMS and Magisk, so it is not a
  suitable source. The LineageOS wiki lists `virtio_x86_64` and `virtio_arm64only` targets and currently
  supported branches 21.0 (Android 14) and 22.0/22.1/22.2 (Android 15); `device/virt/virtio-common` also has
  branches for lineage-20 (Android 13), 21 (Android 14), 22.x (Android 15), 23.x and 24.0. No virtio branch
  exists for lineage-17.1/18.1/19.1 (Android 10–12), so those need a backport/custom bring-up or another source.
- **Build needs:** the LineageOS guide requires 32 GB RAM and 300 GB storage for `lineage-18.1`+, and 64 GB
  RAM and 400 GB storage for `lineage-21`+; x86_64 targets need a CPU with SSE 4.2 (and AVX for LineageOS
  22.1 and earlier). The DELL laptop has 15 GiB RAM and about 22 GiB free, so it cannot build these images.
  Parent's PC GALLAGHER (checked 2026-12-20): Zorin OS 18.2, x86_64, Intel i7-7700T (4 cores/8 threads,
  SSE 4.2 + AVX), 11 GiB RAM (7.6 GiB free), 2 GiB swap, 487 GiB free disk. The user asked to delete the VMs
  and GogglesOS folders (2026-12-20); they are now gone. The RAM is far below 64 GB (and 32 GB). A low-RAM
  build with a larger swap file and low parallelism may work for lineage-20/22, but it will be slow and may
  fail; try only with user approval.
- **LineageOS 20 low-RAM test plan (approved 2026-12-20):** build `lineage-20.0` for `virtio_x86_64` (`user`)
  on GALLAGHER. Add a 24 GiB swap file `/home/user/swap-lineage20` (total swap 26 GiB with the existing
  2 GiB), install the LineageOS build packages plus `libtinfo5`/`libncurses5` from Ubuntu 23.04 `.deb`
  files, shallow-sync the source into `/home/user/android/lineage`, and build with `AB_OTA_UPDATER=false`,
  `breakfast virtio_x86_64 user`, and `m -j2 otapackage`. No ccache, no arm64, and no jqssun 24.0 patches
  in the first test. Disk budget: source up to 120 GiB, `out/` up to 150 GiB, swap 24 GiB; stop below 50 GiB
  free. Run in `tmux` and log to `build.log`; save the output images and SHA-256, then test on DELL KVM.
- **GitHub Actions (checked 2026-12-20):** standard GitHub-hosted runners cannot build these images: a private
  repo gets 2 vCPU, 8 GB RAM and 14 GB SSD (a public repo gets 4 vCPU, 16 GB RAM and 14 GB SSD). jqssun's
  workflow uses a `self-hosted` runner for its builds. GitHub-hosted larger runners have a 16-vCPU Linux size
  with 64 GB RAM and 600 GB SSD ($0.042/min, about $2.52/hour), but they need a GitHub Team or Enterprise
  Cloud organization and are billed even for public repos. User constraint (2026-12-20): no spending, so no
  paid larger runners or paid cloud servers. Self-hosted runners are free on GitHub, so use only owned or
  family hardware. All current hardware is weak; the parent's PC has 11 GiB RAM and 385 GiB free disk, so a
  low-RAM test build is the only free option, with user approval.
- **Plan:** build LineageOS 22.2 (Android 15) and 21 (Android 14) x86_64 + arm64only first from the LineageOS
  guide and jqssun's GPL-3.0 build scripts/patches; then LineageOS 20 (Android 13). Research Android 10–12
  (lineage-17.1/18.1/19.1) separately because there is no current virtio device branch. Pin every built image's
  SHA-256 and exact size in the catalog, keep source/license/patch notes, test on DELL KVM and ROG WHPX, and
  host the images for download (not inside the installer). Builds need a bigger Linux machine or cloud runner.
- **Consequences:** 1.0 waits for the companion app, Android 10–15 images, macOS build/test and QEMU bundling
  choice, GPU acceleration and the remaining Phase 6 work. Android 10–12 are not guaranteed until a working
  bring-up path is found.

## D-041 — Desktop tray, notifications and the small Link v1 protocol (2026-12-20)
**User instruction.** Implement the tray and desktop notifications now, and tighten `docs/LINK_PROTOCOL.md`
to a small v1 while the LineageOS 20 source sync runs on GALLAGHER.
- **Tray and window:** a tray icon with **Show Pocketdroid** and **Quit Pocketdroid** actions. Closing the
  main window hides it to the tray and sends a one-time "still running" notification instead of quitting.
  Showing restores and focuses the window. There is no separate quit-on-close setting yet.
- **Notifications:** **Android started** and **Android stopped** are sent when the GUI starts or stops an
  instance. Notifications are best-effort: init or show errors are logged and do not stop the GUI.
- **Implementation:** `gui/lib/desktop.dart` keeps the platform plugins behind `DesktopBackend`, so widget
  and unit tests use a fake backend without native plugins. `NativeDesktopBackend` uses `tray_manager`
  0.9.2, `window_manager` 0.7.2 and `flutter_local_notifications` 23.x, matching D-011.
- **Link v1:** Android local socket through an adb forward (first drafted on loopback TCP, changed to
  `localabstract:pocketdroid_link` after the live test; see D-042), per-instance 32-byte secret,
  mutual HMAC-SHA256 authentication, JSON lines, and only `status`, `notifications.list` and
  `apps.foreground`. Clipboard was removed in the fresh-eyes review (Android 10+ limits clipboard access
  to the focused app or keyboard). See D-042 for the final v1 protocol and companion app.
- **Tests:** `flutter analyze --no-pub` clean and `flutter test --no-pub` passed 33 tests with 3 skipped on
  the DELL. Its Linux release build finished, and after the DELL came back online the release app started
  on KDE Wayland and registered a tray item (`StatusNotifierWatcher`). A later real-GUI check on the DELL
  (2026-12-20) passed close-to-tray hide (one-time notice), tray Show and Quit, and the start/stop
  notification calls. A follow-up briefly turned KDE Do Not Disturb off: both start/stop popups showed on
  screen; DND was turned back on and its original config restored (see `docs/STATUS.md`). Windows and
  macOS were not tested.

## D-042 — Link v1 final shape and the Pocketdroid Link companion app (2026-12-20)
**Fresh-eyes review result.** The earlier Link v1 draft had clipboard operations and one-way authentication.
The final v1 (`docs/LINK_PROTOCOL.md`) keeps only data that adb cannot read well:
- **Transport and auth:** Android abstract local socket `pocketdroid_link` (`LocalServerSocket`) reached
  with `adb forward tcp:0 localabstract:pocketdroid_link`. The first draft used TCP on `127.0.0.1:47321`,
  but the live test showed that Android refuses `ServerSocket` without the `INTERNET` permission, even
  for loopback; the local socket keeps the companion app free of the `INTERNET` permission and has no
  network listener. A per-instance 32-byte secret lives in `instance.toml` and in the app's scoped file
  `/sdcard/Android/data/org.pocketdroid.link/files/link_secret`. The host pushes the file from a 0600
  host temp file to `link_secret.new`, sets 0644 on the device, then renames it to `link_secret` (a
  failed chmod or rename stops the install with a plain error). The live test showed that shared storage
  shows the file as owned by `shell`, so mode 0600 blocked the app from reading it. The connection uses
  mutual HMAC-SHA256:
  the app sends a random 32-byte nonce, the host signs `host:` + nonce, the app verifies and signs
  `app:` + nonce, and the host verifies. Both sides compare in constant time. The secret is never sent on
  the socket.
- **Operations:** `status`, `notifications.list` (limit 1..100, active only, newest first) and
  `apps.foreground` (last `ACTIVITY_RESUMED` in 10 minutes). Dismiss, launch, file transfer, streaming,
  clipboard and per-app windows are not in v1.
- **Errors:** `bad_request`, `unsupported`, `no_permission` and `auth`. A malformed request returns
  `bad_request`; when no valid request id is available, the response `id` is `null`. Three malformed lines
  close the connection. A timeout is 5 seconds on the host.
- **Companion app (`companion/`):** Kotlin, package `org.pocketdroid.link`, version 1.0.0, min Android 10
  (API 29), target 35. No `INTERNET` permission, no telemetry, no stored history, no root. `LinkService` is a
  foreground service that opens the local socket only after a valid secret file exists; it reads the
  secret on each connection and closes idle connections after 15 seconds. `LinkNotificationListener`
  reads active notifications only. `MainActivity`
  shows the Notification access and Usage access states and opens the Android settings pages. Secret format
  is 64 lowercase hex characters on both sides.
- **Host (`crates/pocketdroid-link-protocol`, CLI `pocketdroid link`):** `install` installs the APK, writes
  the secret through a 0600 temporary file with `adb push` to `link_secret.new`, chmods 0644 and renames
  it to `link_secret` (never on a shell command line), saves `link_secret` and starts the app. If
  authentication fails, `status`/`notifications`/`foreground` rotate the secret, restart the app and retry
  once. Transient local connection errors (for example right after `install` while the app starts) are
  retried for up to 2.5 seconds before the CLI reports `link_unavailable`. `notifications` maps a missing listener permission to
  `link_no_permission` with a clear fix step.
- **Builds:** Kotlin APKs built on the DELL (`~/tmp/pd-link/`, debug and unsigned release); host unit tests
  cover HMAC fixed vectors, framing limits, handshake, typed results, remote errors, bad MAC and timeouts.

## D-043 — Per-app windows use scrcpy virtual displays from the host (2026-12-20)
**Goal.** Open one Android app in its own desktop window next to the main VM window.
- **Decision:** run the host's `scrcpy` (3 or newer, found through `POCKETDROID_SCRCPY`, next to
  `pocketdroid` or on `PATH`) with `-s <serial> --no-audio --window-title=<package> on <name>`. On Android 13+
  (SDK 33+) it adds `--new-display=WxH/DPI --start-app=<package> --no-vd-system-decorations`, so scrcpy
  creates a virtual display at the instance's screen size and starts the app there. On older Android it
  launches the app with `monkey` and scrcpy mirrors the main display (Android 12 and older have no virtual
  display support). The scrcpy process is detached: closing the window does not stop the VM.
- **Why scrcpy and not Link:** scrcpy owns the display, input and video path; Link v1 stays a small data
  protocol and does not stream video or inject input.
- **UI/CLI:** `pocketdroid app-window <instance> <package>` and an **Open in window** button per app on the
  GUI Apps page. Errors are plain (`scrcpy_missing`, `invalid_package`, `adb_error`).
- **Checks:** unit tests in `crates/pocketdroid-core/src/scrcpy.rs` cover argument building, validation,
  scrcpy discovery and detached spawn wiring; live check on the DELL is recorded in `docs/STATUS.md`.

## D-044 — Link release APK signing (2026-12-20)
**Goal.** Ship an installable, update-compatible `org.pocketdroid.link` release APK for 1.0.
- **Decision:** `companion/app/build.gradle.kts` signs the release build when `companion/keystore.properties`
  exists (keys `storeFile`, `storePassword`, `keyAlias`, `keyPassword`; `storeFile` is relative to
  `companion/`). Without it the release build stays unsigned. `keystore.properties`, `*.jks` and `*.keystore`
  are ignored by both the root `.gitignore` and `companion/.gitignore`; secrets are never committed.
- **Key:** a 4096-bit RSA key (alias `pocketdroid-link`, valid until 2054) is stored on jarvis at
  `~/.config/pocketdroid/link-release.jks` with its random password in
  `~/.config/pocketdroid/keystore.properties` (folder 0700, files 0600). The user must back it up: updates
  must use the same key. Certificate SHA-256: `3000418d667853ebe747dd2190d57dcb98d78f915cd3d5f25b8834dab8dfbe06`.
- **Build:** the signed APK was built on the DELL with JDK 17 (`~/.gradle/jdks/eclipse_adoptium-17-amd64-linux.2`)
  and SDK 35, verified by `apksigner` (APK Signature Scheme v2; v1/v3 false), and copied to
  `dist/pocketdroid-link-1.0.0-release.apk` (ignored by git). File SHA-256:
  `bba37261d77804c860a68b2971bcd14427ca0dc5535fcdadefa91fc091b45352`. The keystore copy and build folder on
  the DELL were deleted after the build.
- **Live check (fresh eyes, 2026-12-20):** on DELL with a fresh LineageOS 24.0 VM (KVM, Android 17, API 37)
  the signed release APK installed and started Link (`link install` ok); a second `link install` (same-key
  reinstall) also returned ok. `link status` reported app `1.0.0`, protocol 1, Android 17, and
  `notificationAccess`/`usageAccess` true after the adb grants. `link notifications --limit 5` listed
  Link's "Pocketdroid Link is ready" and a system notification; `link foreground` returned
  `org.pocketdroid.link`. The test instance was stopped and deleted and temp files were removed on DELL
  and jarvis. Android 10–12 release behavior remains unit-tested only.

## D-045 — 1.0 release prep: version 1.0.0 and signed Link APK in app bundles (2026-12-20)
**Goal.** Prepare the 1.0 release locally without pushing or publishing (D-037).
- **Version:** the Rust workspace (`Cargo.toml`, `Cargo.lock`), Flutter GUI (`gui/pubspec.yaml` `1.0.0+1`,
  widget test fixture) and Inno Setup `MyAppVersion` are now `1.0.0`. Nothing is committed, pushed or
  published yet. The built Linux/Windows release bundles are not rebuilt yet.
- **Link APK bundling:** both `installers/linux/build-bundle.sh` and `installers/windows/build-bundle.ps1`
  now require the signed Link APK (default `dist/pocketdroid-link-1.0.0-release.apk`; override with
  `--link-apk` / `-LinkApk`, or env `POCKETDROID_LINK_APK`) and copy it into the app folder as
  `pocketdroid-link.apk` beside `pocketdroid` / `pocketdroid.exe`. The CLI already searches beside itself
  for `pocketdroid-link.apk` (`find_link_apk`), so `link install` and the GUI Link card use the bundled APK
  without `--apk` or an env var. The Linux tar, Windows ZIP, `dist/windows/app` and `Pocketdroid-Setup.exe`
  (which copies `app\*`) all contain it. The signed APK is not committed; release builds supply and verify
  it (D-044).
- **Checks (fake GUI bundles, no real release build yet):** `cargo check --workspace` passed; CLI
  `--version` printed `pocketdroid 1.0.0`; `bash -n` passed; Linux bundle on DELL and Windows bundle on ROG
  each included `pocketdroid-link.apk` with SHA-256 `bba37261…45352`; a missing APK made both scripts stop
  with a clear message. Temp test folders were removed on DELL and ROG.
- **Still to do before 1.0 (only on explicit user ask for push/publish):** wait for the GALLAGHER
  LineageOS 20 build and Android 10–15 image work (D-040), build real Linux/Windows GUI release bundles +
  Inno Setup, test the installed app and bundled Link, remove or replace the hidden `v0.1.0` release, make
  the repo public and publish release 1.0.

## D-046 — Bliss OS 14/15/16 on the legacy BIOS path (2026-12-21)
**Goal.** Cover Android 11–13 with prebuilt images on the legacy BIOS + ISO path before building Android 10/14/15.
- **Catalog:** three new `ImageKind::LegacyIso` entries: `bliss-16` (Bliss OS 16.9.7, Android 13), `bliss-15`
  (15.9.2, Android 12L) and `bliss-14` (14.10.3, Android 11), x86_64 FOSS Generic ISOs from SourceForge
  (`blissos-x86`), each with URL, size and SHA-256. Family `Bliss OS`, license `GPL-3.0` (the FOSS images
  include Apache-2.0 parts; the licensing page restricts the GApps/native-bridge builds).
- **Graphics (`qemu.rs`):** legacy Bliss args keep `-vga std` for SeaBIOS, GRUB and the text installer and add
  `-device virtio-gpu-pci,id=gpu0,xres=W,yres=H` for Android. With `-vga std` only, Android does not finish
  booting. In framed mode the `-vnc` option gets `,display=gpu0` so the frame viewer shows Android instead of
  the black std VGA console. Old Android-x86/CM-x86 arguments are unchanged.
- **Installer (`legacy.rs`):** `Flow` has a Bliss variant chosen by the `bliss-` version prefix: boot menu
  Down×3 + Enter (no `^I` hotkey), hotkey `c` for Create/Modify partitions, gdisk No, cfdisk label `dos`,
  dismiss the "Please Wait - Restarting the installer" dialog, wait for the Choose Partition list and the
  Choose filesystem screen before sending keys, drive-name dialog on all three versions (default `BlissOS`
  on 14, `BlissOS_` on 15/16; Enter skips), format confirm No -> Yes, OTA No, GRUB2 Yes. Bliss dialogs are detected with a separate check because the OTA
  dialog has text on the middle row. QMP screenshots read both the std VGA screen and `gpu0` and use the one
  with more light, because the default screendump is black while Android draws on `gpu0`.
- **UI/CLI:** Bliss version names (`Bliss OS 16`), `Bliss OS 1280×800` card text, boot-menu name `BlissOS`
  in manual-install messages, help text, and `Screen: 1280x800 at 240 dpi (virtio GPU)` in status.
- **Tests:** see `docs/STATUS.md` (DELL KVM, 2026-12-21).

## D-047 — Lower the 1.0 scope: no macOS, no bundled QEMU, look for Android 10/14–15 images (2026-12-21)
**User decisions on the open 1.0 items.** These change the 1.0 scope in D-040. They do not block the 1.0
release.
- **macOS:** not needed and probably never made. The README says macOS is not supported and no macOS build
  is planned. The macOS folder stays in the repo, and the README tells people that if they have a Mac, they
  can work on macOS and send changes. No macOS release asset is planned.
- **QEMU bundling:** no. Pocketdroid does not bundle QEMU; users install it with `pocketdroid install-qemu`
  (winget, Homebrew, or their Linux package manager). This keeps the release small and avoids shipping and
  updating QEMU. The README says this.
- **Android 10 and 14–15 images:** wait, and look for working images. No usable prebuilt image or free build
  machine exists. The README asks people who have a working image to contact `GoboWasTaken` on Discord.
  1.0 already covers Android 17/16 (LineageOS 24.0/23.2), Android 11–13 (Bliss OS 14–16) and old Android
  versions (Android-x86 1.6–9.0, CM-x86 14.1). The LineageOS 20 (Android 13) build stays as a test result and
  is not in the catalog.
- **Consequences:** the remaining 1.0 work is push, remove or replace the hidden `v0.1.0` release, make
  the repo public and publish release 1.0 with the built Linux and Windows assets, only on explicit user ask.
  macOS, QEMU bundling and Android 10/14–15 images can wait for after 1.0.

## D-048 — Add LineageOS TV 21.0 (Android 14) as a manual-install ISO (2026-12-22)
**User asked to add TV images, with the note that not every Android version needs one.**
- **Image:** LineageOS TV x86 21.0, `lineage-21.0-20260331-UNOFFICIAL-x86_64_tv-signed.iso` (Android 14,
  x86_64, 2,630,580,224 bytes, SHA-256 `29c44bb7bb0cb6531a11e3778377c985c4c96b881b2666fba3901e4c21d67bc2`)
  from `https://sourceforge.net/projects/lineageos-tv-x86/`. Only Android 14 is published there, so the
  catalog has one TV entry (`lineage-tv-21.0`, family `LineageOS TV`). The AndroidTV-x86_64 (MRDTeam)
  images were not added: SourceForge labels that project as a 30-day trial with restrictions.
- **Boot and install:** the ISO uses legacy BIOS GRUB with `Try LineageOS 21.0` and `Install LineageOS 21.0`.
  `Install` boots a live desktop with an `Install BlissOS` icon, which opens the graphical Calamares
  installer (GRUB or None bootloader, Erase disk / Manual partitioning, data image, Summary, Install).
- **No automatic install:** the old text installer in `legacy.rs` does not match Calamares, so TV entries skip
  `auto_install_legacy`. `create` still downloads and checks the ISO; the message and CLI/GUI text tell the
  user to start it in a window and install by hand. The Calamares summary on the ROG (WHPX) showed an MSDOS
  (MBR) ext4 partition with the boot flag and GRUB on `/dev/sda`, which `legacy_installed` recognizes on the
  next start. The manual install was finished on the ROG, and the installed disk boots to the Android TV
  setup screen (`Searching for accessories...`) with `-cpu EPYC` on WHPX (D-036 update). With `-cpu Westmere`
  on the AMD host, 32-bit `boringssl_self_test32` crashed and rebooted before `on init`. No prebuilt image is
  saved for TV.
- **UI/CLI:** family name `LineageOS TV`, version name `LineageOS TV 21.0`, card text
  `LineageOS TV 1280×800`, boot-menu name `LineageOS TV` in manual-install messages, and updated help text.
- **Tests:** see `docs/STATUS.md`.
