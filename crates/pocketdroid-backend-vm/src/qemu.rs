// SPDX-License-Identifier: GPL-3.0-or-later
//! QEMU discovery and argument building. Pure functions so they are easy to test.

use pocketdroid_core::error::{PdError, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuMode {
    Auto,
    Hardware,
    Software,
}

impl GpuMode {
    pub fn parse(s: &str) -> GpuMode {
        match s.trim().to_ascii_lowercase().as_str() {
            "hardware" | "hw" | "gl" => GpuMode::Hardware,
            "software" | "sw" => GpuMode::Software,
            _ => GpuMode::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub qemu_bin: PathBuf,
    pub marker: String,
    pub arch: String,
    pub accel: String,
    pub ram_mb: u32,
    pub cpus: u32,
    pub system_disk: PathBuf,
    pub userdata_disk: PathBuf,
    pub efi_vars: PathBuf,
    pub ovmf_code: PathBuf,
    pub adb_port: u16,
    pub fastboot_port: u16,
    pub qmp_port: u16,
    pub headless: bool,
    /// Guest screen size (the GPU EDID preferred mode).
    pub width: u32,
    pub height: u32,
    /// VNC display number for framed mode (`port = 5900 + number`); `None` for normal starts.
    pub vnc_display: Option<u16>,
    pub gpu: GpuMode,
    /// This QEMU build has the `egl-headless` display (needed for headless/framed hardware GPU).
    pub egl_headless: bool,
    /// Use QEMU's GTK window instead of SDL (needed on Windows; see D-030).
    pub gtk_window: bool,
    pub serial_log: PathBuf,
    pub pid_file: PathBuf,
    pub daemonize: bool,
    /// Old Android images: SeaBIOS (no UEFI), IDE disks, `-vga std`, no virtio GPU.
    pub legacy_bios: bool,
    /// ISO image for legacy BIOS boot (attached as a CD-ROM).
    pub iso: Option<PathBuf>,
    /// Legacy install: boot from the CD first. Normal legacy boot uses the disk first.
    pub boot_cd: bool,
    /// Bliss OS images need a virtio GPU beside `-vga std` for Android graphics (D-046).
    pub bliss_video: bool,
}

/// What GPU device and display backend the spec will use.
pub fn gpu_choice(
    gpu: GpuMode,
    headless: bool,
    gtk_window: bool,
    egl_headless: bool,
) -> (&'static str, Vec<String>) {
    // Phase 1: Auto behaves like Software (2D virtio-gpu, software rendering inside Android).
    let hardware = matches!(gpu, GpuMode::Hardware);
    let device = if hardware {
        "virtio-gpu-gl-pci"
    } else {
        "virtio-gpu-pci"
    };
    // On Windows an SDL window that opens behind another window wedges QEMU's main loop
    // under WHPX (D-030). GTK does not have this problem.
    // `virtio-gpu-gl-pci` needs an OpenGL-capable display. Headless and framed (VNC)
    // starts have no window, so they use QEMU's `egl-headless` display when available
    // (D-028). Without it, `backend.rs` stops with a clear error before QEMU starts.
    let display = if hardware && headless {
        let backend = if egl_headless {
            "egl-headless,gl=on"
        } else {
            "none"
        };
        vec!["-display".into(), backend.into()]
    } else if headless {
        vec!["-display".into(), "none".into()]
    } else if hardware {
        vec!["-display".into(), "sdl,gl=on".into()]
    } else if gtk_window {
        vec!["-display".into(), "gtk".into()]
    } else {
        vec!["-display".into(), "sdl,gl=off".into()]
    };
    (device, display)
}

fn push_all(a: &mut Vec<String>, items: &[&str]) {
    for i in items {
        a.push((*i).to_string());
    }
}

pub fn build_args(s: &LaunchSpec) -> Vec<String> {
    if s.legacy_bios {
        return build_legacy_args(s);
    }
    let mut a: Vec<String> = Vec::new();

    push_all(&mut a, &["-name", &format!("pocketdroid-{}", s.marker)]);
    if s.arch == "arm64" {
        if s.machine_is_virt_kvm() {
            push_all(&mut a, &["-machine", "virt,gic-version=3,highmem=off"]);
        } else {
            push_all(&mut a, &["-machine", "virt"]);
        }
    } else {
        push_all(&mut a, &["-machine", "q35"]);
    }
    push_all(&mut a, &["-vga", "none"]);
    push_all(&mut a, &["-accel", &s.accel]);
    match (s.arch.as_str(), s.accel.as_str()) {
        ("arm64", "tcg") => push_all(&mut a, &["-cpu", "max,pauth-impdef=on"]),
        (_, "tcg") => push_all(&mut a, &["-cpu", "max"]),
        _ => push_all(&mut a, &["-cpu", "host"]),
    }
    push_all(&mut a, &["-m", &s.ram_mb.to_string()]);
    push_all(&mut a, &["-smp", &s.cpus.to_string()]);

    // System disk (vda) boots first, then user data (vdb), same order as the upstream README.
    push_all(&mut a, &["-device", "virtio-blk-pci,drive=vda,bootindex=0"]);
    push_all(&mut a, &["-device", "virtio-blk-pci,drive=vdb,bootindex=1"]);
    a.extend(vec![
        "-drive".to_string(),
        format!("if=pflash,unit=1,file={}", s.efi_vars.display()),
    ]);
    a.extend(vec![
        "-drive".to_string(),
        format!(
            "file={},if=none,id=vda,discard=unmap,detect-zeroes=unmap,format=qcow2",
            s.system_disk.display()
        ),
    ]);
    a.extend(vec![
        "-drive".to_string(),
        format!(
            "file={},if=none,id=vdb,discard=unmap,detect-zeroes=unmap,format=qcow2",
            s.userdata_disk.display()
        ),
    ]);

    // Network: only localhost ports are opened; 5555 = adb, 5554 = fastbootd.
    push_all(&mut a, &["-device", "virtio-net-pci,netdev=net0"]);
    a.extend(vec![
        "-netdev".to_string(),
        format!(
            "user,id=net0,hostfwd=tcp:127.0.0.1:{}-:5555,hostfwd=tcp:127.0.0.1:{}-:5554",
            s.adb_port, s.fastboot_port
        ),
    ]);

    // Input and misc devices.
    push_all(&mut a, &["-device", "qemu-xhci,id=usb-bus"]);
    push_all(&mut a, &["-device", "usb-tablet,bus=usb-bus.0"]);
    push_all(&mut a, &["-device", "usb-kbd,bus=usb-bus.0"]);
    push_all(&mut a, &["-device", "virtio-serial"]);
    push_all(&mut a, &["-device", "virtio-rng-pci"]);

    // GPU + display. The GPU tells Android the screen shape before it boots.
    let vnc = s.vnc_display.is_some();
    let (gpu_device, display_args) =
        gpu_choice(s.gpu, s.headless || vnc, s.gtk_window, s.egl_headless);
    a.extend(vec![
        "-device".to_string(),
        format!("{gpu_device},xres={},yres={}", s.width, s.height),
    ]);
    a.extend(display_args);
    if let Some(d) = s.vnc_display {
        a.extend(vec!["-vnc".to_string(), format!("127.0.0.1:{d}")]);
    }

    // UEFI firmware (code read-only, variables per instance).
    a.extend(vec![
        "-drive".to_string(),
        format!(
            "if=pflash,unit=0,file={},file.locking=off,format=raw,readonly=on",
            s.ovmf_code.display()
        ),
    ]);

    // QMP on localhost only (used for pause/resume and clean shutdown).
    a.extend(vec![
        "-qmp".to_string(),
        format!("tcp:127.0.0.1:{},server=on,wait=off", s.qmp_port),
    ]);
    a.extend(vec![
        "-serial".to_string(),
        format!("file:{}", s.serial_log.display()),
    ]);
    if s.daemonize {
        a.extend(vec![
            "-pidfile".to_string(),
            s.pid_file.display().to_string(),
        ]);
        push_all(&mut a, &["-daemonize"]);
    }
    a
}

/// Old Android-x86 / CM-x86 images (D-035): SeaBIOS (no UEFI files), i440fx `pc` machine,
/// IDE disk and CD-ROM, standard VGA and an e1000 NIC. Android-x86 kernels have no virtio-gpu.
/// Host CPU description used to pick the WHPX CPU model for legacy BIOS guests.
/// Windows sets `PROCESSOR_IDENTIFIER`; other systems have no WHPX.
fn host_identifier() -> String {
    std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default()
}

fn whpx_cpu_for_host(identifier: &str) -> &'static str {
    if identifier.contains("AuthenticAMD") || identifier.starts_with("AMD64") {
        "EPYC"
    } else {
        "Westmere"
    }
}

fn build_legacy_args(s: &LaunchSpec) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    push_all(&mut a, &["-name", &format!("pocketdroid-{}", s.marker)]);
    push_all(&mut a, &["-machine", "pc"]);
    push_all(&mut a, &["-accel", &s.accel]);
    match s.accel.as_str() {
        "tcg" => push_all(&mut a, &["-cpu", "max"]),
        // QEMU 11.1 WHPX can stop the guest CPU with "Unexpected VP exit code 4" when
        // `-cpu host` runs the old BIOS installer kernel (seen on the ROG). Westmere has
        // the 64-bit and SSE features these images need and runs under WHPX on Intel.
        // On an AMD host, Westmere makes 32-bit user processes SIGSEGV under WHPX
        // (LineageOS TV: boringssl_self_test32 and zygote_secondary); EPYC matches the
        // AMD host and fixes them (D-036, D-048).
        "whpx" => push_all(&mut a, &["-cpu", whpx_cpu_for_host(&host_identifier())]),
        _ => push_all(&mut a, &["-cpu", "host"]),
    }
    push_all(&mut a, &["-m", &s.ram_mb.to_string()]);
    push_all(&mut a, &["-smp", &s.cpus.to_string()]);

    // One IDE disk is the install target and the data disk of Android-x86.
    a.extend(vec![
        "-drive".to_string(),
        format!(
            "file={},if=ide,index=0,media=disk,format=qcow2",
            s.userdata_disk.display()
        ),
    ]);
    if let Some(iso) = &s.iso {
        a.extend(vec![
            "-drive".to_string(),
            format!(
                "file={},if=ide,index=2,media=cdrom,readonly=on",
                iso.display()
            ),
        ]);
        push_all(&mut a, &["-boot", if s.boot_cd { "order=d" } else { "order=c" }]);
    }

    // Network: only localhost ports are opened; 5555 = adb, 5554 = fastbootd.
    a.extend(vec![
        "-netdev".to_string(),
        format!(
            "user,id=net0,hostfwd=tcp:127.0.0.1:{}-:5555,hostfwd=tcp:127.0.0.1:{}-:5554",
            s.adb_port, s.fastboot_port
        ),
    ]);
    push_all(&mut a, &["-device", "e1000,netdev=net0"]);

    // USB 1.1 input works on every old Android-x86 kernel.
    push_all(&mut a, &["-usb"]);
    push_all(&mut a, &["-device", "usb-tablet"]);
    push_all(&mut a, &["-device", "usb-kbd"]);

    // Standard VGA gives 800x600 in these old images. No virtio GPU, no OVMF.
    push_all(&mut a, &["-vga", "std"]);
    // Bliss OS needs a virtio GPU for Android graphics: with only `-vga std` Android does not
    // finish booting. The VGA device stays for SeaBIOS, GRUB and the installer (D-046).
    if s.bliss_video {
        a.extend(vec![
            "-device".to_string(),
            format!("virtio-gpu-pci,id=gpu0,xres={},yres={}", s.width, s.height),
        ]);
    }
    let vnc = s.vnc_display.is_some();
    if s.headless || vnc {
        push_all(&mut a, &["-display", "none"]);
    } else if s.gtk_window {
        push_all(&mut a, &["-display", "gtk"]);
    } else {
        push_all(&mut a, &["-display", "sdl,gl=off"]);
    }
    if let Some(d) = s.vnc_display {
        // Bliss has two GPUs; link the VNC screen to the virtio GPU so the frame viewer shows
        // Android, not the std VGA text console (D-046).
        let vnc = if s.bliss_video {
            format!("127.0.0.1:{d},display=gpu0")
        } else {
            format!("127.0.0.1:{d}")
        };
        a.extend(vec!["-vnc".to_string(), vnc]);
    }

    a.extend(vec![
        "-qmp".to_string(),
        format!("tcp:127.0.0.1:{},server=on,wait=off", s.qmp_port),
    ]);
    a.extend(vec![
        "-serial".to_string(),
        format!("file:{}", s.serial_log.display()),
    ]);
    if s.daemonize {
        a.extend(vec![
            "-pidfile".to_string(),
            s.pid_file.display().to_string(),
        ]);
        push_all(&mut a, &["-daemonize"]);
    }
    a
}

impl LaunchSpec {
    fn machine_is_virt_kvm(&self) -> bool {
        self.arch == "arm64" && self.accel == "kvm"
    }
}

fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

/// Find QEMU for the guest architecture. `POCKETDROID_QEMU` overrides the search.
pub fn qemu_binary(guest_arch: &str) -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("POCKETDROID_QEMU") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Ok(p);
        }
        return Err(PdError::new(
            "qemu_missing",
            "POCKETDROID_QEMU points to a file that does not exist.",
        )
        .with_details(format!("POCKETDROID_QEMU={}", p.display())));
    }
    let base = if guest_arch == "arm64" {
        "qemu-system-aarch64"
    } else {
        "qemu-system-x86_64"
    };
    let name = exe_name(base);
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let c = dir.join(&name);
            if c.is_file() {
                return Ok(c);
            }
        }
    }
    // Standard install folders that are not always in the PATH of a new shell.
    #[cfg(target_os = "windows")]
    {
        let pf = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        let c = pf.join("qemu").join(&name);
        if c.is_file() {
            return Ok(c);
        }
    }
    #[cfg(target_os = "macos")]
    {
        for dir in ["/Applications/QEMU.app/Contents/MacOS", "/opt/homebrew/bin", "/usr/local/bin"] {
            let c = Path::new(dir).join(&name);
            if c.is_file() {
                return Ok(c);
            }
        }
    }
    Err(PdError::new(
        "qemu_missing",
        "Pocketdroid needs QEMU to run Android, but QEMU was not found on this PC.",
    )
    .with_fix("Install QEMU with the full desktop modules (for example: sudo pacman -S qemu-desktop on Arch/CachyOS, sudo apt install qemu-system-x86 on Debian/Ubuntu, brew install qemu on macOS, or winget install SoftwareFreedomConservancy.QEMU on Windows), then try again."))
}

