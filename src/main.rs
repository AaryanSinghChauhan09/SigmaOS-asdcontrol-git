//! SigmaOS-asdcontrol-git — display config version control CLI.
//!
//! Commands (state at --file PATH or $XDG_DATA_HOME/sigmaos/asd.json):
//!   device add <id> [--brightness N] [--contrast N] [--temp K] [--auto on|off]
//!   device list | device get <id>
//!   set <id> --brightness N | --contrast N | --temp K | --auto on|off
//!   commit <id> <author> "<msg>"     history | log <commit> | diff <a> <b>
//!   rollback <commit>                status

use sigmaos_asdcontrol_git::{AsdController, DisplaySettings};
use std::path::PathBuf;
use std::process::ExitCode;

fn state_path() -> PathBuf {
    std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share")
        })
        .join("sigmaos/asd.json")
}

fn load(path: &PathBuf) -> AsdController {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|_| AsdController::load_from(path).ok())
        .unwrap_or_default()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path = state_path();
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--file" && i + 1 < args.len() {
            path = PathBuf::from(&args[i + 1]);
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    if rest.is_empty() {
        eprintln!("usage: asdcontrol-git [--file PATH] device|set|commit|history|log|diff|rollback|status ...");
        return ExitCode::from(2);
    }
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    let mut ctl = load(&path);
    let persist = |c: &AsdController| -> Result<(), String> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        c.save_to(&path).map_err(|e| e.to_string())
    };
    let cmd = rest[0].as_str();
    let code = match cmd {
        "device" => match rest.get(1).map(String::as_str) {
            Some("add") => {
                let Some(id) = rest.get(2) else {
                    return ExitCode::from(2);
                };
                let mut d = DisplaySettings::new(id);
                let mut j = 3;
                while j < rest.len() {
                    match rest[j].as_str() {
                        "--brightness" => {
                            if let Some(v) = rest.get(j + 1).and_then(|s| s.parse().ok()) {
                                let _ = d.set_brightness(v);
                            }
                            j += 2;
                        }
                        "--contrast" => {
                            if let Some(v) = rest.get(j + 1).and_then(|s| s.parse().ok()) {
                                let _ = d.set_contrast(v);
                            }
                            j += 2;
                        }
                        "--temp" => {
                            if let Some(v) = rest.get(j + 1).and_then(|s| s.parse().ok()) {
                                d.color_temperature_k = v;
                            }
                            j += 2;
                        }
                        "--auto" => {
                            if let Some(v) = rest.get(j + 1) {
                                d.auto_brightness = v == "on" || v == "true";
                            }
                            j += 2;
                        }
                        _ => j += 1,
                    }
                }
                ctl.register_device(d);
                match persist(&ctl) {
                    Ok(()) => {
                        println!("registered {id}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                }
            }
            Some("get") => {
                let Some(id) = rest.get(2) else {
                    return ExitCode::from(2);
                };
                match ctl.get_device(id) {
                    Ok(d) => {
                        println!(
                            "{}: brightness={} contrast={} temp={}K auto={}",
                            d.device_id,
                            d.brightness,
                            d.contrast,
                            d.color_temperature_k,
                            d.auto_brightness
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e.to_string()),
                }
            }
            Some("list") | None => {
                for d in ctl.devices() {
                    println!(
                        "{:<20} b={} c={} {}K {}",
                        d.device_id,
                        d.brightness,
                        d.contrast,
                        d.color_temperature_k,
                        if d.auto_brightness { "auto" } else { "manual" }
                    );
                }
                println!("-- {} device(s)", ctl.device_count());
                ExitCode::SUCCESS
            }
            _ => ExitCode::from(2),
        },
        "set" => {
            let Some(id) = rest.get(1) else {
                return ExitCode::from(2);
            };
            let r = {
                let res = ctl.get_device_mut(id).map(|d| {
                    let mut j = 2;
                    while j < rest.len() {
                        match rest[j].as_str() {
                            "--brightness" => {
                                if let Some(v) = rest.get(j + 1).and_then(|s| s.parse().ok()) {
                                    let _ = d.set_brightness(v);
                                }
                                j += 2;
                            }
                            "--contrast" => {
                                if let Some(v) = rest.get(j + 1).and_then(|s| s.parse().ok()) {
                                    let _ = d.set_contrast(v);
                                }
                                j += 2;
                            }
                            "--temp" => {
                                if let Some(v) = rest.get(j + 1).and_then(|s| s.parse().ok()) {
                                    d.color_temperature_k = v;
                                }
                                j += 2;
                            }
                            "--auto" => {
                                if let Some(v) = rest.get(j + 1) {
                                    d.auto_brightness = v == "on" || v == "true";
                                }
                                j += 2;
                            }
                            _ => j += 1,
                        }
                    }
                });
                res
            };
            match r {
                Ok(()) => match persist(&ctl) {
                    Ok(()) => {
                        println!("updated {id}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                },
                Err(e) => fail(e.to_string()),
            }
        }
        "commit" => {
            let (Some(id), Some(author), Some(msg)) = (rest.get(1), rest.get(2), rest.get(3))
            else {
                return ExitCode::from(2);
            };
            match ctl.commit_snapshot(id, author, msg) {
                Ok(snap) => {
                    let line = format!(
                        "commit {} by {}: {}",
                        snap.commit_id, snap.author, snap.message
                    );
                    match persist(&ctl) {
                        Ok(()) => {
                            println!("{line}");
                            ExitCode::SUCCESS
                        }
                        Err(e) => fail(e),
                    }
                }
                Err(e) => fail(e.to_string()),
            }
        }
        "history" => {
            for s in ctl.history() {
                println!(
                    "{} {} {} — {}",
                    s.commit_id, s.timestamp, s.author, s.message
                );
            }
            println!("-- {} commit(s)", ctl.history_len());
            ExitCode::SUCCESS
        }
        "log" => {
            let Some(id) = rest.get(1) else {
                return ExitCode::from(2);
            };
            match ctl.history().find(|s| s.commit_id == *id) {
                Some(s) => {
                    println!("commit {}", s.commit_id);
                    println!("Date: {}", s.timestamp);
                    println!("Author: {}", s.author);
                    println!("    {}", s.message);
                    for (dev, d) in &s.devices {
                        println!(
                            "    {}: b={} c={} {}K",
                            dev, d.brightness, d.contrast, d.color_temperature_k
                        );
                    }
                    ExitCode::SUCCESS
                }
                None => fail(format!("commit '{id}' not found")),
            }
        }
        "diff" => {
            let (Some(a), Some(b)) = (rest.get(1), rest.get(2)) else {
                return ExitCode::from(2);
            };
            let sa = ctl.history().find(|s| s.commit_id == *a);
            let sb = ctl.history().find(|s| s.commit_id == *b);
            match (sa, sb) {
                (Some(x), Some(y)) => {
                    for line in x.diff(y) {
                        println!("{line}");
                    }
                    ExitCode::SUCCESS
                }
                _ => fail("commit not found".into()),
            }
        }
        "rollback" => {
            let Some(id) = rest.get(1) else {
                return ExitCode::from(2);
            };
            match ctl.rollback_to(id) {
                Ok(()) => match persist(&ctl) {
                    Ok(()) => {
                        println!("rolled back to {id}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                },
                Err(e) => fail(e.to_string()),
            }
        }
        "status" => {
            println!(
                "devices={} commits={}",
                ctl.device_count(),
                ctl.history_len()
            );
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            ExitCode::from(2)
        }
    };
    code
}
