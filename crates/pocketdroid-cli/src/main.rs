// SPDX-License-Identifier: GPL-3.0-or-later
//! Pocketdroid command-line interface. Every GUI action has a CLI command.

mod cli;

use clap::Parser;
use cli::{Cli, Cmd};
use pocketdroid_backend_vm::backend::{list_with_state, resolve};
use pocketdroid_backend_vm::VmBackend;
use pocketdroid_core::addons;
use pocketdroid_core::adb;
use pocketdroid_core::backend::{Backend, CreateRequest, HostCheck, ProgressEvent, StartMode, StartOptions};
use pocketdroid_core::config::Store;
use pocketdroid_core::error::{PdError, Result};
use pocketdroid_core::instance::{
    normalize_language, normalize_theme, save_instance, validate_language, validate_theme,
    validate_timezone,
};
use pocketdroid_core::qemu_setup;
use pocketdroid_core::scrcpy;
use pocketdroid_link_protocol::{
    generate_secret_hex, LinkClient, LinkError, LINK_PACKAGE, LINK_SOCKET,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

struct ProgressPrinter {
    json: bool,
    started: bool,
    last_len: usize,
}

impl ProgressPrinter {
    fn new(json: bool) -> Self {
        Self {
            json,
            started: false,
            last_len: 0,
        }
    }

    fn sink(&mut self) -> impl FnMut(ProgressEvent) + '_ {
        move |ev| self.print(ev)
    }

    fn print(&mut self, ev: ProgressEvent) {
        if self.json {
            return;
        }
        match ev {
            ProgressEvent::Step(msg) => {
                self.end_line();
                eprintln!("• {msg}");
            }
            ProgressEvent::Bytes {
                label,
                done,
                total,
                speed,
            } => {
                let pct = if total > 0 {
                    (done as f64 / total as f64 * 100.0).min(100.0)
                } else {
                    0.0
                };
                let line = format!(
                    "  {label}: {pct:.0}% ({:.1}/{:.1} MB, {:.1} MB/s)",
                    done as f64 / 1_000_000.0,
                    total as f64 / 1_000_000.0,
                    speed as f64 / 1_000_000.0
                );
                let pad = self.last_len.saturating_sub(line.len());
                eprint!("\r{line}{}", " ".repeat(pad));
                let _ = std::io::stderr().flush();
                self.last_len = line.len();
                self.started = true;
            }
            ProgressEvent::Done => self.end_line(),
        }
    }

    fn end_line(&mut self) {
        if self.started && !self.json {
            eprintln!();
        }
        self.started = false;
        self.last_len = 0;
    }
}

fn main() {
    let cli = Cli::parse();
    let json = cli.json;
    match run(cli) {
        Ok(()) => {}
        Err(e) => {
            if json {
                println!(
                    "{}",
                    json!({"ok": false, "error": e.to_json()})
                );
            } else {
                eprintln!("Error: {}", e.message);
                if let Some(fix) = &e.fix {
                    eprintln!("How to fix: {fix}");
                }
                if let Some(details) = &e.details {
                    if std::env::var_os("POCKETDROID_DEBUG").is_some() {
                        eprintln!("Details: {details}");
                    } else {
                        eprintln!("(Set POCKETDROID_DEBUG=1 to see technical details.)");
                    }
                }
            }
            std::process::exit(1);
        }
    }
}

fn open_backend() -> Result<VmBackend> {
    Ok(VmBackend::new(Store::open()?))
}

fn run(cli: Cli) -> Result<()> {
    let json = cli.json;
    let yes = cli.yes;
    let backend = open_backend()?;
    match cli.cmd {
        Cmd::List => cmd_list(&backend, json),
        Cmd::Versions => cmd_versions(&backend, json),
        Cmd::Create {
            name,
            version,
            arch,
            cpus,
            ram,
            storage,
            gpu,
            language,
            theme,
            timezone,
            display,
            no_setup,
        } => {
            let (language, theme, timezone) =
                ask_create_options(language, theme, timezone, json)?;
            let (width, height, dpi) = pocketdroid_core::display::resolve(&display)?;
            let default_cpus = std::thread::available_parallelism()
                .map(|n| n.get() as u32)
                .unwrap_or(2)
                .min(2);
            let req = CreateRequest {
                name,
                version_id: version,
                arch: arch.unwrap_or_default(),
                cpus: cpus.unwrap_or(default_cpus.max(1)),
                ram_mb: ram.unwrap_or(3072),
                storage_gb: storage.unwrap_or(16),
                gpu_mode: gpu.unwrap_or_else(|| "auto".into()),
                language,
                theme,
                timezone,
                width,
                height,
                dpi,
            };
            let mut printer = ProgressPrinter::new(json);
            let mut cfg = {
                let mut sink = printer.sink();
                backend.create_instance(&req, &mut sink)?
            };
            printer.end_line();
            let mut setup_json = Value::Null;
            let mut setup_done = false;
            if !no_setup {
                let outcome = {
                    let mut sink = printer.sink();
                    backend.first_run_setup(&cfg.id, &mut sink)
                };
                printer.end_line();
                match outcome {
                    Ok(o) => {
                        setup_done = o.done;
                        setup_json = json!({"done": o.done, "message": o.message});
                        if !json {
                            if o.done {
                                println!("{}", o.message);
                            } else {
                                eprintln!("Note: {}", o.message);
                            }
                        }
                    }
                    Err(e) => {
                        setup_json = json!({"done": false, "message": e.message});
                        if !json {
                            eprintln!("Note: automatic setup could not run: {}", e.message);
                            eprintln!("Start it with a window and finish the Android welcome screen once.");
                        }
                    }
                }
                cfg.pre_setup_done = setup_done;
            }
            if json {
                print_json(&json!({
                    "ok": true,
                    "instance": instance_json(&cfg, None),
                    "setup": setup_json
                }));
            } else {
                let label = backend
                    .versions()
                    .into_iter()
                    .find(|v| v.id == cfg.version_id)
                    .map(|v| v.label)
                    .unwrap_or_else(|| cfg.version_id.clone());
                println!(
                    "Created \"{}\" ({} / {}, {} cores, {} MB memory, {} GB storage).",
                    cfg.name, label, cfg.arch, cfg.cpus, cfg.ram_mb, cfg.storage_gb
                );
                println!("Start it with: pocketdroid start \"{}\"", cfg.name);
                if cfg.media == "iso" {
                    if no_setup {
                        println!("Installation was skipped. Run `pocketdroid setup \"{}\"` to install it automatically, or start it in a window and use the Installation menu.", cfg.name);
                    } else if !setup_done && !cfg.version_id.starts_with("lineage-tv-") {
                        let menu = pocketdroid_backend_vm::legacy::menu_name(&cfg.version_id);
                        println!("Automatic installation did not finish. Start it in a window and use the {menu} Installation menu.");
                    }
                } else if no_setup {
                    println!("Automatic setup was skipped. Finish the Android welcome screen once in the window, then turn on USB debugging.");
                } else if !setup_done {
                    println!("Automatic setup did not finish. Finish the Android welcome screen once in the window, then run `pocketdroid setup \"{}\"` to try again.", cfg.name);
                }
            }
            Ok(())
        }
        Cmd::Setup { instance } => cmd_setup(&backend, &instance, json),
        Cmd::Start {
            instance,
            headless,
            framed,
        } => cmd_start(&backend, &instance, headless, framed, json),
        Cmd::Stop { instance } => {
            let cfg = resolve(&backend, &instance)?;
            backend.stop_instance(&cfg.id)?;
            if json {
                print_json(&json!({"ok": true, "stopped": cfg.name}));
            } else {
                println!("Stopped \"{}\".", cfg.name);
            }
            Ok(())
        }
        Cmd::Restart {
            instance,
            headless,
            framed,
        } => {
            let cfg = resolve(&backend, &instance)?;
            backend.stop_instance(&cfg.id)?;
            cmd_start(&backend, &cfg.id, headless, framed, json)
        }
        Cmd::Pause { instance } => {
            let cfg = resolve(&backend, &instance)?;
            backend.pause_instance(&cfg.id)?;
            if json {
                print_json(&json!({"ok": true, "paused": cfg.name}));
            } else {
                println!("Paused \"{}\".", cfg.name);
            }
            Ok(())
        }
        Cmd::Resume { instance } => {
            let cfg = resolve(&backend, &instance)?;
            backend.resume_instance(&cfg.id)?;
            if json {
                print_json(&json!({"ok": true, "resumed": cfg.name}));
            } else {
                println!("Resumed \"{}\".", cfg.name);
            }
            Ok(())
        }
        Cmd::Status { instance } => cmd_status(&backend, instance.as_deref(), json),
        Cmd::Delete { instance, force } => {
            let cfg = resolve(&backend, &instance)?;
            if !force && !yes {
                if !confirm(&format!(
                    "Delete \"{}\" and all its apps and data? This cannot be undone. [y/N] ",
                    cfg.name
                ))? {
                    if json {
                        print_json(&json!({"ok": true, "deleted": false, "cancelled": true}));
                    } else {
                        println!("Cancelled. Nothing was deleted.");
                    }
                    return Ok(());
                }
            }
            backend.delete_instance(&cfg.id)?;
            if json {
                print_json(&json!({"ok": true, "deleted": cfg.name}));
            } else {
                println!("Deleted \"{}\".", cfg.name);
            }
            Ok(())
        }
        Cmd::Clone { instance, new_name } => {
            let cfg = resolve(&backend, &instance)?;
            let new_cfg = backend.clone_instance(&cfg.id, &new_name)?;
            if json {
                print_json(&json!({"ok": true, "instance": instance_json(&new_cfg, None)}));
            } else {
                println!("Cloned \"{}\" as \"{}\".", cfg.name, new_cfg.name);
            }
            Ok(())
        }
        Cmd::Rename { instance, new_name } => {
            let cfg = resolve(&backend, &instance)?;
            let new_cfg = backend.rename_instance(&cfg.id, &new_name)?;
            if json {
                print_json(&json!({"ok": true, "instance": instance_json(&new_cfg, None)}));
            } else {
                println!("Renamed \"{}\" to \"{}\".", cfg.name, new_cfg.name);
            }
            Ok(())
        }
        Cmd::Shell { instance, args } => cmd_adb_like(&backend, &instance, AdbKind::Shell(args), json),
        Cmd::Adb { instance, args } => cmd_adb_like(&backend, &instance, AdbKind::Raw(args), json),
        Cmd::Install { instance, file } => cmd_install(&backend, &instance, &file, json),
        Cmd::Apps { instance } => cmd_apps(&backend, &instance, json),
        Cmd::Addons { instance } => cmd_addons(&backend, &instance, json),
        Cmd::Addon {
            instance,
            addon,
            action,
        } => cmd_addon(&backend, &instance, &addon, &action, yes, json),
        Cmd::Launch { instance, package } => cmd_launch(&backend, &instance, &package, json),
        Cmd::AppWindow { instance, package } => {
            cmd_app_window(&backend, &instance, &package, json)
        }
        Cmd::Uninstall { instance, package } => {
            cmd_uninstall(&backend, &instance, &package, yes, json)
        }
        Cmd::Push {
            instance,
            local,
            remote,
        } => cmd_adb_like(
            &backend,
            &instance,
            AdbKind::Args(vec![
                "push".into(),
                local.display().to_string(),
                remote,
            ]),
            json,
        ),
        Cmd::Pull {
            instance,
            remote,
            local,
        } => cmd_adb_like(
            &backend,
            &instance,
            AdbKind::Args(vec!["pull".into(), remote, local.display().to_string()]),
            json,
        ),
        Cmd::Screenshot { instance, out } => cmd_screenshot(&backend, &instance, &out, json),
        Cmd::Logcat { instance, args } => {
            let mut v = vec!["logcat".to_string()];
            v.extend(args);
            cmd_adb_like(&backend, &instance, AdbKind::Args(v), json)
        }
        Cmd::Link {
            instance,
            action,
            limit,
            apk,
        } => cmd_link(&backend, &instance, &action, limit, apk.as_deref(), json),
        Cmd::Doctor => cmd_doctor(&backend, json),
        Cmd::InstallQemu { dry_run } => cmd_install_qemu(&backend, dry_run, json),
        Cmd::Info => cmd_info(&backend, json),
    }
}

