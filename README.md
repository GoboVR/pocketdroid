# Pocketdroid

![License: GPL v3](https://img.shields.io/badge/license-GPLv3-blue)
![Platform: Windows 11 / Linux](https://img.shields.io/badge/platform-Windows%2011%20%7C%20Linux-555)
![macOS: help wanted](https://img.shields.io/badge/macOS-help%20wanted-lightgrey)
![Language: Rust + Flutter](https://img.shields.io/badge/language-Rust%20%2B%20Flutter-orange)
![AI-assisted](https://img.shields.io/badge/AI--assisted-Codebuff-blue)
![Last commit](https://img.shields.io/github/last-commit/GoboVR/pocketdroid)

> [!WARNING]
> **AI-assisted.** This project was written with an AI coding assistant and only lightly reviewed by a human.
> Pocketdroid starts virtual machines and can install system-level add-ons (root, Google apps) into them.
> Read the code before you trust it, and test it in a sandbox first if you plan to use it for anything sensitive.
>
> **Windows SmartScreen:** the installer is **not code-signed**. Windows may show "Windows protected your PC".
> Click **More info**, then **Run anyway**.

Pocketdroid is a free, open-source (GPL-3.0), ad-free, no-telemetry, cross-platform manager for
[LineageOS](https://lineageos.org/) Android virtual machines. It is built to be simple enough to install from a
link and use without a terminal.

## Status

GitHub release `v1.0.0` (2026-12-23) is published with the Linux and Windows downloads. It includes the Rust
core and CLI, the QEMU backend on Windows/Linux, automatic pre-setup, the Flutter desktop GUI, one-click
installers, QEMU setup, reusable ready images, screen shapes and the phone/tablet frame window, old Android
images (4.4–9.0 with legacy BIOS + ISO boot, CM-x86 14.1 and experimental 1.6–4.3), apps and add-ons, tray
and notifications, per-app windows, Bliss OS 14–16, LineageOS TV 21.0 (Android 14) and the signed Pocketdroid
Link companion app (D-044). Automatic install is tested on every automatic catalog entry on Linux (KVM),
and the app also runs on a Windows 11 handheld (WHPX). The earlier `v0.1.0` release was removed. macOS is not
supported and no macOS build is planned (D-047). LineageOS TV 21.0 is a manual-install image (D-048);
Android 10 and phone/tablet Android 14–15 still have no working image, and we are looking for them (D-047).
See [docs/STATUS.md](docs/STATUS.md) for what works now.

## Install

**Windows 11** (unsigned; see the SmartScreen note above): download and run
[`Pocketdroid-Setup.exe`](https://github.com/GoboVR/pocketdroid/releases/latest/download/Pocketdroid-Setup.exe)
from the release. For the script installer, download
[`install.cmd`](https://raw.githubusercontent.com/GoboVR/pocketdroid/main/installers/windows/install.cmd)
and double-click it (or run `install.cmd -From <file-or-url>`). Both put the Flutter app and the
`pocketdroid` command in your user folder (`%LOCALAPPDATA%\Programs\Pocketdroid`), add the folder to your
PATH, and install QEMU with winget when it is missing (the Inno Setup installer runs
`pocketdroid install-qemu` as a checked task; the Start Menu shortcut is optional and off by default). The
script installer also supports `-From <file-or-url>`, `-Shortcuts`, `-NoQemu`, `-NoPath`, `-Uninstall` and
`-Purge`.

**Linux** — one line in a terminal:

```
curl -fsSL https://raw.githubusercontent.com/GoboVR/pocketdroid/main/installers/linux/install.sh | sh
```

It checks the archive SHA-256, installs the GUI bundle and the CLI together in `~/.local/opt/pocketdroid`,
adds `pocketdroid` and `pocketdroid-gui` to `~/.local/bin` and a **Pocketdroid** entry to the app menu. When
QEMU or the UEFI firmware is missing it asks on the terminal before running your package manager with sudo
(never silently, and it skips safely without a terminal). Options: `--from <file-or-url>`, `--no-qemu`,
`--uninstall`, `--purge`, `--prefix <dir>`.

**QEMU later or by hand:** Pocketdroid does not bundle QEMU (D-047). Run `pocketdroid install-qemu` (add
`--dry-run` to see the command). It picks the right command for this PC: winget on Windows, Homebrew on macOS, or the Linux package manager (pacman, apt,
dnf or zypper) with sudo or pkexec. `pocketdroid doctor` checks the PC and points to it when QEMU is missing or
incomplete.

**Release assets:** release `v1.0.0` has the default download names
`pocketdroid-linux-x86_64.tar.gz` (+ `.sha256`), `pocketdroid-windows-x64.zip` (+ `.sha256`) and
`Pocketdroid-Setup.exe`, so the links above work. The assets also bundle the
signed Pocketdroid Link APK as `pocketdroid-link.apk` beside the CLI in the Linux archive, Windows ZIP and
Setup.exe. Build new assets with `installers/linux/build-bundle.sh`, `installers/windows/build-bundle.ps1`
and Inno Setup (`installers/windows/pocketdroid.iss`). Both bundle scripts need the signed Link APK
(default `dist/pocketdroid-link-1.0.0-release.apk`, or `--link-apk` / `-LinkApk`).

## First run

When you create an instance, Pocketdroid asks four questions (or takes them as flags):

- **Language**, for example `en-US` or `de-DE` (default `en-US`).
- **Theme**: `dark` or `light` (default `dark`).
- **Time zone**, an IANA name such as `Europe/Berlin` or `UTC` (default: this PC's time zone on Linux/macOS,
  otherwise `UTC`).
- **Screen shape**: `desktop` 1280×800 @ 240 dpi (default), `phone` 720×1560 @ 320 dpi or `tablet`
  1200×1920 @ 240 dpi. CLI: `--display phone|tablet|desktop` or a custom `WIDTHxHEIGHT@DPI`.

`pocketdroid create` then sets up Android for you, without a window and without taps (this takes a few
minutes on the first boot): it starts Android once, finishes the LineageOS welcome screen through QEMU's
control port (QMP), turns on USB debugging, taps Allow for this PC, applies the chosen language, theme and time
zone with adb, checks that Android reports setup complete, and shuts the instance down. When it finishes it
says:

```
<name> is ready. USB debugging is on and this PC is allowed.
```

From then on, `shell`, `install`, `screenshot` and the other adb commands work as soon as Android boots.
`pocketdroid status "<name>"` also shows Language, Theme, Time zone and `Setup: done`.

If the automatic setup cannot match the Android screen (for example a different LineageOS version):

- The command says so, and `pocketdroid status "<name>"` shows `Setup: not finished (run pocketdroid setup
  <name>)`.
- Start it with a window (`pocketdroid start "<name>"`), finish the Android welcome screen once (you can skip
  Google and Wi-Fi), then turn on USB debugging: Settings > About phone > tap **Build number** 7 times,
  Settings > System > Developer options > **USB debugging**. When Android asks "Allow USB debugging?", tick
  "Always allow from this computer" and tap **Allow**.
- You can also run `pocketdroid setup "<name>"` on a stopped instance to try the automatic steps again; if
  Android is already at the home or lock screen, it skips the welcome screen. If USB debugging and this PC's adb
  key already work (for example after you did the steps above by hand), it also skips the Settings steps and
  just applies the saved language, theme and time zone. `pocketdroid create --no-setup ...` skips the automatic
  setup completely and you do the steps above by hand.

The automatic pre-setup is tested on LineageOS 24.0 (x86_64, 1280x800) on Windows and Linux, and on LineageOS
23.2 (x86_64, 1280x800) on Linux. The automatic setup always runs at 1280×800; for a phone or tablet
instance it then sets the chosen size and density with `adb shell wm size` and `wm density` (tested with
phone 720×1560 @ 320 dpi on Linux). Other LineageOS versions and arm64 images may need an update (D-026,
D-034 in [docs/DECISIONS.md](docs/DECISIONS.md)).

After a setup finishes, Pocketdroid keeps a clean **ready image** of that new Android (no apps, no personal
data) in the local image cache. New instances with the same LineageOS image, screen size/DPI, language,
theme, time zone and storage copy the ready image and are ready right away, without the slow first boot and
another automatic setup. A different image or setting misses the cache and runs the normal setup once
(D-032 in [docs/DECISIONS.md](docs/DECISIONS.md)).

### Bliss OS, LineageOS TV and old Android images (4.4–9.0, experimental 1.6–4.3)

Older Android versions use ISO images with legacy BIOS boot. **Bliss OS** 16.9.7 (Android 13), 15.9.2
(Android 12L) and 14.10.3 (Android 11) are prebuilt FOSS Generic x86_64 ISOs from SourceForge:
`pocketdroid create "<name>" --version bliss-16` (or `bliss-15`, `bliss-14`) downloads the ISO once with
SHA-256 check, installs it to the instance disk with the automatic installer and boots Android. Bliss uses
standard VGA for boot and the installer plus a virtio GPU at 1280×800 for Android; the frame viewer shows
the Android screen. Bliss 15 and 16 have adb ready after boot; Bliss 14 boots to the lock screen and needs
USB debugging turned on by hand. The Bliss images are archived builds without Google apps and get no
updates.

**LineageOS TV** 21.0 (Android 14, Android TV interface) is a signed community ISO from SourceForge:
`pocketdroid create "<name>" --version lineage-tv-21.0` downloads the ISO once with SHA-256 check. It
installs by hand: start it in a window, pick **Install LineageOS 21.0** in the boot menu, open **Install
BlissOS** on the desktop, then choose **GRUB** and **Erase disk**, and click **Install** and **Finish**.
Start it again after the install; Pocketdroid boots the installed disk. The manual install and first boot
were tested on Windows WHPX; the first boot shows the Android TV setup screen. This is an alpha build
without Google apps and has no automatic setup; turn on USB debugging by hand if you want adb.

Android-x86 or CM-x86 ISO images use legacy BIOS boot and 800×600 graphics. `pocketdroid create "<name>"
--version android-x86-4.4` (or `android-x86-9.0`, etc.) downloads the ISO once with SHA-256 check, boots the
installer without a window and installs Android to the instance disk. These catalog entries install
automatically: Bliss OS 14, 15, 16, Android-x86 1.6, 2.2, 3.2, 4.0, 4.3, 4.4, 5.1, 6.0, 7.1, 8.1, 9.0 and
CM-x86 14.1 (tested on Linux KVM). After the automatic install, Pocketdroid keeps a **prebuilt image** of
the installed disk in the local image cache (`cache/images/<version>/<arch>/prebuilt/`); new instances
with the same version, architecture and storage copy it and skip the installer. If the automatic install
does not match (for example on another QEMU or Windows), start the instance in a window, choose
**Installation** in the BlissOS or Android-x86 boot menu and install it by hand. Old images have no automatic
welcome-screen setup: finish the first screens once in the window and turn on USB debugging by hand. The
**Experimental** entries (Android 1.6–4.3) may not boot or run modern apps. CM-x86 13.0 is not listed (only
SHA-1 is published). Android 10 and phone/tablet Android 14–15 still have no working image. We are looking
for images for them: if you have one that works in QEMU, contact `GoboWasTaken` on Discord (D-047).

### Windows notes

- Pocketdroid needs **Windows Hypervisor Platform** for good speed. If it is off, `pocketdroid doctor` shows the
  command to turn it on (run it as administrator, then restart Windows). Without it the VM runs very slowly.
- The first time adb starts in your desktop session, **Windows Firewall** may ask whether `adb.exe` may use
  the network. Pocketdroid only uses adb on 127.0.0.1. Click **Allow** or **Cancel**; if a command seems stuck
  while this prompt is open, answer the prompt first.
- `--gpu hardware` is experimental: on some Windows GPU drivers (seen with AMD) it crashes QEMU. On current
  tests with LineageOS 24.0 the hardware display was not usable on the DELL (Intel) or the ROG (AMD) either.
  The default `auto` (software graphics inside Android) works and is the recommended choice. Headless and
  framed hardware starts use QEMU's `egl-headless` display when the QEMU build has it; otherwise they stop
  with a plain error. See D-028.
- On Windows, window mode uses QEMU's GTK window when the QEMU build has it. An SDL window can freeze the VM
  when another window covers it; without GTK, Pocketdroid falls back to SDL.

## Desktop app (GUI)

The Flutter desktop app lives in `gui/`. It uses the same `pocketdroid` CLI through `--json` (D-029), so keep
the `pocketdroid` binary next to the app or set `POCKETDROID_CLI`.

The GUI shell:

- Lists Android instances and creates one with a wizard (name, LineageOS version, language, dark/light look,
  time zone, screen shape, automatic setup). Simple mode hides CPU, RAM, storage, architecture and GPU
  choices.
- Starts (window, background or **Start with frame**), stops, pauses and resumes instances; renames, copies
  or deletes them (with a confirm prompt); finishes setup for an unfinished instance.
- **Start with frame** runs the VM without a QEMU window and opens a phone/tablet/desktop frame with the live
  Android screen inside, like Android Studio's device frame (tap, drag, scroll and type in it). Closing the
  frame keeps Android running; **Show screen** reopens it. From the CLI: `pocketdroid start "<name>"
  --framed` (the screen stream listens on 127.0.0.1 only).
- **Check PC** shows doctor checks with fix steps. **Settings** has theme, simple mode, large text and the data
  folder. **Help** explains the first run and the limits.

Build and test (needs Flutter 3.50+):

```
cd gui
flutter pub get
flutter analyze
flutter test
flutter build windows --release
```

The create wizard, background start, window start, Pause/Resume, Rename/Copy/Delete, Check PC and Settings
were tested in the Windows release on the ROG. Window start, Pause/Resume, Rename/Copy/Delete, Check PC and
Settings were also clicked through in the Linux release on the DELL (2026-12-19). Window mode on Windows
uses QEMU's GTK display because an SDL window can freeze the VM when another window covers it; after that
fix, a release GUI **Start** in window booted Android on the ROG (2026-12-18).

Linux (`flutter build linux`) was built and launched on the DELL (2026-12-19), and Linux window mode booted
to the LineageOS welcome screen. Phase 5 added the screen shape selector and the framed device viewer; the
live VNC frame (720×1560) and phone automatic setup were verified on the DELL, and the Linux/Windows release
builds passed, but the framed viewer was not clicked through in a real desktop GUI yet. The Apps and
Add-ons pages, the tray icon, desktop notifications, per-app windows and the Pocketdroid Link card are in
release 1.0. Old Android images (4.4–9.0, CM-x86 14.1 and experimental 1.6–4.0) use the legacy BIOS + ISO
path; automatic install was tested on Android-x86 4.4-r5 and 9.0-r2 on Linux, and the other old entries are
catalog-only. LineageOS TV 21.0 is manual-install: the full install and first boot to the Android TV setup
screen were tested on the ROG (WHPX). See [docs/STATUS.md](docs/STATUS.md).

## Plan in one minute

- **Windows 11** (main target): Flutter GUI, QEMU virtual-machine backend, `.exe` installer.
- **Linux** (second target): Flutter GUI, QEMU/KVM virtual-machine backend, installed by a one-line `.sh` script
  you run in a terminal.
- **macOS** (not supported, help wanted): no macOS build is planned. The macOS folder and code are there; if
  you have a Mac, you can work on macOS and send changes (D-047).

Every action in the GUI is also available from the `pocketdroid` command line (`--json` for scripts).

## Documentation

| File | What it covers |
|---|---|
| [docs/RESEARCH.md](docs/RESEARCH.md) | Phase 0 research: projects studied, versions, licenses, reuse/avoid, name check |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Planned crates, backend trait, instance model, data locations, security model |
| [docs/DECISIONS.md](docs/DECISIONS.md) | Choices made and why (VM stack, GApps/microG, root, pre-setup, documentation changes) |
| [docs/STATUS.md](docs/STATUS.md) | What is done after each phase, what works, what does not |
| [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) | Third-party components and their licenses |

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
