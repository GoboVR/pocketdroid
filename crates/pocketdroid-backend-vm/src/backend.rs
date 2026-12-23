// SPDX-License-Identifier: GPL-3.0-or-later
//! The QEMU virtual-machine backend.

use crate::catalog::{self, ImageAsset, ImageKind};
use crate::presetup::{self, QmpUi};
use crate::qemu::{self, GpuMode, LaunchSpec};
use crate::qmp::Qmp;
use crate::ready_image::{self, ReadyImage};
use crate::runtime::{self, RuntimeInfo};
use pocketdroid_core::backend::{
    Backend, CreateRequest, HostCheck, InstanceState, ProgressEvent, ProgressSink, SetupOutcome,
    StartMode, StartOptions, VersionInfo,
};
use pocketdroid_core::config::Store;
use pocketdroid_core::display;
use pocketdroid_core::download::{download, DownloadSpec};
use pocketdroid_core::error::{PdError, Result};
use pocketdroid_core::instance::{
    ensure_name_free, find_instance, list_instances, load_instance_by_id, normalize_language,
    normalize_theme, now_unix, save_instance, validate_language, validate_theme, validate_timezone,
    InstanceConfig,
};
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub struct VmBackend {
    pub store: Store,
}

impl VmBackend {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    fn image_dir(&self, asset: &ImageAsset) -> PathBuf {
        self.store
            .images_dir()
            .join(asset.version_id)
            .join(asset.arch)
    }

    fn base_dir(&self, asset: &ImageAsset) -> PathBuf {
        self.image_dir(asset).join("base")
    }

    fn verified_marker(&self, asset: &ImageAsset) -> PathBuf {
        match asset.kind {
            ImageKind::UefiQcow2Zip => self.base_dir(asset).join("verified"),
            ImageKind::LegacyIso => self.image_dir(asset).join("verified"),
        }
    }

    /// Path of the downloaded ISO for a legacy BIOS image.
    pub fn iso_path(&self, asset: &ImageAsset) -> PathBuf {
        self.image_dir(asset).join(asset.file_name)
    }

    /// True when the base image is present and matches the pinned checksum marker.
    pub fn image_ready(&self, asset: &ImageAsset) -> bool {
        let marker = self.verified_marker(asset);
        let ok = fs::read_to_string(&marker)
            .map(|s| s.lines().next().map(|l| l.trim() == asset.sha256).unwrap_or(false))
            .unwrap_or(false);
        match asset.kind {
            ImageKind::UefiQcow2Zip => {
                ok && self.base_dir(asset).join("vda.qcow2").is_file()
                    && self.base_dir(asset).join("vdb.qcow2").is_file()
                    && self.base_dir(asset).join("efi_vars.fd").is_file()
            }
            ImageKind::LegacyIso => ok && self.iso_path(asset).is_file(),
        }
    }

    /// Make sure the image is downloaded and verified (and unpacked for LineageOS images).
    /// Returns the base folder for LineageOS images or the image folder for ISOs.
    pub fn ensure_image(&self, asset: &ImageAsset, progress: ProgressSink) -> Result<PathBuf> {
        if asset.kind == ImageKind::LegacyIso {
            let img_dir = self.image_dir(asset);
            if self.image_ready(asset) {
                return Ok(img_dir);
            }
            fs::create_dir_all(&img_dir)?;
            let iso = self.iso_path(asset);
            let spec = DownloadSpec {
                label: format!("{} {} (Android {}) ISO", asset.family, asset.lineage, asset.android),
                url: asset.url.to_string(),
                mirrors: self
                    .store
                    .config
                    .mirrors
                    .iter()
                    .map(|m| format!("{}/{}", m.url.trim_end_matches('/'), asset.file_name))
                    .collect(),
                sha256: asset.sha256.to_string(),
                size: asset.size,
            };
            download(&spec, &iso, progress)?;
            fs::write(self.verified_marker(asset), format!("{}\n{}\n", asset.sha256, asset.version_id))?;
            progress(ProgressEvent::Step("Android image is ready.".into()));
            progress(ProgressEvent::Done);
            return Ok(img_dir);
        }
        let base = self.base_dir(asset);
        if self.image_ready(asset) {
            return Ok(base);
        }
        let img_dir = self.image_dir(asset);
        fs::create_dir_all(&img_dir)?;
        let zip_path = img_dir.join(asset.file_name);
        let spec = DownloadSpec {
            label: format!("LineageOS {} (Android {}) image", asset.lineage, asset.android),
            url: asset.url.to_string(),
            mirrors: self
                .store
                .config
                .mirrors
                .iter()
                .map(|m| format!("{}/{}", m.url.trim_end_matches('/'), asset.file_name))
                .collect(),
            sha256: asset.sha256.to_string(),
            size: asset.size,
        };
        download(&spec, &zip_path, progress)?;

        progress(ProgressEvent::Step(
            "Unpacking the LineageOS image (this takes a moment)…".into(),
        ));
        let tmp = img_dir.join("extract-tmp");
        if tmp.exists() {
            fs::remove_dir_all(&tmp)?;
        }
        // The archive holds ~2.5 GB of disk images plus a little metadata.
        let max_total = 12 * 1024 * 1024 * 1024u64;
        pocketdroid_core::archive::extract_zip_safely(&zip_path, &tmp, max_total)?;

        let vda = find_file(&tmp, "vda.qcow2").ok_or_else(|| {
            PdError::new("archive_bad", "The LineageOS image archive did not contain the system disk.")
        })?;
        let vdb = find_file(&tmp, "vdb.qcow2").ok_or_else(|| {
            PdError::new("archive_bad", "The LineageOS image archive did not contain the data disk.")
        })?;
        let efi = find_file(&tmp, "efi_vars.fd").ok_or_else(|| {
            PdError::new("archive_bad", "The LineageOS image archive did not contain the UEFI settings file.")
        })?;
        fs::create_dir_all(&base)?;
        for (from, name) in [(&vda, "vda.qcow2"), (&vdb, "vdb.qcow2"), (&efi, "efi_vars.fd")] {
            let to = base.join(name);
            if to.exists() {
                fs::remove_file(&to)?;
            }
            fs::rename(from, &to).or_else(|_| {
                // Different drive: copy then remove.
                fs::copy(from, &to).map(|_| ()).and_then(|_| fs::remove_file(from))
            })?;
        }
        fs::write(self.verified_marker(asset), format!("{}\n{}\n", asset.sha256, asset.version_id))?;
        let _ = fs::remove_dir_all(&tmp);
        let _ = fs::remove_file(&zip_path);
        progress(ProgressEvent::Step("LineageOS image is ready.".into()));
        progress(ProgressEvent::Done);
        Ok(base)
    }

    /// Make the install disk empty again after a failed automatic install, so a manual install or
    /// a new setup starts from a clean disk.
    fn reset_legacy_disk(&self, cfg: &InstanceConfig) -> Result<()> {
        let dir = self.store.instance_dir(&cfg.id);
        fs::create_dir_all(&dir)?;
        let disk = dir.join("userdata.qcow2");
        let _ = fs::remove_file(&disk);
        let _ = fs::remove_file(dir.join("installed"));
        self.run_qemu_img(&[
            "create".into(),
            "-f".into(),
            "qcow2".into(),
            disk.display().to_string(),
            format!("{}G", cfg.storage_gb),
        ])
    }

