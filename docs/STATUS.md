# Status

## Phase 0 — Research and architecture (done, 2026-12-16)
- Docs only: `docs/RESEARCH.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `README.md`, `LICENSE`,
  `THIRD_PARTY_LICENSES.md`.
- Chosen VM stack: **QEMU + LineageOS official `virtio_*` prebuilt images** (D-003).
- User changes after the Phase 0 report: KernelSU-Next dropped (D-016), Waydroid dropped (D-017), Linux GUI with
  a one-line installer (D-018), jqssun images confirmed (D-019), GApps/microG choices (D-020), unsigned Windows
  installer (D-021), GitHub repo created and pushed (D-022).

## Phase 1 — Rust core, CLI and Linux VM backend (done, 2026-12-17)
Built and pushed to `GoboVR/pocketdroid`:
- Workspace crates `pocketdroid-core`, `pocketdroid-backend-vm`, `pocketdroid-cli` (all GPL-3.0-or-later).
- Core: data folders and movable data dir, instance model, name rules, resumable downloads (`curl`, `.part`,
  progress + speed, SHA-256 + exact size, mirrors, repair), safe zip unpacking (zip-slip, symlink, size guards),
  adb/platform-tools discovery + verified on-demand download from Google's repository XML, adb calls with a
  timeout, process ownership checks (only ever stops Pocketdroid's own QEMU).
- VM backend: pinned LineageOS 24.0 / 23.2 catalog (x86_64 and arm64, SHA-256 + size), image download and unpack,
  per-instance qcow2 overlays (system + userdata) and UEFI vars, QEMU argument builder (q35, OVMF, virtio-blk,
  virtio-net with localhost-only hostfwd, virtio-gpu, QMP on localhost), start/stop/restart/pause/resume,
  status (running / paused / stopped), clone/rename/delete, doctor checks (QEMU + its device modules, OVMF, KVM,
  disk, writable folder, adb).
- CLI (`pocketdroid`): `list versions create start stop restart pause resume status delete clone rename shell adb
  install push pull screenshot logcat doctor info`, global `--json` and `--yes`, plain errors with "How to fix".
- CI (`.github/workflows/ci.yml`): `cargo test` (16 unit tests), release build and `--help` on ubuntu-latest and
  windows-latest pass. The macos-latest runner is slow to start on GitHub and was cancelled while queued, so
  macOS is not checked yet.

### End-to-end test on the DELL laptop (CachyOS, QEMU 11.1.4, KVM)
Tested the release binary with a fresh data folder and the whole cycle. All of these passed:
- `doctor`: fails with a clear fix when QEMU lacks the desktop modules (`qemu-base` on CachyOS); passes with the
  modules available (portable copy used for the test); `--json` output valid.
- `create` (LineageOS 24.0, x86_64, 4 cores, 4 GB): downloads 1.2 GB, checks SHA-256 + size, unpacks, makes the
  instance disks. `list` and `--json status` correct.
- `start --headless`: QEMU starts with KVM, boot to `sys.boot_completed=1` in about 4–5 minutes on first boot.
- First boot: status reports `setup_required`, adb is blocked by ADB Trade-In Mode (D-024). Finishing the Android
  welcome screen (driven with QMP screenshots and keyboard/mouse input in this test), then turning on Developer
  options > USB debugging and tapping Allow makes adb work as uid 2000.
- `status` shows Android 17, "Booted: yes"; `shell`, `adb`, `install` (F-Droid APK), `push`, `pull`,
  `screenshot` (PNG saved), `logcat` all work.
- `pause`: status shows `paused` in milliseconds and does not hang; `shell` on a paused instance returns a plain
  "paused, run resume" error; `resume` works.
- `stop`, `clone`, `rename`, `delete --yes`, `list` correct. After a fresh `start` on the same instance, Android
  booted straight to the home screen, adb worked again without the welcome screen or a new Allow prompt
  (settings and adb key persist), flags `device_provisioned=1`, `user_setup_complete=1`.
- Test instance stopped and deleted; test data folder removed.

### Found and fixed during the test
- Image cache marker was written as two lines but compared whole → `start` said "image not in the cache" after
  `create`. Fixed.
- Doctor's QEMU device check only looked at the exit code, which is 0 even for a missing device → now reads the
  output. Verified both ways on the DELL.
- `status` hung on a paused VM (frozen guest, adb never answers) → adb calls now have a timeout, paused state is
  read from QMP, status shows paused without touching adb.
- Unauthorized adb and the trade-in block now give separate plain messages (finish the welcome screen, then turn
  on USB debugging and tap Allow).

### Known limits after Phase 1
- Headless-only PCs (no desktop) need a UI automation step (or the planned pre-setup, D-026) to finish the
  Android welcome screen and the Allow prompt; a user with no screen cannot tap them.
- Stopping takes about 15 s when Android does not answer the ACPI power button (then QEMU quits).
- No window test on the DELL (only `--headless` was tested from SSH); SDL window path is untested.
- No ARM app translation (D-025). 32-bit ARM apps do not run on the x86_64 image. On ARM64 hosts (Apple Silicon,
  Windows on ARM) the arm64 image runs natively; not tested yet.
- macOS: CI runner queued/cancelled; no local test.
- No GUI, no Windows/ROG test, no installers, no GApps/microG/Magisk add-ons yet.

## Phase 2 — Windows / ROG backend (done, 2026-12-17)
Machine: ASUS ROG Ally (AMD Ryzen Z1, 11.7 GB RAM, 6 cores), Windows 11 IoT Enterprise LTSC 26100, admin user
`Gobo`. Reached over SSH (`rog`). QEMU 11.1.0 from `winget install SoftwareFreedomConservancy.QEMU`.

Windows work in this phase:
- QEMU, `qemu-img` and OVMF are found in `C:\Program Files\qemu` (and macOS app bundle paths) even when a new
  shell has no PATH entry.
- WHPX is checked by probing QEMU (a build can list WHPX while Windows has it off). If WHPX is not usable the
  backend falls back to TCG, `doctor` shows WARN with the exact steps, and `status` says `Speed: slow`. With
  WHPX on, `status` says `Speed: fast (WHPX)`.
- Disk free space is read with the Windows API; an early QEMU exit is caught and turned into a plain error
  (QEMU output goes to `logs/<id>-qemu.log`).
- Standard handles are cleared around process spawns (`spawn_isolated`), so neither QEMU nor the adb server
  inherits the caller's stdout pipe. Without this, `pocketdroid start ... | ...` waited until the VM stopped and
  `pocketdroid status | Out-String` hung when the adb server was started by that command (both found on the ROG
  and fixed).
- Windows Firewall shows a prompt for `adb.exe` the first time adb starts in a desktop session. This comes from
  Windows; Pocketdroid only uses adb on 127.0.0.1. Noted in the README.

With the user's OK, Windows Hypervisor Platform was enabled on the ROG (`dism /online /enable-feature
/featurename:HypervisorPlatform /all /norestart`) and the ROG was restarted. `doctor` then passed every check
(QEMU, OVMF, WHPX ready, disk, data folder, adb).

### End-to-end test on the ROG (WHPX, window and headless)
All of these passed with the release build (16 unit tests pass on Windows too):
- `create` (LineageOS 24.0, x86_64, 4 cores, 3 GB): image already in cache, `qemu-img` overlays and UEFI vars.
- `start --headless`: `runtime.json` records `accel: whpx`; Android boots to the welcome screen in about 2
  minutes. `status` shows `Speed: fast (WHPX)`, then `Android: 17`, `Booted: yes`.
- First run driven with QMP screenshots/taps (same flow as Phase 1): welcome screen, telemetry toggle OFF,
  no screen lock, theme, navigation, swipe up; then Settings > About phone > Build number x7 > Developer options
  > USB debugging, and Allow with "Always allow from this computer".
- adb tools download from Google worked on Windows (platform-tools r37.0.4, checksum checked). `adb devices`,
  `shell` (Android 17, `ro.lineage.version=24.0-20261129-jqssun-virtio_x86_64`, `ro.build.type=user`,
  uid 2000), `install F-Droid.apk`, `push`, `pull` (file content matched), `screenshot` (PNG saved), `logcat`
  all work. Piped forms (`pocketdroid status | Out-String`, piped `shell`) return in seconds.
- `pause`: status shows `paused`; `shell` while paused gives the plain "paused, run resume" error; `resume` works
  and shell works again.
- `stop`: clean stop, no QEMU left behind.
- Window mode (started in the ROG's desktop session): a QEMU window titled `QEMU (pocketdroid-<id>)` opens and
  shows the Android lock screen (desktop screenshot seen); `status` shows `Mode: window`.
- `--gpu hardware` (`virtio-gpu-gl-pci`, `-display sdl,gl=on`): QEMU starts but **crashes** a few seconds later
  with an access violation in the AMD OpenGL driver `atio6axx.dll` (Windows Application Error event 1000,
  0xc0000005). The default `auto` mode stays on software 2D graphics (D-028).
- Test instances and the `pd-e2e` data folder were deleted; the temporary scheduled tasks used to run window
  tests in the desktop session were removed.

### Known limits after Phase 2
- GPU hardware mode is experimental and crashes on this ROG's AMD OpenGL driver (D-028). Default `auto` uses
  software rendering inside Android.
- Window mode on Windows was verified in the desktop session; the SDL window opens at 1280x800 scaled by
  Windows DPI (it filled the 1536x864 screen).
- Headless PCs still need a way to finish the Android welcome screen and the USB debugging Allow prompt; the
  planned pre-setup (D-026) will remove that manual step.
- No ARM translator (D-025).
- macOS: CI runner queued/cancelled; no local test.
- No GUI, no installers, no GApps/microG/Magisk add-ons yet.

## Creation-time pre-setup (D-026) (done, 2026-12-17)

Work in this phase:
- `InstanceConfig` gains `theme` (`dark`/`light`), `timezone` (IANA name) and `pre_setup_done` (default true for
  older configs, false for new ones). `CreateRequest` gains `theme` and `timezone`; the core validates language,
  theme and time zone names.
- CLI: `create` prompts for language, theme and time zone when stdin is a terminal and not `--json`;
  `--language`, `--theme`, `--timezone` skip the prompts. Non-interactive defaults are `en-US`, `dark` and `UTC`
  (on Linux/macOS the default time zone is read from `TZ` or `/etc/localtime`). New `--no-setup` flag skips the
  automatic setup; new `setup <name>` command retries it on a stopped instance. `status` shows Language, Theme,
  Time zone and Setup; `start` shows the manual steps only while setup is not finished.
- VM backend: new `presetup.rs` (`classify` pixel probes for the 1280x800 LineageOS screens, QMP input through
  `UiDriver`, welcome wizard, Settings/USB debugging, adb Allow, `apply_settings`). `UiLayout` picks the
  LineageOS 24.0 wide layout or the 23.2 classic layout from `version_id`. `Qmp` gained
  `screendump_ppm`, absolute mouse move/click/drag/slow-drag, scroll and key send; mock tests cover the QMP
  message format and the setup state machine.
- `first_run_setup` starts the instance headless, drives the welcome wizard (LineageOS 24.0, English/dark),
  turns on USB debugging and allows the adb key, then applies the chosen language (`cmd locale
  set-device-locale`), time zone (`cmd alarm set-timezone`) and theme (`cmd uimode night yes|no`) with adb,
  checks each value plus `user_setup_complete=1` / `device_provisioned=1`, stops the instance and saves
  `pre_setup_done`.
- If a screen does not match, it stops the instance and returns `done=false` with a plain message (finish the
  welcome screen in a window, then `pocketdroid setup <name>`). `setup` on an instance that is already at the
  home or lock screen skips the welcome screen and continues with Settings, Allow and the saved options.
- Screen checks are pinned to the tested LineageOS 1280x800 layouts: 24.0 (`wide`, teal accent) and 23.2
  (`classic`, gold accent). Optional debug aids: `POCKETDROID_SETUP_DEBUG=1` logs the recognized screens;
  `POCKETDROID_SETUP_SHOTS=<dir>` saves each captured screen as a PPM file.
- Unit tests: 29 pass locally (`cargo test --workspace`: 12 core + 17 backend-vm).

### End-to-end test on the ROG (Windows 11, WHPX, QEMU 11.1.0, LineageOS 24.0 x86_64)
- `create --cpus 4 --ram 3072 --language de-DE --theme light --timezone Europe/Berlin SetupTest7`: the
  automatic setup finished inside the same `create` call (welcome wizard → Settings → Developer options → USB
  debugging → Allow → apply settings → stop). Output ended with `SetupTest7 is ready. USB debugging is on and
  this PC is allowed.`; `status` showed `Language: de-DE`, `Theme: light`, `Time zone: Europe/Berlin`,
  `Setup: done`, `State: stopped`.
- Started `SetupTest7` again (`--headless`): `getprop persist.sys.locale` and `cmd locale get-device-locale` =
  `de-DE`, `getprop persist.sys.timezone` = `Europe/Berlin`, `cmd uimode night` = `Night mode: no`,
  `user_setup_complete` = 1, `device_provisioned` = 1, and `pocketdroid shell SetupTest7 -- id` worked as
  `uid=2000(shell)` with no new Allow dialog. Stopped again.
- `create --no-setup` (defaults en-US / dark / UTC): printed that automatic setup was skipped; `status` showed
  `Setup: not finished`. `pocketdroid setup EmptyTest8` then ran the whole automatic setup and ended with
  `Setup: done`; a second `setup` said `already set up`. After a fresh start: `cmd locale get-device-locale` =
  `en-US`, `getprop persist.sys.timezone` = `UTC`, `cmd uimode night` = `Night mode: yes`,
  `user_setup_complete` = 1, `device_provisioned` = 1, `shell` worked as uid 2000.
- Retry on a finished instance (`SetupTest7` with `pre_setup_done` set back to false): `pocketdroid setup`
  saw the home/lock screen, skipped the welcome screen, found adb already allowed, applied de-DE / light /
  Europe/Berlin again with adb, stopped the instance and reported `SetupTest7 is ready. USB debugging is on and
  this PC is allowed.`; `status` then showed `Setup: done`. The first try at this failed because the app drawer
  in German sorts the Settings icon to a different position; this is why the adb-already-works fast path was
  added.
- The test instances and screen dumps were deleted afterwards.

### Re-test on the ROG after the review fixes (Windows 11, WHPX, LineageOS 24.0 x86_64)
- The current code (`8306d10` + `5d57154`) passed all 29 tests on the ROG and built the release binary.
- Fresh `create --version lineage-24.0 --cpus 4 --ram 3072 --language de-DE --theme light --timezone
  Europe/Berlin ROGSetup24` finished the automatic setup (`ROGSetup24 is ready. USB debugging is on and this PC
  is allowed.`), `status` showed `Setup: done`. After a fresh start the values were `de-DE`, `Europe/Berlin`,
  `Night mode: no`, flags 1/1 and `uid=2000(shell)`.
- Reused `setup` (`pre_setup_done=false`) found the display off, pressed the power key, reached Home, skipped the
  welcome screen, found adb already allowed, applied the settings and ended `ROGSetup24 is ready. USB debugging
  is on and this PC is allowed.`; `status` showed `Setup: done`. The instance, data folder and logs were deleted.

### End-to-end test on the DELL (Linux/KVM, QEMU, LineageOS 24.0 and 23.2 x86_64)
- Setup for the test: the laptop's QEMU lacks the desktop `virtio-gpu-pci` modules, so an extracted QEMU prefix
  was used without changing the system; KVM was on.
- LineageOS 24.0: `create --version lineage-24.0 --cpus 4 --ram 3072 --language de-DE --theme light
  --timezone Europe/Berlin` finished the whole automatic setup inside `create` (`DellAuto24b is ready. USB
  debugging is on and this PC is allowed.`), `status` showed `Setup: done`. After a fresh start:
  `cmd locale get-device-locale` and `getprop persist.sys.locale` = `de-DE`, `persist.sys.timezone` =
  `Europe/Berlin`, `cmd uimode night` = `Night mode: no`, `user_setup_complete=1`, `device_provisioned=1`,
  `id` = `uid=2000(shell)`. Stopped again.
- LineageOS 23.2: the same fresh `create` with `--version lineage-23.2` finished the whole automatic setup
  inside `create` (`DellAuto232 is ready. USB debugging is on and this PC is allowed.`), `status` showed
  `Setup: done`. Fresh start values were the same as 24.0 (`de-DE`, `Europe/Berlin`, `Night mode: no`, flags
  1/1, uid 2000). Stopped again.
- Reused 23.2 instance (`pre_setup_done=false`, stopped at the lock screen): `pocketdroid setup` detected the
  lock screen, swiped up, tapped Wait on the `System UI isn't responding` dialog, reached Home and finished
  with `DellReuse232 is ready. USB debugging is on and this PC is allowed.`
