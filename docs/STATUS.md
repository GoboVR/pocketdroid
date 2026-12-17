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

## Next after Phase 2
- Add the creation-time setup (D-026): Pocketdroid asks language, theme, time zone at create, then pre-sets-up
  Android after the first boot (finish welcome screen, USB debugging, allow key, shut down) so the user does not
  have to.
- Look at GPU acceleration again in a later phase (ANGLE/EGL or software GL with QEMU on Windows, test on more
  GPUs; D-028).
- Start the Flutter GUI (Phase 3+ per the plan).
