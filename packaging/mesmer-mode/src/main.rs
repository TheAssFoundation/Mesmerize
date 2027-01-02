//! Mesmer Mode: the game gets the best cores, everybody else gets out of the way, and when it ends everything goes back.

mod comfort;
mod cores;
mod family;
mod gamemode;
mod mode;
mod service;
mod settings;
mod systemd;

use mode::Groups;
use service::{NAME, PATH, Status};
use std::{env, ffi::OsString, fs, os::unix::process::CommandExt, path::Path, process::Command, process::ExitCode};
use zbus::blocking::Proxy;

const HELP: &str = "\
Mesmer Mode: the game gets the best cores, everybody else gets out of the way.

  mesmer-mode COMMAND [ARGUMENTS]   start a command as a game
  mesmer-mode status                what is running where
  mesmer-mode put-back              give everybody all cores back, now
  mesmer-mode -- COMMAND            for a command that is called like one of the words above
";

fn main() -> ExitCode {
    let mut arguments: Vec<OsString> = env::args_os().skip(1).collect();
    let result = match arguments.first().and_then(|first| first.to_str()) {
        None | Some("-h" | "--help") => {
            print!("{HELP}");
            Ok(())
        }
        Some("--version") => {
            println!("mesmer-mode {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("status") if arguments.len() == 1 => status(),
        Some("put-back") if arguments.len() == 1 => systemd::Systemd::new().and_then(|mut systemd| systemd.put_back()),
        // other facts and another bus for the compositor, for tests
        Some("service") => {
            let option = |name: &str| arguments.iter().position(|argument| argument == name).and_then(|at| arguments.get(at + 1)).cloned();
            let sys = option("--sys").unwrap_or_else(|| "/sys".into());
            service::run(Path::new(&sys), option("--compositor").map(|address| address.to_string_lossy().into_owned()))
        }
        _ => {
            if arguments[0] == "--" {
                arguments.remove(0);
            }
            play(&arguments)
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mesmer-mode: {error}");
            ExitCode::FAILURE
        }
    }
}

fn ask<T>(what: &str, with: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> zbus::Result<T>
where
    T: for<'a> zbus::zvariant::DynamicDeserialize<'a>,
{
    Proxy::new(&systemd::connect()?, NAME, PATH, NAME)?.call(what, with)
}

/// This process becomes the game: first it is put where games are, then it turns into the command. So everything the
/// command ever starts is in the right place from its first moment.
fn play(command: &[OsString]) -> Result<(), String> {
    let Some(program) = command.first() else { return Err("which command?".into()) };
    // a game must start, with or without us
    if let Err(error) = ask::<String>("Start", &(std::process::id(), title(command))) {
        eprintln!("mesmer-mode: {error}. Starting without it.");
    }
    Err(format!("{}: {}", program.to_string_lossy(), Command::new(program).args(&command[1..]).exec()))
}

/// What to call it. Steam's line for a Windows game starts with three programs of its own; the game is the .exe in it, or
/// what comes after the last "--".
fn title(command: &[OsString]) -> String {
    let name = |path: &OsString| Path::new(path).file_name().unwrap_or(path).to_string_lossy().into_owned();
    let windows = command.iter().map(name).find(|name| name.to_lowercase().ends_with(".exe"));
    let after = command.iter().rposition(|part| part == "--").and_then(|at| command.get(at + 1));
    windows.unwrap_or_else(|| name(after.unwrap_or(&command[0])))
}

fn status() -> Result<(), String> {
    let text: String = ask("Status", &()).map_err(|error| format!("the service does not answer: {error}"))?;
    let status: Status = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    match (&status.cache, &status.fast) {
        (Some(cache), Some(fast)) => println!("This processor has two kinds of cores: {cache} with the big cache, {fast} without."),
        _ => println!("One kind of core, so nobody is moved ({}). A game only goes first.", status.why),
    }
    if !status.settings.on {
        println!("Mesmer Mode is switched off in Settings.");
    }
    if status.games.is_empty() {
        println!("No game is running.");
    }
    let systemd = systemd::Systemd::new()?;
    for (group, title, front) in &status.games {
        // what the kernel says, not what was asked for
        match systemd.game(group) {
            Some(path) => println!("{title}{}: {} on cores {}.", if *front { ", in front" } else { ", in the back" }, threads(&path), cores(&path)),
            None => println!("{title}: just ended."),
        }
    }
    for (slice, path) in systemd.others() {
        let who = if slice == "app.slice" { "Your other programs" } else { "Work in the background" };
        println!("{who}: {} on cores {}.", threads(&path), cores(&path));
    }
    if !status.limited && !status.games.is_empty() && status.cache.is_some() {
        println!("No game is in front, so the others have all cores.");
    }
    println!("Not touched: the desktop itself, the sound, and everything the system runs (virtual machines too).");
    Ok(())
}

fn cores(group: &Path) -> String {
    systemd::cores_of(group).map_or("unknown".into(), |cores| cores.to_string())
}

/// All threads in a group and the groups below it.
fn threads(group: &Path) -> String {
    fn count(group: &Path) -> usize {
        let own = fs::read_to_string(group.join("cgroup.threads")).map_or(0, |threads| threads.lines().count());
        let below = fs::read_dir(group).into_iter().flatten().flatten();
        own + below.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())).map(|entry| count(&entry.path())).sum::<usize>()
    }
    match count(group) {
        1 => "1 thread".into(),
        count => format!("{count} threads"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_has_its_own_name() {
        let title = |line: &str| title(&line.split(' ').map(OsString::from).collect::<Vec<_>>());
        assert_eq!(title("/s/_v2-entry-point --verb=waitforexitandrun -- /p/proton waitforexitandrun /g/Game.EXE -windowed"), "Game.EXE");
        assert_eq!(title("/s/_v2-entry-point --verb=waitforexitandrun -- /g/hl2_linux -novid"), "hl2_linux");
        assert_eq!(title("/usr/bin/supertuxkart"), "supertuxkart");
        assert_eq!(title("game --"), "game");
    }
}
