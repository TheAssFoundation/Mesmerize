//! `mesmerize-switcher next` is a short-lived program: it writes one word to the running one and is gone.

use std::io::{self, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const UNIT: &str = "mesmerize-switcher.service";

/// +1 for "next", -1 for "previous".
pub fn parse(word: &str) -> Option<isize> {
    match word {
        "next" => Some(1),
        "previous" => Some(-1),
        _ => None,
    }
}

fn socket_path() -> io::Result<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is not set"))?;
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    let display = display.rsplit('/').next().unwrap_or("wayland-0").to_string();
    Ok(PathBuf::from(dir).join(format!("mesmerize-switcher-{display}.sock")))
}

/// The running program's socket; None when another one is already there.
pub fn bind() -> io::Result<Option<UnixListener>> {
    let path = socket_path()?;
    if UnixStream::connect(&path).is_ok() {
        return Ok(None);
    }
    let _ = std::fs::remove_file(&path);
    UnixListener::bind(&path).map(Some)
}

/// Normally the session has started it; when it is not there it is started now.
pub fn send(word: &str) -> io::Result<()> {
    let path = socket_path()?;
    let mut stream = match UnixStream::connect(&path) {
        Ok(s) => s,
        Err(_) => {
            start()?;
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                match UnixStream::connect(&path) {
                    Ok(s) => break s,
                    Err(e) if Instant::now() > deadline => return Err(e),
                    Err(_) => std::thread::sleep(Duration::from_millis(10)),
                }
            }
        }
    };
    stream.write_all(format!("{word}\n").as_bytes())
}

/// As its systemd unit where there is one, so that it is started again after a crash; else on its own.
fn start() -> io::Result<()> {
    let quiet = |c: &mut Command| {
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    };
    let mut unit = Command::new("systemctl");
    unit.args(["--user", "start", UNIT]);
    quiet(&mut unit);
    if unit.status().is_ok_and(|s| s.success()) {
        return Ok(());
    }
    let mut own = Command::new(std::env::current_exe()?);
    own.arg("run");
    quiet(&mut own);
    own.spawn().map(|_| ())
}
