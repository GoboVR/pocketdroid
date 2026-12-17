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

> **Status: Phase 1 (Rust core, CLI, Linux QEMU/KVM backend) and Phase 2 (Windows QEMU/WHPX backend, window
> mode) are done.** Tested on Linux (KVM) and on a Windows 11 handheld (WHPX). The GUI, macOS, installers,
> add-ons and the companion app come in later phases. See [docs/STATUS.md](docs/STATUS.md) for what works now.

## First run (first boot)

When a new instance starts for the first time, Android opens its own welcome screen. Two things are needed
before the Pocketdroid commands (`shell`, `install`, `screenshot`, ...) work:

1. **Finish the Android welcome screen once** in the Android window. You can skip Google and Wi-Fi. Until you
do, Android's trade-in mode blocks PC tools (`adb`).
2. **Turn on USB debugging** in Android: Settings > About phone > tap **Build number** 7 times, then
   Settings > System > Developer options > **USB debugging**. When Android asks "Allow USB debugging?", tick
   "Always allow from this computer" and tap **Allow**.

After that, adb works until you delete the instance. A future phase adds a Pocketdroid setup wizard that does
these steps for you (see D-026 in [docs/DECISIONS.md](docs/DECISIONS.md)).

### Windows notes
- Pocketdroid needs **Windows Hypervisor Platform** for good speed. If it is off, `pocketdroid doctor` shows the
  command to turn it on (run it as administrator, then restart Windows). Without it the VM runs very slowly.
- The first time adb starts in your desktop session, **Windows Firewall** may ask whether `adb.exe` may use
  the network. Pocketdroid only uses adb on 127.0.0.1. Click **Allow** or **Cancel**; if a command seems stuck
  while this prompt is open, answer the prompt first.
- `--gpu hardware` is experimental: on some Windows GPU drivers (seen with AMD) it crashes QEMU. The default
  `auto` (software graphics inside Android) works and is the recommended choice. See D-028.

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
| [docs/DECISIONS.md](docs/DECISIONS.md) | Choices made and why (VM stack, GApps/microG, root, documentation changes) |
| [docs/STATUS.md](docs/STATUS.md) | What is done after each phase, what works, what does not |
| [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) | Third-party components and their licenses |

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
