// SPDX-License-Identifier: GPL-3.0-only
//! The parts that need root, each in a service of its own.
//!
//! `prepare`, before each login screen: what it shows of the user who logged in last. Their home is closed to the login
//! screen, so this reads the few settings it needs and opens the wallpaper *with that user's rights*, and puts the open
//! file (that one, read only) where the login screen can see it. Nothing is copied to the disk.
//!
//! `on`, `off`, `fallback`, `boot`: this login screen or the previous one.

use crate::{CONFIG, RUN, STATE, config_dirs, state_home};
use std::{
    ffi::{CStr, CString},
    fs::{File, Permissions},
    io::Read,
    os::{
        fd::AsRawFd,
        unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
        },
    },
    path::{Path, PathBuf},
};

const SDDM_STATE: &str = "/var/lib/sddm/state.conf";
const SDDM_CONF: &str = "/etc/sddm.conf.d/20-mesmer-login.conf";
const SHIPPED_CONF: &str = "/usr/share/mesmer-login/sddm.conf";
/// The clock entry of a layout file of the desktop's widgets, as a file of its own. `None` when the file is not one.
fn clock_entry(data: &[u8]) -> Option<Vec<u8>> {
    let value: serde_json::Value = serde_json::from_slice(data).ok()?;
    let clock: Vec<serde_json::Value> = value
        .get("widgets")?
        .as_array()?
        .iter()
        .filter(|one| one.get("kind").and_then(serde_json::Value::as_str) == Some("clock"))
        .cloned()
        .collect();
    serde_json::to_vec_pretty(&serde_json::json!({"version": 1, "widgets": clock})).ok()
}

/// Starts of the computer since the last login with this login screen.
const TRIES: &str = "/var/lib/mesmer-login/tries";
/// A setting is a few lines; nothing larger is taken over.
const LARGEST: u64 = 256 * 1024;

struct User {
    uid: u32,
    gid: u32,
    home: PathBuf,
}

fn user(name: &str) -> Option<User> {
    let name = CString::new(name).ok()?;
    let entry = unsafe { libc::getpwnam(name.as_ptr()).as_ref()? };
    let home = unsafe { CStr::from_ptr(entry.pw_dir) }.to_str().ok()?;
    Some(User { uid: entry.pw_uid, gid: entry.pw_gid, home: home.into() })
}

/// Who logged in last, from SDDM's own note.
fn last_user_name(state: &str) -> Option<&str> {
    let last = state.split_once("[Last]")?.1;
    let last = last.split_once("\n[").map_or(last, |(section, _)| section);
    last.lines().find_map(|line| line.trim().strip_prefix("User=")).filter(|name| !name.is_empty())
}

fn last_user() -> Option<User> {
    user(last_user_name(&std::fs::read_to_string(SDDM_STATE).ok()?)?).filter(|user| user.uid >= 1000)
}

/// Runs `work` with the rights of `user`: what they cannot read, this cannot either.
fn as_user<T>(user: &User, work: impl FnOnce() -> T) -> Result<T, String> {
    let set = |uid: u32, gid: u32| unsafe {
        // -1: leave the real and the saved one
        libc::setgroups(0, std::ptr::null()) == 0 && libc::setegid(gid) == 0 && libc::seteuid(uid) == 0
    };
    if !set(user.uid, user.gid) {
        return Err(format!("cannot take the rights of user {}", user.uid));
    }
    let result = work();
    if unsafe { libc::seteuid(0) != 0 || libc::setegid(0) != 0 } {
        std::process::exit(1);
    }
    Ok(result)
}

/// The path of the picture in cosmic-bg's settings.
fn picture_path(entry: &str) -> Option<&str> {
    entry.split_once("source")?.1.split_once("Path(\"")?.1.split_once('"').map(|(path, _)| path)
}

/// The name of the pointer theme in COSMIC's settings: a folder name, not a path.
fn cursor_name(entry: &str) -> Option<&str> {
    let name = entry.split_once("Some(\"")?.1.split_once('"')?.0;
    (!name.is_empty() && !name.starts_with('.') && !name.contains('/')).then_some(name)
}