    /// True when the legacy disk has an Android-x86 installation on it. Checks the marker file
    /// first, then the disk itself for a manual install done in the window: a bootable Linux
    /// partition with a real ext2/3/4 filesystem and boot code in the MBR (GRUB). A bare
    /// partition table after a failed install is not enough.
    fn legacy_installed(&self, id: &str) -> bool {
        let dir = self.store.instance_dir(id);
        if fs::read_to_string(dir.join("installed"))
            .map(|s| s.trim() == "ok")
            .unwrap_or(false)
        {
            return true;
        }
        let disk = dir.join("userdata.qcow2");
        if !disk.is_file() {
            return false;
        }
        let Ok(qemu_img) = qemu::qemu_img_binary() else {
            return false;
        };
        let mbr_probe = dir.join(".mbr-probe");
        let part_probe = dir.join(".part-probe");
        let _ = fs::remove_file(&mbr_probe);
        let _ = fs::remove_file(&part_probe);
        let if_disk = format!("if={}", disk.display());
        let of_mbr = format!("of={}", mbr_probe.display());
        let mbr_ok = Command::new(&qemu_img)
            .args([
                "dd", "-f", "qcow2", "-O", "raw", &if_disk, &of_mbr, "bs=512", "count=1",
            ])
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        let mut installed = false;
        if mbr_ok {
            if let Ok(mbr) = fs::read(&mbr_probe) {
                if let Some(lba) = mbr_linux_bootable_lba(&mbr) {
                    // `qemu-img dd` cannot skip inside a qcow2 file (QEMU 11 on Windows says
                    // "cannot skip to specified offset"). Read from the start up to the
                    // partition's ext superblock and cut the partition out in memory instead.
                    let of_part = format!("of={}", part_probe.display());
                    let count = format!("count={}", lba.saturating_add(3));
                    let part_ok = Command::new(&qemu_img)
                        .args([
                            "dd", "-f", "qcow2", "-O", "raw", &if_disk, &of_part, "bs=512",
                            &count,
                        ])
                        .output()
                        .map(|out| out.status.success())
                        .unwrap_or(false);
                    if part_ok {
                        if let Ok(part) = fs::read(&part_probe) {
                            if let Some(offset) = usize::try_from(lba.saturating_mul(512)).ok() {
                                installed = part
                                    .get(offset..)
                                    .map(ext_superblock_magic)
                                    .unwrap_or(false);
                            }
                        }
                    }
                }
            }
        }
        let _ = fs::remove_file(&mbr_probe);
        let _ = fs::remove_file(&part_probe);
        if installed {
            let _ = fs::write(dir.join("installed"), "ok\n");
        }
        installed
    }

    /// Setup for old Android images: install the ISO on first use, then explain the manual steps.
    fn legacy_install_or_report(
        &self,
        cfg: &mut InstanceConfig,
        progress: ProgressSink,
    ) -> Result<SetupOutcome> {
        let asset = catalog::find_image(&cfg.version_id, &cfg.arch);
        let dir = self.store.instance_dir(&cfg.id);
        if self.legacy_installed(&cfg.id) {
            if !cfg.pre_setup_done {
                cfg.pre_setup_done = true;
                let _ = save_instance(&self.store, cfg);
            }
            let message = if cfg.version_id.starts_with("lineage-tv-") {
                format!(
                    "{} is installed. Start it in a window and finish the first TV setup screens once.",
                    cfg.name
                )
            } else {
                format!(
                    "{} is installed. It is an old Android image: start it in a window and finish the Android welcome screen once.",
                    cfg.name
                )
            };
            return Ok(SetupOutcome { done: true, message });
        }
        if cfg.version_id.starts_with("lineage-tv-") {
            // LineageOS TV uses the BlissOS graphical installer (Calamares), not the text
            // installer in legacy.rs. Download the ISO now; the user installs it in a window.
            cfg.pre_setup_done = false;
            let _ = save_instance(&self.store, cfg);
            return Ok(SetupOutcome {
                done: false,
                message: format!(
                    "Start \"{}\" in a window and choose Install LineageOS 21.0 in the boot menu. On the desktop, open Install BlissOS, choose GRUB and Erase disk, then Install and Finish. Start it again after the install; Pocketdroid will boot the installed disk.",
                    cfg.name
                ),
            });
        }
        let prebuilt = asset.map(|a| {
            (
                self.image_dir(a),
                ready_image::LegacyPrebuilt::for_asset(a, cfg.storage_gb),
            )
        });
        if let Some((base, meta)) = &prebuilt {
            if ready_image::legacy_install(base, &dir, meta).unwrap_or(false) {
                progress(ProgressEvent::Step(
                    "Using the prebuilt Android image (no new install needed)…".into(),
                ));
                let _ = fs::write(dir.join("installed"), "ok\n");
                cfg.pre_setup_done = true;
                cfg.updated_at = now_unix();
                save_instance(&self.store, cfg)?;
                return Ok(SetupOutcome {
                    done: true,
                    message: format!(
                        "{} is installed from the prebuilt Android image. Start it in a window and finish the Android welcome screen once. Then turn on USB debugging in Settings > System > Developer options if you want adb.",
                        cfg.name
                    ),
                });
            }
        }
        let result = self.auto_install_legacy(cfg, progress);
        match result {
            Ok(true) => {
                let _ = fs::write(dir.join("installed"), "ok\n");
                cfg.pre_setup_done = true;
                cfg.updated_at = now_unix();
                save_instance(&self.store, cfg)?;
                if let Some((base, meta)) = &prebuilt {
                    let _ = ready_image::legacy_save(base, &dir, meta);
                }
                Ok(SetupOutcome {
                    done: true,
                    message: format!(
                        "{} is installed. It is an old Android image: start it in a window and finish the Android welcome screen once. Then turn on USB debugging in Settings > System > Developer options if you want adb.",
                        cfg.name
                    ),
                })
            }
            Ok(false) => {
                cfg.pre_setup_done = false;
                cfg.updated_at = now_unix();
                let _ = save_instance(&self.store, cfg);
                let _ = self.reset_legacy_disk(cfg);
                let menu = crate::legacy::menu_name(&cfg.version_id);
                Ok(SetupOutcome {
                    done: false,
                    message: format!(
                        "Pocketdroid could not install \"{}\" automatically. Start it in a window: the {menu} boot menu opens. Choose Installation and install it to the virtual disk, then finish the first screens.",
                        cfg.name
                    ),
                })
            }
            Err(e) => {
                cfg.pre_setup_done = false;
                cfg.updated_at = now_unix();
                let _ = save_instance(&self.store, cfg);
                let _ = self.reset_legacy_disk(cfg);
                Ok(SetupOutcome {
                    done: false,
                    message: format!(
                        "Pocketdroid could not install \"{}\": {}. Start it in a window and use the Installation menu.",
                        cfg.name, e.message
                    ),
                })
            }
        }
    }

    /// Automatically install a legacy Android-x86 ISO onto its disk (D-035).
    fn auto_install_legacy(&self, cfg: &InstanceConfig, progress: ProgressSink) -> Result<bool> {
        let state = self.start_with_boot(
            &cfg.id,
            &StartOptions {
                mode: StartMode::Headless,
                width: None,
                height: None,
            },
            true,
        )?;
        let qmp_port = state.qmp_port.ok_or_else(|| {
            PdError::new("vm_error", "Android started without a control port.")
        })?;
        let shot = self.store.logs_dir().join(format!("{}-install.ppm", cfg.id));
        let disk = self.store.instance_dir(&cfg.id).join("userdata.qcow2");
        let result = (|| -> Result<bool> {
            let mut qmp = None;
            for _ in 0..20 {
                match Qmp::connect(qmp_port) {
                    Ok(q) => {
                        qmp = Some(q);
                        break;
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(500)),
                }
            }
            let mut qmp = qmp.ok_or_else(|| {
                PdError::new("vm_error", "Pocketdroid could not talk to the running Android machine.")
            })?;
            crate::legacy::auto_install(&mut qmp, &disk, &shot, &cfg.version_id, progress)
        })();
        let _ = fs::remove_file(&shot);
        let _ = self.stop_instance(&cfg.id);
        result
    }

    fn instance_files(&self, id: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let dir = self.store.instance_dir(id);
        (
            dir.join("system.qcow2"),
            dir.join("userdata.qcow2"),
            dir.join("efi_vars.fd"),
            dir.join("qemu.pid"),
        )
    }