fn print_json(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

fn instance_json(cfg: &pocketdroid_core::instance::InstanceConfig, state: Option<&pocketdroid_core::backend::InstanceState>) -> Value {
    let mut obj = json!({
        "id": cfg.id,
        "name": cfg.name,
        "version": cfg.version_id,
        "arch": cfg.arch,
        "cpus": cfg.cpus,
        "ram_mb": cfg.ram_mb,
        "storage_gb": cfg.storage_gb,
        "gpu_mode": cfg.gpu_mode,
        "language": cfg.language,
        "theme": cfg.theme,
        "timezone": cfg.timezone,
        "width": cfg.width,
        "height": cfg.height,
        "dpi": cfg.dpi,
        "pre_setup_done": cfg.pre_setup_done,
        "media": cfg.media,
        "experimental": pocketdroid_backend_vm::catalog::find_image(&cfg.version_id, &cfg.arch)
            .map(|a| a.experimental)
            .unwrap_or(false),
        "created_at": cfg.created_at,
    });
    if let Some(s) = state {
        obj["running"] = json!(s.running);
        obj["paused"] = json!(s.paused);
        obj["pid"] = json!(s.pid);
        obj["adb_port"] = json!(s.adb_port);
        obj["headless"] = json!(s.headless);
        obj["accel"] = json!(s.accel);
        obj["vnc_port"] = json!(s.vnc_port);
    }
    obj
}

fn cmd_list(backend: &VmBackend, json: bool) -> Result<()> {
    let rows = list_with_state(backend)?;
    if json {
        let arr: Vec<Value> = rows
            .iter()
            .map(|(cfg, state)| instance_json(cfg, Some(state)))
            .collect();
        print_json(&json!({"ok": true, "instances": arr}));
        return Ok(());
    }
    if rows.is_empty() {
        println!("You have no Android instances yet.");
        println!("Create one with: pocketdroid create \"My Android\"");
        return Ok(());
    }
    println!("{:<24} {:<14} {:<9} {:<12} {}", "NAME", "VERSION", "STATE", "ADB", "ID");
    for (cfg, state) in rows {
        let adb = state
            .adb_port
            .map(|p| format!("127.0.0.1:{p}"))
            .unwrap_or_else(|| "-".into());
        println!(
            "{:<24} {:<14} {:<9} {:<12} {}",
            cfg.name,
            cfg.version_id,
            state_label(&state),
            adb,
            &cfg.id[..8]
        );
    }
    Ok(())
}

fn cmd_versions(backend: &VmBackend, json: bool) -> Result<()> {
    let versions = backend.versions();
    if json {
        print_json(&json!({"ok": true, "versions": versions}));
        return Ok(());
    }
    println!("Android versions Pocketdroid can run on this PC:");
    for v in &versions {
        let star = if v.recommended {
            "  (Recommended)"
        } else if v.experimental {
            "  (Experimental)"
        } else {
            ""
        };
        println!("  {:<20} {}{}", v.id, v.label, star);
        for n in &v.notes {
            println!("      - {n}");
        }
        println!(
            "      Download: about {} MB from {} ({})",
            v.size_mb, v.source, v.license
        );
    }
    println!("\nUse `--version <id>` with `pocketdroid create` to pick one.");
    Ok(())
}

fn cmd_start(
    backend: &VmBackend,
    instance: &str,
    headless: bool,
    framed: bool,
    json: bool,
) -> Result<()> {
    let cfg = resolve(backend, instance)?;
    // If no window was asked for and there is no desktop, run headless automatically.
    let mut headless = headless;
    if !headless && !framed && cfg!(target_os = "linux") {
        let has_display = std::env::var_os("DISPLAY").is_some()
            || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if !has_display {
            if json {
                return Err(no_display_error(&cfg.name));
            }
            eprintln!("No desktop screen was found, so \"{}\" starts in the background without a window.", cfg.name);
            eprintln!("(Use `pocketdroid start \"{}\"` from a desktop, or `--headless` to skip this note.)", cfg.name);
            headless = true;
        }
    }
    let mode = if framed {
        StartMode::Framed
    } else if headless {
        StartMode::Headless
    } else {
        StartMode::Window
    };
    let opts = StartOptions {
        mode,
        width: None,
        height: None,
    };
    let state = backend.start_instance(&cfg.id, &opts)?;
    if json {
        print_json(&json!({"ok": true, "instance": instance_json(&cfg, Some(&state))}));
        return Ok(());
    }
    println!("Started \"{}\".", cfg.name);
    if let Some(port) = state.adb_port {
        println!("ADB address: 127.0.0.1:{port}");
        println!("  Use it with: pocketdroid adb \"{}\" -- devices", cfg.name);
    }
    if let Some(port) = state.vnc_port {
        println!("Screen stream: 127.0.0.1:{port} (for the Pocketdroid frame window).");
    }
    if headless {
        println!("Running in the background. First boot can take a few minutes.");
    } else if framed {
        println!("Android starts without a normal window. Open it in the Pocketdroid app or its frame window.");
    } else {
        println!("The Android window will open. First boot can take a few minutes.");
    }
    if cfg.media == "iso" {
        let bliss = cfg.version_id.starts_with("bliss-");
        let tv = cfg.version_id.starts_with("lineage-tv-");
        if !cfg.pre_setup_done {
            let menu = pocketdroid_backend_vm::legacy::menu_name(&cfg.version_id);
            if tv {
                println!("This LineageOS TV image opens the {menu} boot menu in the window.");
                println!("Choose Install LineageOS 21.0, then open Install BlissOS on the desktop to install it to the virtual disk.");
            } else {
                println!("This old Android image opens the {menu} Installation menu in the window.");
                println!("Choose Installation to install it to the virtual disk, or run `pocketdroid setup \"{}\"`.", cfg.name);
            }
        }
        if tv {
            println!("LineageOS TV: after the install, start it again and finish the TV setup in the window.");
            println!("For adb, turn on USB debugging in Settings, then Allow this computer.");
        } else if bliss {
            println!("Bliss OS: choose a home app (or finish the first screens) once in the window.");
            println!("Bliss OS 15 and 16 have adb ready after boot. On Bliss OS 14, turn on USB debugging:");
            println!("Settings > System > Developer options > USB debugging, and tap Allow.");
        } else {
            println!("Old Android image: finish the Android welcome screen once in the window.");
            println!("For adb, turn on USB debugging: Settings > About phone > tap Build number 7 times,");
            println!("then Settings > System > Developer options > USB debugging, and tap Allow.");
        }
    } else if cfg.pre_setup_done {
        println!("Android is already set up. adb works after Android finishes booting.");
    } else {
        println!("On the first start, finish the Android welcome screen once in the window.");
        println!("Then turn on USB debugging: Settings > About phone > tap Build number 7 times,");
        println!("then Settings > System > Developer options > USB debugging, and tap Allow.");
        println!("Tip: `pocketdroid setup \"{}\"` can do these steps for you.", cfg.name);
    }
    Ok(())
}

fn cmd_setup(backend: &VmBackend, instance: &str, json: bool) -> Result<()> {
    let cfg = resolve(backend, instance)?;
    if backend.instance_state(&cfg.id)?.running {
        return Err(PdError::new(
            "already_running",
            format!("{} is running.", cfg.name),
        )
        .with_fix(format!("Stop it first with `pocketdroid stop \"{}\"`.", cfg.name)));
    }
    let mut printer = ProgressPrinter::new(json);
    let outcome = {
        let mut sink = printer.sink();
        backend.first_run_setup(&cfg.id, &mut sink)
    };
    printer.end_line();
    match outcome {
        Ok(o) => {
            if json {
                print_json(&json!({
                    "ok": true,
                    "instance": cfg.name,
                    "setup": {"done": o.done, "message": o.message}
                }));
            } else if o.done {
                println!("{}", o.message);
            } else {
                eprintln!("Note: {}", o.message);
            }
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn state_label(state: &pocketdroid_core::backend::InstanceState) -> &'static str {
    if !state.running {
        "stopped"
    } else if state.paused {
        "paused"
    } else {
        "running"
    }
}

fn no_display_error(name: &str) -> PdError {
    PdError::new("no_display", "There is no desktop screen to show the Android window on.")
        .with_fix(format!("Use `pocketdroid start \"{name}\" --headless` to run it without a window."))
}

fn cmd_status(backend: &VmBackend, instance: Option<&str>, json: bool) -> Result<()> {
    if let Some(query) = instance {
        let cfg = resolve(backend, query)?;
        let state = backend.instance_state(&cfg.id)?;
        let mut android = Value::Null;
        if state.running && !state.paused {
            if let Some(port) = state.adb_port {
                if let Some(adb_bin) = adb::find_adb(&backend.store) {
                    let serial = format!("127.0.0.1:{port}");
                    adb::adb_connect(&adb_bin, &serial);
                    let probe = ["shell".to_string(), "getprop".into(), "sys.boot_completed".into()];
                    let (ok, out, err) = adb::adb_output_timeout(
                        &adb_bin,
                        &serial,
                        &probe,
                        Duration::from_secs(8),
                    )?;
                    let booted = ok && out.trim() == "1";
                    let setup_required = !ok && is_android_setup_block(err.trim());
                    let adb_unauthorized = !ok && is_adb_unauthorized(err.trim());
                    let (_, ver, _) = if ok {
                        adb::adb_output_timeout(
                            &adb_bin,
                            &serial,
                            &["shell".into(), "getprop".into(), "ro.build.version.release".into()],
                            Duration::from_secs(8),
                        )?
                    } else {
                        (false, String::new(), String::new())
                    };
                    android = json!({
                        "adb_connected": ok,
                        "adb_unauthorized": adb_unauthorized,
                        "boot_completed": booted,
                        "setup_required": setup_required,
                        "android_version": ver.trim()
                    });
                }
            }
        }
        if json {
            print_json(&json!({"ok": true, "instance": instance_json(&cfg, Some(&state)), "android": android}));
        } else {
            println!("Name:      {}", cfg.name);
            println!("Id:        {}", cfg.id);
            println!("Version:   {} ({})", cfg.version_id, cfg.arch);
            println!("Language:  {}", cfg.language);
            println!("Theme:     {}", cfg.theme);
            println!("Time zone: {}", cfg.timezone);
            if cfg.media == "iso" && cfg.version_id.starts_with("bliss-") {
                println!(
                    "Screen:    {}x{} at {} dpi (virtio GPU)",
                    cfg.width, cfg.height, cfg.dpi
                );
            } else if cfg.media == "iso" {
                println!("Screen:    old image default (800x600 VGA)");
            } else {
                println!(
                    "Screen:    {}x{} at {} dpi",
                    cfg.width, cfg.height, cfg.dpi
                );
            }
            if cfg.media == "iso" {
                println!(
                    "Setup:     {}",
                    if cfg.pre_setup_done {
                        "installed (finish the Android welcome screen in the window once)"
                    } else {
                        "not installed (run `pocketdroid setup <name>` or start it in a window)"
                    }
                );
            } else {
                println!(
                    "Setup:     {}",
                    if cfg.pre_setup_done {
                        "done"
                    } else {
                        "not finished (run `pocketdroid setup <name>`)"
                    }
                );
            }
            println!("State:     {}", state_label(&state));
            if let Some(pid) = state.pid {
                println!("Process:   {pid}");
            }
            if let Some(port) = state.adb_port {
                println!("ADB:       127.0.0.1:{port}");
            }
            if state.running {
                println!(
                    "Mode:      {}",
                    if state.vnc_port.is_some() {
                        "frame window (screen stream)"
                    } else if state.headless == Some(true) {
                        "background (no window)"
                    } else {
                        "window"
                    }
                );
                if let Some(a) = state.accel.as_deref() {
                    if a == "tcg" {
                        println!("Speed:     slow (hardware acceleration is off). Run `pocketdroid doctor` for steps.");
                    } else {
                        println!("Speed:     fast ({})", a.to_uppercase());
                    }
                }
                if let Some(v) = android.get("android_version").and_then(|v| v.as_str()) {
                    if !v.is_empty() {
                        println!("Android:   {v}");
                    }
                }
                if let Some(b) = android.get("boot_completed").and_then(|b| b.as_bool()) {
                    println!("Booted:    {}", if b { "yes" } else { "still starting (first boot can take a few minutes)" });
                }
                if state.paused {
                    println!("Frozen:    Android is paused. Run `pocketdroid resume \"{}\"` to continue.", cfg.name);
                }
                if android.get("setup_required").and_then(|b| b.as_bool()) == Some(true) {
                    println!("Setup:     finish the Android welcome screen once in the window, then turn on USB debugging.");
                }
                if android.get("adb_unauthorized").and_then(|b| b.as_bool()) == Some(true) {
                    println!("USB debug: Android waits for you to tap Allow in the window (Settings > System > Developer options > USB debugging).");
                }
            }
        }
        return Ok(());
    }
    let rows = list_with_state(backend)?;
    if json {
        let arr: Vec<Value> = rows
            .iter()
            .map(|(cfg, state)| instance_json(cfg, Some(state)))
            .collect();
        print_json(&json!({"ok": true, "instances": arr}));
        return Ok(());
    }
    if rows.is_empty() {
        println!("No instances yet.");
        return Ok(());
    }
    for (cfg, state) in rows {
        println!(
            "{}: {} ({}, {})",
            cfg.name,
            if state.running { "running" } else { "stopped" },
            cfg.version_id,
            cfg.arch
        );
    }
    Ok(())
}

fn cmd_doctor(backend: &VmBackend, json: bool) -> Result<()> {
    let checks = backend.host_checks();
    let fatal_fail = checks.iter().any(|c| c.fatal && !c.ok);
    if json {
        print_json(&json!({
            "ok": !fatal_fail,
            "ready": !fatal_fail,
            "checks": checks,
        }));
    } else {
        println!("Pocketdroid doctor: checking this PC…\n");
        for c in &checks {
            let mark = if c.ok { "OK  " } else if c.fatal { "FAIL" } else { "WARN" };
            println!("[{mark}] {}: {}", c.title, c.detail);
            if let Some(fix) = &c.fix {
                println!("       How to fix: {fix}");
            }
        }
        println!();
        if fatal_fail {
            println!("Some things need fixing before Pocketdroid can run Android. See the FAIL lines above.");
        } else {
            println!("This PC is ready. Create an Android with: pocketdroid create \"My Android\"");
        }
    }
    if fatal_fail {
        std::process::exit(1);
    }
    Ok(())
}

fn qemu_missing(checks: &[HostCheck]) -> Vec<&HostCheck> {
    checks
        .iter()
        .filter(|c| (c.id == "qemu" || c.id == "firmware") && !c.ok)
        .collect()
}

fn cmd_install_qemu(backend: &VmBackend, dry_run: bool, json: bool) -> Result<()> {
    let checks = backend.host_checks();
    let missing = qemu_missing(&checks);
    if missing.is_empty() {
        if json {
            print_json(&json!({
                "ok": true,
                "already_installed": true,
                "command": Value::Null,
                "checks": checks,
            }));
        } else {
            println!("QEMU and the UEFI firmware are already installed. Nothing to do.");
        }
        return Ok(());
    }
    let step = qemu_setup::qemu_install_step()?;
    if dry_run {
        if json {
            print_json(&json!({
                "ok": true,
                "dry_run": true,
                "command": step.display(),
                "checks": checks,
            }));
        } else {
            println!("{}", step.display());
        }
        return Ok(());
    }
    if !json {
        eprintln!("Installing QEMU and the UEFI firmware. The system may ask for your password.\n$ {}", step.display());
    }
    qemu_setup::run_install_step(&step, !json)?;
    let after = backend.host_checks();
    let still_missing = qemu_missing(&after);
    if still_missing.is_empty() {
        if json {
            print_json(&json!({
                "ok": true,
                "installed": true,
                "command": step.display(),
                "checks": after,
            }));
        } else {
            println!("QEMU and the UEFI firmware are ready now. Run `pocketdroid doctor` to check everything.");
        }
        return Ok(());
    }
    let details = still_missing
        .iter()
        .map(|c| format!("{}: {}", c.title, c.detail))
        .collect::<Vec<_>>()
        .join("; ");
    Err(
        PdError::new("qemu_install", "QEMU is still not ready after the install command.")
            .with_fix(format!(
                "Run the installer yourself and read its messages: {}",
                step.display()
            ))
            .with_details(details),
    )
}

fn cmd_info(backend: &VmBackend, json: bool) -> Result<()> {
    let info = json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "data_dir": backend.store.root,
        "config_dir": backend.store.config_dir,
        "instances_dir": backend.store.instances_dir(),
        "cache_dir": backend.store.cache_dir(),
        "logs_dir": backend.store.logs_dir(),
        "backend": backend.name(),
    });
    if json {
        print_json(&info);
    } else {
        println!("Pocketdroid {}", env!("CARGO_PKG_VERSION"));
        println!("Data folder:   {}", backend.store.root.display());
        println!("Instances:     {}", backend.store.instances_dir().display());
        println!("Cache:         {}", backend.store.cache_dir().display());
        println!("Logs:          {}", backend.store.logs_dir().display());
    }
    Ok(())
}

fn host_timezone() -> String {
    if let Ok(tz) = std::env::var("TZ") {
        let tz = tz.trim().trim_start_matches(':');
        if validate_timezone(tz).is_ok() {
            return tz.to_string();
        }
    }
    #[cfg(unix)]
    {
        if let Ok(link) = std::fs::read_link("/etc/localtime") {
            let s = link.to_string_lossy();
            if let Some(pos) = s.find("zoneinfo/") {
                let tz = &s[pos + "zoneinfo/".len()..];
                if validate_timezone(tz).is_ok() {
                    return tz.to_string();
                }
            }
        }
    }
    "UTC".to_string()
}

fn prompt_value(label: &str, default: &str) -> String {
    eprint!("{label} [{default}]: ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(0) | Err(_) => default.to_string(),
        Ok(_) => {
            let t = line.trim();
            if t.is_empty() {
                default.to_string()
            } else {
                t.to_string()
            }
        }
    }
}

fn ask_create_options(
    language: Option<String>,
    theme: Option<String>,
    timezone: Option<String>,
    json: bool,
) -> Result<(String, String, String)> {
    let interactive = !json && std::io::stdin().is_terminal();
    let default_tz = host_timezone();
    let mut language = language.unwrap_or_default();
    let mut theme = theme.unwrap_or_default();
    let mut timezone = timezone.unwrap_or_default();

    if interactive {
        if language.trim().is_empty() {
            loop {
                let v = prompt_value("Language (for example en-US or de-DE)", "en-US");
                let n = normalize_language(&v);
                if validate_language(&n).is_ok() {
                    language = n;
                    break;
                }
                eprintln!("Use a language tag such as en-US or de-DE.");
            }
        }
        if theme.trim().is_empty() {
            loop {
                let v = prompt_value("Theme (dark or light)", "dark");
                let n = normalize_theme(&v);
                if validate_theme(&n).is_ok() {
                    theme = n;
                    break;
                }
                eprintln!("Use dark or light.");
            }
        }
        if timezone.trim().is_empty() {
            loop {
                let v = prompt_value(
                    "Time zone (for example Europe/Berlin or UTC)",
                    &default_tz,
                );
                let n = v.trim().to_string();
                if validate_timezone(&n).is_ok() {
                    timezone = n;
                    break;
                }
                eprintln!("Use a time zone name such as Europe/Berlin or UTC.");
            }
        }
    }
    if language.trim().is_empty() {
        language = "en-US".to_string();
    }
    if theme.trim().is_empty() {
        theme = "dark".to_string();
    }
    if timezone.trim().is_empty() {
        timezone = default_tz;
    }
    let language = normalize_language(&language);
    let theme = normalize_theme(&theme);
    let timezone = timezone.trim().to_string();
    validate_language(&language)?;
    validate_theme(&theme)?;
    validate_timezone(&timezone)?;
    Ok((language, theme, timezone))
}

fn confirm(question: &str) -> Result<bool> {
    if !std::io::stdin().is_terminal() {
        return Err(PdError::new(
            "needs_confirm",
            "Pocketdroid needs your OK before it does something that cannot be undone.",
        )
        .with_fix("Run the command again with --yes to confirm."));
    }
    eprint!("{question}");
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    let a = answer.trim().to_lowercase();
    Ok(a == "y" || a == "yes")
}

enum AdbKind {
    Shell(Vec<String>),
    Raw(Vec<String>),
    Args(Vec<String>),
}

fn running_serial(backend: &VmBackend, instance: &str) -> Result<(String, String)> {
    let cfg = resolve(backend, instance)?;
    let serial = backend.adb_serial(&cfg.id)?.ok_or_else(|| {
        PdError::new("not_running", format!("{} is not running.", cfg.name))
            .with_fix(format!(
                "Start it first with `pocketdroid start \"{}\"`, and wait for Android to finish booting.",
                cfg.name
            ))
    })?;
    let state = backend.instance_state(&cfg.id)?;
    if state.paused {
        return Err(PdError::new(
            "paused",
            format!("{} is paused (frozen).", cfg.name),
        )
        .with_fix(format!("Run `pocketdroid resume \"{}\"` first.", cfg.name)));
    }
    Ok((cfg.name, serial))
}

fn cmd_adb_like(backend: &VmBackend, instance: &str, kind: AdbKind, json: bool) -> Result<()> {
    let (name, serial) = running_serial(backend, instance)?;
    let mut printer = ProgressPrinter::new(json);
    let adb_bin = adb::ensure_adb(&backend.store, &mut printer.sink())?;
    printer.end_line();
    adb::adb_connect(&adb_bin, &serial);

    let (interactive, args): (bool, Vec<String>) = match kind {
        AdbKind::Shell(a) => {
            if a.is_empty() {
                (true, vec!["shell".into()])
            } else {
                let mut v = vec!["shell".to_string()];
                v.extend(a);
                (false, v)
            }
        }
        AdbKind::Raw(a) => {
            if a.is_empty() {
                return Err(PdError::new("invalid_args", "Tell Pocketdroid which adb command to run.")
                    .with_fix(format!("Example: pocketdroid adb \"{name}\" -- devices -l")));
            }
            (false, a)
        }
        AdbKind::Args(a) => (false, a),
    };

    if interactive && !json {
        let status = adb::adb_command(&adb_bin, &serial, &args)
            .status()
            .map_err(|e| PdError::new("adb_error", "adb could not start.").with_details(e.to_string()))?;
        if !status.success() {
            return Err(PdError::new("adb_error", "adb command failed.").with_details(format!("exit {:?}", status.code())));
        }
        return Ok(());
    }
    let (ok, out, err) = adb::adb_output(&adb_bin, &serial, &args)?;
    if json {
        print_json(&json!({"ok": ok, "instance": name, "adb": serial, "stdout": out, "stderr": err}));
        if !ok {
            std::process::exit(1);
        }
        return Ok(());
    }
    print!("{out}");
    if !err.trim().is_empty() {
        eprint!("{err}");
    }
    if !ok {
        return Err(adb_failure(&name, &err));
    }
    Ok(())
}

fn is_android_setup_block(err: &str) -> bool {
    let e = err.to_ascii_lowercase();
    e.contains("closed") || e.contains("tradein")
}

fn is_adb_unauthorized(err: &str) -> bool {
    err.to_ascii_lowercase().contains("unauthorized")
}

/// Plain-language error for a failed adb call, with the first-time setup hint when relevant.
fn adb_failure(name: &str, err: &str) -> PdError {
    if is_android_setup_block(err) {
        return PdError::new(
            "android_setup",
            format!("\"{name}\" is still on its Android welcome screen, so Android blocks PC tools for now."),
        )
        .with_fix("Open the instance window and finish the Android welcome screen once (you can skip Google and Wi-Fi). Then turn on USB debugging: Settings > About phone > tap Build number 7 times, then Settings > System > Developer options > USB debugging, and tap Allow when Android asks.")
        .with_details(err.trim().to_string());
    }
    if is_adb_unauthorized(err) {
        return PdError::new(
            "adb_unauthorized",
            format!("Android has not allowed this PC to use adb on \"{name}\" yet."),
        )
        .with_fix("Open the instance window and tap Allow on the \"Allow USB debugging?\" dialog (tick \"Always allow from this computer\"). If no dialog shows, turn on Settings > System > Developer options > USB debugging.")
        .with_details(err.trim().to_string());
    }
    if err.to_ascii_lowercase().contains("offline") || err.to_ascii_lowercase().contains("not found") {
        return PdError::new("adb_error", format!("Pocketdroid cannot reach \"{name}\" yet."))
            .with_fix("Android may still be starting. Wait a minute and check `pocketdroid status`.")
            .with_details(err.trim().to_string());
    }
    PdError::new("adb_error", "adb command failed.")
        .with_fix("Is the instance still booting? Try `pocketdroid status` and wait a minute.")
        .with_details(err.trim().to_string())
}

/// Connect adb to a running instance. Returns the name, the adb program and the serial.
fn running_adb(
    backend: &VmBackend,
    instance: &str,
    json: bool,
) -> Result<(String, std::path::PathBuf, String)> {
    let (name, serial) = running_serial(backend, instance)?;
    let mut printer = ProgressPrinter::new(json);
    let adb_bin = adb::ensure_adb(&backend.store, &mut printer.sink())?;
    printer.end_line();
    adb::adb_connect(&adb_bin, &serial);
    Ok((name, adb_bin, serial))
}

fn validate_package(package: &str) -> Result<()> {
    if adb::valid_package_name(package) {
        Ok(())
    } else {
        Err(PdError::new(
            "invalid_args",
            format!("\"{package}\" is not a valid Android app package name."),
        )
        .with_fix("Use a package name such as org.fdroid.fdroid. See `pocketdroid apps <instance>`."))
    }
}

fn cmd_apps(backend: &VmBackend, instance: &str, json: bool) -> Result<()> {
    let (name, adb_bin, serial) = running_adb(backend, instance, json)?;
    let args = vec![
        "shell".to_string(),
        "pm".to_string(),
        "list".to_string(),
        "packages".to_string(),
        "-3".to_string(),
    ];
    let (ok, out, err) = adb::adb_output(&adb_bin, &serial, &args)?;
    if !ok {
        return Err(adb_failure(&name, &err));
    }
    let packages = adb::parse_pm_list_packages(&out);
    if json {
        let apps: Vec<Value> = packages
            .iter()
            .map(|p| json!({"package": p}))
            .collect();
        print_json(&json!({"ok": true, "instance": name, "apps": apps}));
        return Ok(());
    }
    if packages.is_empty() {
        println!("\"{name}\" has no user apps installed yet.");
        return Ok(());
    }
    for p in packages {
        println!("{p}");
    }
    Ok(())
}

fn adb_shell_args(args: &[&str]) -> Vec<String> {
    let mut full = vec!["shell".to_string()];
    full.extend(args.iter().map(|s| s.to_string()));
    full
}

fn cmd_addons(backend: &VmBackend, instance: &str, json: bool) -> Result<()> {
    let (name, adb_bin, serial) = running_adb(backend, instance, json)?;
    let (ok, out, err) = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &adb_shell_args(&["pm", "list", "packages"]),
        Duration::from_secs(20),
    )?;
    if !ok {
        return Err(adb_failure(&name, &err));
    }
    let all: BTreeSet<String> = adb::parse_pm_list_packages(&out).into_iter().collect();
    let (ok_s, out_s, err_s) = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &adb_shell_args(&["pm", "list", "packages", "-s"]),
        Duration::from_secs(20),
    )?;
    if !ok_s {
        return Err(adb_failure(&name, &err_s));
    }
    let system: BTreeSet<String> = adb::parse_pm_list_packages(&out_s)
        .into_iter()
        .collect();
    let magisk_probe = if all.contains("com.topjohnwu.magisk") {
        None
    } else {
        let (ok_m, out_m, _) = adb::adb_output_timeout(
            &adb_bin,
            &serial,
            &adb_shell_args(&["magisk", "-v"]),
            Duration::from_secs(5),
        )?;
        if ok_m {
            Some(out_m)
        } else {
            None
        }
    };
    let sdk_from_adb = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &adb_shell_args(&["getprop", "ro.build.version.sdk"]),
        Duration::from_secs(5),
    )
    .ok()
    .filter(|(ok, _, _)| *ok)
    .and_then(|(_, out, _)| out.trim().parse::<u32>().ok());
    let release_from_adb = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &adb_shell_args(&["getprop", "ro.build.version.release"]),
        Duration::from_secs(5),
    )
    .ok()
    .filter(|(ok, _, _)| *ok)
    .map(|(_, out, _)| out.trim().to_string())
    .unwrap_or_default();
    let fallback = resolve(backend, instance)
        .ok()
        .and_then(|cfg| addons::android_sdk_for_version(&cfg.version_id));
    let sdk = sdk_from_adb.or_else(|| fallback.map(|(s, _)| s));
    let release = if release_from_adb.is_empty() {
        fallback.map(|(_, r)| r.to_string()).unwrap_or_default()
    } else {
        release_from_adb
    };
    let states = addons::statuses(&all, &system, magisk_probe.as_deref(), sdk, &release);
    if json {
        print_json(&json!({"ok": true, "instance": name, "addons": states}));
        return Ok(());
    }
    println!("Add-ons on \"{name}\":");
    for a in states.iter().filter(|a| a.supported) {
        println!(
            "  {}: {}",
            a.name,
            if a.installed { "installed" } else { "not installed" }
        );
        println!("      {}", a.detail);
    }
    let unsupported: Vec<_> = states.iter().filter(|a| !a.supported).collect();
    if !unsupported.is_empty() {
        println!("Unsupported on this Android Version:");
        for a in unsupported {
            println!(
                "  {}: {}",
                a.name,
                if a.installed { "installed" } else { "not installed" }
            );
            println!("      {}", a.detail);
            println!("      {}", a.support_note);
        }
    }
    println!("Use `pocketdroid addon \"{name}\" <gapps|microg|magisk|supersu> install` or `remove` to see the steps.");
    Ok(())
}