- After the review fixes, fresh `create` passed again for both 23.2 and 24.0. Reused 24.0 `setup` started with a
  blank (display-off) screen, pressed the power key after 10 s, reached Home and finished.

### Found and fixed during the test
- LineageOS 23.2 uses a centered classic wizard with gold accents and its own Settings layout. Added
  `UiLayout` (from `version_id`), `classify_classic`, classic wizard/Settings/Allow flows, gold ON-switch
  detection, and a rare `System UI isn't responding` dialog handler (tap Wait at `(470,437)`).
- The 23.2 kernel boot console is black and grey and looked like some wizard screens. Added `has_ui_colors` to
  reject greyscale frames and `gold_wallpaper` for the classic Home screen.
- 24.0 wizard: after Location, the transition briefly dimmed the screen and the telemetry read was wrong. The
  flow now waits 1 s before reading the switch, probes `(1195,172)` for teal, and retries Next until Protect
  appears (up to 6 s per try, 3 tries).
- 24.0 Settings: fast drags on the System page sometimes stopped one row short, so the click at y=526 opened
  Backup instead of Developer options and the retry loop stayed on that subpage. The System scroll now uses four
  slow drags, which clamp at the bottom for both 24.0 (Developer options at y=526) and 23.2 (y=582).
- 23.2 Settings: the first switch below the sticky "Use developer options" bar is USB debugging at a variable y
  (for example y=558); classic Settings finds it and accepts the adb Allow dialog.
- `pocketdroid setup` on a reused 23.2 instance stayed on an Unknown screen until the 600 s timeout. The booted
  lock screen (and a black frame when the display is off) did not match any wizard screen, and `wait_for_welcome`
  accepted only Welcome or Home. Added a lock-screen classification (hidden status clock, date label, large
  clock, unlock hint) for both layouts, a swipe up to unlock, a power-key wake after 10 s of a blank frame, and
  Home/Settings/DevOptions as resumed states. Also moved the Settings left-pane scroll to slow drags and made
  the Developer options retry reopen System before scrolling again, so a wrong tap can recover.
- The first automatic run stopped at the Settings screen: the first-open "Swipe up slowly to show the Taskbar"
  hint made Settings look like the wizard's Protect screen, and mouse-wheel scrolling did not scroll. Fixed by
  recognizing Settings (black background + left-pane icon) before the wizard checks, closing the hint with a tap
  in the left pane, and using slow drags for About phone and Developer options.
- Wizard taps sometimes landed while a screen was still settling; taps now retry until the expected screen
  appears.
- `classify` for Protect and Language was fixed after pixel probes (use the empty part of the "Not now" card;
  Language needs the first-row text pixel).
- Windows `taskkill` is now run with captured output, so a normal stop no longer prints harmless "could not be
  terminated" lines to the user.

### Known limits after D-026
- Tested with the automatic pre-setup at 1280x800: LineageOS 24.0 x86_64 on Windows/WHPX (ROG) and Linux/KVM
  (DELL); LineageOS 23.2 x86_64 on Linux/KVM (DELL). arm64 images, other screen sizes, and 23.2 on Windows were
  not tested and may hit the fallback.
- The window-mode fallback (finishing the welcome screen in a window by hand) was not re-tested for D-026; the
  fallback message, the headless `setup` retry, and an already-finished non-English instance (adb fast path)
  were tested. If the user finishes the welcome screen by hand in a non-English language *and* does not turn on
  USB debugging, the Settings icon position in that localized app drawer is not handled; turning on USB
  debugging by hand or running `setup` after it uses the adb fast path.
- Interactive prompts (`Language ... [en-US]:`) were not tested in a real TTY; non-interactive defaults and
  explicit flags were tested.
- On Windows the default time zone is `UTC` unless `--timezone` or the prompt value is given (the host time
  zone is only read on Unix via `TZ` or `/etc/localtime`).

## Phase 3 — Flutter desktop GUI (initial shell, done 2026-12-17)

Built in `gui/` with Flutter 3.50.2 / Dart 3.14.2 (`material_ui` 1.x, because Flutter 3.50.2 deprecates
`package:flutter/material.dart`):
- App shell: responsive navigation rail (bottom bar on narrow windows), Instances, Check PC, Settings and Help
  pages; dark/light/system theme, Simple mode, large text (1.25x) and a data folder field in Settings.
- Instances page: empty state, instance cards with state/Android info, Start (window or background), Stop, Pause,
  Resume, Finish setup, Rename, Copy and Delete (with confirm). New Android wizard: name, LineageOS version
  picker, dark/light look, language, time zone, automatic setup toggle; advanced CPU/RAM/storage/architecture/GPU
  fields are hidden in Simple mode; progress and result views.
- Check PC page: doctor checks with status icons, fix steps and version info. Help page.
- Backend: `PocketdroidCli` runs `pocketdroid --json` as a subprocess, so the GUI shares the Rust core (D-029;
  flutter_rust_bridge remains planned). The CLI is found via `POCKETDROID_CLI`, next to the app, or on PATH.
- Desktop runners for Windows, Linux and macOS: app name `Pocketdroid`, window titles and metadata/icons. The
  Windows window fits the desktop work area in logical pixels (max 1240x820, centered); the Linux window is
  1180x760.
- Tests on the ROG: `flutter analyze --no-pub` found no issues; `flutter test --no-pub` passed 17 unit/widget
  tests; `flutter test --no-pub test/real_cli_test.dart` with `POCKETDROID_TEST_CLI` set passed 2 tests against
  the release CLI (read commands and plain error mapping). `flutter build windows --release` passed.
- Visual check on the ROG (Windows 11 desktop session): the release app opened in a normal centered window with
  the dark Instances page, left rail, one New Android button and the refresh icon; no overflow or stale pixels.
  A double `ShowWindow` workaround was tried and removed again: a Task Scheduler launch with maximized startup
  info left part of the old maximized frame behind, while the standard single `ShowWindow(SW_SHOWNORMAL)` renders
  correctly with a normal launch.

### Review fixes (2026-12-17)
- `gui/lib/create_wizard.dart` imported `../app_controller.dart`, `../models.dart` and `../widgets/common.dart`
  from `gui/lib/`, so the committed app did not compile. Fixed to local imports (`app_controller.dart`,
  `models.dart`, `widgets/common.dart`). `flutter analyze` is clean again.
- `AppController.initialize()` now ignores a second call while it is loading; `refreshInstances()` clears an old
  error banner after a success. A missing or misplaced `pocketdroid` program now shows a plain message with the
  `POCKETDROID_CLI` hint instead of a raw `ProcessException`.
- The creation result screen no longer repeats "USB debugging is on and this PC is allowed." on success or the
  window/setup instructions on failure.
- Windows window centering now includes the work area's left/top offset (for example a taskbar on the left or
  top).
- Checks on the ROG: `flutter analyze --no-pub` clean; `flutter test --no-pub` 18 tests pass; the 2 real-CLI
  tests pass against the release CLI; `flutter build windows --release` passes.

### End-to-end test in the Windows GUI on the ROG (2026-12-17, release build)
- Launched the release app (`pocketdroid_gui.exe` with `pocketdroid.exe` next to it) in the desktop session. It
  opened maximized through the Task Scheduler test launcher (startup info), but rendered correctly.
- New Android wizard: name `GuiTest`, LineageOS 24.0, look Light, language `de-DE`, time zone
  `Europe/Berlin`, automatic setup on. Create Android downloaded and unpacked LineageOS 24.0, ran the automatic
  setup and showed the result screen `"GuiTest" is ready.`; `pocketdroid status GuiTest` showed `Setup: done`,
  `Language: de-DE`, `Theme: light`, `Time zone: Europe/Berlin`.
- Start in background: the card showed Running, `Background (no window)`, `adb 127.0.0.1:<port>`, `Fast
  (WHPX)`; Android 17 reached `Booted: yes`; `getprop persist.sys.locale` = `de-DE`, `persist.sys.timezone` =
  `Europe/Berlin`, `cmd uimode night` = `Night mode: no`.
- Start (window): the result screen's Start Android button and the card's Start button both launched the QEMU
  window and the card showed Running / `Window` / `Fast (WHPX)`; Stop returned the card to Stopped; Refresh
  updated the card after a CLI stop; the wizard opened and went back.
- Window-mode freeze seen during this test (not GUI-specific): the QEMU window opened but Android froze at
  early kernel boot (serial log stopped at 2.5-3.5 s; QEMU CPU stayed flat). The same freeze happened when
  window mode was started directly from the CLI in the desktop session, while headless start booted normally.
  Cause found and fixed on 2026-12-18 (D-030).

### Window-mode freeze fixed (2026-12-18)
- Cause: on the ROG, QEMU's SDL window opened behind the maximized terminal window. With the SDL window in
  the background, QEMU 11.1.0 under WHPX wedged its main loop at about 2.4-2.7 s of kernel boot: the serial
  log stopped at USB tablet/virtio init, QEMU CPU stayed flat, Windows showed the window as "(Not
  Responding)", and QMP stopped answering. Bringing the SDL window to the foreground right after launch let
  the same VM boot; `-display sdl` without `gl=off` froze the same way. `-display gtk` and `--headless`
  booted normally, with the GTK window still behind the terminal. The exact QEMU/SDL bug is not identified;
  the trigger is the SDL window not being in front.
- Fix (D-030): on Windows, window mode uses `-display gtk` when `qemu -display help` lists GTK, and falls back
  to `sdl,gl=off` if GTK is missing. Linux and macOS keep SDL; `--gpu hardware` keeps `sdl,gl=on` (D-028).
- Checked on the ROG with the rebuilt release CLI: `pocketdroid start WinBoot` launched QEMU with `-display
  gtk`; the serial log passed 25-30 s, QEMU CPU kept rising, QMP answered, the desktop showed the QEMU GTK
  window with Android, and the guest screen reached the LineageOS welcome screen (1280x800, first boot). A
  `pocketdroid --json list` about 1.7 s after start (the call the GUI makes) did not wedge it. Headless start
  still worked. `cargo test --workspace` passed (30 tests).

### Real GUI window start re-tested on the ROG (2026-12-18)
- Rebuilt the release CLI (`cargo build --release`) and the Flutter GUI (`flutter build windows --release`) on the
  ROG from `6024036`, with the GTK fix in place. `flutter analyze --no-pub` was not re-run; the GUI source was
  unchanged since the last clean check.
- Launched the release GUI in the desktop session with `POCKETDROID_HOME` pointing at a test folder. Clicked
  **Start** on the `WinGuiStart` card (LineageOS 24.0, automatic setup had not finished).
- The GUI launched QEMU with `-display gtk` (seen in the QEMU command line); `pocketdroid status` showed
  `State: running`, `Mode: window`, `Speed: fast (WHPX)`. The serial log passed 90 s, QEMU CPU kept rising and
  stayed responsive, and QMP answered. The desktop and QMP screenshots showed the LineageOS boot animation and
  then the Android lock screen in the QEMU GTK window. A Windows Security firewall prompt for Chroma.exe was in
  front and blocked input; it was dismissed with **Cancel** (nothing allowed).
- The test instance, data folder, logs, scheduled tasks and temp files were removed afterwards.

### Remaining GUI controls clicked through on the ROG (2026-12-19)
- Source synced to `3434ba2`. On the ROG: `cargo test --workspace` passed, `cargo build --release` passed,
  `flutter analyze --no-pub` was clean and `flutter test` passed. The release GUI was started with the new
  `pocketdroid.exe` next to it and a test data folder (`POCKETDROID_HOME`), with a new instance `GuiStage`
  (LineageOS 24.0, `--no-setup`).
- **Check PC**: opened the page (all checks OK), clicked **Check again** and the page showed the results again.
- **Settings**: opened the page; **Larger text** on and off, **Simple mode** off and on (the card showed and
  then hid the CPU/RAM/storage line), theme **Light** and back to **Same as PC**. The saved prefs are back to
  the defaults.
- **Rename**: ⋮ menu → **Rename**, typed a new name, clicked **Rename**. The card and `pocketdroid list`
  showed the new name. **Copy**: ⋮ menu → **Copy** with the default name, clicked **Copy**. A second card
  and a second instance appeared.
- **Start in background** → Running / `Background (no window)` / `Fast (WHPX)`, `pocketdroid status` showed
  `running`. **Pause** → chip Paused, status `paused`. **Resume** → Running, status `running`. **Stop** →
  Stopped, status `stopped`, no QEMU process left.
