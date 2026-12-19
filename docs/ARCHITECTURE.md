# Pocketdroid architecture

Status: updated 2026-12-17 — Phase 1 (core, QEMU backend, CLI), Phase 2 (Windows/WHPX), the creation-time
pre-setup and the initial Flutter GUI shell (`gui/`) are built (see `docs/STATUS.md`). Remaining phases are still
plans. Details marked **(prototype)** must be proven on the ROG / DELL before we depend on them.

First-run note (D-024, D-026): the LineageOS image is a user build with ADB Trade-In Mode before the welcome
screen is finished, and adb is switched off after setup until USB debugging is enabled. The planned pre-setup
step uses QMP screen capture + input events to finish the welcome screen, enable USB debugging and allow the
PC's adb key during instance creation, so the user never has to touch the Android welcome screen.

## 1. Shape

```
┌────────────────────────────┐     ┌──────────────────────────┐
│ Flutter GUI                 │     │ pocketdroid CLI          │
│ Windows, Linux, macOS       │     │  --json for scripts      │
└─────────────┬───────────────┘     └────────────┬─────────────┘
              │ flutter_rust_bridge 2.x          │
┌─────────────▼──────────────────────────────────▼─────────────┐
│ pocketdroid-core: instance model, Backend trait, add-ons,    │
│ downloads, checksums, adb, snapshots, events, plain errors    │
│   ├─ pocketdroid-backend-vm     (QEMU + LineageOS virtio)     │
│   ├─ pocketdroid-daemon         (background/tray service)     │
│   └─ pocketdroid-link-protocol  (host side of the link)       │
└───────────────┬───────────────────────────────────────────────┘
                │ process spawn (no shell), monitored PIDs
    ┌───────────▼────────────────────────────┐
    │ qemu-system-x86_64 / qemu-system-aarch64│
    │ (qcow2 + OVMF + virtio + QMP)           │
    └───────────┬────────────────────────────┘
                │ adb (127.0.0.1:<port>) + adb-forwarded socket
        ┌───────▼───────────────────────────────────────┐
        │ Pocketdroid Link (Kotlin companion, APK)      │
        │ notifications, app catalog, virtual displays, │
        │ clipboard, files, status, remote actions      │
        └───────────────────────────────────────────────┘
```

One shared Rust core. The GUI and CLI call the same functions, so they behave the same.

Current GUI adapter (D-029): `gui/` calls `pocketdroid --json` as a subprocess for now; `flutter_rust_bridge`
remains the planned long-term bridge. The GUI also uses the standalone `material_ui` 1.x package on Flutter 3.50.

There is **one backend** now: the QEMU virtual-machine backend. The `Backend` trait stays, so another backend can
be added later, but nothing else is planned.

## 2. Crates (Rust workspace)

| Crate | Job |
|---|---|
| `pocketdroid-core` | `Backend` trait, instances, settings, templates, groups, add-on manifest engine, download manager (resumable, speed, SHA-256, mirrors), archive safety (zip-slip), adb/platform-tools manager, process ownership, error type with plain messages + `fix` hint, event stream |
| `pocketdroid-backend-vm` | QEMU backend: image cache, instance disk (qcow2 overlay), QEMU args per OS/accel/GPU, GTK (Windows) or SDL window, or headless, snapshots (QMP/qcow2), port allocation, fastboot/sideload automation (prototype), pause via QMP |
| `pocketdroid-cli` | `list create start stop delete clone backup restore install push pull shell adb screenshot record launch addon status doctor update setup`, `--json`, coloured friendly help |
| `pocketdroid-daemon` | Background service: keeps instances running without a window, tray/menu-bar IPC, start-at-login, start-instance-at-login, notifications bridge |
| `pocketdroid-link-protocol` | Message framing, auth (per-instance secret), typed messages |
| `pocketdroid-frb` (small) | flutter_rust_bridge API surface used by the GUI |
| `companion/` (Kotlin, not Rust) | "Pocketdroid Link" Android app |
| `gui/` (Flutter) | Desktop GUI for Windows, Linux and macOS: wizard, Instances, Apps, Add-ons, Settings, Help; Simple/Advanced mode, themes, large text |

## 3. Backend trait (draft)

