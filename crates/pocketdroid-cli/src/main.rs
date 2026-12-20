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
    normalize_language, normalize_theme, validate_language, validate_theme, validate_timezone,
};
use pocketdroid_core::qemu_setup;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{IsTerminal, Write};
use std::path::Path;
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
                    } else if !setup_done {
                        println!("Automatic installation did not finish. Start it in a window and use the Android-x86 Installation menu.");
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
        if !cfg.pre_setup_done {
            println!("This old Android image opens the Android-x86 Installation menu in the window.");
            println!("Choose Installation to install it to the virtual disk, or run `pocketdroid setup \"{}\"`.", cfg.name);
        }
        println!("Old Android image: finish the Android welcome screen once in the window.");
        println!("For adb, turn on USB debugging: Settings > About phone > tap Build number 7 times,");
        println!("then Settings > System > Developer options > USB debugging, and tap Allow.");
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
            if cfg.media == "iso" {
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

fn cmd_addons(backend: &VmBackend, instance: &str, json: bool) -> Result<()> {
    let (name, adb_bin, serial) = running_adb(backend, instance, json)?;
    let all_args = ["shell", "pm", "list", "packages"]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let (ok, out, err) = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &all_args,
        Duration::from_secs(20),
    )?;
    if !ok {
        return Err(adb_failure(&name, &err));
    }
    let all: BTreeSet<String> = adb::parse_pm_list_packages(&out).into_iter().collect();
    let system_args = ["shell", "pm", "list", "packages", "-s"]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let (ok_s, out_s, err_s) = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &system_args,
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
        let mag_args = ["shell", "magisk", "-v"]
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>();
        let (ok_m, out_m, _) = adb::adb_output_timeout(
            &adb_bin,
            &serial,
            &mag_args,
            Duration::from_secs(5),
        )?;
        if ok_m {
            Some(out_m)
        } else {
            None
        }
    };
    let sdk_args = ["shell", "getprop", "ro.build.version.sdk"]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let sdk_from_adb = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &sdk_args,
        Duration::from_secs(5),
    )
    .ok()
    .filter(|(ok, _, _)| *ok)
    .and_then(|(_, out, _)| out.trim().parse::<u32>().ok());
    let release_args = ["shell", "getprop", "ro.build.version.release"]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let release_from_adb = adb::adb_output_timeout(
        &adb_bin,
        &serial,
        &release_args,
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