fn cmd_addon(
    backend: &VmBackend,
    instance: &str,
    addon: &str,
    action: &str,
    yes: bool,
    json: bool,
) -> Result<()> {
    let cfg = resolve(backend, instance)?;
    let def = addons::find_addon(addon).ok_or_else(|| {
        PdError::new(
            "invalid_args",
            format!("There is no add-on named \"{addon}\"."),
        )
        .with_fix("Use gapps, microg, magisk or supersu. See `pocketdroid addons <instance>`.")
    })?;
    let sdk = addons::android_sdk_for_version(&cfg.version_id).map(|(s, _)| s);
    let display = addons::display_name(def, sdk);
    let warning = addons::warning_for(def, sdk);
    let action = action.trim().to_ascii_lowercase();
    let steps = match action.as_str() {
        "install" => def.install_steps,
        "remove" => def.remove_steps,
        _ => {
            return Err(PdError::new(
                "invalid_args",
                format!("\"{action}\" is not install or remove."),
            )
            .with_fix("Use `install` or `remove`."));
        }
    };
    if !yes {
        let question = format!(
            "Show the {action} steps for {} on \"{}\"? Pocketdroid will not change Android. [y/N] ",
            display, cfg.name
        );
        if !confirm(&question)? {
            if json {
                print_json(&json!({
                    "ok": true,
                    "addon": def.id,
                    "action": action,
                    "cancelled": true
                }));
            } else {
                println!("Cancelled. Android was not changed.");
            }
            return Ok(());
        }
    }
    if json {
        print_json(&json!({
            "ok": true,
            "addon": def.id,
            "action": action,
            "steps": steps,
            "cancelled": false
        }));
        return Ok(());
    }
    println!(
        "{}: {action} steps for \"{}\"",
        display, cfg.name
    );
    println!("Warning: {}", warning);
    for (i, step) in steps.iter().enumerate() {
        println!("  {}. {step}", i + 1);
    }
    println!("These steps are manual. Pocketdroid did not change Android.");
    Ok(())
}