    fn disk_space_gb(&self) -> Option<u64> {
        #[cfg(unix)]
        {
            use std::ffi::CString;
            use std::os::unix::ffi::OsStrExt;
            let path = self.store.root.as_os_str().as_bytes();
            let c = CString::new(path).ok()?;
            let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
            let rc = unsafe { libc::statvfs(c.as_ptr(), &mut stat) };
            if rc != 0 {
                return None;
            }
            let avail = stat.f_bavail as u64 * stat.f_frsize as u64;
            Some(avail / (1024 * 1024 * 1024))
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            #[link(name = "kernel32")]
            extern "system" {
                fn GetDiskFreeSpaceExW(
                    dir: *const u16,
                    free_to_caller: *mut u64,
                    total: *mut u64,
                    total_free: *mut u64,
                ) -> i32;
            }
            let wide: Vec<u16> = self
                .store
                .root
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let mut free = 0u64;
            let mut total = 0u64;
            let mut total_free = 0u64;
            let ok = unsafe {
                GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut total_free)
            };
            if ok == 0 {
                None
            } else {
                Some(free / (1024 * 1024 * 1024))
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            None
        }
    }

    fn accel_for(&self, guest_arch: &str) -> Result<String> {
        #[cfg(target_os = "linux")]
        {
            if guest_arch != catalog::host_guest_arch() {
                return Ok("tcg".into());
            }
            if Path::new("/dev/kvm").exists() {
                // Readable /dev/kvm means we can use KVM.
                if fs::OpenOptions::new().read(true).open("/dev/kvm").is_ok() {
                    return Ok("kvm".into());
                }
            }
            Ok("tcg".into())
        }
        #[cfg(target_os = "macos")]
        {
            if guest_arch != catalog::host_guest_arch() {
                Ok("tcg".into())
            } else {
                Ok("hvf".into())
            }
        }
        #[cfg(target_os = "windows")]
        {
            if guest_arch != catalog::host_guest_arch() {
                return Ok("tcg".into());
            }
            // Use WHPX only when it really works; otherwise Android would not start at all.
            if let Ok(bin) = qemu::qemu_binary(guest_arch) {
                if qemu::qemu_lists(&bin, "-accel", "whpx") && qemu::accel_starts(&bin, "whpx") {
                    return Ok("whpx".into());
                }
            }
            Ok("tcg".into())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            let _ = guest_arch;
            Ok("tcg".into())
        }
    }

    fn run_qemu_img(&self, args: &[String]) -> Result<()> {
        let bin = qemu::qemu_img_binary()?;
        let out = Command::new(&bin).args(args).output().map_err(|e| {
            PdError::new("qemu_missing", "qemu-img could not start.").with_details(e.to_string())
        })?;
        if !out.status.success() {
            return Err(PdError::new(
                "vm_error",
                "Pocketdroid could not create the Android disk.",
            )
            .with_fix("Check that there is enough free disk space and try again.")
            .with_details(format!(
                "qemu-img {:?}: {}",
                args,
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(())
    }
}

fn find_file(root: &Path, name: &str) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).ok()?;
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().and_then(|n| n.to_str()) == Some(name) {
                return Some(p);
            }
        }
    }
    None
}

/// Reserve a free localhost VNC display number (QEMU uses port 5900 + number).
fn allocate_vnc_display() -> Result<u16> {
    for display in 1u16..=99 {
        if TcpListener::bind(("127.0.0.1", 5900 + display)).is_ok() {
            return Ok(display);
        }
    }
    Err(PdError::new(
        "port_alloc",
        "Pocketdroid could not find a free local screen port for the frame window.",
    )
    .with_fix("Close other Android screen windows and try again."))
}

fn allocate_ports() -> Result<(u16, u16, u16)> {
    let mut listeners = Vec::new();
    for _ in 0..3 {
        let l = TcpListener::bind("127.0.0.1:0").map_err(|e| {
            PdError::new("port_alloc", "Pocketdroid could not reserve a local port for Android.")
                .with_details(e.to_string())
        })?;
        listeners.push(l);
    }
    let mut ports = Vec::new();
    for l in &listeners {
        ports.push(l.local_addr().map_err(|e| {
            PdError::new("port_alloc", "Pocketdroid could not reserve a local port for Android.")
                .with_details(e.to_string())
        })?.port());
    }
    drop(listeners);
    Ok((ports[0], ports[1], ports[2]))
}