- **Delete**: ⋮ menu → **Delete**, confirm dialog, clicked **Delete** for both instances; the empty state
  `No Android yet` showed and `pocketdroid list` was empty. Test data folder, GUI, scheduled tasks, logs and
  temp files were removed afterwards.
- `qemu-system-x86_64.exe -display help` on the ROG lists `gtk` and `sdl`. The SDL fallback path was not
  forced in a real run; the unit test `windowed_software_mode_uses_sdl_without_gl` covers it.

### Linux GUI built and tested on the DELL (2026-12-19)
- Installed Flutter 3.50.2 stable (`flutter_linux_3.50.2-stable.tar.xz`) and a portable CMake 3.31.6 in the
  DELL user folder (`~/.local/flutter`, `~/.local/cmake`; no system packages). `cargo build --release`,
  `flutter pub get`, `flutter analyze --no-pub`, `flutter test` (18 passed, 2 skipped) and
  `flutter build linux --release` all passed on the DELL.
- Launched the release Linux GUI (`build/linux/x64/release/bundle/pocketdroid_gui`, with the `pocketdroid`
  binary next to it) in the Plasma Wayland desktop session with a test data folder and instance `GuiLinux`
  (LineageOS 24.0, `--no-setup`). The window showed the instance card and the Check PC warning, both on
  XWayland (`GDK_BACKEND=x11`) and on native Wayland. Without extra QEMU modules the warning was correct: the
  DELL has only `qemu-base` (no `virtio-gpu-pci`, no display modules); `pocketdroid doctor` showed the FAIL
  line with the `qemu-desktop` fix step.
- Linux window mode: with the QEMU display modules (`qemu-ui-sdl`, `qemu-ui-opengl`,
  `qemu-hw-display-virtio-gpu`, `qemu-hw-display-virtio-gpu-pci`, `sdl2_image`) extracted to a temp folder and
  pointed to by `QEMU_MODULE_DIR` and `LD_LIBRARY_PATH`, `pocketdroid start GuiLinux` opened the QEMU SDL
  window (`Mode: window`, `Speed: fast (KVM)`). QEMU CPU stayed active, the serial log passed 360 s, and the
  window reached the "Welcome to LineageOS" screen.
- GUI controls clicked through in the release Linux GUI on the DELL (2026-12-19, after the user allowed KDE
  input control), with the extracted QEMU modules in `QEMU_MODULE_DIR` and `LD_LIBRARY_PATH`: **Check PC**
  opened with all checks OK and **Check again** refreshed it; **Settings**: **Larger text** on and off,
  **Simple mode** off and on, theme **Light** and back to **Same as PC**; **Rename** changed `GuiLinux` to
  `GuiTwo` (card and `pocketdroid list`); **Copy** added `GuiTwo copy`; **Start** (window) from the card
  launched QEMU with `-display sdl,gl=off` (`Mode: window`, `Speed: fast (KVM)`) and the QEMU SDL window
  showed the LineageOS boot menu; **Pause** → status `paused`, **Resume** → `running`, **Stop** → `stopped`
  with no QEMU process left; **Delete** with the confirm dialog for both instances gave the empty state and
  an empty `pocketdroid list`.
- Test instance, data folder, extracted modules and temp files were removed afterwards; Flutter and CMake
  stay installed in `~/.local` on the DELL.

### Known limits after Phase 3
- No Apps, Add-ons, tray, notifications, per-app windows or flutter_rust_bridge yet (D-029).
- Full create/setup flow, background start and window start were tested end-to-end in the real Windows GUI.
  After the D-030 fix, **Start** in the real GUI booted Android to its lock screen on the ROG (2026-12-18).
  Pause/Resume, Rename/Copy/Delete, Check PC and Settings were clicked through in the real release GUI on the
  ROG (2026-12-19). The **Finish setup** button was covered by widget tests, not clicked through in the real
  GUI.
- Linux GUI builds and starts on the DELL (2026-12-19, XWayland and Wayland); the GUI controls, Start in
  window (QEMU `-display sdl,gl=off`, KVM) and Delete were clicked through in the release GUI, and Linux
  window mode booted to the LineageOS welcome screen. The DELL still has only `qemu-base`, so its Check PC
  page warns until `qemu-desktop` is installed (the test used extracted QEMU modules in a temp folder). macOS
  build and window mode are not tested yet (no Mac). No installers yet.
- Window-mode start on the ROG uses GTK and boots (D-030); Linux uses SDL and booted on the DELL desktop
  (2026-12-19).
- GUI work and docs in this phase are committed and pushed to `origin/main` (`3434ba2`, 2026-12-19).

## Phase 4 — One-click installers, QEMU setup and reusable ready image (done, 2026-12-19)
User instruction: start the next stage with the one-click installer and QEMU dependency handling, then the
reusable clean set-up image idea (D-031, D-032). The Android version range answer is recorded in D-033.

### What was added
- **`pocketdroid install-qemu [--dry-run]`** checks QEMU, its desktop modules and OVMF. When something is
  missing it runs the right command: winget (Windows), Homebrew (macOS), or the detected Linux package
  manager (pacman: qemu-desktop + edk2-ovmf; apt-get: qemu-system-x86 + qemu-utils + ovmf; dnf: qemu-kvm +
  qemu-ui-sdl + qemu-img + edk2-ovmf; zypper: qemu-x86 + qemu-tools + ovmf) through sudo on a terminal or
  pkexec without one, then re-checks and reports. `--json` captures installer output so JSON stays valid.
  Doctor fix steps and QEMU start errors now point to `pocketdroid install-qemu`.
- **Linux installer** `installers/linux/install.sh` (+ `build-bundle.sh`): one-line `curl | sh`, checksum
  verified, installs GUI + CLI in `~/.local/opt/pocketdroid`, symlinks `pocketdroid`/`pocketdroid-gui` in
  `~/.local/bin`, writes an app-menu `.desktop` entry, checks QEMU/OVMF and asks before sudo; supports
  `--from`, `--no-qemu`, `--uninstall`, `--purge`, `--prefix`.
- **Windows installer** `installers/windows/install.ps1` + `install.cmd` + `build-bundle.ps1` + Inno Setup
  `pocketdroid.iss`: per-user install, checksum verified, PATH entry, optional Start Menu shortcut (off by
  default), winget QEMU install when missing; Setup.exe adds a checked `pocketdroid.exe install-qemu` task
  when QEMU is missing and removes the PATH entry on uninstall.
- **Reusable ready image** (D-032): after a successful automatic setup the clean set-up disks are saved under
  `cache/images/<version>/<arch>/base/ready/<key>/` with `ready.json`; new instances with the same image
  checksum, screen size/DPI, language, theme, time zone and storage copy it and skip first boot and setup.
  New module `ready_image.rs` with tests; `create` and `first_run_setup` use it.

### Tests (2026-12-19)
- Rust: `cargo test --workspace` passed locally (21 backend + 15 core tests), on the DELL and on the ROG;
  `cargo build --release -p pocketdroid-cli` passed on both. Flutter release builds passed on the DELL (Linux)
  and the ROG (Windows).
- DELL Linux installer in a test HOME: `build-bundle.sh --skip-cargo` made
  `pocketdroid-linux-x86_64.tar.gz` (11 MB) + `.sha256`; `install.sh --from … --no-qemu` installed CLI + GUI,
  symlinks and desktop entry, `pocketdroid --version` = `pocketdroid 0.1.0`; `install-qemu --dry-run` printed
  `sudo pacman -S --needed --noconfirm qemu-desktop edk2-ovmf` and `--dry-run --json` gave valid JSON; doctor
  showed the qemu-base FAIL with the `install-qemu` fix. Non-TTY run skipped the QEMU prompt without error;
  with a pseudo-terminal `n` ran no sudo, `y` ran a fake sudo with that pacman command and then warned QEMU is
  still incomplete. A bad checksum exited 1 with nothing installed; `--uninstall --purge` removed files,
  symlinks, desktop entry and test data. With a fake sudo, `pocketdroid install-qemu` ran the step and
  returned a plain + valid JSON `qemu_install` error after the re-check still failed.
- DELL ready image end-to-end (KVM, LineageOS 24.0, extracted QEMU display modules from the earlier test, image
  downloaded once): `create SeedA` ran the automatic setup and saved
  `base/ready/28e5e772…/ready.json` + `system.qcow2`, `userdata.qcow2`, `efi_vars.fd` (key includes the base
  image SHA-256 and settings). `create SeedB` with the same settings reused it (`pre_setup_done = true`),
  started headless, and `shell` showed `sys.boot_completed = 1` and `secure user_setup_complete = 1`; Stop
  worked. `create SeedC --language de-DE --theme light --timezone Europe/Berlin --no-setup` made fresh small
  overlays and stayed `pre_setup_done = false`. `create SeedD` printed `Using the ready Android image…` and
  `SeedD is already set up.` with `pre_setup_done = true`. No QEMU left running.
- ROG Windows: `build-bundle.ps1 -SkipCargo` made `pocketdroid-windows-x64.zip` (12.8 MB) + `.sha256` and
  `dist/windows/app`; `install.ps1 -From … -NoQemu -NoShortcuts -NoPath -NoLaunch` installed the files,
  `--version` worked, `install-qemu --dry-run --json` reported `already_installed: true` with QEMU/WHPX OK;
  the run without `-NoQemu` printed `QEMU and the UEFI firmware are ready.`; a bad checksum failed with exit
  1; uninstall removed the install folder and (with a test LOCALAPPDATA) the data folder. Inno Setup 6.7.3
  compiled `pocketdroid.iss` to `Pocketdroid-Setup.exe` (11.2 MB); silent install (`/VERYSILENT /TASKS= /DIR=test`)
  installed the app + uninstaller and added the test folder to the user PATH, `--version` ran; silent uninstall
  removed the folder and the PATH entry (user PATH matched the state before the test).

### Release published (2026-12-19)
- Phase 4 committed and pushed to `origin/main` as `8078a1a`.
- Built release assets from `8078a1a` on DELL and ROG and published GitHub release `v0.1.0` (latest)
  with notes: `pocketdroid-linux-x86_64.tar.gz` (10,909,513 bytes, SHA-256
  `d64b6669760ab67510e751169cb66c45884d636c4622448259794cc13779bb5c`) + `.sha256`,
  `pocketdroid-windows-x64.zip` (12,830,857 bytes, SHA-256
  `069a98f4c3eb64617e61866734db9ea042328008a2d10eaa94328fbfb3cd1640`) + `.sha256`, and
  `Pocketdroid-Setup.exe` (11,233,205 bytes, SHA-256
  `ccd88ee5044435a25ff1061df222237081db9858aefe49ecb202b39d99d8a41a`).
- All default URLs returned HTTP 200 (`releases/latest/download/<asset>` for the 5 assets, plus raw
  `installers/linux/install.sh` and `installers/windows/install.cmd`).
- Default Linux one-line install on DELL in a test HOME:
  `curl -fsSL https://raw.githubusercontent.com/GoboVR/pocketdroid/main/installers/linux/install.sh | sh -s -- --no-qemu`
  installed `pocketdroid 0.1.0` and created the symlinks and desktop entry. The default Windows
  `Pocketdroid-Setup.exe` link was only checked with HTTP 200; the Setup.exe itself was tested from the
  local build earlier, not downloaded from the release link again.

### Known limits after Phase 4 (so far)
- The published `v0.1.0` assets contain commit `8078a1a` only; Phase 5 (screen shapes/frame viewer) below
  is not in that release.
- The Windows Setup.exe is unsigned (D-021). Shortcut creation and PATH changes in `install.ps1`, the Inno
  Start Menu shortcut and the Inno QEMU task were not exercised (silent test used `/TASKS=` and `-NoPath`).
- A real admin QEMU install (sudo/pkexec/winget) was not run; dry-run, fake-sudo and installer prompts were
  tested. Real QEMU/QEMU-module changes on the DELL still need `qemu-desktop` installed.
- Ready image reuse only matches the exact creation settings and base image checksum; each cached ready image
  copies the clean disks (about 1.1 GB in the test), so it uses extra disk space. It contains no user apps or
  data and stays local.
- Old Android versions (4.4–9.0, CM-x86, Android-x86) are planned in D-033 but not added yet; macOS is still
  untested; Apps/Add-ons/tray/notifications/FRB remain later work.

## Phase 5 — Screen shapes and device frame viewer (built, 2026-12-19; committed locally, not pushed)
User idea: phone/tablet/desktop window sizes and a phone/tablet border like Android Studio. Full design in
D-034.

### What was added
- `pocketdroid-core/src/display.rs`: screen presets `desktop` 1280×800 @ 240 dpi, `phone` 720×1560 @
  320 dpi, `tablet` 1200×1920 @ 240 dpi, custom `WIDTHxHEIGHT@DPI` parsing and validation.
- `width`/`height`/`dpi` are stored in `instance.toml`; `create --display <shape>` (CLI) and a **Screen
  shape** selector in the GUI create wizard.
- QEMU gets `virtio-gpu-pci,xres=W,yres=H` (or `virtio-gpu-gl-pci,...` in hardware mode). Automatic setup
  still runs at 1280×800; after USB debugging is on, `wm size WxH` and `wm density DPI` are applied with
  adb and verified (only if not 1280×800 @ 240).
- Framed mode (`start --framed`, `restart --framed`, GUI **Start with frame**): QEMU runs with
  `-display none -vnc 127.0.0.1:<display>`; display number chosen from 1..=99 by binding port
  `5900+n`; `vnc_port` stored in `runtime.json` and JSON/status output.
- GUI `DeviceViewerPage` draws a phone/tablet/desktop bezel around the live screen using the new
  `gui/lib/vnc.dart` RFB 3.8 client (Raw, DesktopSize, pointer/tap/drag/scroll, keyboard). Closing the
  viewer keeps the VM running; the card shows **Show screen**.
- Fixed during tests: automatic setup used the instance width/height for QMP click mapping while the
  setup screen runs at 1280×800; it now maps clicks with 1280×800. VNC client now reads signed encodings
  and handles QEMU DesktopSize updates (QEMU starts at 640×480/1024×768 during boot and switches to the
  Android shape).

### Tests (2026-12-19)
- Rust: `cargo test --workspace` passed locally (17 core + 21 backend tests); DELL and ROG: `cargo test
  --workspace` passed (includes new display/qemu tests) and release CLI built.
- Flutter: `flutter analyze --no-pub` clean and `flutter test` (20 passed, 3 skipped) on DELL and ROG;
  `flutter build linux --release` on DELL and `flutter build windows --release` on ROG passed.