fn cmd_launch(backend: &VmBackend, instance: &str, package: &str, json: bool) -> Result<()> {
    validate_package(package)?;
    let (name, adb_bin, serial) = running_adb(backend, instance, json)?;
    let args = vec![
        "shell".to_string(),
        "monkey".to_string(),
        "-p".to_string(),
        package.to_string(),
        "-c".to_string(),
        "android.intent.category.LAUNCHER".to_string(),
        "1".to_string(),
    ];
    let (ok, out, err) = adb::adb_output(&adb_bin, &serial, &args)?;
    let opened = ok && out.contains("Events injected");
    if json {
        print_json(&json!({
            "ok": opened,
            "instance": name,
            "package": package,
            "stdout": out.trim(),
            "stderr": err.trim()
        }));
        if !opened {
            std::process::exit(1);
        }
        return Ok(());
    }
    if opened {
        println!("Opened {package} on \"{name}\".");
        Ok(())
    } else {
        let reason = format!("{out}{err}");
        Err(PdError::new(
            "adb_error",
            format!("Android could not open {package}."),
        )
        .with_fix("Check that the app is installed and has a screen to open. Wait until Android finished booting.")
        .with_details(reason.trim().to_string()))
    }
}

fn cmd_app_window(
    backend: &VmBackend,
    instance: &str,
    package: &str,
    json: bool,
) -> Result<()> {
    validate_package(package)?;
    let cfg = resolve(backend, instance)?;
    let (name, adb_bin, serial) = running_adb(backend, &cfg.id, json)?;

    let sdk_args = vec![
        "shell".to_string(),
        "getprop".to_string(),
        "ro.build.version.sdk".to_string(),
    ];
    let (ok, out, err) =
        adb::adb_output_timeout(&adb_bin, &serial, &sdk_args, Duration::from_secs(15))?;
    if !ok {
        return Err(adb_failure(&name, &err));
    }
    let sdk_text = out.trim();
    let sdk: u32 = sdk_text.parse().map_err(|_| {
        PdError::new(
            "adb_error",
            format!("Pocketdroid could not read the Android version on \"{name}\"."),
        )
        .with_fix("Wait until Android finished booting, then try again.")
        .with_details(format!("{out}{err}").trim().to_string())
    })?;
    let virtual_display = sdk >= 33;

    if !virtual_display {
        let launch_args = vec![
            "shell".to_string(),
            "monkey".to_string(),
            "-p".to_string(),
            package.to_string(),
            "-c".to_string(),
            "android.intent.category.LAUNCHER".to_string(),
            "1".to_string(),
        ];
        let (ok, out, err) = adb::adb_output_timeout(
            &adb_bin,
            &serial,
            &launch_args,
            Duration::from_secs(20),
        )?;
        if !(ok && out.contains("Events injected")) {
            let reason = format!("{out}{err}");
            if is_android_setup_block(&reason) || is_adb_unauthorized(&reason) {
                return Err(adb_failure(&name, &reason));
            }
            return Err(PdError::new(
                "adb_error",
                format!("Android could not open {package} on \"{name}\"."),
            )
            .with_fix("Check that the app is installed and has a screen to open. Wait until Android finished booting.")
            .with_details(reason.trim().to_string()));
        }
    }

    let scrcpy_bin = scrcpy::find_scrcpy_or_error()?;
    let raw_title = format!("{package} on {name}");
    let title = if raw_title.chars().count() <= 120 {
        raw_title
    } else {
        let mut short: String = raw_title.chars().take(117).collect();
        short.push_str("...");
        short
    };
    let pid = scrcpy::spawn_app_window(
        &scrcpy_bin,
        &adb_bin,
        &serial,
        package,
        &title,
        cfg.width,
        cfg.height,
        cfg.dpi,
        virtual_display,
    )?;
    let mode = if virtual_display {
        "virtual_display"
    } else {
        "mirror"
    };
    if json {
        print_json(&json!({
            "ok": true,
            "instance": name,
            "package": package,
            "pid": pid,
            "sdk": sdk,
            "mode": mode,
            "scrcpy": scrcpy_bin.display().to_string()
        }));
        return Ok(());
    }
    println!("Opened {package} in its own window on \"{name}\".");
    if !virtual_display {
        println!("Android 12 or older has no virtual displays; the window mirrors the Android screen.");
    }
    Ok(())
}

