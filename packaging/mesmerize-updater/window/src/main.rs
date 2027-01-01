// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! Mesmerize Update, the window: one sentence, one main button, everything technical behind Details.
//!
//!   mesmerize-updater            the window
//!   mesmerize-updater --tray     the icon in the panel
//!   mesmerize-updater --extras   used by the window itself (in a unit of its own)

mod extras;
mod tray;
mod window;

use std::process::{Command, Stdio};

/// Ask root's half for something. Ok(false): the person closed the password window.
pub fn request(args: &[&str]) -> Result<bool, String> {
    let program = std::env::var("MESMERIZE_UPDATER_REQUEST").unwrap_or_else(|_| "/usr/lib/mesmerize-updater/updater-request".into());
    let o = Command::new("pkexec").arg(program).args(args).stdin(Stdio::null()).stdout(Stdio::null()).output().map_err(|e| e.to_string())?;
    match o.status.code() {
        Some(0) => Ok(true),
        Some(126) => Ok(false),
        _ => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let code = match args[..] {
        [] => i32::from(window::run().is_err()),
        ["--tray"] => tray::run(),
        ["--extras", what @ ("apps" | "others")] => extras::work(what),
        ["--version"] => { println!("mesmerize-updater {}", env!("CARGO_PKG_VERSION")); 0 }
        _ => { eprintln!("usage: mesmerize-updater [--tray | --version]"); 2 }
    };
    std::process::exit(code);
}