- DELL phone E2E (LineageOS 24.0, KVM, extracted QEMU display modules): fixed automatic setup on
  `PhoneAuto` (`--display phone`) finished (`Setup: done`, ready image saved); after a framed start Android
  booted (`Booted: yes`), `wm size` reported `Physical size: 720x1560` and `wm density` reported
  `Override density: 320`; `status` shows `Screen: 720x1560 at 320 dpi` and `Mode: frame window (screen
  stream)`.
- Live VNC test against framed QEMU on DELL: received and converted a 720×1560 frame (34,940 non-black
  pixels) through `VncClient`, including the boot-time DesktopSize changes; test passed. Pointer/key
  messages are covered by the fake-server unit test. After stop no QEMU process was left.
- Not tested: clicking through the framed viewer in a real desktop GUI (bezel/keyboard/tap visually),
  phone/tablet shape in native window mode on a desktop, framed mode on Windows at runtime (ROG build and
  unit tests passed, no VM boot), and old Android images (D-035).

### Known limits after Phase 5
- Old Android images (4.4–9.0, CM-x86, experimental 1.6–4.0) are added now; see the next section (D-035).
- The frame viewer was verified with real frames and unit tests, not clicked through in the real GUI; the
  bezel look was not checked on screen.
- `v0.1.0` release assets do not include this phase yet; commit is local only.
- Remaining later work: Apps/Add-ons pages, tray/notifications/per-app windows, flutter_rust_bridge
  (D-029), macOS build/test, GPU acceleration (D-028), real admin QEMU install test.

## Old Android images — legacy BIOS + ISO (built, 2026-12-19)
User instruction: add the legacy BIOS + ISO boot path and one tested Android-x86 entry on the DELL, then
expand the 4.4–17 range plus experimental 1.6–4.0. Design and catalog sources in D-035.

### What was added
- **Catalog (`catalog.rs`):** LineageOS 24.0 and 23.2 stay recommended. Old ISO entries: Android-x86 4.4-r5
  (32-bit), 5.1-rc1 (32-bit), 6.0-r3, 7.1-r5, 8.1-r6, 9.0-r2 (64-bit), CM-x86 14.1-r5 (Android 7.1), and
  experimental Android-x86 4.3-20130725, 4.0-RC2 (eeepc), 3.2-RC2 (eeepc), 2.2-r2 (eeepc), 1.6-r2. Each has
  URL, size and pinned SHA-256; experimental entries carry a flag and note. Android-x86 4.4/5.1/7.1/8.1/9.0
  download from SourceForge; 6.0, CM-x86 14.1 and experimental entries from archive.org. CM-x86 13.0 is not
  listed (only SHA-1 published); Android 10–15 have no prebuilt image yet.
- **Legacy boot (`qemu.rs`, `instance.rs`, `backend.rs`):** `ImageKind::LegacyIso`, `media = "iso"` in
  `instance.toml`, one `userdata.qcow2` install disk. QEMU args: `-machine pc` (SeaBIOS, no OVMF), `-vga std`,
  IDE disk + IDE CD-ROM, `-boot order=d`, e1000 NIC, USB tablet and USB keyboard. Old images use the default
  800×600 VGA screen regardless of the screen shape setting.
- **ISO download and state:** ISO cached under `cache/images/<version>/<arch>/` and verified by size +
  SHA-256 (`verified` marker). The `installed` marker plus an MBR probe of the first sector decides the
  installed state. `create` runs the automatic installer on first use; `setup` installs an uninstalled old
  instance or reports it installed; `clone` copies ISO media; `delete` removes the instance.
- **Automatic installer (`legacy.rs`):** QMP key-driven flow for Android-x86: boot menu hotkey `i`, create
  partition, MBR, cfdisk primary/bootable/write, first real filesystem, format confirm, GRUB yes, EFI GRUB
  skip, read-write yes, then waits for the "Congratulations" dialog and a static disk. When the flow does
  not match, `create` prints the manual steps and leaves the instance for manual install in a window.
- **CLI / GUI:** CLI version list prints the Android version and marks `(Experimental)`; instance JSON has
  `media`; status explains old-image Setup and Screen. GUI models, create wizard and instance page show
  version labels, Experimental and Installed/Not installed chips, and `Install Android` button text.

### Tests (2026-12-19)
- Rust: `cargo test --workspace` passed on jarvis (17 core + 24 backend tests) and on DELL; release CLI built
  on DELL.
- DELL KVM, Android-x86 4.4-r5: `create OldKitKat --version android-x86-4.4 --cpus 2 --ram 2048 --storage 16`
  downloaded the 462,422,016-byte ISO from SourceForge, verified SHA-256, ran the automatic installer
  (disk ~1.16 GB, `installed` marker, `pre_setup_done = true`, `media = "iso"`). Headless `start` booted
  Android 4.4.4, `shell … getprop ro.build.version.release` = `4.4.4`, `status` showed `Android: 4.4.4`,
  `Screen: old image default (800x600 VGA)`, `Setup: installed (...)` and `Booted: yes`; `stop` worked;
  `setup` on the stopped instance reported it installed; framed `start` showed `Mode: frame window (screen
  stream)` on 127.0.0.1:5901 and `stop` worked.
- DELL KVM, Android-x86 9.0-r2: `create Pie7 --version android-x86-9.0 --cpus 2 --ram 3072 --storage 16`
  downloaded the 965,738,496-byte ISO, ran the automatic installer (disk ~1.3 GB) and reported it installed;
  headless `start` from the installed disk ran (adb was offline 40 s after first boot; welcome screen not
  finished, so Android version was not read through adb). The earlier 3 attempts on 9.0 failed in the menu,
  cfdisk-write and dialog-detection steps; those were fixed (menu hotkey + Enter, longer partition write wait,
  top-left blue dialog check, taller "Congratulations" box plus static disk check).
- DELL KVM, Android-x86 7.1-r5 (after the local commit): `create SevenOne --version android-x86-7.1 --cpus 2
  --ram 3072 --storage 16` downloaded the 921,698,304-byte ISO from SourceForge (`android-x86_64-7.1-r5.iso`,
  SHA-256 `43ef7d7a…aa25`), ran the automatic installer on the first try (disk ~1.33 GB, `installed` marker),
  and headless `start` from the installed disk ran for 45 s; `status` showed `Screen: old image default (800x600
  VGA)`, `Setup: installed (...)`, `Booted: still starting`; adb was offline because the welcome screen was not
  finished. `stop` worked and `setup` reported it installed.
- Clone/delete: `clone OldKitKat OldClone` copied the ISO instance and `delete OldClone --force` removed it.
- Flutter on DELL: `flutter analyze --no-pub` clean; `flutter test --no-pub` 20 passed, 3 skipped.
- Final clean binary (after removing temporary debug screenshots): `cargo test --workspace` and release build
  passed on DELL; `clone OldKitKat OldClone` copied the ISO instance files and `delete OldClone --force`
  removed it; `create Pie8 --version android-x86-9.0` (cached ISO) auto-installed on DELL again.

#### Review, remaining old versions and prebuilt images (2026-12-19, later)
- **Review fixes:** removed dead catalog constants/placeholders and the unused `PdError` in `legacy.rs`;
  SourceForge source label is now correct; installed probe needs GRUB boot code in the MBR *and* an ext
  superblock (bare partition table is not installed); a failed automatic install resets the disk so retry
  starts clean; legacy instances show the Experimental chip and 32-bit 4.4/5.1 label; wizard/result/help text
  now says Install Android (not LineageOS setup); added legacy probe/prebuilt unit tests.
- **All old versions install automatically:** on DELL KVM, Android-x86 1.6-r2, 2.2-r2, 3.2-RC2, 4.0-RC2, 4.3,
  4.4-r5, 5.1-rc1, 6.0-r3, 7.1-r5, 8.1-r6, 9.0-r2 and CM-x86 14.1-r5 each verified their ISO, installed to
  `userdata.qcow2` with the `installed` marker and reported installed. Installer differences found and fixed:
  old 1.6–4.3 use the old partition list (Create/Modify is already selected), have no GPT or EFI question,
  format confirm and GRUB default to Yes, and read-write defaults to No on 2.2/3.2/4.0; 6.0 keeps the old
  partition list but asks GPT and read-write defaults to No; the formatting progress bar is 70 columns wide,
  so the GRUB wait now matches only shorter question dialogs.
- **Prebuilt old images:** after a successful automatic install Pocketdroid saves the installed
  `userdata.qcow2` as `cache/images/<version>/<arch>/prebuilt/<key>.qcow2` plus `<key>.json` metadata, keyed by ISO
  SHA-256, version, architecture and storage. A new instance with the same settings copies it in `setup`
  and skips the installer. Prebuilt images were generated for all 12 old catalog versions (Android-x86
  1.6–9.0 and CM-x86 14.1) in the `pd-old` test home (12 `<key>.qcow2` + `<key>.json` pairs), and a fresh
  Android-x86 4.3 `create` copied the prebuilt disk in under 1 s, reported `Using the prebuilt Android
  image`, `Setup: installed` and deleted cleanly.
- **Boot checks (pd-old, headless start 30 s each):** 4.4, 5.1, 6.0, 8.1, CM-x86 14.1, 4.3, 4.0, 3.2, 2.2 and
  1.6 all started from the installed disk and showed `State: running`, `Speed: fast (KVM)` and `Setup:
  installed`. Android-x86 4.3 booted fully and reported `Android: 4.3`, `Booted: yes` (adb worked); the
  others showed `Booted: still starting` because adb is offline until the manual welcome screen is finished
  (same as 7.1/9.0).
- **GUI on DELL:** built the Linux release GUI (user-space Flutter + portable CMake) and launched it on the
  KDE Plasma display (XWayland) with the `pd-old` home. Screenshots checked by scrolling with XTest: cards
  show `Experimental`, `Not installed`, `Install Android`, `Old image 800×600` (Donut16/Froyo22) and
  `Installed` with no Install button (KitKat/Lollipop); Oreo showed `Running` + `Not installed` during its
  install. Flutter `analyze` clean, `test` 21 passed, 3 skipped (new old-image widget test).
- Rust `cargo test --workspace` passes (17 core + 26 backend tests) on jarvis and DELL.

#### Zorin OS and ROG tests (2026-12-19, later)
- **Machines:** parents' PC `gallagher` (Zorin OS 18.2, QEMU 8.2.2, KVM usable through `/dev/kvm` ACL, 8 cores,
  11 GB RAM, no Pocketdroid) and the ROG (Windows 11, QEMU 11.1.0, WHPX). Builds of the current source:
  `cargo test --workspace` (27 backend + 17 core), `flutter analyze --no-pub` clean, `flutter test --no-pub`
  21 passed with 3 skipped, Linux release CLI + GUI built on DELL; Windows release CLI + GUI built on ROG.
- **Zorin OS, KVM:** Android-x86 4.4-r5 `create KitKat` verified the SourceForge ISO and finished the
  automatic installer (`KitKat is installed`, disk 1.16 GB); a second 4.4 `create Pre44` reused the prebuilt
  image in 3 s (`Using the prebuilt Android image`, `Setup: installed`). Android-x86 1.6-r2 `create Donut16`
  verified the archive.org ISO and finished the automatic installer (54.7 MB ISO, disk 451 MB).
  `create Uninst16 --no-setup` left `Setup: not installed`. Headless `start KitKat` showed `State: running`,
  `Speed: fast (KVM)`, `Booted: still starting` after 20 s; `stop` worked.
- **Zorin OS GUI:** the Linux release GUI opened a 1180×760 window; a debug build logged `initialize` →
  4 instances loaded and the instances page built with `loading=false`, `inited=true`, `n=4`. The desktop
  session was locked (`ScreenSaver.GetActive` true, `LockedHint=yes`), so the compositor did not present
  later frames and the capture showed only the first (loading) frame. The loaded cards could not be checked
  on screen on this PC.
- **ROG (WHPX), QEMU 11.1.0 fix:** the first 4.4 automatic install failed; QEMU logged
  `WHPX: Unexpected VP exit code 4` after the installer kernel started with `-cpu host`. Manual QEMU tests:
  `-cpu host` and `-cpu max` stopped with the same WHPX error after the install-menu key; `-cpu qemu64`,
  `-cpu Westmere` and `-cpu Nehalem` kept running. Legacy QEMU args now use `-cpu Westmere` on WHPX
  (`qemu.rs`, D-036). After rebuilding the CLI on the ROG, `create KitKat` (4.4) and `create Donut16` (1.6)
  both finished automatic install; `create Pre44` (4.4) reused the prebuilt image in 0.5 s;
  `create Uninst16 --no-setup` showed `not installed`. Headless `start KitKat` showed `State: running`,
  `Speed: fast (WHPX)` after 25 s; `stop` worked.
- **ROG GUI:** release GUI launched in the desktop session (`MainWindowTitle=Pocketdroid`, responding); the
  screen capture showed the cards: Donut16 (`Installed`, `Experimental`, `Old image 800×600`), KitKat
  (`Android-x86 4.4 • 32-bit`, `Installed`), Pre44, plus the New Android button. The `Check PC` page was
  not clicked; `doctor` reported QEMU, OVMF, WHPX, disk and the test data folder OK.
- **Cleanup:** test homes, logs, temp binaries/sources and the temporary `PDGuiTest` scheduled task were
  removed on both PCs; no Pocketdroid, QEMU or GUI processes remain. The ROG
  `C:\Users\Gobo\tmp\pocketdroid-build` checkout was updated to the current source and rebuilt. Rust
  cleanup: removed dead `LEGACY_META_FILE`, added `#[cfg(unix)]` to `wait_for_pidfile` (removes a Windows
  warning), and added a WHPX CPU-model unit test.

#### Apps page and repository status (2026-12-19, later)
- **Repository:** `GoboVR/pocketdroid` is now private (D-037). The first public release will be 1.0 when the
  project is finished. The hidden `v0.1.0` release is still attached to the repo.
- **Apps page:** added an Apps section to the GUI with an instance dropdown, app list, Open, Install APK
  (typed full path) and Uninstall with a confirm dialog; stopped or paused instances show a plain message.
  New CLI commands: `apps <instance>`, `launch <instance> <package>`, `uninstall <instance> <package>`
  (`--yes` for scripts). The Installed app list comes from `adb shell pm list packages -3` and shows package
  names only (no labels or icons yet). Added core package parsing/validation test, GUI adapter test and
  widget tests for the Apps page. `cargo test --workspace` passed on jarvis (27 backend + 18 core).
  On the laptop `flutter analyze --no-pub` was clean and `flutter test --no-pub` passed 24 tests (3 skipped).
- **Build-state fix:** the list loading moved out of `build` into a child panel (`_AppsPanel`) that loads in
  `initState` and `didUpdateWidget`. The page now changes state only in user actions and async results.