pub fn qemu_img_binary() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("POCKETDROID_QEMU_IMG") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Ok(p);
        }
    }
    let name = exe_name("qemu-img");
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let c = dir.join(&name);
            if c.is_file() {
                return Ok(c);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let pf = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        let c = pf.join("qemu").join(&name);
        if c.is_file() {
            return Ok(c);
        }
    }
    #[cfg(target_os = "macos")]
    {
        for dir in ["/Applications/QEMU.app/Contents/MacOS", "/opt/homebrew/bin", "/usr/local/bin"] {
            let c = Path::new(dir).join(&name);
            if c.is_file() {
                return Ok(c);
            }
        }
    }
    Err(PdError::new(
        "qemu_missing",
        "Pocketdroid needs qemu-img to make Android disks, but it was not found.",
    )
    .with_fix("Install the QEMU package for your system (it usually comes with QEMU), then try again."))
}

/// Find the UEFI firmware (OVMF / AAVMF) for the guest architecture.
pub fn find_ovmf(guest_arch: &str) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("POCKETDROID_OVMF") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let candidates: &[&str] = if guest_arch == "arm64" {
        &[
            "/usr/share/AAVMF/AAVMF_CODE.fd",
            "/usr/share/edk2/aarch64/QEMU_EFI-pflash.raw",
            "/usr/share/edk2/aarch64/QEMU_CODE.fd",
            "/opt/homebrew/share/qemu/edk2-aarch64-code.fd",
            "/usr/local/share/qemu/edk2-aarch64-code.fd",
            "/Applications/QEMU.app/Contents/Resources/qemu/share/edk2-aarch64-code.fd",
            r"C:\Program Files\qemu\share\edk2-aarch64-code.fd",
            r"C:\Program Files\qemu\share\edk2-arm-code.fd",
        ]
    } else {
        &[
            "/usr/share/edk2/x64/OVMF_CODE.4m.fd",
            "/usr/share/edk2-ovmf/x64/OVMF_CODE.4m.fd",
            "/usr/share/OVMF/OVMF_CODE_4M.fd",
            "/usr/share/ovmf/x64/OVMF_CODE.4m.fd",
            "/usr/share/OVMF/OVMF_CODE.fd",
            "/usr/share/edk2/ovmf/OVMF_CODE.fd",
            "/opt/homebrew/share/qemu/edk2-x86_64-code.fd",
            "/usr/local/share/qemu/edk2-x86_64-code.fd",
            "/Applications/QEMU.app/Contents/Resources/qemu/share/edk2-x86_64-code.fd",
            r"C:\Program Files\qemu\share\edk2-x86_64-code.fd",
            r"C:\Program Files\qemu\share\edk2-i386-code.fd",
        ]
    };
    for c in candidates {
        let p = Path::new(c);
        if p.is_file() {
            return Some(p.to_path_buf());
        }
    }
    // QEMU installed in a custom folder on Windows.
    #[cfg(target_os = "windows")]
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        let share = PathBuf::from(pf).join("qemu").join("share");
        let names: &[&str] = if guest_arch == "arm64" {
            &["edk2-aarch64-code.fd", "edk2-arm-code.fd"]
        } else {
            &["edk2-x86_64-code.fd", "edk2-i386-code.fd"]
        };
        for n in names {
            let p = share.join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Ask QEMU whether a `help` list contains an item.
/// Examples: `-display help` lists `gtk`/`sdl`, `-accel help` lists `whpx`/`hvf`/`tcg`.
pub fn qemu_lists(qemu_bin: &Path, flag: &str, item: &str) -> bool {
    match std::process::Command::new(qemu_bin).args([flag, "help"]).output() {
        Ok(out) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            out.status.success() && text.lines().any(|l| l.trim() == item)
        }
        Err(_) => false,
    }
}

