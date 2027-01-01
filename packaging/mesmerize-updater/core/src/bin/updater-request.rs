// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! The only thing a normal user's program can start as root (through pkexec, see data/*.policy). It takes three words and
//! a fingerprint, compares that with what root's own check wrote down, and starts root's own unit for it. Nothing else
//! from outside is read: no names, no paths, no commands, no environment.

use std::process::{Command, ExitCode};
use updater_core::{judge::{Kind, Reason}, state::{self, Check, Paths}};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let refuse = |why: &str| {
        eprintln!("{why}");
        ExitCode::from(2)
    };
    let unit = match args[..] {
        ["check"] => "mesmerize-updater-check.service".to_string(),
        [what @ ("install" | "install-other"), id] => {
            if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) { return refuse("not a fingerprint") }
            let Some(check) = state::read::<Check>(&Paths::default().state.join("check.json")) else { return refuse("nothing was checked yet") };
            if let Err(why) = allowed(&check, id, what == "install-other") { return refuse(why) }
            format!("mesmerize-updater-install@{id}.service")
        }
        _ => return refuse("usage: updater-request check | install FINGERPRINT | install-other FINGERPRINT"),
    };
    let done = Command::new("/usr/bin/systemctl").env_clear().args(["start", "--no-block", &unit]).status();
    if done.is_ok_and(|s| s.success()) { ExitCode::SUCCESS } else { refuse("the unit could not be started") }
}

fn allowed(check: &Check, id: &str, password_given: bool) -> Result<(), &'static str> {
    if check.id != id { return Err("the updates have changed since") }
    if check.kind == Kind::Nothing { return Err("there is nothing to install") }
    if check.reasons.iter().any(|r| !r.can_go_on()) { return Err("this set cannot be installed as it is") }
    if !password_given && check.reasons.iter().any(|r| matches!(r, Reason::Other(_))) { return Err("this set needs a password") }
    Ok(())
}