- **Install error fix:** a failed `install --json` now returns the standard `{"ok":false,"error":{...}}`
  object. The GUI shows a plain error message with the fix step instead of the raw JSON output.
- **Real GUI test (2026-12-20, DELL, Linux release GUI, LineageOS 24.0 KVM):** the Apps page showed the
  running `GuiApps` instance and the empty state. **Install APK** with the typed path installed F-Droid;
  the list then showed `org.fdroid.fdroid`. **Open** showed `Asked Android to open org.fdroid.fdroid.`.
  **Uninstall** asked first, removed the app, and the list returned to the empty state. After **Stop** and
  the top-bar refresh, the page showed `GuiApps (stopped)` with `Start "GuiApps" first...` and disabled
  action buttons. The old Android-x86 4.4 test image hung in its package manager during install, so the
  final GUI test used LineageOS 24.0. All test instances, homes, screenshots and temp files were removed.
#### Add-ons page and SuperSU (2026-12-20)
- **Add-ons page:** added an Add-ons section to the GUI with an instance dropdown, state cards for GApps,
  microG, Magisk and SuperSU, and **Install steps** / **Remove steps** buttons that open a confirm dialog
  with the warning, numbered steps, Cancel and Copy steps (clipboard). Stopped or paused instances show a
  plain message. Install and remove are manual steps only; the page does not change Android.
- **CLI:** `pocketdroid addons <instance>` reports states plus `supported` / `support_note` (JSON), and
  `pocketdroid addon <instance> <gapps|microg|magisk|supersu> install|remove` asks first (or `--yes`) and
  prints the steps. It reads the Android SDK/release through adb, with the catalog version map as fallback.
  Magisk detection requires `com.topjohnwu.magisk` or `:MAGISK` in `magisk -v` output (so the `not found`
  error no longer counts as installed); SuperSU is detected by `eu.chainfire.supersu`.
- **Names and compatibility (D-039):** GApps shows its build in parentheses: `GApps (OpenGApps)` on Android
  4.4–11 (SDK 19–30) and `GApps (MindTheGapps)` on Android 16–17 (SDK 36–37). microG needs Android 4.4+;
  Magisk needs Android 7.0+; SuperSU v2.82 supports Android 2.3–7.1 and its steps give the official ZIP URL
  and `adb sideload` in a custom recovery. On Android 7.0–7.1, where both Magisk and SuperSU work, SuperSU
  adds: "Not recommended for this Android version: Magisk is still maintained and supports it." Unsupported
  add-ons are grayed out (55% opacity, disabled buttons) under **Unsupported on this Android Version** at the
  bottom.
- **Tests:** core add-on tests cover detection and all compatibility ranges, including SuperSU detection and
  the both-supported warning. `cargo test --workspace` passed on jarvis/DELL (27 backend + 26 core); Flutter
  `analyze --no-pub` was clean and `test --no-pub` passed 28 tests (3 skipped).
- **Real GUI test (2026-12-20, DELL, Linux release GUI, Android-x86 4.4.4 prebuilt image, KVM):** the running
  `GuiAdd` instance showed `GApps (OpenGApps)` Installed + Creation only (the image has built-in GApps), microG
  Not installed + Creation only, SuperSU supported at the top, and Magisk grayed out under **Unsupported on
  this Android Version** with "Magisk needs Android 7.0 or newer. This Android runs Android 4.4.4." and
  disabled buttons. **Install steps** for SuperSU showed the download URL and sideload steps; **Copy steps**
  put the steps on the KDE clipboard. After **Stop** and the top-bar refresh, the page showed `GuiAdd
  (stopped)`, the start-first message and disabled Refresh. The both-supported SuperSU warning on Android
  7.0/7.1 was covered by unit/widget tests, not the real GUI. No add-on was installed or removed; all test
  data and temp files were removed.
### Tray and desktop notifications (2026-12-20)
- Added `gui/lib/desktop.dart` with a small `DesktopBackend` interface and `DesktopIntegration`:
  `NativeDesktopBackend` uses `tray_manager` 0.9.2 for a tray icon with **Show Pocketdroid** and
  **Quit Pocketdroid** menu items, `window_manager` 0.7.2 to hide the window on close, and
  `flutter_local_notifications` 23.2.0 for desktop notifications.
- Closing the window hides it to the tray and shows a one-time notice that Pocketdroid is still running.
  Tray click or Show restores and focuses the window; Quit removes the tray icon and exits. Starting and
  stopping an instance sends **Android started** / **Android stopped** notifications.
- Added `gui/assets/tray_icon.png` (from the macOS app icon), dependencies in `gui/pubspec.yaml`, and
  `gui/pubspec.lock` plus the Flutter 3.50 `gui/analysis_options.yaml` excludes.
- Fake-backend tests in `gui/test/desktop_test.dart` cover tray setup, show, the one-time hide notice,
  quit and notifications; `gui/test/widget_test.dart` covers start/stop notifications.
- Checks on the DELL: `flutter pub get` passed, `flutter analyze --no-pub` found no issues, and
  `flutter test --no-pub` passed 33 tests with 3 skipped. The SSH session timed out while the Linux
  release build was running, but the bundle finished at 23:41. After the DELL came back online, the
  release app started on KDE Wayland and `org.kde.StatusNotifierWatcher` listed its new tray item
  (`org.kde.StatusNotifierItem-<pid>-1/StatusNotifierItem`); no plugin init errors were logged
  (`flutter_local_notifications` initialized without error). The start/stop popup, close-to-tray hide and
  Quit action were checked later in the real GUI (see below). The temporary copy `~/tmp/pd-phase6` on the
  DELL was removed.
- `docs/LINK_PROTOCOL.md` is now the final small v1 (D-042): mutual HMAC-SHA256 authentication, JSON
  lines, and only `status`, `notifications.list` and `apps.foreground`; clipboard was removed in the
  fresh-eyes review. A malformed request with no valid id returns `id: null`. Dismiss, launch, file
  transfer, streaming and virtual displays are not in v1; per-app windows use scrcpy from the host
  (D-043).
- **Remaining for Phase 6:** `flutter_rust_bridge` stays deferred (D-029 review), macOS build/test, GPU
  acceleration (D-028), and the 1.0 release (version bump, remove or replace `v0.1.0`). The tray and
  notification live checks are recorded below.

### Companion app, per-app windows and live Link test (2026-12-20)
- **Fresh-eyes review changes (D-041 to D-043):** Link v1 now has mutual HMAC-SHA256, `status`,
  `notifications.list` and `apps.foreground` only (clipboard removed), and returns `id: null` for a
  malformed request with no valid id. Host crate `crates/pocketdroid-link-protocol` and CLI `link`
  commands (`install`, `start`, `status`, `notifications`, `foreground`) were added; `link install`
  installs the APK, writes the secret through a 0600 host temp file with `adb push` (never on a shell
  command line), sets the device file mode, saves `link_secret` and starts the app. A failed app MAC
  rotates the secret, restarts the app and retries once.
- **Companion app:** `companion/` is a Kotlin app (package `org.pocketdroid.link`, version 1.0.0, min
  Android 10, target 35, no `INTERNET` permission, no telemetry, no stored history). `LinkService` is a
  foreground service on the Android abstract local socket `pocketdroid_link`; `LinkNotificationListener`
  reads active notifications; `MainActivity` shows Notification access and Usage access states and opens
  the Android settings pages. Debug and unsigned release APKs build on the DELL.
- **Per-app windows:** `crates/pocketdroid-core/src/scrcpy.rs` finds scrcpy (`POCKETDROID_SCRCPY`, next to
  `pocketdroid`, then `PATH`), validates package/title/serial/display and detaches it. Android 13+ gets
  `--new-display=WxH/DPI --start-app=<package> --no-vd-system-decorations`; older Android launches the
  app and mirrors the main screen. CLI: `pocketdroid app-window <instance> <package>`. GUI: **Open in
  window** per app and the Pocketdroid Link card on the Apps page.
- **Live test on the DELL (LineageOS 24.0 x86_64, KVM, Android 17, scrcpy 5.0.1, KDE Wayland):**
  `POCKETDROID_HOME=~/tmp/pd-live` created `LinkTest`; the first automatic setup failed at USB debugging
  and `pocketdroid setup LinkTest` finished (`Setup: done`). Headless start booted (`Booted: yes`,
  fast KVM). `link install --apk ~/tmp/pd-link/pocketdroid-link-debug.apk` installed and started Link;
  adb granted the notification listener and usage access. `link status` reported app 1.0.0, Android 17
  (API 37), notification and usage access allowed; `link notifications --limit 5` listed active
  notifications; `link foreground` returned `com.android.settings` and later `org.pocketdroid.link`.
  A wrong `link_secret` in `instance.toml` was rotated and the retry succeeded (`ROTATED`). `app-window
  LinkTest org.pocketdroid.link --json` reported `mode: virtual_display`, scrcpy PID alive after 10 s,
  and Android showed a 1280x800 @ 240 dpi virtual display owned by scrcpy. The release Link card and
  Open in window button were clicked through later in the real GUI (see the real-GUI section below).
- **Two bugs found and fixed by the live test:** (1) Android refuses a TCP `ServerSocket` without the
  `INTERNET` permission, even on loopback, so Link moved from `127.0.0.1:47321` to the abstract local
  socket `pocketdroid_link` with `adb forward tcp:0 localabstract:pocketdroid_link`; the app still has no
  `INTERNET` permission. (2) The pushed secret file was owned by `shell` in shared storage, so mode 0600
  blocked the app from reading it; the host now sets mode 0644 (the `Android/data/<package>` folder keeps
  other apps out). The companion also now accepts only 64 lowercase hex characters, as the protocol
  says.
- **Second fresh-eyes review (later 2026-12-20):** companion socket reads now set `socket.soTimeout =
  15_000`, so an idle local client cannot hold a handler thread forever. The host pushes the secret to
  `link_secret.new`, checks every adb step (`mkdir`, `push`, `chmod 644`, `mv`) and only then renames it
  to `link_secret`, so the app never reads a partial file and a failed chmod or rename stops `install`
  with a clear error. The CLI retries transient local connection errors (`ConnectionClosed`/`Io`) for up
  to 2.5 s, fixing the first `link status` right after `link install`. Stale "loopback/port" texts in
  `MainActivity`, `AndroidManifest.xml`, `LinkService` comment, `companion/README.md` and docs were
  replaced with local-socket wording.
- **Checks after the fixes (DELL), repeated after the second review:** `cargo test --workspace` passed
  (27 + 33 + 8 tests, 0 failed),
  `cargo build --release -p pocketdroid-cli` passed, `flutter analyze --no-pub` found no issues,
  `flutter test --no-pub` passed 37 tests with 3 skipped, `flutter build linux --release` passed; the
  debug and unsigned release companion APKs built. `Cargo.lock` md5 `ff9d1370ffbb9a9c4204d9f49b1dfc57`
  did not change.
- **Second DELL live Link test (after the review):** fresh `LinkTest` on LineageOS 24.0 (Android 17):
  `link status`, `link notifications --limit 5` and `link foreground` all returned `ok: true` immediately
  after `link install` (the 2.5 s connect retry worked). The device folder held only `link_secret` (64
  bytes, mode `0644`, owner `shell`); no `link_secret.new` remained. A wrong secret in `instance.toml`
  was rotated and the retry succeeded; `app-window` again reported `mode: virtual_display`. The instance
  and temp files were removed again.
- **GALLAGHER LineageOS 20 build:** the first build ended at 03:55 because `weekly-reboot.timer`
  rebooted GALLAGHER at 03:55:31 (not a build crash). The real pre-reboot error was `ninja: outputs
  should be files, not directories: out/target/product/virtio_x86_64/obj/KERNEL_OBJ`: `vendor/lineage/
  build/tasks/kernel.mk` defined make targets for directories, and kati turned them into ninja edges
  after the directory already existed. Patched `kernel.mk` on GALLAGHER to remove the directory-target
  rules and run `mkdir -p` inside the recipes (`KERNEL_OUT`, helper defconfig targets, recovery). Swap
  `/home/user/swap-lineage20` (24 GiB, plus 2 GiB `/swapfile`) is active again after the reboot. The
  build was restarted in tmux `lineage20` at 09:27 EST; it regenerated the 728 MB build ninja file
  (the `KERNEL_OBJ` edge is gone from the new file) and is running ninja (slow on 11 GiB RAM/low CPU,
  -j2). The jarvis systemd user unit
  `pocketdroid-lineage20-watch` was recreated and is active; it sends one Telegram message when the
  session ends. Output images/SHA-256 are not ready yet. Next `weekly-reboot.timer` run is 2026-12-27
  03:55 EST.
- **Cleanup:** `LinkTest` stopped and deleted, `~/tmp/pd-live`, `~/tmp/pd-phase6`, test scripts and logs
  removed on the DELL after the checks; `~/tmp/pd-link` APKs kept for later tests.
- **Not tested:** Android 10–12 paths and the older app-window mirror path are unit-tested only;
  Windows/macOS Link and per-app windows are untested. (The earlier Phase 6 test used the debug APK; the
  release APK is now signed and tested, see D-044.)

### Real-GUI checks: Link card, Open in window, tray and notifications (2026-12-20, DELL)
- **Setup:** Linux release GUI (`~/tmp/pd-phase6/gui/build/linux/x64/release/bundle/pocketdroid_gui`)
  with `GDK_BACKEND=x11`, `POCKETDROID_HOME=~/tmp/pd-gui`, `POCKETDROID_CLI=~/tmp/pd-phase6/target/release/pocketdroid`,
  the extracted QEMU modules in `QEMU_MODULE_DIR`/`LD_LIBRARY_PATH`, and `pocketdroid-link.apk` beside
  the CLI. The test instance `GuiLink` (LineageOS 24.0, Android 17, KVM) was created, set up, started
  headless, and had Link installed with Notification access and Usage access allowed via adb. The KDE
  Plasma desktop was 1366×768; XTest clicks on the XWayland window and `spectacle` screenshots were used.
- **Apps page and Link card:** the Apps page showed `GuiLink`, the `org.pocketdroid.link` row and the
  Pocketdroid Link card with `Version 1.0.0 on Android 17 (API 37).`, `Notification access: Allowed` and
  `Usage access: Allowed`. **Refresh Link** reloaded the same status; **Install Link** showed `Installed
  Pocketdroid Link on "GuiLink".`; **Start Link** showed `Started Pocketdroid Link on "GuiLink".`;
  **Show notifications** opened `Active notifications` showing `Pocketdroid Link (org.pocketdroid.link)` /
  `Pocketdroid Link is ready` and the Android notification list; **Foreground app** showed `Foreground app:
  org.pocketdroid.link`.