/// True when QEMU can really start with this accelerator (probes by starting it paused).
/// Needed because a QEMU build can list WHPX while the Windows feature is still turned off.
#[cfg(target_os = "windows")]
pub fn accel_starts(qemu_bin: &Path, accel: &str) -> bool {
    use std::process::{Command, Stdio};
    let child = Command::new(qemu_bin)
        .args([
            "-machine", "q35", "-accel", accel, "-m", "64", "-nodefaults", "-display", "none", "-S",
            "-serial", "none", "-monitor", "none",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return false;
    };
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return false,
            Ok(None) if start.elapsed() >= std::time::Duration::from_millis(2500) => {
                let _ = child.kill();
                let _ = child.wait();
                return true;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(_) => {
                let _ = child.kill();
                return false;
            }
        }
    }
}

/// Ask QEMU whether a device model exists in this build (catches partial distro packages).
pub fn qemu_has_device(qemu_bin: &Path, device: &str) -> bool {
    // QEMU exits with code 0 even when the device is unknown, so read the output.
    match std::process::Command::new(qemu_bin)
        .args(["-device", &format!("{device},help")])
        .output()
    {
        Ok(out) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            out.status.success()
                && !text.contains("not found")
                && !text.contains("No such device")
                && text.contains("options:")
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_spec() -> LaunchSpec {
        LaunchSpec {
            qemu_bin: PathBuf::from("qemu-system-x86_64"),
            marker: "abc-123".into(),
            arch: "x86_64".into(),
            accel: "kvm".into(),
            ram_mb: 3072,
            cpus: 2,
            system_disk: PathBuf::from("/data/instances/abc/system.qcow2"),
            userdata_disk: PathBuf::from("/data/instances/abc/userdata.qcow2"),
            efi_vars: PathBuf::from("/data/instances/abc/efi_vars.fd"),
            ovmf_code: PathBuf::from("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
            adb_port: 15555,
            fastboot_port: 15554,
            qmp_port: 15556,
            headless: true,
            width: 1280,
            height: 800,
            vnc_display: None,
            gpu: GpuMode::Auto,
            egl_headless: false,
            gtk_window: false,
            serial_log: PathBuf::from("/data/logs/abc-serial.log"),
            pid_file: PathBuf::from("/data/instances/abc/qemu.pid"),
            daemonize: true,
            legacy_bios: false,
            iso: None,
            boot_cd: false,
            bliss_video: false,
        }
    }

    #[test]
    fn args_include_key_devices_and_localhost_ports() {
        let args = build_args(&sample_spec());
        let line = args.join(" ");
        assert!(line.contains("-name pocketdroid-abc-123"));
        assert!(line.contains("-machine q35"));
        assert!(line.contains("-accel kvm"));
        assert!(line.contains("-device virtio-blk-pci,drive=vda,bootindex=0"));
        assert!(line.contains("-device virtio-blk-pci,drive=vdb,bootindex=1"));
        assert!(line.contains("hostfwd=tcp:127.0.0.1:15555-:5555"));
        assert!(line.contains("hostfwd=tcp:127.0.0.1:15554-:5554"));
        assert!(!line.contains("0.0.0.0"));
        assert!(line.contains("-qmp tcp:127.0.0.1:15556,server=on,wait=off"));
        assert!(line.contains("-display none"));
        assert!(line.contains("-daemonize"));
        assert!(line.contains("boot_x86_64") == false);
        assert!(line.contains("OVMF_CODE.4m.fd"));
    }

    #[test]
    fn windowed_software_mode_uses_sdl_without_gl() {
        let mut s = sample_spec();
        s.headless = false;
        s.gpu = GpuMode::Software;
        let line = build_args(&s).join(" ");
        assert!(line.contains("-device virtio-gpu-pci,xres=1280,yres=800"));
        assert!(line.contains("-display sdl,gl=off"));
    }

    #[test]
    fn phone_shape_and_framed_mode_use_gpu_size_and_local_vnc() {
        let mut s = sample_spec();
        s.width = 720;
        s.height = 1560;
        s.vnc_display = Some(97);
        let line = build_args(&s).join(" ");
        assert!(line.contains("-device virtio-gpu-pci,xres=720,yres=1560"));
        assert!(line.contains("-display none"));
        assert!(line.contains("-vnc 127.0.0.1:97"));
        assert!(!line.contains("-display sdl"));
        assert!(!line.contains("0.0.0.0"));
    }

    #[test]
    fn gtk_window_uses_gtk_display() {
        let mut s = sample_spec();
        s.headless = false;
        s.gpu = GpuMode::Auto;
        s.gtk_window = true;
        let line = build_args(&s).join(" ");
        assert!(line.contains("-device virtio-gpu-pci"));
        assert!(line.contains("-display gtk"));
        assert!(!line.contains("-display sdl"));
    }

    #[test]
    fn hardware_gpu_mode_uses_gl_device() {
        let mut s = sample_spec();
        s.headless = false;
        s.gpu = GpuMode::Hardware;
        s.gtk_window = true; // hardware mode keeps SDL OpenGL, even on Windows (D-028)
        let line = build_args(&s).join(" ");
        assert!(line.contains("-device virtio-gpu-gl-pci"));
        assert!(line.contains("-display sdl,gl=on"));
        assert_eq!(GpuMode::parse("software"), GpuMode::Software);
        assert_eq!(GpuMode::parse("nonsense"), GpuMode::Auto);
    }

    #[test]
    fn hardware_headless_uses_egl_headless_when_available() {
        let mut s = sample_spec();
        s.headless = true;
        s.gpu = GpuMode::Hardware;
        s.egl_headless = true;
        let line = build_args(&s).join(" ");
        assert!(line.contains("-device virtio-gpu-gl-pci"));
        assert!(line.contains("-display egl-headless,gl=on"));
        assert!(!line.contains("-display none"));
    }

    #[test]
    fn hardware_framed_uses_egl_headless_with_local_vnc() {
        let mut s = sample_spec();
        s.headless = true;
        s.vnc_display = Some(97);
        s.gpu = GpuMode::Hardware;
        s.egl_headless = true;
        let line = build_args(&s).join(" ");
        assert!(line.contains("-device virtio-gpu-gl-pci"));
        assert!(line.contains("-display egl-headless,gl=on"));
        assert!(line.contains("-vnc 127.0.0.1:97"));
        assert!(!line.contains("-display none"));
    }

    #[test]
    fn legacy_bios_uses_pc_ide_vga_and_cdrom() {
        let mut s = sample_spec();
        s.legacy_bios = true;
        s.iso = Some(PathBuf::from("/data/images/android-x86-4.4-r5.iso"));
        s.boot_cd = true;
        s.vnc_display = Some(55);
        let line = build_args(&s).join(" ");
        assert!(line.contains("-machine pc"));
        assert!(line.contains("-vga std"));
        assert!(!line.contains("virtio-gpu"));
        assert!(!line.contains("pflash"));
        assert!(!line.contains("OVMF"));
        assert!(line.contains("if=ide,index=0,media=disk,format=qcow2"));
        assert!(line.contains("android-x86-4.4-r5.iso,if=ide,index=2,media=cdrom,readonly=on"));
        assert!(line.contains("-boot order=d"));
        assert!(line.contains("-device e1000,netdev=net0"));
        assert!(line.contains("-display none"));
        assert!(line.contains("-vnc 127.0.0.1:55"));
        assert!(line.contains("hostfwd=tcp:127.0.0.1:15555-:5555"));
        s.boot_cd = false;
        assert!(build_args(&s).join(" ").contains("-boot order=c"));
    }

    #[test]
    fn legacy_bliss_adds_virtio_gpu_beside_vga() {
        let mut s = sample_spec();
        s.legacy_bios = true;
        s.bliss_video = true;
        s.width = 1280;
        s.height = 800;
        s.vnc_display = Some(55);
        let args = build_args(&s);
        let line = args.join(" ");
        assert!(line.contains("-machine pc"));
        assert!(line.contains("-vga std"));
        assert!(line.contains("-device virtio-gpu-pci,id=gpu0,xres=1280,yres=800"));
        assert!(line.contains("-vnc 127.0.0.1:55,display=gpu0"));
        assert!(!line.contains("pflash"));
        assert!(!line.contains("OVMF"));
        // Old Android-x86 images keep the single std VGA screen in VNC.
        s.bliss_video = false;
        let old = build_args(&s).join(" ");
        assert!(old.contains("-vnc 127.0.0.1:55"));
        assert!(!old.contains("display=gpu0"));
        assert!(!old.contains("virtio-gpu"));
    }

    #[test]
    fn tcg_uses_max_cpu() {
        let mut s = sample_spec();
        s.accel = "tcg".into();
        let line = build_args(&s).join(" ");
        assert!(line.contains("-cpu max"));
    }

    #[test]
    fn legacy_whpx_uses_westmere_cpu() {
        let mut s = sample_spec();
        s.legacy_bios = true;
        s.accel = "whpx".into();
        let line = build_args(&s).join(" ");
        assert!(line.contains("-machine pc"));
        assert!(line.contains("-cpu Westmere"));
    }

    #[test]
    fn legacy_whpx_picks_epyc_on_amd_host() {
        assert_eq!(whpx_cpu_for_host("AMD64 Family 25 Model 116 Stepping 1, AuthenticAMD"), "EPYC");
        assert_eq!(whpx_cpu_for_host("Intel64 Family 6 Model 158 Stepping 10, GenuineIntel"), "Westmere");
        assert_eq!(whpx_cpu_for_host(""), "Westmere");
    }
}
