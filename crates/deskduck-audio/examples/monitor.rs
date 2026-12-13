//! Headless WASAPI monitor CLI for verifying live `DeskDuck` audio ducking on Windows.
//!
//! Run with:
//! ```powershell
//! cargo run -p deskduck-audio --example monitor -- --target Spotify --trigger Discord
//! ```

use std::collections::HashMap;
use std::env;
use std::process::ExitCode;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use deskduck_audio::{
    AudioEvent, AudioService, MeterDemand, ShutdownTrigger,
    deskduck_core::{AppSettings, ProcessName, TriggerMode},
};
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, SetConsoleCtrlHandler,
};
use windows::core::BOOL;

struct ShutdownSync {
    trigger: ShutdownTrigger,
    done: (Mutex<bool>, Condvar),
}

static SHUTDOWN_SYNC: OnceLock<ShutdownSync> = OnceLock::new();

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    if matches!(
        ctrl_type,
        CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT
    ) {
        if let Some(sync) = SHUTDOWN_SYNC.get() {
            sync.trigger.trigger();
            if ctrl_type == CTRL_CLOSE_EVENT {
                let (lock, cvar) = &sync.done;
                if let Ok(guard) = lock.lock() {
                    let _ = cvar.wait_timeout_while(guard, Duration::from_secs(2), |done| !*done);
                }
            }
        }
        BOOL(1)
    } else {
        BOOL(0)
    }
}

struct CliOptions {
    settings: AppSettings,
    show_meters: bool,
    run_test_duck: bool,
    show_help: bool,
}

fn parse_next<T>(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<T, String>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    let raw = args
        .next()
        .ok_or_else(|| format!("{flag} requires a value"))?;
    raw.parse::<T>()
        .map_err(|err| format!("invalid {flag} value {raw:?}: {err}"))
}

fn parse_args() -> Result<CliOptions, String> {
    let mut settings = AppSettings::load_default();
    let mut custom_triggers: Vec<ProcessName> = Vec::new();
    let mut show_meters = false;
    let mut run_test_duck = false;
    let mut show_help = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => show_help = true,
            "--target" => {
                let raw = args
                    .next()
                    .ok_or_else(|| "--target requires a process name".to_owned())?;
                settings.target_process_name = ProcessName::new(&raw)
                    .ok_or_else(|| format!("invalid --target process name: {raw:?}"))?;
            }
            "--trigger" => {
                let raw = args
                    .next()
                    .ok_or_else(|| "--trigger requires a process name".to_owned())?;
                let name = ProcessName::new(&raw)
                    .ok_or_else(|| format!("invalid --trigger process name: {raw:?}"))?;
                custom_triggers.push(name);
            }
            "--mode" => {
                let raw = args
                    .next()
                    .ok_or_else(|| "--mode requires 'activity' or 'level'".to_owned())?;
                if raw.eq_ignore_ascii_case("activity") {
                    settings.trigger_mode = TriggerMode::Activity;
                } else if raw.eq_ignore_ascii_case("level") {
                    settings.trigger_mode = TriggerMode::Level;
                } else {
                    return Err(format!(
                        "invalid --mode: {raw:?} (use 'activity' or 'level')"
                    ));
                }
            }
            "--threshold" => settings.threshold_db = parse_next(&mut args, "--threshold")?,
            "--duck" => settings.duck_factor = parse_next(&mut args, "--duck")?,
            "--attack" => settings.attack_milliseconds = parse_next(&mut args, "--attack")?,
            "--hold" => settings.hold_milliseconds = parse_next(&mut args, "--hold")?,
            "--release" => settings.release_milliseconds = parse_next(&mut args, "--release")?,
            "--meters" => show_meters = true,
            "--test-duck" => run_test_duck = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    if !custom_triggers.is_empty() {
        settings.trigger_processes = custom_triggers;
    }
    settings.enabled = true;
    settings.normalize();

    Ok(CliOptions {
        settings,
        show_meters,
        run_test_duck,
        show_help,
    })
}