- **Open in window:** the **Open in window** button next to `org.pocketdroid.link` opened a window
  `org.pocketdroid.link on GuiLink` showing the Link app in a virtual display: the app text `It listens
  only on a local socket that adb can reach.`, service state `Listening on local socket pocketdroid_link`,
  and both permissions `Granted`. `/usr/bin/scrcpy -s 127.0.0.1:37979 --no-audio
  --window-title=org.pocketdroid.link on GuiLink --new-display=1280x800/240
  --start-app=org.pocketdroid.link --no-vd-system-decorations` was running. The scrcpy window was on
  native Wayland; XTest could not click its close button, so the helper scrcpy process was stopped at
  cleanup.
- **Start/stop notifications:** clicking **Stop** on the GuiLink card stopped the instance (card showed
  `Stopped` with Start / Start with frame / Start in background). Clicking **Start in background** started
  it again (`Running`, `Background (no window)`, `Fast (KVM)`). `dbus-monitor` saw
  `org.freedesktop.Notifications.Notify` from app `pocketdroid_gui` for both: `Android stopped` /
  `GuiLink stopped.` and `Android started` / `GuiLink is running.`, each with the `default` action
  `Open Pocketdroid`. **The KDE popups did not show at first because Do Not Disturb was active on the
  DELL**: `org.freedesktop.Notifications.Inhibited` was `true` and `~/.config/plasmanotifyrc` had
  `[DoNotDisturb] Until=2027,11,22,...`. In a follow-up check (later 2026-12-20) DND was turned off
  briefly with the Plasma shortcut `toggle do not disturb`: with a non-fullscreen Pocketdroid window
  active, `Inhibited` became `false`, and a new `PopTest` instance (LineageOS 24.0, `--no-setup`, created
  only for this test) was started with **Start in background** and stopped with **Stop**. Screenshots
  showed both popups on screen: `pocketdroid_gui` / `Android started` / `PopTest is running.` and
  `pocketdroid_gui` / `Android stopped` / `PopTest stopped.`, each with a close X. DND was then turned back
  on, and `~/.config/plasmanotifyrc` was restored to its exact original content (SHA-256
  `6a418d67c95ec9908198308a42c7f0526819115c189d66fbde8bd8ae6fd00dfd`, with `[DoNotDisturb]
  Until=2027,11,22,15,37,41.65` and `NotificationSoundsMuted=true`); `Inhibited` is `true` again. Note:
  the DELL had a fullscreen Parsec window active while Pocketdroid was hidden, which also sets
  `Inhibited` to `true` (KDE `WhenFullscreen` default); that setting was not changed.
- **Close-to-tray hide, Show and Quit:** clicking the window close X hid the window (the X11 window became
  unmapped). The GUI process stayed alive, the tray item stayed registered
  (`org.kde.StatusNotifierItem-143521-1/StatusNotifierItem`, tooltip `Pocketdroid`), and the app called
  Notify with `Pocketdroid is still running` / `Choose Show Pocketdroid in the tray menu to open the
  window, or Quit Pocketdroid to exit.` A second close hid the window again without a second notification
  (one-time notice). The tray menu (`com.canonical.dbusmenu` on `/StatusNotifierItem/Menu`) had items
  `Show Pocketdroid` and `Quit Pocketdroid`. Activating **Show Pocketdroid** through the tray menu mapped
  and focused the window again; activating **Quit Pocketdroid** exited the GUI process and removed the
  tray item. The tray menu items were activated through the tray's DBus menu interface (same click event
  as a panel menu click), not by physical mouse clicks on the KDE panel.
- **Cleanup:** `GuiLink` and `PopTest` stopped and deleted; `~/tmp/pd-gui`, `~/tmp/pd-pop`,
  `~/tmp/pd-phase6` (including the copied APK), the DND config backup, scripts, logs and screenshots were
  removed on the DELL; no QEMU, scrcpy or GUI process was left. `~/tmp/pd-link` APKs were kept.

### Known limits
- Every catalog old version installs automatically on DELL KVM (all 12 entries). Zorin OS KVM and ROG WHPX
  (Windows) were tested with Android-x86 4.4 and 1.6 only; prebuilt reuse was tested on 4.4 on both. The
  prebuilt cache is written only after an automatic install, not from a disk installed by hand.
  Experimental 1.6–4.3 builds may not boot or run modern apps after install, and their welcome screens were
  not finished (adb stays offline until they are). macOS legacy timing is untested.
- Android 10–15 images are planned as own LineageOS virtio builds before 1.0 (D-040); no image is in the
  catalog yet. CM-x86 13.0 is not listed (no published SHA-256), so the current range is 4.4–9.0 old images +
  LineageOS 16/17.
- Old images have no automatic welcome-screen setup, 800×600 graphics and a ~15 s stop when Android does
  not answer ACPI powerdown (Pocketdroid falls back to QMP quit). Some old images (for example Android-x86
  4.4.4) include Google apps already; the Add-ons page shows that state. Prebuilt old images live in each
  user's local cache only; they are not uploaded with releases yet.
- The repository is private until the 1.0 release (D-037). `v0.1.0` does not contain Phase 5 or the
  old-image work; nothing new is pushed yet.
- The Apps page shows package names only and needs a running instance with adb; Install APK uses a typed
  path, not a file picker. Install APK was not tested in the real GUI on an old Android-x86 image (the 4.4
  test image package manager hung); the Apps real GUI test used LineageOS 24.0.
- The Add-ons page only shows states and manual steps; it never changes Android. SuperSU steps need a custom
  recovery that Pocketdroid does not provide yet. Compatibility is fixed in code: GApps `OpenGApps` on
  Android 4.4–11 and `MindTheGapps` on Android 16–17, microG on Android 4.4+, Magisk on Android 7.0+,
  SuperSU v2.82 on Android 2.3–7.1. The real GUI test used Android-x86 4.4.4; the SuperSU warning on Android
  7.0/7.1 was covered by unit/widget tests only.
- Tray and desktop notifications are implemented and tested in the real GUI on the DELL: close hides to
  the tray, the notice is shown once, Show restores, Quit exits, and start/stop call desktop
  notifications. The start/stop popups were checked with KDE Do Not Disturb turned off briefly: both
  showed on screen; DND was turned back on and its original config restored. The close button always
  hides to the tray; there is no setting yet to quit on close. Windows and macOS tray/notifications are
  not tested.
- Link v1 and per-app windows were tested live on the DELL with LineageOS 24.0; the signed release APK
  was installed and passed install, same-key reinstall, status, notifications and foreground checks
  (D-044), and an earlier live test used the debug APK. Android 10–12 paths (app-window mirror mode,
  older permission screens) were only covered by unit tests. The Link GUI card and **Open in window**
  button were clicked through in the real GUI on the DELL (see the real-GUI section above). Windows and
  macOS were not tested.

## Link release APK signing (2026-12-20)
- `companion/app/build.gradle.kts` now signs the release APK when `companion/keystore.properties` exists;
  `.gitignore` excludes `keystore.properties` and `*.jks`/`*.keystore` (D-044).
- A 4096-bit RSA key (`pocketdroid-link`, valid until 2054) is stored on jarvis at
  `~/.config/pocketdroid/link-release.jks` with its random password in owner-only
  `~/.config/pocketdroid/keystore.properties`. Certificate SHA-256:
  `3000418d667853ebe747dd2190d57dcb98d78f915cd3d5f25b8834dab8dfbe06`.
- Built signed release APK on DELL with JDK 17 + SDK 35; `apksigner verify --print-certs` says `Verifies`
  with APK Signature Scheme v2 (v1/v3 false) and the certificate above. File SHA-256
  `bba37261d77804c860a68b2971bcd14427ca0dc5535fcdadefa91fc091b45352`; saved to
  `dist/pocketdroid-link-1.0.0-release.apk` (gitignored). Keystore copy and build temp on DELL removed.
- Fresh-eyes review: `backend.rs` now probes `egl-headless` only for hardware headless/framed starts;
  keystores are also ignored in `companion/.gitignore`; `docs/LINK_PROTOCOL.md` says Link is not in the
  public `v0.1.0` release yet. Backend-vm tests repeated: 29 passed.
- Live test with the signed release APK (DELL, fresh LineageOS 24.0 VM, KVM, Android 17/API 37): `link
  install` returned ok and started Link; a second `link install` (same-key reinstall) returned ok. `link
  status` reported app `1.0.0`, protocol 1, Android 17; after adb grants, `notificationAccess` and
  `usageAccess` were true. `link notifications --limit 5` listed Link's "Pocketdroid Link is ready" and
  a system notification; `link foreground` returned `org.pocketdroid.link`. The VM was stopped and
  deleted; DELL `~/tmp/pd-linktest` and jarvis test logs were removed.
- Not checked: Android 10–12 release behavior (unit tests only).

## GPU hardware re-check (2026-12-20, DELL + ROG)
Goal: make `--gpu hardware` work beyond the old experimental `sdl,gl=on` path (D-028). Test image:
LineageOS 24.0 `virtio_x86_64` (SHA-256 `bb045088…`, same as the catalog entry). Results:
- **Code bug found and fixed:** hardware mode in headless or framed mode passed `-display none` with
  `virtio-gpu-gl-pci`; QEMU rejects that with "The display backend does not have OpenGL support enabled".
  `gpu_choice` now uses `-display egl-headless,gl=on` when QEMU lists `egl-headless` (`qemu -display help`),
  and `backend.rs` stops with error `gpu_unavailable` plus a plain fix when it does not. New unit tests cover
  hardware headless and framed args; backend-vm tests: 29 passed. Windowed hardware keeps `sdl,gl=on`.
- **DELL (Intel HD 520, KVM, QEMU 11.1.4):** `virtio-gpu-gl-pci` + `sdl,gl=on` boots Android
  (`sys.boot_completed=1` in 53 s, QEMU alive) but the QEMU window shows only the placeholder `Display output
  is not active.` and no Android UI. QMP screendump says `no surface`; QEMU logs
  `vrend_renderer_transfer_internal: context error reported 7 "android.display" IOV data size exceeds
  resource capacity`; guest serial shows `udmabuf` denials for RenderThread and `llvmpipe` processes. This
  QEMU has no `egl-headless` module, so hardware headless/framed now stops with `gpu_unavailable`. Software
  mode works and shows the kernel console in QMP.
- **ROG (AMD Radeon, WHPX, QEMU 11.1.0):** tests ran in the desktop session through a temporary scheduled
  task. Reproduced `sdl,gl=on` crash at 28 s and `gtk,gl=on` crash at 19 s. `sdl,gl=es` (ANGLE) fails at
  start with `qemu_gl_create_compile_shader` (with `virtio-gpu-gl-pci` and `virtio-vga-gl`); `gtk,gl=es` is
  not supported and crashes like `gl=on`. QEMU keeps only the last `-display`, so combining GTK/SDL with an
  EGL display gave no window. `egl-headless,gl=on` stays alive and reaches `sys.boot_completed=1` in about
  130-143 s; VNC port opens, but the VNC frame is black and QMP screendump says `no surface`. QEMU logs
  repeated `virtio_gpu_virgl_process_cmd: ctrl 0x103, error 0x1203`.
- **Outcome:** hardware GPU remains experimental and off by default; the default software mode is still the
  usable choice. Not a 1.0 blocker. Test VMs, temp images, helper scripts, scheduled tasks and screenshots
  were removed from both PCs.

## 1.0 release prep (2026-12-20/21, in progress; no push or publish yet)
- **Version:** workspace `Cargo.toml`/`Cargo.lock`, GUI `pubspec.yaml` (`1.0.0+1`), GUI test fixture and Inno
  Setup `MyAppVersion` are now `1.0.0` (D-045). `cargo check --workspace` passed and the release CLI printed
  `pocketdroid 1.0.0` on DELL. The real Linux and Windows Flutter bundles are built (below).
- **Signed Link APK bundling:** `installers/linux/build-bundle.sh` and
  `installers/windows/build-bundle.ps1` now require the signed Link APK (default
  `dist/pocketdroid-link-1.0.0-release.apk`; override with `--link-apk` / `-LinkApk` or
  `POCKETDROID_LINK_APK`). They copy it into the app folder as `pocketdroid-link.apk` beside `pocketdroid` /
  `pocketdroid.exe`; the CLI already searches there, so `link install` and the GUI Link card use it without
  `--apk`. The Linux tar, Windows ZIP, `dist/windows/app` and `Pocketdroid-Setup.exe` include it.
- **Smoke checks with fake GUI bundles:** Linux bundle on DELL and Windows bundle on ROG each produced an
  archive/app folder with `pocketdroid-link.apk` (SHA-256 `bba37261…45352`) and failed clearly when the APK
  was missing; DELL/ROG temp folders were removed. `bash -n` passed. The real bundles are below.
- **Real Linux bundle (2026-12-21, DELL):** Flutter 3.50.2 `flutter build linux --release` passed; then
  `installers/linux/build-bundle.sh` built `dist/linux/pocketdroid-linux-x86_64.tar.gz` (12 MB, SHA-256
  `bb09446182efa4a4cdece583972c15a0c837c4d900584d095b613b62e45eea49`; `sha256sum -c` OK). Extracted contents:
  `pocketdroid` (prints `pocketdroid 1.0.0`; `versions` lists bliss-14/15/16), `pocketdroid_gui`, Flutter
  `data/`, `pocketdroid-link.apk` with SHA-256 `bba37261…45352` (same as the signed APK), LICENSE and README.
  The GUI window was not started on a desktop and the installed bundle was not run yet.
- **Real Windows bundle and installer (2026-12-21, ROG):** Flutter 3.50.2 `flutter build windows --release`
  first stopped on missing `atlbase.h`; installed the VS Build Tools component
  `Microsoft.VisualStudio.Component.VC.ATL` (exit 0, header present) and the rebuild passed. Then
  `installers/windows/build-bundle.ps1` built `dist/windows/pocketdroid-windows-x64.zip` (14 MB, SHA-256
  `8ea63896f1486b0e31df7717d5770891d714bc613826988f0da6916984152f1a`, matches the `.sha256` file),
  `dist/windows/app/` and Inno Setup 6 `ISCC.exe` built `dist/windows/Pocketdroid-Setup.exe` (12 MB, SHA-256
  `57064d5d8b293e6382fad3d4fc9f41b2423ff8b8e7e9db1ab6af3f870b137e4a`). The app folder and ZIP contain 23
  entries: `pocketdroid.exe` (prints `pocketdroid 1.0.0`; `versions` lists bliss-14/15/16),
  `pocketdroid_gui.exe`, `pocketdroid-link.apk` with SHA-256 `bba37261…45352` (same as the signed APK),
  Flutter `data/`, DLLs, LICENSE and README. Copies are in jarvis `dist/windows/`.