fn cmd_uninstall(
    backend: &VmBackend,
    instance: &str,
    package: &str,
    yes: bool,
    json: bool,
) -> Result<()> {
    validate_package(package)?;
    let cfg = resolve(backend, instance)?;
    if !yes {
        if !confirm(&format!(
            "Uninstall {package} from \"{}\"? Its app data is deleted. [y/N] ",
            cfg.name
        ))? {
            if json {
                print_json(&json!({"ok": true, "uninstalled": false, "cancelled": true}));
            } else {
                println!("Cancelled. Nothing was removed.");
            }
            return Ok(());
        }
    }
    let (name, adb_bin, serial) = running_adb(backend, &cfg.id, json)?;
    let args = vec!["uninstall".to_string(), package.to_string()];
    let (ok, out, err) = adb::adb_output(&adb_bin, &serial, &args)?;
    let done = ok && format!("{out}{err}").contains("Success");
    if json {
        print_json(&json!({
            "ok": done,
            "instance": name,
            "package": package,
            "stdout": out.trim(),
            "stderr": err.trim()
        }));
        if !done {
            std::process::exit(1);
        }
        return Ok(());
    }
    if done {
        println!("Uninstalled {package} from \"{name}\".");
        Ok(())
    } else {
        let reason = format!("{out}{err}");
        Err(PdError::new(
            "adb_error",
            format!("Android did not uninstall {package}."),
        )
        .with_fix("Some system apps cannot be removed. Check that Android finished booting and try again.")
        .with_details(reason.trim().to_string()))
    }
}

