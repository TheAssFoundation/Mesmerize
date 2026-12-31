// SPDX-License-Identifier: GPL-3.0-only
//! What SDDM starts as its greeter's compositor (`CompositorCommand`), as the user `sddm`: the desktop's compositor with
//! the wallpaper and the clock of whoever logged in last. SDDM puts its own window (the theme) on top.
//!
//! When someone has logged in SDDM asks this to stop, and gives it five seconds. It uses them: the compositor lives on
//! without the display, and with it the last picture, until the desktop's compositor puts up its own.

use crate::{CONFIG, RUN, STATE, config_dirs, copy_tree, uptime};
use std::{
    os::unix::process::{CommandExt, ExitStatusExt},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus},
    time::{Duration, Instant},
};

/// How long the last picture is kept for the desktop. SDDM kills after 5 s.
const KEEP: Duration = Duration::from_millis(4300);
/// A compositor that ends sooner than this did not work.
const TOO_SOON: Duration = Duration::from_secs(8);

/// It broke, as opposed to: it was asked to end.
fn broke(status: ExitStatus) -> bool {
    !status.success() && status.signal() != Some(libc::SIGTERM)
}

fn compositor() -> &'static str {
    ["/usr/lib/cosmic-hdr/cosmic-comp", "/usr/bin/cosmic-comp"].into_iter().find(|p| Path::new(p).exists()).unwrap_or("cosmic-comp")
}

/// The terminal (`tty2`) that is on the display.
fn active_terminal() -> String {
    std::fs::read_to_string("/sys/class/tty/tty0/active").unwrap_or_default().trim().to_string()
}

fn start(command: &mut Command) -> Option<Child> {
    let parent = std::process::id() as i32;
    // it goes when this process does, however that ends
    unsafe {
        command.pre_exec(move || {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            if libc::getppid() != parent { Err(std::io::ErrorKind::Interrupted.into()) } else { Ok(()) }
        })
    };
    let program = command.get_program().to_string_lossy().into_owned();
    command.spawn().inspect_err(|e| eprintln!("mesmer-login: {program}: {e}")).ok()
}