- **Windows installer test (2026-12-21, ROG):** ran `Pocketdroid-Setup.exe` with `/VERYSILENT
  /SUPPRESSMSGBOXES /NORESTART /TASKS=` (QEMU and launch tasks off); exit 0. Installed to
  `%LOCALAPPDATA%\Programs\Pocketdroid` with all app files and the uninstaller; `pocketdroid-link.apk`
  SHA-256 `bba37261…45352`; `pocketdroid.exe --version` = `pocketdroid 1.0.0` and `versions` lists
  bliss-14/15/16; GUI was not running; the PATH entry had the app folder; the log had no QEMU or launch
  commands. Uninstall (`unins000.exe /VERYSILENT`) exit 0: app folder, PATH entry and uninstall registry key
  were removed. The existing `%LOCALAPPDATA%\Pocketdroid` data folder was already there before the test and
  was left alone; temp files were removed.
- **Linux GUI bundle window test (2026-12-21, DELL KDE Wayland):** extracted `dist/linux/pocketdroid-linux-x86_64.tar.gz`
  to a temp folder with a test `POCKETDROID_HOME` holding two instances (`ReleaseCheck` lineage-24.0 and
  `BlissCheck` bliss-16). Started `./pocketdroid_gui` in the user's Wayland session with `POCKETDROID_CLI`
  unset and the bundle not on PATH; the active-window screenshot (spectacle) showed the Pocketdroid window with
  "My Androids", both instance cards (`Bliss OS 16`, `Bliss OS 1280×800`, `Stopped`, `Installed`; `LineageOS
  24.0`, `Desktop 1280×800`, `Stopped`, `Setup done`) and the core warning banner from `doctor`. The GUI was
  closed after the check; the temp bundle, test home and screenshot were removed. The GUI used its bundled
  `pocketdroid` next to it. No buttons were clicked.
- **Local commit:** the 1.0 prep, Bliss OS work and these docs are committed locally as `661c0aa` (2026-12-21).
  Nothing is pushed or published.
- **Remaining release steps (only on explicit user ask):** push `main`, remove or replace the hidden `v0.1.0`
  release, make the repo public and publish release 1.0 with the built Linux and Windows assets.

## LineageOS 20 image test (2026-12-20/21, DELL KVM, Q35, 4 GB RAM, QEMU 11.1.4)
Goal: boot the finished LineageOS 20 (`virtio_x86_64`, Android 13) image in a VM and check the basics.
- **Image from GALLAGHER build:** `lineage_virtio_x86_64-ota-eng.user.zip` 722 MB, SHA-256
  `0107c3379d6210b0d74aab1a86847b3f322124880c7f009d7e9d551e25bbf133`. A hand-made FAT32 installer image
  (`lineage-install.img`, 795 MB, SHA-256 `6d654139df39f6f3f6c778ee19226d89516c5159e1f4f965bbd1be12559943e6`)
  boots GRUB + Lineage recovery UI (Version 20.0, product `virtio_x86_64`).
- **Stock install fails:** recovery "Apply update" shows only "Apply from ADB". Recovery's volume manager
  cannot read `/sys/.../sda/device/vendor` (SELinux denies `recovery` read of sysfs), so the USB FAT install
  volume is not listed; ADB sideload stays offline because QEMU has no USB gadget (functionfs). fastbootd
  starts and answers over TCP, but every partition lookup fails because `/dev/block/by-name` links do not
  exist.
- **Stock disk boot fails:** first-stage init cannot find `/dev/block/by-name/super` and panics ("Failed to
  mount required partitions early"). Root cause: the image cmdline has `androidboot.boot_devices=any`
  (`device/virt/virt-common/BoardConfigVirtCommon.mk`), but Android 13 init only creates
  `/dev/block/by-name` links for devices that match `boot_devices`; the Q35 virtio-blk PCI device name is
  `pci0000:00/0000:00:02.0` (or another slot). This also breaks `/dev/block/by-name/misc` and EFI handling
  in recovery.
- **Test-only workaround (not in the repo):** built `super.img` host-side from the OTA `.new.dat.br` +
  transfer lists (`sdat2img.py`, `lpmake`) and wrote `super`, `boot.img` and `EFI.img` at the GPT offsets
  directly. Patched the EFI `grub.cfg` cmdline to `androidboot.boot_devices=pci0000:00/0000:00:01.0`,
  `androidboot.graphics=swiftshader`, `androidboot.nobootanim=1`; the VM used `-device virtio-gpu-pci`
  (QEMU module from the extracted prefix). The VM also needs the `androidboot.install=1` path only for the
  installer image.
- **Graphics:** with `-vga std` (no virtio-gpu) or with virtio-gpu and default graphics, SurfaceFlinger
  aborts (signal 6) 4 times and init reboots to recovery. With `virtio-gpu-pci` + `swiftshader`, Android
  reaches `sys.boot_completed=1` in about 22 s (one early SurfaceFlinger abort at ~9 s, then it restarts).
- **Works (checked via QMP screenshots and input):** setup wizard to launcher, built-in apps (Browser,
  Calculator, Calendar, Camera, Clock, Contacts, Files, Gallery, Music, Recorder, AudioFX, Settings),
  Settings pages, display 1280x800, mouse/tablet input, DHCP network (IP 10.0.2.15 + IPv6), storage view
  (8 GB total, 4.1 GB system), version `20-20261220-UNOFFICIAL-virtio_x86_64` (Android 13,
  `TQ3A.230901.001 test-keys`).
- **Fails or missing:** no Wi-Fi and no Bluetooth (About phone shows unavailable; setup skips network), no
  battery ("Problem reading the battery meter"), default time zone GMT-11 Samoa and clock not synced,
  adbd stopped (no adb shell checks), camera and sound not testable (VM has no such devices).
- All test VMs, images, scripts and screenshots were removed from DELL, GALLAGHER and jarvis.

## Prebuilt Bliss OS ISO test (2026-12-21, DELL KVM, i440fx `pc`, QEMU 11.1.4)
Goal: test if prebuilt Bliss OS images (BlissLabs SourceForge archives, x86_64, FOSS Generic) work for
Pocketdroid's legacy BIOS + ISO path, so Android 11–13 may not need long LineageOS builds. VM: 4 GB RAM, 4 cores,
16 GB qcow2 IDE disk, 1280x800, QEMU args copied from `qemu.rs` `build_legacy_args` (SeaBIOS `pc`, IDE disk +
CD-ROM, e1000, `usb-tablet`/`usb-kbd`, `-vga std`).
- **ISOs tested (size, SHA-256):** Bliss 16.9.7 Android 13 `Bliss-v16.9.7-x86_64-OFFICIAL-foss-20241011.iso`
  (2,342,518,784; `735cb962ec6bd92b62eb82a812831a38d79a0dfdf12b7973d2d0f7ab001ba68e`), Bliss 15.9.2 Android
  12L `Bliss-v15.9.2-x86_64-OFFICIAL-foss-20241011.iso` (2,019,557,376;
  `686d53f5f270ac2924430a88f9fb94085936a45fcff849044fade792fa39739b`), Bliss 14.10.3 Android 11
  `Bliss-v14.10.3-x86_64-OFFICIAL-foss-20241012.iso` (2,040,528,896;
  `44e4144a3d31f8233a5826b6a5079c4514589286a2f9b59bdf8d303d10e8f577`).
- **ISO boot and installer:** all three boot the GRUB menu at 640x480 in legacy BIOS mode (entries: Live CD,
  PC-Mode (Intel), PC-Mode (Intel) w/ FFMPEG, Installation, VM and other options). There is no `^I` hotkey;
  Installation is Down×3 + Enter. The installer is the Android-x86 text installer (720x400, blue dialogs) modified
  by BlissLabs. Flow differs from Android-x86 4.4+: "Choose Partition" has no `/dev/sda` entry and lists
  Create/Modify partitions, Setup userdata partition, Restart the installer, Open command-line shell; the cursor
  starts on Restart (Enter restarts the installer), so use hotkey `c` + Enter for Create/Modify partitions. Then
  "switch to gdisk?" -> default No (Enter); cfdisk "Select label type" defaults to gpt -> Down + Enter for dos (MBR,
  used for SeaBIOS). The rest matches the existing flow: cfdisk n/ret/ret/b/shift+w/y/e/s/ret/wait/q, Enter on sda1,
  Down + Enter for ext4, format confirm No -> Left + Enter. Bliss 15 and 16 ask "customize the formatted drive name?"
  (default BlissOS_ on 15/16, BlissOS on 14; Enter skips; this research note first missed the Bliss 14 dialog,
  confirmed in the implementation test below). All three ask "prepare for OTA update? This operation will
  double the system size!" (default Yes -> Right + Enter for No) and "install Grub2 bootloader?" (default Skip ->
  Left + Enter for Yes). No EFI GRUB question and no read-write question in BIOS mode. Install ends with the
  "Congratulations! BlissOS-X is installed successfully" dialog. Installed disk uses 5.1 GB of 16 GB; layout is
  `/boot` + `/android-<date>/{data,initrd.img,kernel,system.img}` + graphical GRUB2 menu (1024x768, ~5 s, entries
  with FFMPEG, PC-Mode, VM Options, Debugging, Advanced options).
- **Graphics and boot:** with only `-vga std` the installed disk boots the kernel (Bliss 16.9.7: 6.1.112-gloria-xanmod1)
  but Android does not finish: screen stays on the kernel console and ADB TCP 5555 stays offline (8 min on Bliss
  16). Keeping `-vga std` and adding `-device virtio-gpu-pci,id=gpu0,xres=1280,yres=800` makes Bliss 16 reach
  `sys.boot_completed=1` in about 85 s (DELL `qemu-base` lacks the module; the extracted qprefix was used, and
  `pocketdroid doctor` already asks for the desktop QEMU modules that include it). With both GPUs QMP `screendump`
  of the default display is black; use `screendump` with `device: gpu0` or `adb exec-out screencap`. Window and VNC
  mode with two GPUs were not tested. In inner GRUB Debugging -> Debug the root shell showed no `/dev/dri` and
  SurfaceFlinger aborted with "Binder driver could not be opened" (debug init shell stage); the exact cause of the
  `-vga std`-only failure is not proven.
- **Basics with virtio-gpu-pci:** Bliss 16.9.7 = Android 13, SDK 33, build `TQ3A.230901.001.C1`, model `Generic
  Android-x86_64`, build type user, 1280x800 at 160 dpi, eth0 DHCP 10.0.2.15 + IPv6, adb over TCP authorized
  (`ro.adb.secure=0`), 318 packages (5 third-party: KernelSU, Amaze File Manager, OpenCamera, Termux, Xtr
  keymapper). First screen is "Select a Home app" (Taskbar for Bliss OS, Launcher3, Smart Dock); picking Launcher3
  "Just once" shows the Bliss home screen. Bliss 15.9.2 = Android 12L (release 12), SDK 32, build
  `SQ3A.220705.004`, 1280x800 at 160 dpi, eth0 10.0.2.15, adb authorized, 289 packages; the home chooser lists
  Taskbar for Bliss OS, Quickstep, Smart Dock (Quickstep chosen, home screen shown). Bliss 14.10.3 = Android 11
  boots to the lock screen (seen with `screendump device=gpu0`: clock, date Mon Dec 21, keyboard and Settings
  notifications); ADB TCP stays offline because USB debugging is off by default. Bliss 14 was not unlocked or
  finished.
- **Fit for Pocketdroid:** good, with three changes: (1) add Bliss catalog entries (the three ISOs above);
  (2) legacy QEMU args for Bliss need `-vga std` plus a virtio-gpu-pci device (and a working display of that GPU
  for the user window/VNC is still to check); (3) a Bliss variant in `legacy.rs` (boot menu Down×3 + Enter, hotkey
  `c` on Choose Partition, `dos` label, optional drive-name dialog on 15/16, OTA No, GRUB2 Yes, no EFI/read-write
  prompts), with messages saying BlissOS. Bliss 15/16 have adb ready after boot, so Pocketdroid `shell`/`install`
  work without the welcome wizard; Bliss 14 needs USB debugging on (same as Android-x86 9.0). The Bliss archives
  are frozen snapshots (public images paused August 2026) and the FOSS builds have no GApps.
- **UEFI test (q35 + OVMF, Bliss 16.9.7, same ISO SHA-256):** installation and boot work. VM: `-machine q35`,
  OVMF `/usr/share/edk2/x64/OVMF_CODE.4m.fd` (non-secure-boot) with a writable copy of `OVMF_VARS.4m.fd`,
  virtio-blk disk, SATA `ide-cd` ISO, e1000, xHCI tablet/keyboard, `-vga std` + `virtio-gpu-pci,id=gpu0`.
  The ISO UEFI GRUB menu is at 1024x768 (Live, Live w/ FFMPEG, Live PC-Mode, Live PC-Mode w/ FFMPEG,
  Installation = Down×4 + Enter, VM Options, Debugging, Advanced options). The installer dialogs are 800x600.
  Flow: "WARNING: UEFI System detected" pause (OK or wait 7 s) -> "Choose Partition" menu with Create/Modify
  partitions, Restart the installer, Open command-line shell, Skip (Not Recommended). Enter on this menu gives
  "Error: This is not an EFI System Partition, please check again". A GPT disk with an EFI System partition is
  needed first: from Open command-line shell run `sgdisk --zap-all /dev/vda`,
  `sgdisk --new=1::+260M --typecode=1:EF00 --largest-new=2 --typecode=2:8300 /dev/vda`,
  `mkdosfs -n EFI /dev/vda1`, `exit` (cfdisk from Create/Modify partitions also works: label gpt, 512M
  partition, type EFI System, rest Linux filesystem). The installer restarts (normal loop) and the menu now
  lists `vda1 vfat EFI` and `vda2`; pick vda1 -> filesystem "Do not re-format" -> confirm Yes -> pick vda2 ->
  ext4 -> drive name (Enter) -> format confirm Yes -> "prepare for OTA update?" No -> copies files (~2.1 GB) ->
  "Choose EFI Boot" (Grub2 EFI Bootloader / rEFInd) -> Grub2 EFI Bootloader -> "BlissOS-16.9.7 is installed
  successfully". The installer script also has an `AUTO_INSTALL` kernel parameter whose `auto_partition` makes the
  same 260M EF00 ESP + 8300 GPT layout with sgdisk; not tested. Booting the installed disk alone under OVMF
  (no ISO) shows the installed GRUB2 graphical menu (BlissOS-16.9.7, FFMPEG, PC-Mode, VM Options, Debugging,
  Advanced options, "BlissOS at hd0,gpt1 ->") at 1024x768. The default entry boots Android 13:
  `sys.boot_completed=1` in about 85 s, SDK 33, build `TQ3A.230901.001.C1`, kernel 6.1.112-gloria-xanmod1,
  1280x800, eth0 10.0.2.15, adb device, 318 packages, `/data` on vda2 (15G, 4.6G used), home chooser "Select a
  Home app" -> Launcher3 -> Always -> Bliss home screen (seen with `adb exec-out screencap`; QMP `gpu0`
  screendump was black). The same GPU pair was used; `-vga std` only was not re-tested in UEFI. Bliss 15/14 UEFI
  were not tested. Secure Boot was off (Bliss does not support it).