```rust
pub trait Backend: Send + Sync {
    fn kind(&self) -> BackendKind;                       // Vm (extensible)
    fn capabilities(&self) -> Capabilities;              // multi_instance, pause, snapshots,
                                                         // export_import, per_app_windows, root_kinds…
    fn supported_versions(&self) -> Vec<VersionInfo>;    // LineageOS/Android versions
    fn host_check(&self) -> HostCheck;                   // KVM/WHPX/HVF, fixes with actions

    fn create(&self, req: CreateInstance) -> Result<Instance>;
    fn start(&self, id: &InstanceId, opts: StartOptions) -> Result<()>;  // window/headless/eco
    fn stop(&self, id: &InstanceId, mode: StopMode) -> Result<()>;
    fn restart(&self, id: &InstanceId) -> Result<()>;
    fn pause(&self, id: &InstanceId) -> Result<()>;      // QMP stop
    fn status(&self, id: &InstanceId) -> Result<InstanceState>;
    fn clone(&self, id: &InstanceId, new_name: &str) -> Result<Instance>;
    fn rename(&self, id: &InstanceId, new_name: &str) -> Result<()>;
    fn delete(&self, id: &InstanceId) -> Result<()>;

    fn snapshot(&self, id: &InstanceId, name: &str) -> Result<Snapshot>;
    fn snapshots(&self, id: &InstanceId) -> Result<Vec<Snapshot>>;
    fn rollback(&self, id: &InstanceId, snap: &SnapshotId) -> Result<()>;
    fn delete_snapshot(&self, id: &InstanceId, snap: &SnapshotId) -> Result<()>;

    fn backup(&self, id: &InstanceId, to: &Path) -> Result<()>;
    fn restore(&self, from: &Path, name: &str) -> Result<Instance>;
    fn export(&self, id: &InstanceId, to: &Path) -> Result<()>;            // single file
    fn import(&self, from: &Path) -> Result<Instance>;

    fn addons_available(&self, id: &InstanceId) -> Result<Vec<AddonState>>;
    fn addon_install(&self, id: &InstanceId, addon: &AddonId, opts: AddonOpts) -> Result<()>;
    fn addon_remove(&self, id: &InstanceId, addon: &AddonId) -> Result<()>;

    fn adb_endpoint(&self, id: &InstanceId) -> Result<AdbEndpoint>;       // 127.0.0.1:<port>
    fn shell(&self, id: &InstanceId, cmd: &[String]) -> Result<ShellSession>;
    fn logcat(&self, id: &InstanceId, filter: LogFilter) -> Result<LogStream>;
    fn forward(&self, id: &InstanceId, spec: &str) -> Result<()>;

    fn apps(&self, id: &InstanceId) -> Result<Vec<AppInfo>>;              // names, icons, packages
    fn install_package(&self, id: &InstanceId, file: &Path, progress: ProgressSink) -> Result<()>;
    fn uninstall_app(&self, id: &InstanceId, pkg: &str) -> Result<()>;
    fn clear_app_data(&self, id: &InstanceId, pkg: &str) -> Result<()>;
    fn launch_app(&self, id: &InstanceId, pkg: &str, window: WindowMode) -> Result<()>;

    fn push_file / pull_file / screenshot / record / fake_location / set_dpi / set_rotation …
    fn diagnostics(&self, id: Option<&InstanceId>) -> Result<DiagnosticsReport>;
}
```

Anything a backend cannot do is reported through `capabilities()`; the UI hides or disables the control and says
why in plain words. Nothing is silently skipped.

## 4. VM backend (Windows, Linux, macOS) — **QEMU + LineageOS `virtio_*` image**

- **Engine:** QEMU (`qemu-system-x86_64`, GPL-2.0, bundled or auto-downloaded; on Apple Silicon
  `qemu-system-aarch64`).
- **Guest:** LineageOS official `virtio_x86_64` build (and `virtio_arm64only` on Apple Silicon) from
  `jqssun/android-lineage-qemu` GitHub releases (GPL-3.0, attested). Versions: LineageOS 24.0 (Android 17,
  recommended) and 23.2 (Android 16).
- **Machine:** q35 + OVMF UEFI, virtio-blk, virtio-net with `hostfwd tcp:127.0.0.1:<port>-:5555` for adb,
  virtio-tablet/keyboard, virtio-gpu. Each instance has its own qcow2 overlay on top of the shared read-only
  image, so instances are separate and cheap.
- **Acceleration:** KVM (Linux), WHPX (Windows; enable feature + reboot with "Fix it for me"), HVF (macOS, same
  arch). Software TCG only as last resort with a clear slow-mode warning.
- **GPU:** try virgl (`virtio-vga-gl` + `-display sdl,gl=on`); on Windows use a virgl-enabled QEMU build
  **(prototype)**; on macOS, UTM-style patched QEMU **(prototype)**. Fallback chain: virgl → 2D virtio-vga →
  software rendering inside Android. The diagnostics screen reports which renderer is active.
- **Window:** one QEMU window per instance by default (GTK on Windows, SDL on Linux/macOS; D-030).
  Pause/resume via QMP; snapshots via qcow2/QMP; `-display none` for background instances.
- **Linux:** same backend with KVM. GUI and CLI.
- **macOS:** arm64 VM on Apple Silicon; x86_64 VM on Intel. Built by GitHub Actions; labelled
  **experimental / untested**.

## 5. Instance model and data layout

Default data folder (user can move it in Settings):
- Windows: `%LOCALAPPDATA%\Pocketdroid`
- Linux: `$XDG_DATA_HOME/pocketdroid` (`~/.local/share/pocketdroid`)
- macOS: `~/Library/Application Support/Pocketdroid`