fn stop(child: &mut Child, wait: Duration) {
    unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
    let since = Instant::now();
    while since.elapsed() < wait {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Asks systemd for one of this package's root services; the polkit rule lets `sddm` start these and nothing else.
fn root_service(name: &str, wait: bool) -> bool {
    let mut command = Command::new("systemctl");
    command.args(["--no-ask-password", "start"]);
    if !wait {
        command.arg("--no-block");
    }
    command.arg(name).status().is_ok_and(|s| s.success())
}

/// The next SIGTERM (or SIGINT, SIGHUP), if there is one within `wait`.
fn told_to_stop(signals: &libc::sigset_t, wait: Duration) -> bool {
    let time = libc::timespec { tv_sec: wait.as_secs() as i64, tv_nsec: i64::from(wait.subsec_nanos()) };
    unsafe { libc::sigtimedwait(signals, std::ptr::null_mut(), &time) > 0 }
}

pub fn run() -> Result<(), String> {
    let began = Instant::now();
    let mut signals: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut signals);
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut signals, signal);
        }
        libc::sigprocmask(libc::SIG_BLOCK, &signals, std::ptr::null_mut());
    }
    if !root_service("mesmer-login-prepare.service", true) {
        eprintln!("mesmer-login: nobody's wallpaper and settings, going on with the defaults");
    }
    for old in ["handoff", "at"] {
        let _ = std::fs::remove_file(Path::new(STATE).join(old));
    }

    // The compositor may write to its settings: it gets a copy of its own, in memory.
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("XDG_RUNTIME_DIR is not set")?;
    let own = runtime.join("mesmer-login");
    let _ = std::fs::remove_dir_all(&own);
    for dir in ["config/cosmic", "state/cosmic-comp"] {
        std::fs::create_dir_all(own.join(dir)).map_err(|e| format!("{}: {e}", own.display()))?;
    }
    for name in config_dirs() {
        copy_tree(&Path::new(CONFIG).join(name), &own.join("config/cosmic").join(name));
    }
    let _ = std::fs::copy(Path::new(RUN).join("outputs.ron"), own.join("state/cosmic-comp/outputs.ron"));
    // the place of the glass clock, as prepare copied it from the desktop's widgets
    if Path::new(CONFIG).join("mesmerize/widgets.json").is_file() {
        let _ = std::fs::create_dir_all(own.join("config/mesmerize"));
        let _ = std::fs::copy(Path::new(CONFIG).join("mesmerize/widgets.json"), own.join("config/mesmerize/widgets.json"));
    }

    let command = |program: &str| {
        let mut command = Command::new(program);
        command
            .env("XDG_CONFIG_HOME", own.join("config"))
            .env("XDG_STATE_HOME", own.join("state"))
            .env("XCURSOR_PATH", format!("{RUN}/icons:/usr/share/icons:/usr/share/pixmaps"))
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY");
        let bus = runtime.join("bus");
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() && bus.exists() {
            command.env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", bus.display()));
        }
        command
    };
    let mut comp = start(command(compositor()).env("MESMERIZE_GREETER", "1").env("COSMIC_DISABLE_XWAYLAND", "1"))
        .ok_or("the compositor does not start")?;

    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let video = Path::new(RUN).join("wallpaper");
    let has_video = std::fs::File::open(&video).is_ok();
    let mut scene: Vec<Child> = Vec::new();
    if has_video {
        let position = Path::new(STATE).join("position");
        scene.extend(start(
            command("cosmic-ext-flux-daemon").arg("--source").arg(&video).arg("--publish").arg(position),
        ));
    }
    scene.extend(start(command(&me.to_string_lossy()).arg("clock")));
    // The plain wallpaper, which the video covers. It does not wait for the compositor.
    let mut backdrop = (!has_video).then(|| start(command(&me.to_string_lossy()).args(["wait", "cosmic-bg"]))).flatten();

    // Until SDDM says stop, or the compositor is gone.
    loop {
        let told = told_to_stop(&signals, Duration::from_millis(500));
        // SDDM's own window falls over with the compositor, and then SDDM says stop before this has looked.
        if let Some(status) = comp.try_wait().ok().flatten().filter(|status| !told || broke(*status)) {
            for child in scene.iter_mut().chain(&mut backdrop) {
                stop(child, Duration::from_millis(300));
            }
            if began.elapsed() < TOO_SOON {
                // SDDM would try again without end, on a black display
                eprintln!("mesmer-login: the compositor ended at once ({status})");
                root_service("mesmer-login-fallback.service", false);
            }
            return Err(format!("the compositor ended: {status}"));
        }
        if told {
            break;
        }
    }

    // Has someone logged in? Then their session gets the display, on a terminal of its own.
    let own_terminal = std::env::var("XDG_VTNR").map(|n| format!("tty{n}")).unwrap_or_default();
    // On a cold start that takes a second. logind knows about them before SDDM says stop.
    let limit = if crate::root::someone_is_at_the_display() { 3000 } else { 700 };
    let asked = Instant::now();
    let mut login = false;
    while !login && asked.elapsed() < Duration::from_millis(limit) {
        login = !own_terminal.is_empty() && active_terminal() != own_terminal;
        if !login {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    if login {
        // The player does not notice that nobody sees it: where it is now is where the desktop goes on.
        let state = Path::new(STATE);
        let _ = std::fs::copy(state.join("position"), state.join("at"));
        let note = format!("{:.3} {}\n", uptime(), if has_video { "video" } else { "still" });
        let file = Path::new(STATE).join("handoff");
        if let Err(e) = std::fs::write(&file, note) {
            eprintln!("mesmer-login: {}: {e}", file.display());
        }
        // The compositor needs a moment to notice that the display is not its own any more. Until then it draws, so
        // nothing may disappear; afterwards the wallpaper need not play.
        std::thread::sleep(Duration::from_millis(500));
        if let Some(video) = scene.first_mut().filter(|_| has_video) {
            stop(video, Duration::from_millis(300));
        }
        std::thread::sleep(KEEP.saturating_sub(asked.elapsed()));
        for child in scene.iter_mut().chain(&mut backdrop) {
            stop(child, Duration::from_millis(100));
        }
    } else {
        for child in scene.iter_mut().chain(&mut backdrop) {
            stop(child, Duration::from_millis(300));
        }
    }
    stop(&mut comp, Duration::from_millis(400));
    let _ = std::fs::remove_dir_all(&own);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_or_asked_to_end() {
        let ended = |raw| broke(ExitStatus::from_raw(raw));
        assert!(ended(1 << 8) && ended(libc::SIGSEGV) && ended(libc::SIGABRT));
        assert!(!ended(0) && !ended(libc::SIGTERM));
    }
}