impl Backend for VmBackend {
    fn name(&self) -> &'static str {
        "qemu"
    }

    fn versions(&self) -> Vec<VersionInfo> {
        catalog::versions_for_arch(catalog::host_guest_arch())
    }

    fn host_checks(&self) -> Vec<HostCheck> {
        let mut checks = Vec::new();
        let guest_arch = catalog::host_guest_arch();

        // 1. QEMU program and the devices we need.
        match qemu::qemu_binary(guest_arch) {
            Ok(bin) => {
                let missing: Vec<&str> = ["virtio-gpu-pci", "virtio-blk-pci", "virtio-net-pci"]
                    .into_iter()
                    .filter(|d| !qemu::qemu_has_device(&bin, d))
                    .collect();
                if missing.is_empty() {
                    checks.push(HostCheck {
                        id: "qemu".into(),
                        title: "Virtual machine engine (QEMU)".into(),
                        ok: true,
                        detail: format!("QEMU is installed at {}.", bin.display()),
                        fix: None,
                        fatal: true,
                    });
                } else {
                    checks.push(HostCheck {
                        id: "qemu".into(),
                        title: "Virtual machine engine (QEMU)".into(),
                        ok: false,
                        detail: format!(
                            "QEMU is installed, but it is missing parts Pocketdroid needs: {}.",
                            missing.join(", ")
                        ),
                        fix: Some(qemu_fix_hint()),
                        fatal: true,
                    });
                }
            }
            Err(e) => checks.push(HostCheck {
                id: "qemu".into(),
                title: "Virtual machine engine (QEMU)".into(),
                ok: false,
                detail: e.message.clone(),
                fix: Some(qemu_fix_hint()),
                fatal: true,
            }),
        }

        // 2. UEFI firmware.
        match qemu::find_ovmf(guest_arch) {
            Some(p) => checks.push(HostCheck {
                id: "firmware".into(),
                title: "UEFI firmware (OVMF)".into(),
                ok: true,
                detail: format!("Firmware found at {}.", p.display()),
                fix: None,
                fatal: true,
            }),
            None => checks.push(HostCheck {
                id: "firmware".into(),
                title: "UEFI firmware (OVMF)".into(),
                ok: false,
                detail: "The UEFI firmware file that Android needs to start was not found.".into(),
                fix: Some(
                    "Run `pocketdroid install-qemu` (it installs QEMU and the firmware), or install it: sudo pacman -S edk2-ovmf (Arch/CachyOS) or sudo apt install ovmf (Debian/Ubuntu)."
                        .into(),
                ),
                fatal: true,
            }),
        }

        // 3. Hardware acceleration.
        #[cfg(target_os = "linux")]
        {
            let has_kvm = fs::OpenOptions::new().read(true).open("/dev/kvm").is_ok();
            if has_kvm {
                checks.push(HostCheck {
                    id: "accel".into(),
                    title: "Hardware acceleration (KVM)".into(),
                    ok: true,
                    detail: "KVM is ready. Android runs at good speed.".into(),
                    fix: None,
                    fatal: false,
                });
            } else {
                let fix = if Path::new("/dev/kvm").exists() {
                    "Add your user to the kvm group (sudo usermod -aG kvm $USER), log out and back in."
                } else {
                    "Turn on virtualization (VT-x/AMD-V) in the BIOS/UEFI settings. It is usually under CPU settings."
                };
                checks.push(HostCheck {
                    id: "accel".into(),
                    title: "Hardware acceleration (KVM)".into(),
                    ok: false,
                    detail: "KVM is not available. Android can still start, but it will be very slow.".into(),
                    fix: Some(fix.into()),
                    fatal: false,
                });
            }
        }
        #[cfg(target_os = "windows")]
        {
            let whpx_fix = "Turn on Windows Hypervisor Platform: press Start, search for 'Turn Windows features on or off', tick 'Windows Hypervisor Platform', click OK and restart Windows (or run as administrator: dism /online /enable-feature /featurename:HypervisorPlatform /all).";
            let bin = qemu::qemu_binary(guest_arch).ok();
            let listed = bin
                .as_deref()
                .map(|b| qemu::qemu_lists(b, "-accel", "whpx"))
                .unwrap_or(false);
            let works = matches!(&bin, Some(b) if listed && qemu::accel_starts(b, "whpx"));
            checks.push(HostCheck {
                id: "accel".into(),
                title: "Hardware acceleration (Windows Hypervisor Platform)".into(),
                ok: works,
                detail: if works {
                    "WHPX is ready. Android runs at good speed.".into()
                } else if bin.is_none() {
                    "QEMU was not found, so hardware acceleration cannot be checked yet.".into()
                } else if !listed {
                    "This QEMU build does not support Windows Hypervisor Platform (WHPX). Android will be very slow.".into()
                } else {
                    "Windows Hypervisor Platform (WHPX) is turned off in Windows. Android can still start, but it will be very slow.".into()
                },
                fix: if works || bin.is_none() {
                    None
                } else if !listed {
                    Some("Install QEMU for Windows from qemu.org or with: winget install SoftwareFreedomConservancy.QEMU".into())
                } else {
                    Some(whpx_fix.into())
                },
                fatal: false,
            });
        }
        #[cfg(target_os = "macos")]
        {
            checks.push(HostCheck {
                id: "accel".into(),
                title: "Hardware acceleration (Hypervisor framework)".into(),
                ok: true,
                detail: "macOS uses the built-in Hypervisor framework (HVF).".into(),
                fix: None,
                fatal: false,
            });
        }

        // 4. Free disk space (base image ~2.5 GB + per-instance data).
        match self.disk_space_gb() {
            Some(gb) => {
                let ok = gb >= 8;
                checks.push(HostCheck {
                    id: "disk".into(),
                    title: "Free disk space".into(),
                    ok,
                    detail: format!("{gb} GB free on the data folder's drive."),
                    fix: if ok {
                        None
                    } else {
                        Some("Free up at least 8 GB, or move the data folder to another drive in Settings.".into())
                    },
                    fatal: false,
                });
            }
            None => checks.push(HostCheck {
                id: "disk".into(),
                title: "Free disk space".into(),
                ok: true,
                detail: "Disk space was not checked on this system.".into(),
                fix: None,
                fatal: false,
            }),
        }

        // 5. Data folder writable.
        let probe = self.store.root.join(format!(".write-test-{}", std::process::id()));
        let writable = fs::write(&probe, b"ok").is_ok();
        let _ = fs::remove_file(&probe);
        checks.push(HostCheck {
            id: "data_dir".into(),
            title: "Pocketdroid data folder".into(),
            ok: writable,
            detail: if writable {
                format!("Pocketdroid can write to {}.", self.store.root.display())
            } else {
                format!("Pocketdroid cannot write to {}.", self.store.root.display())
            },
            fix: if writable {
                None
            } else {
                Some("Choose a different data folder, or fix the folder permissions.".into())
            },
            fatal: true,
        });

        // 6. adb (optional; downloaded on first use).
        match pocketdroid_core::adb::find_adb(&self.store) {
            Some(p) => checks.push(HostCheck {
                id: "adb".into(),
                title: "Android tools (adb)".into(),
                ok: true,
                detail: format!("adb found at {}.", p.display()),
                fix: None,
                fatal: false,
            }),
            None => checks.push(HostCheck {
                id: "adb".into(),
                title: "Android tools (adb)".into(),
                ok: true,
                detail: "adb is not installed yet. Pocketdroid will download it from Google (about 10 MB) when you first need it.".into(),
                fix: None,
                fatal: false,
            }),
        }

        checks
    }

    fn create_instance(&self, req: &CreateRequest, progress: ProgressSink) -> Result<InstanceConfig> {
        ensure_name_free(&self.store, &req.name, None)?;
        let arch = if req.arch.trim().is_empty() {
            catalog::host_guest_arch().to_string()
        } else {
            req.arch.trim().to_string()
        };
        let asset = catalog::find_image(&req.version_id, &arch).ok_or_else(|| {
            PdError::new(
                "unsupported",
                format!("LineageOS {} is not available for {} on this PC.", req.version_id, arch),
            )
            .with_fix("Run `pocketdroid versions` to see the supported versions.")
        })?;

        // Reasonable limits with plain messages.
        let max_cpus = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(2)
            .clamp(1, 12);
        if req.cpus == 0 || req.cpus > max_cpus {
            return Err(PdError::new(
                "invalid_config",
                format!("Choose between 1 and {max_cpus} CPU cores for this PC."),
            ));
        }
        if !(1024..=32768).contains(&req.ram_mb) {
            return Err(PdError::new(
                "invalid_config",
                "Choose between 1024 MB (1 GB) and 32768 MB (32 GB) of memory.",
            ));
        }
        if !(16..=512).contains(&req.storage_gb) {
            return Err(PdError::new(
                "invalid_config",
                "Choose between 16 GB and 512 GB of storage.",
            ));
        }
        let gpu_mode = match GpuMode::parse(&req.gpu_mode) {
            GpuMode::Hardware => "hardware",
            GpuMode::Software => "software",
            GpuMode::Auto => "auto",
        };
        let language = if req.language.trim().is_empty() {
            "en-US".to_string()
        } else {
            normalize_language(&req.language)
        };
        validate_language(&language)?;
        let theme = normalize_theme(&req.theme);
        validate_theme(&theme)?;
        let timezone = if req.timezone.trim().is_empty() {
            "UTC".to_string()
        } else {
            req.timezone.trim().to_string()
        };
        validate_timezone(&timezone)?;
        let (width, height, dpi) = if req.width == 0 || req.height == 0 || req.dpi == 0 {
            (
                display::DEFAULT_WIDTH,
                display::DEFAULT_HEIGHT,
                display::DEFAULT_DPI,
            )
        } else {
            (req.width, req.height, req.dpi)
        };
        display::validate_display(width, height, dpi)?;

        if asset.kind == ImageKind::LegacyIso {
            progress(ProgressEvent::Step(format!(
                "Preparing {} {} (Android {})…",
                asset.family, asset.lineage, asset.android
            )));
            self.ensure_image(asset, progress)?;
            let mut cfg = InstanceConfig::new(
                &req.name,
                asset.version_id,
                asset.arch,
                req.cpus,
                req.ram_mb,
                req.storage_gb,
            )?;
            cfg.width = width;
            cfg.height = height;
            cfg.dpi = dpi;
            cfg.gpu_mode = gpu_mode.to_string();
            cfg.language = language;
            cfg.theme = theme;
            cfg.timezone = timezone;
            cfg.media = "iso".to_string();
            let dir = self.store.instance_dir(&cfg.id);
            fs::create_dir_all(&dir)?;
            let userdata = dir.join("userdata.qcow2");
            self.run_qemu_img(&[
                "create".into(),
                "-f".into(),
                "qcow2".into(),
                userdata.display().to_string(),
                format!("{}G", req.storage_gb),
            ])?;
            if let Err(e) = save_instance(&self.store, &cfg) {
                let _ = fs::remove_dir_all(&dir);
                return Err(e);
            }
            return Ok(cfg);
        }

        let base = self.ensure_image(asset, progress)?;

        let mut cfg = InstanceConfig::new(
            &req.name,
            asset.version_id,
            asset.arch,
            req.cpus,
            req.ram_mb,
            req.storage_gb,
        )?;
        cfg.width = width;
        cfg.height = height;
        cfg.dpi = dpi;
        cfg.gpu_mode = gpu_mode.to_string();
        cfg.language = language;
        cfg.theme = theme;
        cfg.timezone = timezone;
        let dir = self.store.instance_dir(&cfg.id);
        fs::create_dir_all(&dir)?;

        // A clean, set-up image from an earlier instance with the same settings avoids the slow first
        // boot and the automatic setup (D-032).
        let ready = ReadyImage::for_instance(asset, &cfg);
        match ready_image::install(&base, &dir, &ready) {
            Ok(true) => {
                progress(ProgressEvent::Step(
                    "Using the ready Android image (automatic setup is already done)…".into(),
                ));
                cfg.pre_setup_done = true;
                if let Err(e) = save_instance(&self.store, &cfg) {
                    let _ = fs::remove_dir_all(&dir);
                    return Err(e);
                }
                return Ok(cfg);
            }
            Ok(false) => {}
            Err(e) => {
                let _ = fs::remove_dir_all(&dir);
                return Err(PdError::new(
                    "io",
                    "The ready Android image could not be copied. Is there enough free disk space?",
                )
                .with_details(e.to_string()));
            }
        }

        let (system, userdata, efi_vars, _) = self.instance_files(&cfg.id);
        self.run_qemu_img(&[
            "create".into(),
            "-f".into(),
            "qcow2".into(),
            "-b".into(),
            base.join("vda.qcow2").display().to_string(),
            "-F".into(),
            "qcow2".into(),
            system.display().to_string(),
        ])?;
        self.run_qemu_img(&[
            "create".into(),
            "-f".into(),
            "qcow2".into(),
            "-b".into(),
            base.join("vdb.qcow2").display().to_string(),
            "-F".into(),
            "qcow2".into(),
            userdata.display().to_string(),
        ])?;
        if req.storage_gb != 16 {
            self.run_qemu_img(&[
                "resize".into(),
                userdata.display().to_string(),
                format!("{}G", req.storage_gb),
            ])?;
        }
        fs::copy(base.join("efi_vars.fd"), &efi_vars)?;
        if let Err(e) = save_instance(&self.store, &cfg) {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(cfg)
    }

    fn start_instance(&self, id: &str, opts: &StartOptions) -> Result<InstanceState> {
        self.start_with_boot(id, opts, false)
    }

    fn stop_instance(&self, id: &str) -> Result<()> {
        let cfg = load_instance_by_id(&self.store, id)?;
        let runtime = match runtime::read_runtime(&self.store, id) {
            Some(r) if pocketdroid_core::process::is_our_process(r.pid, &r.marker) => r,
            _ => {
                runtime::clear_runtime(&self.store, id);
                return Ok(());
            }
        };
        let pid = runtime.pid;
        let marker = runtime.marker.clone();
        // 1. Ask Android to shut down cleanly.
        if let Ok(mut qmp) = Qmp::connect(runtime.qmp_port) {
            let _ = qmp.powerdown();
        }
        if wait_until_stopped(pid, &marker, Duration::from_secs(15)) {
            runtime::clear_runtime(&self.store, id);
            return Ok(());
        }
        // 2. Ask QEMU to quit.
        if let Ok(mut qmp) = Qmp::connect(runtime.qmp_port) {
            let _ = qmp.quit();
        }
        if wait_until_stopped(pid, &marker, Duration::from_secs(4)) {
            runtime::clear_runtime(&self.store, id);
            return Ok(());
        }
        // 3. Try to end our own process, then force it.
        let _ = pocketdroid_core::process::terminate_ours(pid, &marker);
        if wait_until_stopped(pid, &marker, Duration::from_secs(4)) {
            runtime::clear_runtime(&self.store, id);
            return Ok(());
        }
        pocketdroid_core::process::kill_ours(pid, &marker)?;
        let _ = wait_until_stopped(pid, &marker, Duration::from_secs(3));
        runtime::clear_runtime(&self.store, id);
        let _ = cfg;
        Ok(())
    }

    fn pause_instance(&self, id: &str) -> Result<()> {
        let runtime = self.running_runtime(id)?;
        let mut qmp = Qmp::connect(runtime.qmp_port)?;
        qmp.stop_vm()
    }

    fn resume_instance(&self, id: &str) -> Result<()> {
        let runtime = self.running_runtime(id)?;
        let mut qmp = Qmp::connect(runtime.qmp_port)?;
        qmp.cont_vm()
    }

    fn instance_state(&self, id: &str) -> Result<InstanceState> {
        match runtime::read_runtime(&self.store, id) {
            Some(r) if pocketdroid_core::process::is_our_process(r.pid, &r.marker) => {
                let paused = Qmp::connect(r.qmp_port)
                    .and_then(|mut q| q.query_status())
                    .map(|s| s == "paused")
                    .unwrap_or(false);
                Ok(InstanceState {
                    running: true,
                    paused,
                    pid: Some(r.pid),
                    adb_port: Some(r.adb_port),
                    qmp_port: Some(r.qmp_port),
                    headless: Some(r.headless),
                    accel: if r.accel.is_empty() { None } else { Some(r.accel.clone()) },
                    vnc_port: r.vnc_port,
                })
            }
            Some(_) => {
                // Stale runtime file: the process is gone. Clean it up.
                runtime::clear_runtime(&self.store, id);
                Ok(InstanceState::stopped())
            }
            None => Ok(InstanceState::stopped()),
        }
    }

    fn clone_instance(&self, id: &str, new_name: &str) -> Result<InstanceConfig> {
        let src = load_instance_by_id(&self.store, id)?;
        ensure_name_free(&self.store, new_name, None)?;
        if self.instance_state(id)?.running {
            return Err(PdError::new(
                "already_running",
                format!("Stop {} before you clone it.", src.name),
            ));
        }
        let mut cfg = InstanceConfig::new(
            new_name,
            &src.version_id,
            &src.arch,
            src.cpus,
            src.ram_mb,
            src.storage_gb,
        )?;
        cfg.width = src.width;
        cfg.height = src.height;
        cfg.dpi = src.dpi;
        cfg.gpu_mode = src.gpu_mode.clone();
        cfg.language = src.language.clone();
        cfg.theme = src.theme.clone();
        cfg.timezone = src.timezone.clone();
        cfg.pre_setup_done = src.pre_setup_done;
        cfg.media = src.media.clone();
        let src_dir = self.store.instance_dir(&src.id);
        let dst_dir = self.store.instance_dir(&cfg.id);
        fs::create_dir_all(&dst_dir)?;
        let names: &[&str] = if src.is_legacy_iso() {
            &["userdata.qcow2", "installed"]
        } else {
            &["system.qcow2", "userdata.qcow2", "efi_vars.fd"]
        };
        for name in names {
            let from = src_dir.join(name);
            if !from.is_file() {
                continue;
            }
            fs::copy(&from, dst_dir.join(name)).map_err(|e| {
                let _ = fs::remove_dir_all(&dst_dir);
                PdError::new("io", "The instance could not be copied. Is there enough free disk space?")
                    .with_details(e.to_string())
            })?;
        }
        if let Err(e) = save_instance(&self.store, &cfg) {
            let _ = fs::remove_dir_all(&dst_dir);
            return Err(e);
        }
        Ok(cfg)
    }

    fn rename_instance(&self, id: &str, new_name: &str) -> Result<InstanceConfig> {
        let mut cfg = load_instance_by_id(&self.store, id)?;
        ensure_name_free(&self.store, new_name, Some(id))?;
        cfg.name = new_name.trim().to_string();
        cfg.updated_at = now_unix();
        save_instance(&self.store, &cfg)?;
        Ok(cfg)
    }

    fn delete_instance(&self, id: &str) -> Result<()> {
        let cfg = load_instance_by_id(&self.store, id)?;
        if self.instance_state(id)?.running {
            return Err(PdError::new(
                "already_running",
                format!("Stop {} before you delete it.", cfg.name),
            )
            .with_fix(format!("Run `pocketdroid stop \"{}\"` first.", cfg.name)));
        }
        let dir = self.store.instance_dir(id);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        Ok(())
    }

    fn adb_serial(&self, id: &str) -> Result<Option<String>> {
        let state = self.instance_state(id)?;
        Ok(if state.running {
            state.adb_port.map(|p| format!("127.0.0.1:{p}"))
        } else {
            None
        })
    }

    fn first_run_setup(&self, id: &str, progress: ProgressSink) -> Result<SetupOutcome> {
        let mut cfg = load_instance_by_id(&self.store, id)?;
        if cfg.is_legacy_iso() {
            return self.legacy_install_or_report(&mut cfg, progress);
        }
        if cfg.pre_setup_done {
            return Ok(SetupOutcome {
                done: true,
                message: format!("{} is already set up.", cfg.name),
            });
        }
        if let Err(e) = validate_language(&cfg.language) {
            return Ok(SetupOutcome {
                done: false,
                message: format!("The language setting is not valid: {}", e.message),
            });
        }
        if let Err(e) = validate_theme(&cfg.theme) {
            return Ok(SetupOutcome {
                done: false,
                message: format!("The theme setting is not valid: {}", e.message),
            });
        }
        if let Err(e) = validate_timezone(&cfg.timezone) {
            return Ok(SetupOutcome {
                done: false,
                message: format!("The time zone setting is not valid: {}", e.message),
            });
        }
        progress(ProgressEvent::Step(
            "Starting Android for the first-time setup (this takes a few minutes)…".into(),
        ));
        let state = self.start_instance(
            id,
            &StartOptions {
                mode: StartMode::Headless,
                width: Some(display::DEFAULT_WIDTH),
                height: Some(display::DEFAULT_HEIGHT),
            },
        )?;
        let qmp_port = state.qmp_port.ok_or_else(|| {
            PdError::new("vm_error", "Android started without a control port.")
        })?;
        let adb_port = state.adb_port.ok_or_else(|| {
            PdError::new("vm_error", "Android started without an adb port.")
        })?;
        let serial = format!("127.0.0.1:{adb_port}");
        let shot_path = self.store.logs_dir().join(format!("{id}-setup.ppm"));
        let result = (|| -> Result<bool> {
            let mut qmp = None;
            for _ in 0..20 {
                match Qmp::connect(qmp_port) {
                    Ok(q) => {
                        qmp = Some(q);
                        break;
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(500)),
                }
            }
            let qmp = qmp.ok_or_else(|| {
                PdError::new("vm_error", "Pocketdroid could not talk to the running Android machine.")
            })?;
            // The automatic setup runs at the tested 1280x800 layout (see start_instance).
            let mut ui = QmpUi::new(
                qmp,
                display::DEFAULT_WIDTH,
                display::DEFAULT_HEIGHT,
                shot_path.clone(),
            );
            let layout = presetup::UiLayout::for_version(&cfg.version_id);
            if !presetup::run_wizard(&mut ui, progress, Duration::from_secs(600), layout)? {
                return Ok(false);
            }
            let adb_bin = pocketdroid_core::adb::ensure_adb(&self.store, progress)?;
            if !presetup::adb_ready(&adb_bin, &serial) {
                if !presetup::run_settings(&mut ui, progress, layout)? {
                    return Ok(false);
                }
                if !presetup::allow_adb(&mut ui, &adb_bin, &serial, progress, layout)? {
                    return Ok(false);
                }
            } else {
                progress(ProgressEvent::Step(
                    "USB debugging is already on and this PC is allowed.".into(),
                ));
            }
            progress(ProgressEvent::Step(
                "Applying language, theme and time zone…".into(),
            ));
            if !presetup::apply_settings(&adb_bin, &serial, &cfg)? {
                return Ok(false);
            }
            Ok(true)
        })();
        let _ = fs::remove_file(&shot_path);
        // Always shut the instance down after the setup attempt.
        let _ = self.stop_instance(id);
        match result {
            Ok(true) => {
                cfg.pre_setup_done = true;
                cfg.updated_at = now_unix();
                save_instance(&self.store, &cfg)?;
                // Keep the clean, set-up disks for new instances with the same settings (D-032).
                if let Some(asset) = catalog::find_image(&cfg.version_id, &cfg.arch) {
                    let meta = ReadyImage::for_instance(asset, &cfg);
                    let base = self.base_dir(asset);
                    let inst = self.store.instance_dir(&cfg.id);
                    if ready_image::save(&base, &inst, &meta).is_ok() {
                        progress(ProgressEvent::Step(
                            "Saved the ready Android image for faster new Androids.".into(),
                        ));
                    }
                }
                Ok(SetupOutcome {
                    done: true,
                    message: format!(
                        "{} is ready. USB debugging is on and this PC is allowed.",
                        cfg.name
                    ),
                })
            }
            Ok(false) => {
                cfg.pre_setup_done = false;
                cfg.updated_at = now_unix();
                let _ = save_instance(&self.store, &cfg);
                Ok(SetupOutcome {
                    done: false,
                    message: format!(
                        "Pocketdroid could not finish the automatic setup of \"{}\". Start it with a window and finish the Android welcome screen once, then turn on USB debugging (Settings > About phone > tap Build number 7 times, Settings > System > Developer options > USB debugging) and tap Allow. You can also run `pocketdroid setup \"{}\"` to try again.",
                        cfg.name, cfg.name
                    ),
                })
            }
            Err(e) => {
                cfg.pre_setup_done = false;
                cfg.updated_at = now_unix();
                let _ = save_instance(&self.store, &cfg);
                Ok(SetupOutcome {
                    done: false,
                    message: format!(
                        "Pocketdroid could not finish the automatic setup of \"{}\": {}. Start it with a window and finish the Android welcome screen once.",
                        cfg.name, e.message
                    ),
                })
            }
        }
    }
}