/// The user's own pointer theme, if it is one of those in their home.
fn open_cursors(home: &Path, config: &Path) -> Option<(String, File)> {
    let dark = std::fs::read_to_string(config.join("com.system76.CosmicTheme.Mode/v1/is_dark"));
    let mode = if dark.is_ok_and(|v| v.trim() == "false") { "Light" } else { "Dark" };
    let entry = std::fs::read_to_string(config.join(format!("com.system76.CosmicTheme.{mode}/v2/cursor_theme"))).ok()?;
    let name = cursor_name(&entry)?;
    [".local/share/icons", ".icons"].iter().find_map(|dir| {
        let theme = File::options()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NONBLOCK)
            .open(home.join(dir).join(name))
            .ok()?;
        theme.metadata().is_ok_and(|m| m.mode() & 0o005 == 0o005).then(|| (name.to_string(), theme))
    })
}

/// The settings files of one `cosmic-config` folder: `v1/name` and the like.
fn read_settings(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for version in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        for file in std::fs::read_dir(version.path()).into_iter().flatten().flatten() {
            let mut data = Vec::new();
            let opened = File::options().read(true).custom_flags(libc::O_NONBLOCK).open(file.path());
            let Ok(opened) = opened else { continue };
            if !opened.metadata().is_ok_and(|m| m.is_file() && m.len() <= LARGEST) {
                continue;
            }
            if opened.take(LARGEST).read_to_end(&mut data).is_ok() && found.len() < 300 {
                found.push((PathBuf::from(version.file_name()).join(file.file_name()), data));
            }
        }
    }
    found
}

fn open_file(path: &Path) -> Option<File> {
    let file = File::options().read(true).custom_flags(libc::O_NONBLOCK).open(path).ok()?;
    // the login screen reads it as itself
    file.metadata().is_ok_and(|m| m.is_file() && m.mode() & 0o004 != 0).then_some(file)
}

fn c_path(path: &Path) -> CString {
    CString::new(path.as_os_str().as_bytes()).unwrap_or_default()
}

fn unmount(target: &Path) {
    unsafe { while libc::umount2(c_path(target).as_ptr(), libc::MNT_DETACH) == 0 {} }
    let _ = std::fs::remove_file(target);
    let _ = std::fs::remove_dir(target);
}

/// Shows the open `file` (or folder) at `target`, read only.
fn show(file: &File, target: &Path) -> Result<(), String> {
    let place = if file.metadata().is_ok_and(|m| m.is_dir()) {
        std::fs::create_dir_all(target)
    } else {
        File::create(target).map(|_| ())
    };
    place.map_err(|e| format!("{}: {e}", target.display()))?;
    let (source, at) = (CString::new(format!("/proc/self/fd/{}", file.as_raw_fd())).unwrap(), c_path(target));
    let flags = libc::MS_BIND | libc::MS_REMOUNT | libc::MS_RDONLY | libc::MS_NOSUID | libc::MS_NODEV | libc::MS_NOEXEC;
    let none = std::ptr::null();
    let done = unsafe {
        libc::mount(source.as_ptr(), at.as_ptr(), none, libc::MS_BIND, none.cast()) == 0
            && libc::mount(none, at.as_ptr(), none, flags, none.cast()) == 0
    };
    if done { Ok(()) } else { Err(format!("{}: {}", target.display(), std::io::Error::last_os_error())) }
}