```
<data>/
  config.toml                  global settings (simple mode, theme, mirrors, notifications, data dir)
  addons/catalog.json          downloaded/updated add-on manifest (signed/checksummed)
  cache/
    images/<version>/<arch>/   LineageOS image zip + base disk after verify
    platform-tools/<ver>/      adb, fastboot
    qemu/<ver>/                QEMU binaries (Windows/macOS)
    addons/<id>/<ver>/         verified add-on downloads
  instances/<id>/
    instance.toml              name, version, cpu, ram, storage, dpi, orientation, gpu mode,
                               refresh rate, language, profile, group, link secret (0600)
    disk.qcow2                 per-instance qcow2 overlay (backing file = cached base)
    snapshots/
    shortcuts.json             installed host shortcuts for this instance
  logs/
  exports/
```

- `id` is a random UUID; name is unique and shown to the user. Renaming does not move data.
- Every instance gets its own **Link secret** (32 random bytes) at creation.
- Writes to config use temp file + rename; a lock file stops two Pocketdroid processes changing the same instance.

## 6. Downloads, mirrors, updates

- All downloads: HTTPS only (`rustls`), resumable via HTTP Range, progress + speed events, SHA-256 verified
  against the manifest/source; `.part` files; corrupt/partial files are repaired (re-fetch) instead of crashing.
- Mirrors: user-configurable list for images/add-ons/platform-tools; each mirror entry carries its own checksum.
- Update checker is **opt-in**, checks GitHub releases only, sends no identifiers.
- Archive unpack: reject absolute paths, `..` components, symlinks escaping the target, and unknown compression
  bombs (zip-slip guard + size cap).

## 7. Add-ons

- Manifest-driven (`docs/ADDONS.md` in Phase 4): `id, name, version, description, plain_explainer, license,
  applies_to {lineage versions, arch}, requires_reboot, install_later (yes/no), conflict rules,
  steps[] {download, verify sha256, install method}, uninstall steps`.
- Built-in add-ons:
  - **Google apps (GApps)** — creation-only with the required warning. Community x86_64 package (MindTheGapps
    x86_64 fork or LiteGapps), clearly labelled. **Recommended unless you know what you are doing.**
  - **microG** — creation-only alternative: microG + F-Droid + Aurora Store preinstalled (like LineageOS for
    microG, plus Aurora Store), clearly labelled as the open-source option for people who know what they are
    doing.
  - **Root** — Magisk only, one choice, removable and reversible.
  - Optional: ad-blocking DNS, open-source browser, file manager, keyboard + keymap, custom launcher.
- Add-ons are never installed silently: every step has a preview and a confirm.

## 8. Companion app (Pocketdroid Link)

- Kotlin Android app, minimal permissions, no exported network listeners; listens only on a localhost TCP socket
  that the host reaches through `adb forward`. Per-instance secret authenticates every connection. Final
  protocol in `docs/LINK_PROTOCOL.md` (Phase 5).
- Installation: installed via adb at first boot with granted permissions where possible; placing it in the
  system image is a Phase 5 experiment (`adb root` + remount on the userdebug build, or image rebuild).
- Notification listener, usage stats (foreground app), clipboard bridge, file bridge, status, remote actions,
  virtual displays (via scrcpy server), root helper (shows whether Magisk is active and explains root).

## 9. Security model

- Never kill a process we did not start: each instance records PID + start time + marker; we only signal our own.
- No shell: `std::process::Command` with argument arrays, never `sh -c` with user text.
- Checksums for every download; HTTPS only; zip-slip and symlink checks; per-instance secret files `0600`.
- Companion: no external network listener, no telemetry, short auditable code, allowlisted permissions.
- Root and GApps are explicit opt-ins with plain warnings; root is reversible.
- Diagnostics export redacts the link secret and tokens.

## 10. CLI and GUI parity

Every GUI action is a core call, and every core call has a CLI subcommand with `--json`. Planned CLI surface:
`list create start stop delete clone backup restore install push pull shell adb screenshot record launch addon
status doctor update setup` plus `group`, `snapshot`, `export`, `import`, `preset`, `apps`, `forward`,
`logcat`, `notify`, `keymap`.

## 11. Testing plan

- Unit tests in `pocketdroid-core`: manifest parsing, checksum/resume state machine, zip-slip guard, port
  allocator, QEMU argument builder per OS/accel/GPU mode, config/instance serialization, error-to-plain-text.
- Backend integration: VM backend on DELL (KVM) and ROG (WHPX) by running real instances and checking
  `sys.boot_completed=1`.
- E2E on ROG: install `.exe`, run wizard, create instance, boot, install APK by drag-drop, launch, stop.
- CI (GitHub Actions): Linux, Windows, macOS builds; Rust tests; Flutter analyze/test; artifact upload; macOS
  `.dmg` labelled experimental.
