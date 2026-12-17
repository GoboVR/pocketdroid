# Status

## Phase 0 — Research and architecture (done, 2026-12-16)
- Docs only: `docs/RESEARCH.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `README.md`, `LICENSE`,
  `THIRD_PARTY_LICENSES.md`.
- Chosen VM stack: **QEMU + LineageOS official `virtio_*` prebuilt images** (D-003).
- User changes after the Phase 0 report: KernelSU-Next dropped (D-016), Waydroid dropped (D-017), Linux GUI with
  a one-line installer (D-018), jqssun images confirmed (D-019), GApps/microG choices (D-020), unsigned Windows
  installer (D-021), GitHub repo created and pushed (D-022).

## Phase 1 — Rust core, CLI and Linux VM backend (in progress, 2026-12-16)
Done so far:
- Workspace: `pocketdroid-core`, `pocketdroid-backend-vm`, `pocketdroid-cli` (all GPL-3.0-or-later).
- Core: data folders and movable data dir, instance config, name rules, resumable downloads (`curl`, `.part`,
  speed/progress, SHA-256 + size check, mirrors, repair), safe zip extraction (zip-slip, symlink and size guards),
  adb/platform-tools discovery + on-demand verified download from Google's repository XML, process ownership
  checks (only ever signals Pocketdroid's own QEMU).
- VM backend: pinned LineageOS 24.0 / 23.2 image catalog (x86_64 and arm64, SHA-256 + exact size), image
  download/unpack, per-instance qcow2 overlays (system + userdata) and UEFI vars, QEMU argument builder (q35,
  OVMF, virtio-blk/net/gpu, localhost-only hostfwd, QMP on localhost), qemu-img operations, start/stop/pause/
  resume/status/clone/rename/delete, doctor checks (QEMU + devices, firmware, KVM, disk, writable folder, adb).
- CLI: `list versions create start stop restart pause resume status delete clone rename shell adb install push
  pull screenshot logcat doctor info`, global `--json` and `--yes`, plain errors with "How to fix".
- CI workflow runs `cargo test`, `cargo build` and `--help` on ubuntu-latest, windows-latest, macos-latest.
- Tests: 16 unit tests (core, backend-vm, QMP against a mock server) pass on Linux and Windows in CI
  (macos runner was still queued at the time of writing).
- Manual boot test on the DELL (CachyOS, QEMU 11.1.4, KVM): the LineageOS 24.0 `virtio_x86_64` image boots with
  our exact device set to `sys.boot_completed=1`. Found: (1) CachyOS `qemu-base` lacks `virtio-gpu-pci`, the
  `qemu-desktop` package is needed (doctor reports this); (2) LineageOS 24.0 user builds limit adb before the
  Android welcome screen is done (ADB Trade-In Mode, D-024). Normal adb works after the setup screen or after
  `adb shell tradeinmode evaluate` (test only; forces a factory reset on next boot).

Not yet done in Phase 1:
- End-to-end CLI test on the DELL (`doctor → create → start → status → shell/install → stop → delete`): blocked
  because the DELL went offline on Tailscale during the build and did not come back.
- Real-platform builds are checked by CI only so far; no build on the ROG yet (Phase 2).

Next: finish the DELL end-to-end test when the laptop is back, then Phase 2 (Windows/ROG: WHPX, GPU acceleration).