pub fn prepare() -> Result<(), String> {
    let run = Path::new(RUN);
    let fail = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let (wallpaper, still, scene) = (run.join("wallpaper"), run.join("still"), run.join("scene"));
    std::fs::create_dir_all(run).map_err(|e| fail(run, e))?;
    std::fs::set_permissions(run, Permissions::from_mode(0o755)).map_err(|e| fail(run, e))?;
    unmount(&wallpaper);
    unmount(&still);
    let icons = run.join("icons");
    for theme in std::fs::read_dir(&icons).into_iter().flatten().flatten() {
        unmount(&theme.path());
    }
    let _ = std::fs::remove_file(&scene);
    let _ = std::fs::remove_dir_all(CONFIG);
    let _ = std::fs::remove_file(run.join("outputs.ron"));

    // what the login screen itself writes
    let sddm = user("sddm").ok_or("there is no user sddm")?;
    let state = Path::new(STATE);
    std::fs::create_dir_all(state).map_err(|e| fail(state, e))?;
    std::os::unix::fs::chown(state, Some(sddm.uid), Some(sddm.gid)).map_err(|e| fail(state, e))?;

    let Some(user) = last_user() else {
        println!("nobody has logged in yet");
        return Ok(());
    };
    let config = user.home.join(".config/cosmic");
    let mut found = as_user(&user, || {
        let settings: Vec<_> = config_dirs().iter().map(|name| (*name, read_settings(&config.join(name)))).collect();
        let outputs = std::fs::read(user.home.join(".local/state/cosmic-comp/outputs.ron")).unwrap_or_default();
        let source = std::fs::read_to_string(state_home(&user.home).join("wallpaper")).unwrap_or_default();
        let source = source.trim_end_matches('\n').to_string();
        let video = (!source.is_empty()).then(|| open_file(Path::new(&source))).flatten();
        let picture = std::fs::read_to_string(config.join("com.system76.CosmicBackground/v1/all")).unwrap_or_default();
        let picture = picture_path(&picture).map(String::from);
        let file = picture.as_ref().and_then(|path| open_file(Path::new(path)));
        let cursors = open_cursors(&user.home, &config);
        // the desktop's widgets, for the place of the glass clock (copied below, the clock entry only)
        let widgets = std::fs::read(user.home.join(".config/mesmerize/widgets.json")).ok();
        (settings, outputs, video.map(|file| (source, file)), picture.zip(file), cursors, widgets)
    })?;

    if let Some((_, file)) = &found.3 {
        if let Err(e) = show(file, &still) {
            eprintln!("the picture: {e}");
            found.3 = None;
        }
    }
    if let Some((name, theme)) = &found.4
        && let Err(e) = show(theme, &icons.join(name))
    {
        eprintln!("the pointer: {e}");
    }
    // Between the user and the login screen: nobody else reads it.
    std::fs::create_dir_all(CONFIG)
        .and_then(|()| std::fs::set_permissions(CONFIG, Permissions::from_mode(0o750)))
        .and_then(|()| std::os::unix::fs::chown(CONFIG, Some(0), Some(sddm.gid)))
        .map_err(|e| fail(Path::new(CONFIG), e))?;
    for (name, files) in found.0 {
        for (path, mut data) in files {
            // the picture is in a place of its own here
            if let (Some((picture, _)), Ok(text)) = (&found.3, std::str::from_utf8(&data))
                && name == "com.system76.CosmicBackground"
            {
                data = text.replace(&format!("Path(\"{picture}\")"), &format!("Path(\"{}\")", still.display())).into_bytes();
            }
            let to = Path::new(CONFIG).join(name).join(&path);
            let _ = to.parent().map(std::fs::create_dir_all);
            std::fs::write(&to, data).map_err(|e| fail(&to, e))?;
        }
    }
    // The clock of the desktop, where the desktop has it: only its entry, so that the login screen shows it in the same place.
    if let Some(data) = &found.5
        && let Some(text) = clock_entry(data)
    {
        let dir = Path::new(CONFIG).join("mesmerize");
        let to = dir.join("widgets.json");
        std::fs::create_dir_all(&dir)
            .and_then(|()| std::os::unix::fs::chown(&dir, Some(0), Some(sddm.gid)))
            .and_then(|()| std::fs::write(&to, text))
            .and_then(|()| std::fs::set_permissions(&to, Permissions::from_mode(0o640)))
            .and_then(|()| std::os::unix::fs::chown(&to, Some(0), Some(sddm.gid)))
            .map_err(|e| fail(&to, e))?;
    }
    if found.1.len() < LARGEST as usize && !found.1.is_empty() {
        let to = run.join("outputs.ron");
        std::fs::write(&to, found.1).map_err(|e| fail(&to, e))?;
    }
    if let Some((source, file)) = found.2 {
        match show(&file, &wallpaper) {
            Ok(()) => {
                // Only its owner may know what it is called.
                std::fs::write(&scene, "").map_err(|e| fail(&scene, e))?;
                std::fs::set_permissions(&scene, Permissions::from_mode(0o400)).map_err(|e| fail(&scene, e))?;
                std::fs::write(&scene, format!("{source}\n")).map_err(|e| fail(&scene, e))?;
                std::os::unix::fs::chown(&scene, Some(user.uid), Some(user.gid)).map_err(|e| fail(&scene, e))?;
            }
            Err(e) => eprintln!("the video: {e}"),
        }
    }
    Ok(())
}