impl VmBackend {
    fn start_with_boot(&self, id: &str, opts: &StartOptions, force_cd: bool) -> Result<InstanceState> {
        let cfg = load_instance_by_id(&self.store, id)?;
        let state = self.instance_state(id)?;
        if state.running {
            return Err(PdError::new(
                "already_running",
                format!("{} is already running.", cfg.name),
            ));
        }
        let asset = catalog::find_image(&cfg.version_id, &cfg.arch).ok_or_else(|| {
            PdError::new("unsupported", "This instance uses an Android version that is not in the catalog.")
        })?;
        if !self.image_ready(asset) {
            return Err(PdError::new(
                "not_found",
                format!(
                    "The {} {} image for this instance is not in the cache anymore.",
                    asset.family, asset.lineage
                ),
            )
            .with_fix("Run `pocketdroid doctor` for details, or create a new instance to download it again."));
        }
        let qemu_bin = qemu::qemu_binary(&cfg.arch)?;
        let legacy = cfg.is_legacy_iso();
        let ovmf = if legacy {
            PathBuf::new()
        } else {
            qemu::find_ovmf(&cfg.arch).ok_or_else(|| {
                PdError::new(
                    "firmware_missing",
                    "The UEFI firmware file that Android needs to start was not found.",
                )
                .with_fix("Install OVMF: sudo pacman -S edk2-ovmf (Arch/CachyOS) or sudo apt install ovmf (Debian/Ubuntu).")
            })?
        };
        let accel = self.accel_for(&cfg.arch)?;
        let headless = opts.mode == StartMode::Headless;
        let framed = opts.mode == StartMode::Framed;
        // Automatic setup always runs at the tested 1280x800 layout. Normal starts use the
        // screen shape chosen at creation.
        let (disp_w, disp_h) = match (opts.width, opts.height) {
            (Some(w), Some(h)) => (w, h),
            _ => (cfg.width, cfg.height),
        };
        let disp_w = if disp_w == 0 { display::DEFAULT_WIDTH } else { disp_w };
        let disp_h = if disp_h == 0 { display::DEFAULT_HEIGHT } else { disp_h };
        let disp_dpi = if cfg.dpi == 0 { display::DEFAULT_DPI } else { cfg.dpi };
        display::validate_display(disp_w, disp_h, disp_dpi)?;
        let vnc_display = if framed { Some(allocate_vnc_display()?) } else { None };
        if opts.mode == StartMode::Window && cfg!(target_os = "linux") {
            let has_display = std::env::var_os("DISPLAY").is_some()
                || std::env::var_os("WAYLAND_DISPLAY").is_some();
            if !has_display {
                return Err(PdError::new(
                    "no_display",
                    "There is no desktop screen to show the Android window on.",
                )
                .with_fix("Use `pocketdroid start <name> --headless` to run it without a window."));
            }
        }
        let (adb_port, fastboot_port, qmp_port) = allocate_ports()?;
        let (system, userdata, efi_vars, pid_file) = self.instance_files(id);
        let mut files: Vec<(&PathBuf, &str)> = vec![(&userdata, "data disk")];
        if legacy {
            // The old Android-x86 image boots from the ISO until it is installed on this disk.
        } else {
            files.push((&system, "system disk"));
            files.push((&efi_vars, "UEFI settings"));
        }
        for (path, what) in files {
            if !path.is_file() {
                return Err(PdError::new(
                    "not_found",
                    format!("The instance is missing its {what} ({}).", path.display()),
                )
                .with_fix("Delete the instance and create it again."));
            }
        }
        let serial_log = self.store.logs_dir().join(format!("{id}-serial.log"));
        let marker = id.to_string();
        // Windows: SDL windows can wedge QEMU when another window covers them (D-030).
        let gtk_window = !headless && cfg!(target_os = "windows") && qemu::qemu_lists(&qemu_bin, "-display", "gtk");
        let gpu = GpuMode::parse(&cfg.gpu_mode);
        // Hardware GPU in headless or framed mode needs an OpenGL display without a window.
        let needs_egl_headless = !legacy && gpu == GpuMode::Hardware && (headless || framed);
        let egl_headless =
            needs_egl_headless && qemu::qemu_lists(&qemu_bin, "-display", "egl-headless");
        if needs_egl_headless && !egl_headless {
            return Err(PdError::new(
                "gpu_unavailable",
                "GPU hardware mode needs QEMU's egl-headless display, which this QEMU does not have.",
            )
            .with_details("started with --gpu hardware in headless or framed mode")
            .with_fix("Use the default software GPU mode, or install a QEMU build with the egl-headless module."));
        }
        let boot_cd = legacy && (force_cd || !self.legacy_installed(id));
        // Bliss OS needs a virtio GPU beside `-vga std` (D-046).
        let bliss_video = asset.family == "Bliss OS";
        let spec = LaunchSpec {
            qemu_bin: qemu_bin.clone(),
            marker: marker.clone(),
            arch: cfg.arch.clone(),
            accel,
            ram_mb: cfg.ram_mb,
            cpus: cfg.cpus,
            system_disk: system,
            userdata_disk: userdata,
            efi_vars,
            ovmf_code: ovmf,
            adb_port,
            fastboot_port,
            qmp_port,
            headless: headless || framed,
            width: disp_w,
            height: disp_h,
            vnc_display,
            gpu,
            egl_headless,
            gtk_window,
            serial_log,
            pid_file: pid_file.clone(),
            daemonize: cfg!(unix),
            legacy_bios: legacy,
            iso: if legacy { Some(self.iso_path(asset)) } else { None },
            boot_cd,
            bliss_video,
        };
        let args = qemu::build_args(&spec);

        let pid: u32;
        #[cfg(unix)]
        {
            let _ = fs::remove_file(&pid_file);
            let out = Command::new(&qemu_bin)
                .args(&args)
                .output()
                .map_err(|e| {
                    PdError::new("vm_error", "QEMU could not start.").with_details(e.to_string())
                })?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr);
                return Err(map_qemu_error(&stderr));
            }
            pid = wait_for_pidfile(&pid_file, &marker).ok_or_else(|| {
                PdError::new("vm_error", "QEMU started but did not report its process id.")
                    .with_details(format!("pid file: {}", pid_file.display()))
            })?;
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let qemu_log = self.store.logs_dir().join(format!("{id}-qemu.log"));
            let log_file = fs::File::create(&qemu_log).ok();
            let err_file = log_file.as_ref().and_then(|f| f.try_clone().ok());
            let mut cmd = Command::new(&qemu_bin);
            cmd.args(&args)
                .stdin(std::process::Stdio::null())
                .creation_flags(CREATE_NO_WINDOW);
            match (&log_file, &err_file) {
                (Some(o), Some(e)) => {
                    cmd.stdout(o.try_clone().map_err(|e| {
                        PdError::new("io", "Pocketdroid could not write the QEMU log.").with_details(e.to_string())
                    })?);
                    cmd.stderr(e.try_clone().map_err(|e| {
                        PdError::new("io", "Pocketdroid could not write the QEMU log.").with_details(e.to_string())
                    })?);
                }
                _ => {
                    cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                }
            }
            // Do not let QEMU inherit the caller's stdout/stderr pipe. Without this, a piped
            // `pocketdroid start` waits until the VM stops.
            let mut child = pocketdroid_core::process::spawn_isolated(&mut cmd).map_err(|e| {
                PdError::new("vm_error", "QEMU could not start.").with_details(e.to_string())
            })?;
            // Catch a quick failure (missing WHPX, bad path, ...) and show the real reason.
            let start = Instant::now();
            let mut early_exit = None;
            while start.elapsed() < Duration::from_millis(1500) {
                match child.try_wait() {
                    Ok(Some(st)) => {
                        early_exit = Some(st);
                        break;
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                    Err(_) => break,
                }
            }
            if let Some(st) = early_exit {
                drop(log_file);
                drop(err_file);
                let log = fs::read_to_string(&qemu_log).unwrap_or_default();
                let _ = fs::remove_file(&qemu_log);
                let text = if log.trim().is_empty() {
                    format!("QEMU exited with {st} and wrote no message.")
                } else {
                    log
                };
                return Err(map_qemu_error(&text));
            }
            pid = child.id();
            std::mem::forget(child);
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = &args;
            pid = 0;
        }