- All test VM disks, ISOs, screenshots and helper scripts were removed from DELL `~/tmp/pd-bliss`,
  `~/tmp/pd-bliss-uefi` and jarvis.

## Bliss OS entries on the legacy BIOS path (2026-12-21, implementation + DELL test)
Implementation of the research above (D-046).
- **Catalog:** `bliss-16` (Bliss OS 16.9.7, Android 13), `bliss-15` (15.9.2, Android 12L) and `bliss-14`
  (14.10.3, Android 11), x86_64 FOSS Generic ISOs from SourceForge with the sizes and SHA-256 values above,
  family `Bliss OS`, license `GPL-3.0`, kind `LegacyIso`. New test `bliss_os_entries_are_legacy_isos`.
- **QEMU args:** `LaunchSpec.bliss_video` adds `-device virtio-gpu-pci,id=gpu0,xres=W,yres=H` beside
  `-vga std` for Bliss only. In framed mode the VNC option gets `,display=gpu0` so the frame window shows
  Android, not the std VGA text screen. `qmp.rs` has `screendump_ppm_device` for `device: gpu0`; the installer
  captures both screens and uses the one with more light. New QEMU test `legacy_bliss_adds_virtio_gpu_beside_vga`.
- **Installer:** Bliss variant in `legacy.rs`: boot menu Down×3 + Enter, hotkey `c`, gdisk No, `dos` label,
  dismiss the "Restarting the installer" dialog, wait for the Choose Partition list and the Choose filesystem
  screen, drive-name dialog (Enter skips; all three versions show it — Bliss 14 default `BlissOS`, 15/16
  `BlissOS_`), format confirm No -> Left + Enter, OTA No -> Right + Enter, GRUB2 Yes -> Left + Enter. A separate
  `bliss_dialog` check finds the Bliss dialogs (text on the middle row). The first Bliss 14 test stopped on the
  OTA dialog because the flow skipped the drive-name step for 14; the screenshots showed the drive-name dialog,
  and all Bliss versions now use it.
- **CLI/GUI:** version names (`Bliss OS 16`, etc.), `Screen: 1280x800 at 240 dpi (virtio GPU)`, boot-menu
  name `BlissOS` in manual-install messages, Bliss help/create text and GUI card text.
- **Tests on DELL (KVM, QEMU 11.1.4, release CLI):** `cargo test --workspace` passed on jarvis (31 + 33 + 8
  tests, 0 failed). `create Bliss16`, `create Bliss15` and `create Bliss14` each downloaded the ISO, installed
  automatically to a 4.8 GB qcow2 disk and wrote the `installed` marker. Headless `start`: Bliss 16 = Android 13,
  `Booted: yes`, 1280x800, 318 packages; Bliss 15 = Android 12, `Booted: yes`, 1280x800, 289 packages;
  Bliss 14 = `running`, `Screen: 1280x800 at 240 dpi (virtio GPU)`, `Booted: still starting` because adb is off
  by default (expected). Framed `start Bliss16`: screen stream on `127.0.0.1:5901`, VNC snapshot showed the
  Android 13 lock screen at 1280x800, adb `sys.boot_completed=1`. Framed `start Bliss14`: screen stream on
  `127.0.0.1:5901`, VNC snapshot at 100 s was black and at 155 s showed the Android 11 lock screen at 1280x800.
- **Not tested:** window mode (SDL/GTK) with two GPUs, Windows/WHPX, UEFI for Bliss 15/14 (UEFI deferred).
  Flutter on DELL (SDK at `~/.local/flutter`, 3.50.2 / Dart 3.14.2): `flutter pub get` passed (two newer-version
  notices only), `flutter analyze --no-pub` is clean after removing two unnecessary braces in `models.dart`, and
  `flutter test --no-pub` passed 37 tests with 3 skipped.
- All test instances, ISOs, prebuilt images, screenshots and helper files were removed from DELL
  `~/tmp/pd-bliss` and jarvis `/home/jarvis/tmp`.

## LineageOS TV 21.0 (Android 14) test (2026-12-22, ROG WHPX, QEMU 11.1.0)
Goal: add TV images to the catalog without needing every Android version.
- **Image:** LineageOS TV x86 21.0 `lineage-21.0-20260331-UNOFFICIAL-x86_64_tv-signed.iso` (SourceForge
  `lineageos-tv-x86`), 2,630,580,224 bytes. Downloaded on the ROG; SHA-256
  `29c44bb7bb0cb6531a11e3778377c985c4c96b881b2666fba3901e4c21d67bc2` matched the published `.sha256sum`
  file. Only Android 14 is published there, so the catalog has one TV entry (`lineage-tv-21.0`).
- **Boot:** legacy BIOS GRUB menu showed `Try LineageOS 21.0`, `Install LineageOS 21.0`, `Advanced options`
  and `Power options`, with a 30-second countdown (Down + Enter opens Install). The Install entry booted a
  1280×720 live desktop with `HOW_TO_USE.png`, `Install BlissOS`, `Monitor Settings` and `README` icons.
  Choosing `Install BlissOS` opened Calamares.
- **Installer screens:** first a bootloader dialog (`GRUB` / `None`; GRUB was chosen), then the BlissOS
  Installer Welcome page, Partitions (Erase disk / Manual partitioning, `QEMU HARDDISK 16.00 GiB (/dev/sda)`),
  a `Create a EXT4 data.img instead?` question (`No` chosen), and the Summary. The Summary showed: create an
  MSDOS partition table on `/dev/sda`, one 16383 MiB ext4 partition with boot flag, install BlissOS, install
  GRUB on `/dev/sda`. This matches `legacy_installed` detection (MBR bootable ext4).
- **Install and boot (completed 2026-12-22, ROG WHPX):** the manual Calamares install finished; Pocketdroid
  detected the installed disk (`TVTest is installed...`) and started the VM. The installed system first failed
  before `on init`: with `-cpu Westmere` on the AMD host, 32-bit `boringssl_self_test32` got SIGSEGV and
  triggered `reboot,boringssl-self-check-failed`; `/dev/binder` was never mounted and Android services aborted.
  With `-cpu EPYC` under WHPX, all 32-bit processes work (self-tests exit 0, `zygote_secondary` stays up),
  `/dev/binder` is mounted, `sys.boot_completed=1` is reached in about 54 s guest time, and a QMP screenshot
  showed the Android TV setup screen `Searching for accessories...`. `qemu.rs` now picks `EPYC` for AMD hosts
  and `Westmere` otherwise (D-036 update). TCG with `-cpu max` also passes the 32-bit tests and boots (slower).
  Automatic install is not supported for TV; `legacy.rs` skips it and the messages tell the user to install by
  hand. The ISO/installer were tested on ROG WHPX only, not Linux KVM. ROG test files and jarvis temp files
  were removed after the test.
- **Not added:** AndroidTV-x86_64 (MRDTeam) ATV9/11/13/14 ISOs. SourceForge lists that project as a 30-day
  trial with use limits; it is not a free image for the catalog.

## Next
- **1.0 published (2026-12-23, user ask):** `main` was pushed, the hidden `v0.1.0` release and tag were
  deleted, the repository `GoboVR/pocketdroid` was made public, and release `v1.0.0` was published with the
  built Linux/Windows assets (tar.gz + sha256, ZIP + sha256, `Pocketdroid-Setup.exe`), each with the signed
  Link APK bundled. The LineageOS TV additions (D-048) and the WHPX CPU fix (D-036 update) are in that
  release. The assets were rebuilt from `b6e84bb` on 2026-12-23 (Linux bundle on DELL, Windows ZIP +
  `Pocketdroid-Setup.exe` on ROG) because the first upload was built before the TV entry; the extracted CLI
  binaries contain `lineage-tv-21.0` and `EPYC`. SHA-256: Linux tar.gz `5f7e3a61…7c03`, Windows ZIP
  `694f2e09…25de`, `Pocketdroid-Setup.exe` `7b9c0061…c447`; all download links answered 200. Nothing of the
  1.0 checklist is left.
- **Scope lowered (D-047, user decisions 2026-12-21):** these wait after 1.0 and are not 1.0 blockers:
  - **macOS:** not needed and probably never made. The README says macOS is not supported and no macOS build
    is planned; it tells people with a Mac that they can work on macOS and send changes.
  - **QEMU bundling:** no. Users install QEMU with `pocketdroid install-qemu`; Pocketdroid does not bundle it.
  - **Android 10 and 14–15 images:** wait and look for images. LineageOS TV 21.0 now adds a manual-install
    Android 14 TV image (D-048); Android 10 and phone/tablet Android 14–15 are still wanted. The README asks
    people who have a working image to contact `GoboWasTaken` on Discord.
- Android 10–15 images (D-040, changed by D-047): prebuilt Bliss OS ISOs (Android 11/12L/13) now install and
  boot in the legacy BIOS path (D-046; see the Bliss OS entries section above); Bliss 16.9.7 also installs and
  boots in UEFI mode (q35 + OVMF, GPT with ESP), UEFI is deferred. Android 14–15 still have no usable prebuilt
  image (Bliss 17/20 are alpha/paused), so we are looking for images. LineageOS 20 image test (2026-12-20/21):
  stock image did not install or boot on Q35; Android booted only with test-only workarounds (host-side super
  write + patched EFI grub.cfg cmdline + virtio-gpu-pci + swiftshader). Not in the catalog.
- Build own Android 10–15 LineageOS QEMU images (D-040, deferred by D-047): kept here for later reference only.
  LineageOS 22.2 Android 15 and 21 Android 14 first,
  then 20 Android 13; research custom bring-up for Android 10–12. This needs a Linux build machine with
  64 GB RAM and 400 GB free storage for Android 14/15 (32 GB and 300 GB for Android 11+); the DELL cannot
  build them. GitHub Actions standard hosted runners are too small; the user wants no spending, so no paid
  larger runners or paid cloud servers. A free self-hosted runner on owned/family hardware is the only path.
  Parent's PC GALLAGHER (checked 2026-12-20) has Zorin OS 18.2 x86_64, an i7-7700T (4 cores/8 threads,
  SSE 4.2 + AVX), 11 GiB RAM, 2 GiB swap and 487 GiB free disk after the VMs and GogglesOS were deleted. The
  user approved a LineageOS 20 (`lineage-20.0`, `virtio_x86_64`, `user`) test build: 24 GiB swap file
  `/home/user/swap-lineage20`, LineageOS packages plus `libtinfo5`/`libncurses5` from Ubuntu 23.04 `.deb`
  files, shallow source sync, `AB_OTA_UPDATER=false`, `breakfast virtio_x86_64 user`, `m -j2 otapackage`,
  no ccache, no arm64, and no jqssun 24.0 patches. Budget: source up to 120 GiB, `out/` up to 150 GiB,
  stop below 50 GiB free; run in `tmux` and log to `build.log`. The shallow source sync started on GALLAGHER
  (2026-12-20, remote background process PID 46611; it will not notify this chat when it ends). The sudo
  setup script has finished on GALLAGHER: build packages and `libtinfo5`/`libncurses5` are installed and
  `/home/user/swap-lineage20` (24 GiB) is active with the existing 2 GiB swap (25 GiB total). A `tmux`
  session `lineage20` runs `/home/user/android/lineage/build-lineage20.sh`: it waits for the first sync to
  end, runs a quick `repo sync` recheck, checks free disk, sets `AB_OTA_UPDATER=false`, runs `breakfast
  virtio_x86_64 user` and `m -j2 otapackage`, logs to `build.log`, and writes the output SHA-256 values on
  success. The first sync ended at 23:51 EST on 2026-12-19 and the recheck passed (`RESYNC_EXIT=0`).
  `breakfast` first failed because the LineageOS 20 manifest lacked the virtio device projects; its
  `roomservice.py` step fetched `device/virt/virtio_x86_64`, `device/virt/virtio-common`,
  `device/virt/virt-common`, `kernel/virt/virtio` and `prebuilts/bootmgr`
  (`.repo/local_manifests/roomservice.xml`), then `breakfast` succeeded (`BREAKFAST_EXIT=0`) and
  `m -j2 otapackage` ran until 12:03 EST on 2026-12-20, then failed at 43% (48488/110480) in host tool
  `objtool`: `ld.lld: undefined symbol: __isoc23_strtol/__isoc23_strtoul/__isoc23_strtoull`. Cause:
  `kernel/virt/virtio/tools/lib/subcmd/Makefile` replaced CFLAGS without the glibc 2.17 sysroot flags from
  `HOSTCFLAGS`, so it compiled against Ubuntu 24.04 glibc headers and linked against old glibc. Patched that
  Makefile locally to append `CFLAGS += $(HOSTCFLAGS)` (backup `Makefile.subcmd.orig`); resumed at 12:26 EST
  in tmux `lineage20` with `resume-lineage20.sh` (skips the first repo sync, logs to `build.log`, same output
  SHA-256 step). The fix worked: `objtool` built at 12:45 EST and the build continued; at 12:54 EST it was compiling
  `hardware/interfaces` (1224/61993). The Telegram watcher service was started again after it exited at the
  12:03 failure. A systemd user service
  on jarvis (`pocketdroid-lineage20-watch`, script `/home/jarvis/bin/pocketdroid-lineage20-watch`) watches
  the `lineage20` tmux session and sends one Telegram message with success or failure when it ends. Test
  on DELL KVM and ROG WHPX after the build, then pin SHA-256 and size in the catalog and host the images.
- GPU hardware mode stays experimental and off by default after the 2026-12-20 re-test (D-028; no usable
  hardware display yet on DELL or ROG).
- CM-x86 13.0 needs a published SHA-256.
- Finish with the 1.0 release: build release assets with the signed Link APK bundled, remove or replace the
  hidden `v0.1.0` release, make the repo public and publish (including hosted prebuilt old images if the
  user wants them) only on explicit user ask.
