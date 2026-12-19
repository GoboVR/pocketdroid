# Pocketdroid

![License: GPL v3](https://img.shields.io/badge/license-GPLv3-blue)
![Platform: Windows 11 / Linux / macOS (experimental)](https://img.shields.io/badge/platform-Windows%2011%20%7C%20Linux%20%7C%20macOS%20(experimental)-555)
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

> **Status: Phase 1 (Rust core, CLI, Linux QEMU/KVM backend), Phase 2 (Windows QEMU/WHPX backend, window
> mode), the creation-time pre-setup (D-026) and the initial Flutter desktop GUI shell (Phase 3) are done.**
> Tested on Linux (KVM, Phase 1) and on a Windows 11 handheld (WHPX); the GUI release was built and launched
> on the ROG and on the DELL (Linux, 2026-12-19), while the macOS GUI build is not tested yet. Apps, add-ons,
> tray, notifications, installers and the companion app come in later phases. See
> [docs/STATUS.md](docs/STATUS.md) for what works now.

## First run

When you create an instance, Pocketdroid asks three questions (or takes them as flags):

- **Language**, for example `en-US` or `de-DE` (default `en-US`).
- **Theme**: `dark` or `light` (default `dark`).
- **Time zone**, an IANA name such as `Europe/Berlin` or `UTC` (default: this PC's time zone on Linux/macOS,
  otherwise `UTC`).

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
23.2 (x86_64, 1280x800) on Linux. Other LineageOS versions, arm64 images and other screen sizes may need an
update (D-026 in [docs/DECISIONS.md](docs/DECISIONS.md)).

### Windows notes
- Pocketdroid needs **Windows Hypervisor Platform** for good speed. If it is off, `pocketdroid doctor` shows the
  command to turn it on (run it as administrator, then restart Windows). Without it the VM runs very slowly.
- The first time adb starts in your desktop session, **Windows Firewall** may ask whether `adb.exe` may use
  the network. Pocketdroid only uses adb on 127.0.0.1. Click **Allow** or **Cancel**; if a command seems stuck
  while this prompt is open, answer the prompt first.
- `--gpu hardware` is experimental: on some Windows GPU drivers (seen with AMD) it crashes QEMU. The default
  `auto` (software graphics inside Android) works and is the recommended choice. See D-028.
- On Windows, window mode uses QEMU's GTK window when the QEMU build has it. An SDL window can freeze the VM
  when another window covers it; without GTK, Pocketdroid falls back to SDL.

## Desktop app (GUI)

The Flutter desktop app lives in `gui/`. It uses the same `pocketdroid` CLI through `--json` (D-029), so keep
the `pocketdroid` binary next to the app or set `POCKETDROID_CLI`.

The first GUI shell:
- Lists Android instances and creates one with a wizard (name, LineageOS version, language, dark/light look,
  time zone, automatic setup). Simple mode hides CPU, RAM, storage, architecture and GPU choices.
- Starts (window or background), stops, pauses and resumes instances; renames, copies or deletes them (with a
  confirm prompt); finishes setup for an unfinished instance.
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
fix, a release GUI **Start** in window booted Android on the ROG (2026-12-18). See `docs/STATUS.md`.

Linux (`flutter build linux`) was built and launched on the DELL (2026-12-19), and Linux window mode booted
to the LineageOS welcome screen. macOS (`flutter build macos`) is generated but not tested yet. Apps,
add-ons, tray, notifications and installers are not in this shell yet.

## Plan in one minute

- **Windows 11** (main target): Flutter GUI, QEMU virtual-machine backend, `.exe` installer.
- **Linux** (second target): Flutter GUI, QEMU/KVM virtual-machine backend, installed by a one-line `.sh` script
  you run in a terminal.
- **macOS**: Flutter GUI + QEMU virtual-machine backend, built by GitHub Actions, marked **experimental and
  untested**.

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
