// SPDX-License-Identifier: GPL-3.0-only
//! The desktop's side: the wallpaper goes on where the login screen left it.

use crate::{RUN, STATE, state_home, uptime};
use std::{
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME").map(PathBuf::from).ok_or("HOME is not set".into())
}

/// The first thing of a session, long before the desktop: the wallpaper and the clock get ready while it starts.
pub fn run() -> Result<(), String> {
    let state = state_home(&home()?);
    let _ = std::fs::create_dir_all(&state);
    // that a login worked (root.rs, `boot`)
    let _ = std::fs::write(state.join("login"), "");
    Command::new("systemctl")
        .args(["--user", "--no-block", "start", "mesmer-clock.service"])
        .args(login_video().map(|_| "cosmic-ext-flux-daemon.service"))
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The video that the login screen was showing a moment ago, if it is this user's.
fn login_video() -> Option<PathBuf> {
    let note = std::fs::read_to_string(Path::new(STATE).join("handoff")).ok()?;
    let age = uptime() - note.split_whitespace().next()?.parse::<f64>().ok()?;
    // Readable only by the user whose it is.
    let source = std::fs::read_to_string(Path::new(RUN).join("scene")).ok()?;
    let source = PathBuf::from(source.trim_end_matches('\n'));
    ((0.0..30.0).contains(&age) && source.is_file()).then_some(source)
}

/// Becomes the wallpaper daemon.
pub fn wallpaper() -> Result<(), String> {
    let mut flux = Command::new("cosmic-ext-flux-daemon");
    flux.arg("--remember").arg(state_home(&home()?).join("wallpaper"));
    if let Some(source) = login_video() {
        flux.arg("--source").arg(source).arg("--at").arg(Path::new(STATE).join("at"));
    }
    Err(format!("cosmic-ext-flux-daemon: {}", flux.exec()))
}

/// Becomes `program` once there is a compositor, with the name of its socket.
pub fn wait(program: Option<std::ffi::OsString>) -> Result<(), String> {
    let program = program.ok_or("wait for what?")?;
    let name = crate::socket(std::time::Duration::from_secs(20)).ok_or("no compositor")?;
    Err(format!("{program:?}: {}", Command::new(&program).env("WAYLAND_DISPLAY", name).exec()))
}