        let vnc_port = vnc_display.map(|d| 5900 + d);
        let info = RuntimeInfo {
            pid,
            marker,
            adb_port,
            fastboot_port,
            qmp_port,
            headless: headless || framed,
            started_at: now_unix(),
            accel: spec.accel.clone(),
            vnc_port,
        };
        runtime::write_runtime(&self.store, id, &info)?;
        Ok(InstanceState {
            running: true,
            paused: false,
            pid: Some(pid),
            adb_port: Some(adb_port),
            qmp_port: Some(qmp_port),
            headless: Some(headless || framed),
            accel: Some(spec.accel.clone()),
            vnc_port,
        })
    }


    fn running_runtime(&self, id: &str) -> Result<RuntimeInfo> {
        let cfg = load_instance_by_id(&self.store, id)?;
        match runtime::read_runtime(&self.store, id) {
            Some(r) if pocketdroid_core::process::is_our_process(r.pid, &r.marker) => Ok(r),
            _ => Err(PdError::new(
                "not_running",
                format!("{} is not running.", cfg.name),
            )
            .with_fix(format!("Start it with `pocketdroid start \"{}\"`.", cfg.name))),
        }
    }
}

fn wait_until_stopped(pid: u32, marker: &str, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if !pocketdroid_core::process::is_our_process(pid, marker) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    !pocketdroid_core::process::is_our_process(pid, marker)
}