fn print_usage() {
    println!(
        "DeskDuck headless WASAPI monitor CLI\n\n\
         USAGE:\n  \
         cargo run -p deskduck-audio --example monitor -- [OPTIONS]\n\n\
         OPTIONS:\n  \
         --target <name>         Target music process (e.g. Spotify)\n  \
         --trigger <name>        Trigger process (repeatable; overrides saved triggers)\n  \
         --mode <activity|level> Trigger detection mode\n  \
         --threshold <dB>        Level-mode threshold in dBFS (-60..=0)\n  \
         --duck <factor>         Duck volume factor (0.01..=1.0)\n  \
         --attack <ms>           Attack ramp duration in ms\n  \
         --hold <ms>             Hold duration in ms\n  \
         --release <ms>          Release ramp duration in ms\n  \
         --meters                Enable 100 ms live peak meter output\n  \
         --test-duck             Trigger a one-shot Test Duck on startup\n  \
         -h, --help              Show this help message"
    );
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("error: {err}");
            eprintln!("Run with --help for usage.");
            return ExitCode::FAILURE;
        }
    };

    if opts.show_help {
        print_usage();
        return ExitCode::SUCCESS;
    }

    let triggers: Vec<&str> = opts
        .settings
        .trigger_processes
        .iter()
        .map(ProcessName::as_str)
        .collect();
    println!(
        "DeskDuck monitor starting | target={} | triggers=[{}] | mode={:?} | duck={:.0}% | A={}ms H={}ms R={}ms",
        opts.settings.target_process_name,
        triggers.join(", "),
        opts.settings.trigger_mode,
        opts.settings.duck_factor * 100.0,
        opts.settings.attack_milliseconds,
        opts.settings.hold_milliseconds,
        opts.settings.release_milliseconds,
    );
    println!("Press Ctrl+C to restore target volume and exit.");

    let (mut service, events) = match AudioService::spawn(opts.settings) {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!("failed to start audio service: {err}");
            return ExitCode::FAILURE;
        }
    };

    let _ = SHUTDOWN_SYNC.set(ShutdownSync {
        trigger: service.shutdown_trigger(),
        done: (Mutex::new(false), Condvar::new()),
    });
    // SAFETY: `console_ctrl_handler` is a valid `PHANDLER_ROUTINE` that only touches a lock-free channel.
    let _ = unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), true) };

    if opts.show_meters {
        let _ = service.set_meter_demand(MeterDemand::Active);
    }
    if opts.run_test_duck {
        let _ = service.test_duck();
    }

    let mut session_names: HashMap<String, String> = HashMap::new();
    while let Ok(event) = events.recv() {
        print_event(event, &mut session_names);
    }

    service.shutdown();
    if let Some(sync) = SHUTDOWN_SYNC.get() {
        let (lock, cvar) = &sync.done;
        if let Ok(mut done) = lock.lock() {
            *done = true;
            cvar.notify_all();
        }
    }
    println!("DeskDuck monitor stopped cleanly.");
    ExitCode::SUCCESS
}

fn print_event(event: AudioEvent, session_names: &mut HashMap<String, String>) {
    match event {
        AudioEvent::StateChanged {
            state,
            reason,
            current_volume,
            active_triggers,
        } => {
            let names: Vec<&str> = active_triggers.iter().map(ProcessName::as_str).collect();
            println!(
                "[state] {state:?} | vol={:.0}% | triggers=[{}] | {reason}",
                current_volume * 100.0,
                names.join(", ")
            );
        }
        AudioEvent::SessionsChanged {
            device_name,
            sessions,
        } => {
            session_names.clear();
            println!(
                "[sessions] device='{device_name}' ({} tracked)",
                sessions.len()
            );
            for s in &sessions {
                session_names.insert(s.session_id.clone(), s.process_name.as_str().to_owned());
                println!(
                    "  - {:<20} pid={:<6} state={:<8} peak={}",
                    s.process_name.as_str(),
                    s.pid,
                    s.state,
                    s.peak_db
                        .map_or_else(|| "Unavailable".to_owned(), |db| format!("{db:.1} dB"))
                );
            }
        }
        AudioEvent::MetersUpdated { levels } => {
            let summary: Vec<String> = levels
                .iter()
                .filter_map(|(id, db)| db.filter(|value| *value > -59.5).map(|value| (id, value)))
                .map(|(id, db)| {
                    let label = session_names.get(id).map_or_else(
                        || id.rsplit('\\').next().unwrap_or(id.as_str()),
                        String::as_str,
                    );
                    format!("{label}={db:.1}dB")
                })
                .collect();
            if !summary.is_empty() {
                println!("[meters] {}", summary.join(" | "));
            }
        }
        AudioEvent::Log(msg) => {
            println!("[log] {msg}");
        }
        // Intentionally ignore PersistSettings (do not overwrite %AppData%\DeskDuck\settings.json)
        // and any future non-exhaustive AudioEvent variants.
        _ => {}
    }
}