fn find_link_apk(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        return Err(PdError::new(
            "not_found",
            format!("The Pocketdroid Link app file was not found: {}", path.display()),
        )
        .with_fix("Pass the full path with --apk /path/to/pocketdroid-link.apk."));
    }
    if let Some(from_env) = std::env::var_os("POCKETDROID_LINK_APK") {
        let path = PathBuf::from(from_env);
        if path.is_file() {
            return Ok(path);
        }
        return Err(PdError::new(
            "not_found",
            "The Pocketdroid Link app file in POCKETDROID_LINK_APK was not found.",
        )
        .with_fix("Set POCKETDROID_LINK_APK to the full path of pocketdroid-link.apk, or pass --apk.")
        .with_details(path.display().to_string()));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["pocketdroid-link.apk", "PocketdroidLink.apk"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }
    Err(PdError::new(
        "not_found",
        "The Pocketdroid Link app file was not found.",
    )
    .with_fix("Pass --apk /path/to/pocketdroid-link.apk, set POCKETDROID_LINK_APK to its path, or put pocketdroid-link.apk beside the pocketdroid program."))
}

fn start_link_app(name: &str, adb_bin: &Path, serial: &str) -> Result<String> {
    let args = vec![
        "shell".to_string(),
        "am".to_string(),
        "start".to_string(),
        "-n".to_string(),
        format!("{LINK_PACKAGE}/.MainActivity"),
    ];
    let (ok, out, err) = adb::adb_output_timeout(adb_bin, serial, &args, Duration::from_secs(15))?;
    let combined = format!("{out}{err}");
    if !ok || combined.contains("Error:") || combined.contains("Exception") {
        return Err(PdError::new(
            "link_unavailable",
            format!("Pocketdroid Link could not start on \"{name}\"."),
        )
        .with_fix(format!(
            "Install it first with `pocketdroid link \"{name}\" install`."
        ))
        .with_details(combined.trim().to_string()));
    }
    Ok(combined)
}