fn is_root() -> Result<(), String> {
    if unsafe { libc::geteuid() } == 0 { Ok(()) } else { Err("this needs root: put sudo in front of it".into()) }
}

pub fn on() -> Result<(), String> {
    is_root()?;
    let _ = std::fs::remove_file(TRIES);
    let _ = std::fs::create_dir_all("/etc/sddm.conf.d");
    std::fs::copy(SHIPPED_CONF, SDDM_CONF).map_err(|e| format!("{SDDM_CONF}: {e}"))?;
    println!("The next login screen is the Mesmerize one. Back: sudo mesmer-login off");
    Ok(())
}

pub fn off() -> Result<(), String> {
    is_root()?;
    match std::fs::remove_file(SDDM_CONF) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{SDDM_CONF}: {e}")),
        _ => println!("The next login screen is the previous one again. This one: sudo mesmer-login on"),
    }
    Ok(())
}

/// Whether a display is there, from the kernel's connectors as (name, state). Without any connector nobody can tell.
fn no_display(connectors: &[(String, String)]) -> bool {
    !connectors.is_empty() && connectors.iter().all(|(_, state)| state == "disconnected")
}

/// The connectors below `/sys/class/drm`. `ask`: have the graphics card look again first, but not at a connector that
/// was set by hand on the kernel's command line (`video=HDMI-A-1:d`), which that would undo.
fn connectors(ask: bool) -> Vec<(String, String)> {
    let by_hand = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((_, name)) = name.split_once('-').filter(|(_, name)| !name.starts_with("Writeback")) else { continue };
        let file = entry.path().join("status");
        if ask && !by_hand.contains(&format!("video={name}:")) {
            let _ = std::fs::write(&file, "detect");
        }
        if let Ok(state) = std::fs::read_to_string(&file) {
            found.push((name.to_string(), state.trim().to_string()));
        }
    }
    found
}

/// Whether one of systemd-logind's notes is of someone who is logged in at this computer's own display.
fn is_at_the_display(session: &str) -> bool {
    let has = |line: &str| session.lines().any(|l| l == line);
    has("CLASS=user") && has("SEAT=seat0") && !has("STATE=closing")
}

pub fn someone_is_at_the_display() -> bool {
    let sessions = std::fs::read_dir("/run/systemd/sessions").into_iter().flatten().flatten();
    sessions.filter_map(|s| std::fs::read_to_string(s.path()).ok()).any(|s| is_at_the_display(&s))
}