#[cfg(unix)]
fn wait_for_pidfile(pid_file: &Path, marker: &str) -> Option<u32> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if let Ok(text) = fs::read_to_string(pid_file) {
            if let Ok(pid) = text.trim().parse::<u32>() {
                if pocketdroid_core::process::is_our_process(pid, marker) {
                    return Some(pid);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

fn map_qemu_error(stderr: &str) -> PdError {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("could not access kvm") || lower.contains("kvm") && lower.contains("permission") {
        return PdError::new("no_accel", "Android could not start because this PC's hardware virtualization (KVM) is not usable.")
            .with_fix("Add your user to the kvm group (sudo usermod -aG kvm $USER), log out and back in. If /dev/kvm is missing, turn on virtualization in the BIOS.")
            .with_details(stderr.trim().to_string());
    }
    if lower.contains("whpx") {
        return PdError::new("no_accel", "Android could not start because Windows Hypervisor Platform (WHPX) is not ready.")
            .with_fix("Turn on Windows Hypervisor Platform: press Start, search for 'Turn Windows features on or off', tick 'Windows Hypervisor Platform', click OK and restart Windows. Then try again.")
            .with_details(stderr.trim().to_string());
    }
    if lower.contains("virtio-gpu") && (lower.contains("not a valid device") || lower.contains("not found")) {
        return PdError::new("qemu_missing", "QEMU is missing a display part that Pocketdroid needs.")
            .with_fix(qemu_fix_hint())
            .with_details(stderr.trim().to_string());
    }
    if lower.contains("sdl") || lower.contains("could not connect to display") || lower.contains("no available video device") {
        return PdError::new("no_display", "The Android window could not be opened.")
            .with_fix("Start it without a window with --headless, or run Pocketdroid from a desktop session.")
            .with_details(stderr.trim().to_string());
    }
    if lower.contains("failed to lock") || lower.contains("is another process using the image") {
        return PdError::new("already_running", "Android is already using this instance's disk.")
            .with_fix("Check `pocketdroid status` and stop the instance first.")
            .with_details(stderr.trim().to_string());
    }
    PdError::new("vm_error", "Android could not start (QEMU reported an error).")
        .with_fix("Pocketdroid doctor checks this PC for common problems.")
        .with_details(stderr.trim().to_string())
}

fn qemu_fix_hint() -> String {
    if cfg!(target_os = "linux") {
        "Run `pocketdroid install-qemu` (it asks for your password), or install the full QEMU desktop package yourself: sudo pacman -S qemu-desktop edk2-ovmf (Arch/CachyOS) or sudo apt install qemu-system-x86 qemu-utils ovmf (Debian/Ubuntu).".into()
    } else if cfg!(target_os = "macos") {
        "Run `pocketdroid install-qemu` (uses Homebrew), or: brew install qemu".into()
    } else {
        "Run `pocketdroid install-qemu` (uses winget), or: winget install SoftwareFreedomConservancy.QEMU".into()
    }
}

/// Helper used by the CLI: list instances and their states.
pub fn list_with_state(backend: &VmBackend) -> Result<Vec<(InstanceConfig, InstanceState)>> {
    let mut out = Vec::new();
    for cfg in list_instances(&backend.store)? {
        let state = backend.instance_state(&cfg.id)?;
        out.push((cfg, state));
    }
    Ok(out)
}

/// A bootable Linux partition in an MBR disk, with boot code in the first 440 bytes. The boot code
/// check rejects a disk that was only partitioned (for example after a failed install).
fn mbr_linux_bootable_lba(mbr: &[u8]) -> Option<u64> {
    if mbr.len() < 512 || mbr[510] != 0x55 || mbr[511] != 0xAA {
        return None;
    }
    if mbr[..440].iter().all(|b| *b == 0) {
        return None;
    }
    for i in 0..4 {
        let off = 446 + i * 16;
        let boot = mbr[off];
        let ptype = mbr[off + 4];
        let lba = u32::from_le_bytes([
            mbr[off + 8],
            mbr[off + 9],
            mbr[off + 10],
            mbr[off + 11],
        ]) as u64;
        if boot == 0x80 && ptype == 0x83 && lba > 0 {
            return Some(lba);
        }
    }
    None
}

/// ext2/3/4 superblock magic (0xEF53) at byte 1024 + 0x38 in the partition.
fn ext_superblock_magic(part: &[u8]) -> bool {
    part.len() >= 1082 && part[1080] == 0x53 && part[1081] == 0xEF
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;
    use crate::ready_image::{self, ReadyImage, READY_FILES};

    #[test]
    fn legacy_disk_probe_reads_ext_magic_at_partition_lba() {
        let mut mbr = vec![0u8; 512];
        mbr[0] = 0xFA;
        mbr[510] = 0x55;
        mbr[511] = 0xAA;
        mbr[446] = 0x80;
        mbr[450] = 0x83;
        mbr[454..458].copy_from_slice(&2048u32.to_le_bytes());
        let lba = mbr_linux_bootable_lba(&mbr).unwrap();
        let mut disk = vec![0u8; (lba as usize + 3) * 512];
        disk[..512].copy_from_slice(&mbr);
        let part = &mut disk[(lba as usize) * 512..];
        assert!(!ext_superblock_magic(part));
        part[1080] = 0x53;
        part[1081] = 0xEF;
        assert!(ext_superblock_magic(part));
    }

    #[test]
    fn legacy_disk_probe_needs_boot_code_and_ext_filesystem() {
        let mut mbr = vec![0u8; 512];
        mbr[510] = 0x55;
        mbr[511] = 0xAA;
        mbr[446] = 0x80;
        mbr[450] = 0x83;
        mbr[454..458].copy_from_slice(&1u32.to_le_bytes());
        // Partition table only, no boot code: not installed.
        assert_eq!(mbr_linux_bootable_lba(&mbr), None);
        mbr[0] = 0xFA;
        assert_eq!(mbr_linux_bootable_lba(&mbr), Some(1));
        let mut part = vec![0u8; 1536];
        assert!(!ext_superblock_magic(&part));
        part[1080] = 0x53;
        part[1081] = 0xEF;
        assert!(ext_superblock_magic(&part));
        assert!(!ext_superblock_magic(&part[..1081]));
    }

    #[test]
    fn create_instance_uses_ready_image_when_settings_match() {
        let dir = std::env::temp_dir().join(format!("pd-backend-test-{}", uuid::Uuid::new_v4()));
        let store = Store::open_at(dir.clone()).unwrap();
        let asset = catalog::find_image("lineage-24.0", "x86_64").unwrap();
        let base = store
            .images_dir()
            .join("lineage-24.0")
            .join("x86_64")
            .join("base");
        fs::create_dir_all(&base).unwrap();
        for (name, data) in [
            ("vda.qcow2", "base-vda"),
            ("vdb.qcow2", "base-vdb"),
            ("efi_vars.fd", "base-efi"),
        ] {
            fs::write(base.join(name), data).unwrap();
        }
        fs::write(
            base.join("verified"),
            format!("{}\n{}\n", asset.sha256, asset.version_id),
        )
        .unwrap();
        let backend = VmBackend::new(store.clone());

        // Simulate an instance that finished the automatic setup and saved its ready image.
        let src = InstanceConfig::new("Source", "lineage-24.0", "x86_64", 2, 3072, 16).unwrap();
        let src_dir = store.instance_dir(&src.id);
        fs::create_dir_all(&src_dir).unwrap();
        for (i, name) in READY_FILES.iter().enumerate() {
            fs::write(src_dir.join(name), format!("ready-{i}")).unwrap();
        }
        let meta = ReadyImage::for_instance(asset, &src);
        ready_image::save(&base, &src_dir, &meta).unwrap();

        // A new instance with the same creation settings copies the ready image and skips setup.
        let req = CreateRequest {
            name: "New".into(),
            version_id: "lineage-24.0".into(),
            arch: "x86_64".into(),
            cpus: 4,
            ram_mb: 4096,
            storage_gb: 16,
            gpu_mode: "auto".into(),
            language: "en-US".into(),
            theme: "dark".into(),
            timezone: "UTC".into(),
            width: 1280,
            height: 800,
            dpi: 240,
        };
        let mut steps: Vec<String> = Vec::new();
        let mut sink = |ev: ProgressEvent| {
            if let ProgressEvent::Step(s) = ev {
                steps.push(s);
            }
        };
        let created = backend.create_instance(&req, &mut sink).unwrap();
        assert!(created.pre_setup_done);
        let dst = store.instance_dir(&created.id);
        for (i, name) in READY_FILES.iter().enumerate() {
            assert_eq!(
                fs::read_to_string(dst.join(name)).unwrap(),
                format!("ready-{i}")
            );
        }
        assert!(steps.iter().any(|s| s.contains("ready Android image")));
        let _ = fs::remove_dir_all(dir);
    }
}

/// Resolve an instance name, id or id prefix.
pub fn resolve(backend: &VmBackend, query: &str) -> Result<InstanceConfig> {
    find_instance(&backend.store, query)
}