fn cmd_link(
    backend: &VmBackend,
    instance: &str,
    action: &str,
    limit: Option<u32>,
    apk: Option<&Path>,
    json: bool,
) -> Result<()> {
    let action = action.trim().to_ascii_lowercase();
    match action.as_str() {
        "install" => cmd_link_install(backend, instance, apk, json),
        "start" => cmd_link_start(backend, instance, json),
        "status" | "notifications" | "foreground" => {
            cmd_link_query(backend, instance, &action, limit, json)
        }
        other => Err(PdError::new(
            "invalid_args",
            format!("\"{other}\" is not a Pocketdroid Link action."),
        )
        .with_fix("Use install, start, status, notifications or foreground.")),
    }
}

fn cmd_link_install(
    backend: &VmBackend,
    instance: &str,
    apk: Option<&Path>,
    json: bool,
) -> Result<()> {
    let apk_path = find_link_apk(apk)?;
    let ext = apk_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "apk" {
        return Err(PdError::new(
            "unsupported",
            "Pocketdroid Link must be installed from an .apk file.",
        )
        .with_fix("Use pocketdroid-link.apk and try again."));
    }
    let mut cfg = resolve(backend, instance)?;
    let (name, adb_bin, serial) = running_adb(backend, &cfg.id, json)?;
    if !json {
        println!("Installing {} on \"{}\"…", apk_path.display(), name);
    }
    let install_args = vec![
        "install".to_string(),
        "-r".to_string(),
        "-g".to_string(),
        apk_path.display().to_string(),
    ];
    let (ok, out, err) = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &install_args,
        Duration::from_secs(120),
    )?;
    let combined = format!("{out}{err}");
    if !(ok && combined.contains("Success")) {
        if is_android_setup_block(&combined) || is_adb_unauthorized(&combined) {
            return Err(adb_failure(&name, &combined));
        }
        return Err(PdError::new(
            "install_failed",
            format!("Android did not install Pocketdroid Link on \"{name}\"."),
        )
        .with_fix("Check that Android finished booting and that the APK is valid, then try again.")
        .with_details(combined.trim().to_string()));
    }

    // Every install rotates the secret; a failed authentication is fixed by running install again.
    let secret = generate_secret_hex();
    push_link_secret(&name, &adb_bin, &serial, &secret)?;
    cfg.link_secret = secret;
    save_instance(&backend.store, &cfg)?;
    start_link_app(&name, &adb_bin, &serial)?;

    let next_steps = json!([
        "Open Pocketdroid Link on the Android.",
        "Allow Notification access.",
        "Allow Usage access.",
        format!("Run: pocketdroid link \"{name}\" status")
    ]);
    if json {
        print_json(&json!({
            "ok": true,
            "instance": name,
            "action": "install",
            "apk": apk_path.display().to_string(),
            "started": true,
            "next_steps": next_steps
        }));
    } else {
        println!("Installed and started Pocketdroid Link on \"{name}\".");
        println!("On the Android, open Pocketdroid Link and allow:");
        println!("  1. Notification access");
        println!("  2. Usage access");
        println!("Then check it with: pocketdroid link \"{name}\" status");
    }
    Ok(())
}

/// Write the Link secret to the app's external files folder.
///
/// The secret goes through a temporary 0600 file and `adb push` to `link_secret.new`,
/// then a checked chmod 0644 and rename to `link_secret`, so it never appears in
/// an Android shell command line or in logs. The host temporary file is removed after
/// the push.
fn push_link_secret(name: &str, adb_bin: &Path, serial: &str, secret: &str) -> Result<()> {
    let files_dir = format!("/sdcard/Android/data/{LINK_PACKAGE}/files");
    let secret_path = format!("{files_dir}/link_secret");
    let staged_path = format!("{files_dir}/link_secret.new");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_path = std::env::temp_dir().join(format!(
        "pocketdroid-link-secret-{}-{stamp}",
        std::process::id()
    ));
    let write_temp = || -> std::io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp_path)?;
        file.write_all(secret.as_bytes())?;
        file.sync_all()
    };
    if let Err(error) = write_temp() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(PdError::new(
            "link_secret",
            "Pocketdroid could not prepare the Link secret file.",
        )
        .with_fix("Check that the temporary folder is writable, then try again.")
        .with_details(error.to_string()));
    }

    let result = (|| -> Result<()> {
        let run = |args: Vec<String>| -> Result<()> {
            let (ok, out, err) =
                adb::adb_output_timeout(adb_bin, serial, &args, Duration::from_secs(20))?;
            if ok {
                return Ok(());
            }
            let reason = format!("{out}{err}");
            if is_android_setup_block(&reason) || is_adb_unauthorized(&reason) {
                return Err(adb_failure(name, &reason));
            }
            Err(PdError::new(
                "link_secret",
                format!("Pocketdroid could not write the Link secret on \"{name}\"."),
            )
            .with_fix("Wait until Android finished booting, then run the install command again.")
            .with_details(reason.trim().to_string()))
        };
        run(vec!["shell".to_string(), "mkdir".to_string(), "-p".to_string(), files_dir])?;
        run(vec![
            "push".to_string(),
            temp_path.display().to_string(),
            staged_path.clone(),
        ])?;
        // Shared storage shows the pushed file as owned by shell, so 0600 blocked the app.
        // 0644 lets the app read it; the Android/data folder keeps other apps out.
        run(vec!["shell".to_string(), "chmod".to_string(), "644".to_string(), staged_path.clone()])?;
        // Rename after chmod so the app never reads a partial or unreadable secret file.
        run(vec!["shell".to_string(), "mv".to_string(), staged_path, secret_path])?;
        Ok(())
    })();
    let _ = std::fs::remove_file(&temp_path);
    result
}

fn cmd_link_start(backend: &VmBackend, instance: &str, json: bool) -> Result<()> {
    let cfg = resolve(backend, instance)?;
    let (name, adb_bin, serial) = running_adb(backend, &cfg.id, json)?;
    start_link_app(&name, &adb_bin, &serial)?;
    if json {
        print_json(&json!({"ok": true, "instance": name, "action": "start", "started": true}));
    } else {
        println!("Started Pocketdroid Link on \"{name}\".");
    }
    Ok(())
}

fn link_error(name: &str, error: LinkError) -> PdError {
    let auth_error = || {
        PdError::new(
            "link_auth",
            format!("Pocketdroid Link on \"{name}\" did not accept this PC's secret."),
        )
        .with_fix(format!(
            "Run `pocketdroid link \"{name}\" install` again to write a new secret and restart the app."
        ))
    };
    let unavailable = |details: String| {
        PdError::new(
            "link_unavailable",
            format!("Pocketdroid Link is not running on \"{name}\" or did not answer."),
        )
        .with_fix(format!(
            "Open Pocketdroid Link on the Android, or run `pocketdroid link \"{name}\" start` or `install`, then try again."
        ))
        .with_details(details)
    };
    let protocol_error = |reason: String| {
        PdError::new(
            "link_protocol",
            format!("Pocketdroid Link on \"{name}\" sent an answer that Pocketdroid could not read."),
        )
        .with_fix(format!(
            "Update the Link app with `pocketdroid link \"{name}\" install` and try again."
        ))
        .with_details(reason)
    };
    match error {
        LinkError::InvalidSecret(reason) => PdError::new(
            "invalid_config",
            format!("The Link secret for \"{name}\" is damaged."),
        )
        .with_fix(format!(
            "Run `pocketdroid link \"{name}\" install` again to write a new secret."
        ))
        .with_details(reason),
        LinkError::Auth => auth_error(),
        LinkError::Remote { code, message } => match code.as_str() {
            "auth" => auth_error(),
            "no_permission" => PdError::new(
                "link_no_permission",
                format!("Pocketdroid Link on \"{name}\" needs an Android permission."),
            )
            .with_fix("Open Pocketdroid Link on the Android and allow Notification access (for notifications) or Usage access (for the foreground app).")
            .with_details(message),
            "bad_request" => PdError::new(
                "invalid_args",
                format!("Pocketdroid Link did not accept that request for \"{name}\"."),
            )
            .with_fix("Check the options, for example --limit between 1 and 100.")
            .with_details(message),
            "unsupported" => PdError::new(
                "link_unsupported",
                format!("Pocketdroid Link on \"{name}\" does not support that request."),
            )
            .with_fix(format!(
                "Update the Link app with `pocketdroid link \"{name}\" install`."
            ))
            .with_details(message),
            _ => PdError::new(
                "link_error",
                if message.is_empty() {
                    format!("Pocketdroid Link on \"{name}\" returned an error.")
                } else {
                    format!("Pocketdroid Link on \"{name}\": {message}")
                },
            )
            .with_details(format!("code: {code}")),
        },
        LinkError::Timeout => PdError::new(
            "link_timeout",
            format!("Pocketdroid Link on \"{name}\" did not answer."),
        )
        .with_fix(format!(
            "Open Pocketdroid Link on the Android and try again. If it still fails, run `pocketdroid link \"{name}\" install`."
        )),
        LinkError::ConnectionClosed => unavailable("connection closed".to_string()),
        LinkError::Io(error) => unavailable(error.to_string()),
        LinkError::Protocol(reason) => protocol_error(reason),
        LinkError::InvalidNonce(reason) => protocol_error(reason),
        LinkError::LineTooLong => protocol_error("message larger than 1 MiB".to_string()),
    }
}

