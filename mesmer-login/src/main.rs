// SPDX-License-Identifier: GPL-3.0-only
//! mesmer-login: the glass clock, and the login screen that turns into the desktop. See README.md.

mod clock;
mod digits;
mod greeter;
mod root;
mod session;

use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Duration, Instant},
};

/// A setting of the desktop: the user's, else the one the packages ship.
pub fn config_text(path: &str) -> Option<String> {
    let own = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")));
    own.into_iter()
        .chain([PathBuf::from("/usr/share")])
        .find_map(|dir| std::fs::read_to_string(dir.join("cosmic").join(path)).ok())
}

/// Made anew for each login screen by `prepare`, as root.
pub const RUN: &str = "/run/mesmer-login";
/// The last user's settings in there.
pub const CONFIG: &str = "/run/mesmer-login/config";
/// The one place in there that the login screen writes to: `position`, `at` and `handoff`.
pub const STATE: &str = "/run/mesmer-login/state";

/// The settings the login screen looks like the desktop with.
pub fn config_dirs() -> &'static [&'static str] {
    &[
        "com.system76.CosmicAppletTime",
        "com.system76.CosmicBackground",
        "com.system76.CosmicComp",
        "com.system76.CosmicTheme.Dark",
        "com.system76.CosmicTheme.Light",
        "com.system76.CosmicTheme.Mode",
        "com.system76.CosmicTk",
        "io.github.franz_net.CosmicExtAppletFlux",
        "net.mesmerize.Glass",
    ]
}

/// What this program keeps in a user's home.
pub fn state_home(home: &Path) -> PathBuf {
    home.join(".local/state/mesmer-login")
}

pub fn uptime() -> f64 {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) };
    time.tv_sec as f64 + time.tv_nsec as f64 / 1e9
}

pub fn copy_tree(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &to);
        } else {
            let _ = to.parent().map(std::fs::create_dir_all);
            let _ = std::fs::copy(entry.path(), &to);
        }
    }
}

/// The socket of the compositor, waiting for it to start. A service that starts together with the session does not know
/// its name yet: then it is the one in the runtime directory that answers.
pub fn socket(limit: Duration) -> Option<PathBuf> {
    let start = Instant::now();
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_default();
    let named = std::env::var_os("WAYLAND_DISPLAY").map(|name| runtime.join(name));
    loop {
        let found = match &named {
            Some(path) => Some(path.clone()).filter(|path| answers(path)),
            None => (0..10).map(|n| runtime.join(format!("wayland-{n}"))).find(|path| answers(path)),
        };
        if found.is_some() || start.elapsed() > limit {
            return found;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn answers(path: &Path) -> bool {
    std::os::unix::net::UnixStream::connect(path).is_ok()
}

/// Connects to the compositor, waiting for it to start.
pub fn connect(limit: Duration) -> Option<wayland_client::Connection> {
    let stream = std::os::unix::net::UnixStream::connect(socket(limit)?).ok()?;
    wayland_client::Connection::from_socket(stream).ok()
}

const USAGE: &str = "usage: mesmer-login on | off      the Mesmerize login screen, or the previous one (as root)
       mesmer-login clock         the glass clock
parts that run by themselves: greeter, prepare, session, wallpaper, wait, boot, fallback";

fn main() -> ExitCode {
    let result = match std::env::args().nth(1).as_deref() {
        Some("clock") => clock::run(),
        Some("greeter") => greeter::run(),
        Some("prepare") => root::prepare(),
        Some("on") => root::on(),
        Some("off") => root::off(),
        Some("fallback") => root::fallback(),
        Some("boot") => root::boot(),
        Some("session") => session::run(),
        Some("wallpaper") => session::wallpaper(),
        Some("wait") => session::wait(std::env::args_os().nth(2)),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mesmer-login: {error}");
            ExitCode::FAILURE
        }
    }
}
