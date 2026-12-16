# Status

## Phase 0 — Research and architecture (done, 2026-12-16)
- No code yet, by design.
- Done: `docs/RESEARCH.md` (Waydroid, Androidbox, WSA-Next, Magisk, KernelSU-Next, DroidNest, LineageOS versions
  and images, NikGapps/MindTheGapps/microG, virtualization/GPU, scrcpy, adb, Flutter/FRB, installers/CI, name
  check), `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `README.md`, `LICENSE` (GPL-3.0),
  `THIRD_PARTY_LICENSES.md`.
- Chosen VM stack: **QEMU + LineageOS official `virtio_*` prebuilt images** (details D-003).
- User changes after the Phase 0 report (all recorded in DECISIONS.md):
  - D-016: KernelSU-Next dropped; root is Magisk only.
  - D-017: Waydroid dropped; QEMU VM is the only backend. Linux uses QEMU/KVM.
  - D-018: Linux gets the GUI app, installed by a one-line shell installer (not CLI-first).
  - D-019/020: jqssun images confirmed; GApps (community x86_64) recommended creation-only option, or microG +
    F-Droid + Aurora Store preinstalled, or none.
  - D-021: Windows installer unsigned; SmartScreen steps in README.
  - D-022: GitHub repo `GoboVR/pocketdroid` created, initial commit pushed.
- Checks: no build or tests in this phase (docs only).

## Next: Phase 1 — Rust core, CLI and Linux VM backend
- Backend trait, VM (QEMU) backend booting LineageOS 24.0 in QEMU/KVM on the DELL (CachyOS), CLI commands.
- Builds run on the DELL laptop over SSH (user confirmed the laptop is on).