/// Connect to the forwarded Link port, with a short wait for a just-started app.
fn connect_link(port: u16, secret: &str) -> std::result::Result<LinkClient, LinkError> {
    let mut attempts = 0;
    loop {
        match LinkClient::connect(port, secret) {
            Ok(client) => return Ok(client),
            Err(error)
                if matches!(&error, LinkError::ConnectionClosed | LinkError::Io(_))
                    && attempts < 10 =>
            {
                attempts += 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(error) => return Err(error),
        }
    }
}

fn cmd_link_query(
    backend: &VmBackend,
    instance: &str,
    action: &str,
    limit: Option<u32>,
    json: bool,
) -> Result<()> {
    let mut cfg = resolve(backend, instance)?;
    let (name, adb_bin, serial) = running_adb(backend, &cfg.id, json)?;
    let forward_args = vec![
        "forward".to_string(),
        "tcp:0".to_string(),
        format!("localabstract:{LINK_SOCKET}"),
    ];
    let (ok, out, err) = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &forward_args,
        Duration::from_secs(15),
    )?;
    if !ok {
        return Err(adb_failure(&name, &err));
    }
    let port_text = out.trim().lines().last().unwrap_or("").trim();
    let port: u16 = port_text.parse().map_err(|_| {
        PdError::new(
            "adb_error",
            "adb did not return a local port for Pocketdroid Link.",
        )
        .with_fix("Check that Android finished booting, then try again.")
        .with_details(format!("{out}{err}").trim().to_string())
    })?;

    let result = (|| -> Result<Value> {
        let mut client = match connect_link(port, &cfg.link_secret) {
            Ok(client) => client,
            Err(LinkError::Auth) => {
                // A failed app MAC means the host probably reached another process on the local socket.
                // Rotate the secret and restart the Link app, then try once more.
                let secret = generate_secret_hex();
                push_link_secret(&name, &adb_bin, &serial, &secret)?;
                cfg.link_secret = secret;
                save_instance(&backend.store, &cfg)?;
                start_link_app(&name, &adb_bin, &serial)?;
                connect_link(port, &cfg.link_secret).map_err(|error| link_error(&name, error))?
            }
            Err(error) => return Err(link_error(&name, error)),
        };
        match action {
            "status" => {
                let status = client.status().map_err(|error| link_error(&name, error))?;
                let status_value = serde_json::to_value(&status).map_err(|error| {
                    PdError::new("internal", "Could not format the Link status.")
                        .with_details(error.to_string())
                })?;
                if !json {
                    println!("Pocketdroid Link on \"{name}\":");
                    println!("  App:                 {}", status.app);
                    println!("  Android:             {} (API {})", status.android, status.sdk);
                    println!(
                        "  Notification access: {}",
                        if status.notification_access {
                            "allowed"
                        } else {
                            "not allowed"
                        }
                    );
                    println!(
                        "  Usage access:        {}",
                        if status.usage_access {
                            "allowed"
                        } else {
                            "not allowed"
                        }
                    );
                    if !status.notification_access || !status.usage_access {
                        println!("Open Pocketdroid Link on the Android to allow the missing access.");
                    }
                }
                Ok(json!({
                    "ok": true,
                    "instance": name,
                    "action": "status",
                    "status": status_value
                }))
            }
            "notifications" => {
                let result = client
                    .notifications(limit)
                    .map_err(|error| link_error(&name, error))?;
                let notifications_value = serde_json::to_value(&result.notifications)
                    .map_err(|error| {
                        PdError::new("internal", "Could not format the Link notifications.")
                            .with_details(error.to_string())
                    })?;
                if !json {
                    if result.notifications.is_empty() {
                        println!("No active notifications on \"{name}\".");
                    } else {
                        println!("Active notifications on \"{name}\":");
                        for item in &result.notifications {
                            let title = item.title.replace('\r', " ").replace('\n', " ");
                            let text = item.text.replace('\r', " ").replace('\n', " ");
                            if text.trim().is_empty() {
                                println!("  {}: {}", item.package, title.trim());
                            } else {
                                println!("  {}: {} — {}", item.package, title.trim(), text.trim());
                            }
                        }
                    }
                }
                Ok(json!({
                    "ok": true,
                    "instance": name,
                    "action": "notifications",
                    "notifications": notifications_value
                }))
            }
            "foreground" => {
                let result = client
                    .foreground()
                    .map_err(|error| link_error(&name, error))?;
                if !json {
                    match &result.package {
                        Some(package) => {
                            println!("Foreground app on \"{name}\": {package}")
                        }
                        None => println!("No foreground app was reported on \"{name}\"."),
                    }
                }
                Ok(json!({
                    "ok": true,
                    "instance": name,
                    "action": "foreground",
                    "package": result.package
                }))
            }
            _ => unreachable!(),
        }
    })();

    let remove_args = vec![
        "forward".to_string(),
        "--remove".to_string(),
        format!("tcp:{port}"),
    ];
    let _ = adb::adb_output_timeout(&adb_bin, &serial, &remove_args, Duration::from_secs(10));
    let value = result?;
    if json {
        print_json(&value);
    }
    Ok(())
}

fn cmd_install(backend: &VmBackend, instance: &str, file: &Path, json: bool) -> Result<()> {
    if !file.is_file() {
        return Err(PdError::new(
            "not_found",
            format!("The file does not exist: {}", file.display()),
        ));
    }
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "apk" {
        return Err(PdError::new(
            "unsupported",
            format!("Pocketdroid can install .apk files for now; \".{ext}\" bundles are not supported yet."),
        )
        .with_fix("Use an .apk file. .xapk, .apks and .apkm support comes in a later version."));
    }
    let (name, serial) = running_serial(backend, instance)?;
    let mut printer = ProgressPrinter::new(json);
    let adb_bin = adb::ensure_adb(&backend.store, &mut printer.sink())?;
    printer.end_line();
    adb::adb_connect(&adb_bin, &serial);
    if !json {
        println!("Installing {}…", file.display());
    }
    let args = vec![
        "install".to_string(),
        "-r".to_string(),
        file.display().to_string(),
    ];
    let (ok, out, err) = adb::adb_output(&adb_bin, &serial, &args)?;
    if json && ok {
        print_json(&json!({"ok": true, "instance": name, "stdout": out.trim(), "stderr": err.trim()}));
        return Ok(());
    }
    if ok && (out.contains("Success") || err.contains("Success")) {
        println!("Installed {} on \"{name}\".", file.display());
        Ok(())
    } else {
        let reason = format!("{}{}", out, err);
        if is_android_setup_block(&reason) {
            return Err(adb_failure(&name, &reason));
        }
        Err(PdError::new(
            "adb_error",
            "Android did not install that app.",
        )
        .with_fix("Check that Android finished booting, that it is an Android app made for this Android version, and that it is not blocked by the system.")
        .with_details(reason.trim().to_string()))
    }
}

fn cmd_screenshot(backend: &VmBackend, instance: &str, out: &Path, json: bool) -> Result<()> {
    let (name, serial) = running_serial(backend, instance)?;
    let mut printer = ProgressPrinter::new(json);
    let adb_bin = adb::ensure_adb(&backend.store, &mut printer.sink())?;
    printer.end_line();
    adb::adb_connect(&adb_bin, &serial);
    let output = Command::new(&adb_bin)
        .args(["-s", &serial, "exec-out", "screencap", "-p"])
        .output()
        .map_err(|e| PdError::new("adb_error", "adb could not start.").with_details(e.to_string()))?;
    if !output.status.success() {
        return Err(PdError::new("adb_error", "The screenshot could not be taken.")
            .with_fix("Wait until Android finished booting, then try again.")
            .with_details(String::from_utf8_lossy(&output.stderr).trim().to_string()));
    }
    if output.stdout.len() < 8 || &output.stdout[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(PdError::new("adb_error", "Android did not send a screenshot (it may still be starting).")
            .with_fix("Wait a minute and try again."));
    }
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut f = File::create(out)?;
    f.write_all(&output.stdout)?;
    if json {
        print_json(&json!({"ok": true, "instance": name, "path": out, "bytes": output.stdout.len()}));
    } else {
        println!("Saved screenshot to {}", out.display());
    }
    Ok(())
}
