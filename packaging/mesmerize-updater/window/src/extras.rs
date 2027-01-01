// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! What belongs to the person and not to the system: apps from Flatpak, and programs built by other people (AUR). Root's
//! half never touches these. They are updated in a unit of the person's own session, so closing the window ends nothing.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use updater_core::state::{self, born};
use updater_core::words::{ExtraRun, Extras};

pub const UNIT: &str = "mesmerize-updater-extras";

fn dir(var: &str, other: &str) -> PathBuf {
    let d = std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(other)).join("mesmerize-updater");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn kept() -> PathBuf { dir("XDG_STATE_HOME", ".local/state").join("extras.json") }
fn run_file() -> PathBuf { dir("XDG_STATE_HOME", ".local/state").join("extras-run.json") }
pub fn log_file() -> PathBuf { dir("XDG_STATE_HOME", ".local/state").join("extras.log") }

#[derive(Serialize, Deserialize)]
struct Run { pid: u32, born: String, ok: Option<bool>, seen: bool }

fn helper() -> Option<&'static str> {
    ["paru", "yay"].into_iter().find(|h| std::path::Path::new("/usr/bin").join(h).exists())
}

fn out(c: &mut Command) -> Option<String> {
    let o = c.env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).into())
}

/// The last list, at once.
pub fn known() -> Extras {
    state::read(&kept()).unwrap_or_default()
}

/// Look again; this asks the network and takes seconds.
pub fn look() -> Extras {
    let apps = out(Command::new("timeout").args(["60", "flatpak", "remote-ls", "--updates", "--app", "--columns=name,version"])).unwrap_or_default();
    let apps = apps.lines().filter(|l| !l.trim().is_empty()).map(|l| {
        let (n, v) = l.split_once('\t').unwrap_or((l, ""));
        (n.trim().to_string(), v.trim().to_string())
    }).collect();
    let others = helper().and_then(|h| out(Command::new("timeout").args(["60", h, "-Qua"]))).unwrap_or_default();
    let others = others.lines().filter(|l| !l.contains("[ignored]")).filter_map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        (w.len() >= 4 && w[2] == "->").then(|| (w[0].to_string(), w[1].to_string(), w[3].to_string()))
    }).collect();
    let x = Extras { apps, others };
    let _ = state::write(&kept(), &x);
    x
}

pub fn running() -> ExtraRun {
    match state::read::<Run>(&run_file()) {
        Some(r) if r.ok.is_none() => if born(r.pid).is_some_and(|b| b == r.born) { ExtraRun::Working } else { ExtraRun::Failed },
        Some(r) if r.ok == Some(false) && !r.seen => ExtraRun::Failed,
        _ => ExtraRun::No,
    }
}

/// A failure was read; it is not shown again.
pub fn seen() {
    if let Some(mut r) = state::read::<Run>(&run_file()) { r.ok = r.ok.or(Some(false)); r.seen = true; let _ = state::write(&run_file(), &r); }
}

/// Start the unit that does the work.
pub fn start(what: &str) -> bool {
    let me = std::env::current_exe().unwrap_or_else(|_| "/usr/bin/mesmerize-updater".into());
    Command::new("systemd-run").args(["--user", "--quiet", "--collect", "--property=KillMode=process", &format!("--unit={UNIT}")]).arg(me).args(["--extras", what])
        .stdin(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Inside that unit.
pub fn work(what: &str) -> i32 {
    let me = std::process::id();
    let mut r = Run { pid: me, born: born(me).unwrap_or_default(), ok: None, seen: false };
    let _ = state::write(&run_file(), &r);
    let log = std::fs::File::create(log_file()).ok();
    let mut c = match (what, helper()) {
        ("others", Some(h)) => {
            let mut c = Command::new(h);
            // Every question gets its careful default answer; what it needs root for asks for the password in a window.
            c.args(["-Sua", "--noconfirm", "--sudo", "pkexec"]);
            if h == "paru" { c.arg("--skipreview"); } else { c.args(["--answerdiff", "None", "--answerclean", "None"]); }
            c
        }
        _ => { let mut c = Command::new("flatpak"); c.args(["update", "--app", "-y", "--noninteractive"]); c }
    };
    if let Some(l) = log { if let Ok(l2) = l.try_clone() { c.stdout(l).stderr(l2); } }
    r.ok = Some(c.stdin(Stdio::null()).status().is_ok_and(|s| s.success()));
    let _ = state::write(&run_file(), &r);
    look();
    i32::from(r.ok != Some(true))
}