fn restart_sddm() -> Result<(), String> {
    // it may have been started too often by now
    let _ = std::process::Command::new("systemctl").args(["reset-failed", "sddm.service"]).status();
    std::process::Command::new("systemctl")
        .args(["--no-block", "restart", "sddm.service"])
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// The login screen does not work: back to the previous one, at once. Unless there is no display (a television that is
/// off, or that lost power together with the computer): then nothing is broken, and it starts again when there is one.
pub fn fallback() -> Result<(), String> {
    if !Path::new(SDDM_CONF).exists() {
        return Ok(());
    }
    if no_display(&connectors(true)) {
        eprintln!("No display is connected. The login screen starts when there is one.");
        // these are not the starts that `boot` counts
        let _ = std::fs::remove_file(TRIES);
        for second in 1u64.. {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if !no_display(&connectors(second % 3 == 0)) {
                break;
            }
        }
        // SDDM ends the sessions it started when it ends
        if someone_is_at_the_display() {
            eprintln!("A display is there, but someone is logged in: SDDM is left alone.");
            return Ok(());
        }
        eprintln!("A display is there: SDDM starts again.");
        return restart_sddm();
    }
    off()?;
    eprintln!("The Mesmerize login screen did not work, so SDDM starts again with the previous one.");
    restart_sddm()
}

/// Before SDDM at each start of the computer. Someone who sees nothing but black switches it off and on again: after the
/// second start without a login the previous login screen is back.
pub fn boot() -> Result<(), String> {
    if !Path::new(SDDM_CONF).exists() {
        return Ok(());
    }
    let tries: u32 = std::fs::read_to_string(TRIES).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    let last_start = std::fs::metadata(TRIES).and_then(|m| m.modified()).ok();
    let last_login = last_user()
        .and_then(|user| as_user(&user, || std::fs::metadata(state_home(&user.home).join("login")).ok()?.modified().ok()).ok()?);
    let tries = if last_login.is_some_and(|login| last_start.is_none_or(|start| login > start)) { 0 } else { tries };
    if tries >= 2 {
        eprintln!("Two starts without a login: back to the previous login screen.");
        let _ = std::fs::remove_file(TRIES);
        return off();
    }
    let _ = std::fs::create_dir_all("/var/lib/mesmer-login");
    std::fs::write(TRIES, format!("{}\n", tries + 1)).map_err(|e| format!("{TRIES}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_user_of_sddm() {
        assert_eq!(last_user_name("[Last]\n# Name\nSession=/a.desktop\nUser=kim\n\n"), Some("kim"));
        assert_eq!(last_user_name("[Last]\nUser=\n[Other]\nUser=no\n"), None);
        assert_eq!(last_user_name(""), None);
    }

    #[test]
    fn whether_there_is_a_display() {
        let c = |states: &[&str]| states.iter().map(|s| ("HDMI-A-1".to_string(), s.to_string())).collect::<Vec<_>>();
        assert!(no_display(&c(&["disconnected", "disconnected"])));
        // one is there, one cannot say, and no graphics card at all: no reason to wait
        assert!(!no_display(&c(&["disconnected", "connected"])));
        assert!(!no_display(&c(&["disconnected", "unknown"])));
        assert!(!no_display(&[]));
    }

    #[test]
    fn who_is_at_the_display() {
        assert!(is_at_the_display("UID=1000\nSTATE=online\nCLASS=user\nSEAT=seat0\n"));
        assert!(!is_at_the_display("STATE=closing\nCLASS=user\nSEAT=seat0\n"));
        assert!(!is_at_the_display("STATE=active\nCLASS=greeter\nSEAT=seat0\n"));
        assert!(!is_at_the_display("STATE=active\nCLASS=user\n"));
    }

    #[test]
    fn the_name_of_the_pointer() {
        assert_eq!(cursor_name("Some(\"Kite Mesh\")"), Some("Kite Mesh"));
        for bad in ["None", "Some(\"\")", "Some(\"../../etc\")", "Some(\".hidden\")"] {
            assert_eq!(cursor_name(bad), None);
        }
    }

    #[test]
    fn the_picture_of_cosmic_bg() {
        let entry = "(\n    output: \"all\",\n    source: Path(\"/home/a b/ü.jpg\"),\n    filter_by_theme: true)";
        assert_eq!(picture_path(entry), Some("/home/a b/ü.jpg"));
        assert_eq!(picture_path("(output: \"all\", source: Color(Single((0.1, 0.2, 0.3))))"), None);
    }
}
