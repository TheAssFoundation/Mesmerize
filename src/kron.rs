// SPDX-License-Identifier: GPL-3.0-only

//! Mesmerize: live wallpaper controls for the desktop context menu.
//!
//! Kron Shuffle (the `kron-shuffle` systemd user service) picks the videos, Flux
//! (`io.github.franz_net.CosmicExtFlux1` on the session bus) plays them. This module only drives them through
//! their existing interfaces: `systemctl --user` for the service, Kron's SIGUSR1 for "next", Flux's D-Bus
//! `Play`/`Pause`. Nothing here decodes or renders video.
//!
//! The menu is built in `view`, which must not block, so it reads a cached [`State`]. The desktop refreshes
//! that cache when a right click starts (the menu opens on release) and after every command.

use std::path::PathBuf;
use std::process::{Command as Process, Stdio};
use std::sync::{LazyLock, RwLock};

pub const UNIT: &str = "kron-shuffle";
const FLUX_BUS: &str = "io.github.franz_net.CosmicExtFlux1";
const FLUX_OBJECT: &str = "/io/github/franz_net/CosmicExtFlux";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The service is installed for this user. Without it the menu shows nothing of this.
    pub installed: bool,
    /// The service is running (shuffle on).
    pub shuffling: bool,
    /// The service starts at login.
    pub autostart: bool,
    /// Flux is playing (`None`: Flux is not on the bus).
    pub playing: Option<bool>,
    /// File name of what Flux shows now.
    pub current: Option<String>,
    /// Kron's video folder, from its config.
    pub folder: Option<PathBuf>,
}

static STATE: LazyLock<RwLock<State>> = LazyLock::new(|| RwLock::new(State::default()));

pub fn snapshot() -> State {
    STATE.read().map(|s| s.clone()).unwrap_or_default()
}

pub fn store(state: State) {
    if let Ok(mut s) = STATE.write() {
        *s = state;
    }
}

/// A control in the menu. The toggles are resolved against the state when they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Next,
    PlayPause,
    Shuffle,
    Autostart,
    Restart,
    OpenFolder,
}

/// One command to run for a control, given the current state. `None`: nothing to do.
pub fn plan(control: Control, state: &State) -> Option<Vec<String>> {
    let sys = |args: &[&str]| {
        Some(
            ["systemctl", "--user"]
                .iter()
                .chain(args)
                .map(|s| (*s).to_owned())
                .collect(),
        )
    };
    let flux = |method: &str| {
        Some(
            [
                "busctl",
                "--user",
                "--timeout=3",
                "call",
                FLUX_BUS,
                FLUX_OBJECT,
                FLUX_BUS,
                method,
            ]
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        )
    };
    match control {
        Control::Next if state.shuffling => sys(&["kill", "--signal=SIGUSR1", UNIT]),
        Control::Next => None,
        Control::PlayPause => match state.playing {
            Some(true) => flux("Pause"),
            Some(false) => flux("Play"),
            None => None,
        },
        Control::Shuffle if state.shuffling => sys(&["stop", UNIT]),
        Control::Shuffle => sys(&["start", UNIT]),
        Control::Autostart if state.autostart => sys(&["disable", UNIT]),
        Control::Autostart => sys(&["enable", UNIT]),
        Control::Restart => sys(&["restart", UNIT]),
        Control::OpenFolder => state.folder.as_ref().map(|folder| {
            vec![
                "cosmic-files".to_owned(),
                folder.to_string_lossy().into_owned(),
            ]
        }),
    }
}

fn output(argv: &[&str]) -> Option<String> {
    let out = Process::new(argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// `b true` -> true, `s "/a/b.mp4"` -> "/a/b.mp4" (busctl get-property output).
fn busctl_value(text: &str) -> Option<&str> {
    let (_, value) = text.split_once(' ')?;
    Some(value.trim().trim_matches('"'))
}

/// Kron's folder from `{"folder": "~/Videos/anime", ...}`.
fn config_folder(text: &str, home: Option<PathBuf>) -> Option<PathBuf> {
    // cosmic-files has no JSON dependency; Kron's config is one flat object, so take the string after "folder".
    let rest = &text[text.find("\"folder\"")? + 8..];
    let rest = rest
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?;
    let mut folder = String::new();
    let mut chars = rest.chars();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => folder.push(chars.next()?),
            c => folder.push(c),
        }
    }
    let folder = folder.as_str();
    Some(match folder.strip_prefix("~/") {
        Some(rest) => home?.join(rest),
        None => PathBuf::from(folder),
    })
}

/// Read the state now. Blocking: a few short `systemctl` and `busctl` calls.
pub fn query() -> State {
    let enabled = output(&["systemctl", "--user", "is-enabled", UNIT]).unwrap_or_default();
    let installed = !enabled.is_empty() && enabled != "not-found";
    if !installed {
        return State::default();
    }
    let active = output(&["systemctl", "--user", "is-active", UNIT]).unwrap_or_default();
    let prop = |name: &str| {
        output(&[
            "busctl",
            "--user",
            "--timeout=2",
            "get-property",
            FLUX_BUS,
            FLUX_OBJECT,
            FLUX_BUS,
            name,
        ])
        .filter(|s| !s.is_empty())
    };
    let playing = prop("Playing").and_then(|s| busctl_value(&s).map(|v| v == "true"));
    let current = prop("Source").and_then(|s| {
        busctl_value(&s).and_then(|v| {
            std::path::Path::new(v)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
    });
    let folder = dirs::config_dir()
        .map(|d| d.join("kron-shuffle/config.json"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|text| config_folder(&text, dirs::home_dir()));
    State {
        installed,
        shuffling: active == "active",
        autostart: enabled == "enabled",
        playing,
        current,
        folder,
    }
}

/// Run a control (blocking) and return the state after it.
pub fn run(control: Control) -> Result<State, String> {
    let before = snapshot();
    let Some(argv) = plan(control, &before) else {
        return Ok(query());
    };
    if control == Control::OpenFolder {
        crate::spawn_detached::spawn_detached(Process::new(&argv[0]).args(&argv[1..]))
            .map_err(|e| format!("{}: {e}", argv[0]))?;
        return Ok(query());
    }
    let status = Process::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("{}: {e}", argv[0]))?;
    if !status.success() {
        return Err(format!("{} failed: {status}", argv.join(" ")));
    }
    // Flux updates Source/Playing asynchronously after SetSource or Pause.
    std::thread::sleep(std::time::Duration::from_millis(250));
    Ok(query())
}

/// Shorten a file name for the menu.
pub fn short(name: &str, max: usize) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    if stem.chars().count() <= max {
        stem.to_owned()
    } else {
        let mut s: String = stem.chars().take(max.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(shuffling: bool, autostart: bool, playing: Option<bool>) -> State {
        State {
            installed: true,
            shuffling,
            autostart,
            playing,
            current: None,
            folder: Some(PathBuf::from("/v")),
        }
    }

    fn cmd(c: Control, s: &State) -> Option<String> {
        plan(c, s).map(|v| v.join(" "))
    }

    #[test]
    fn controls_map_to_the_documented_commands() {
        let on = st(true, true, Some(true));
        assert_eq!(
            cmd(Control::Next, &on).as_deref(),
            Some("systemctl --user kill --signal=SIGUSR1 kron-shuffle")
        );
        assert_eq!(
            cmd(Control::Shuffle, &on).as_deref(),
            Some("systemctl --user stop kron-shuffle")
        );
        assert_eq!(
            cmd(Control::Autostart, &on).as_deref(),
            Some("systemctl --user disable kron-shuffle")
        );
        assert_eq!(
            cmd(Control::Restart, &on).as_deref(),
            Some("systemctl --user restart kron-shuffle")
        );
        assert!(
            cmd(Control::PlayPause, &on)
                .unwrap()
                .ends_with("CosmicExtFlux1 Pause")
        );
        let off = st(false, false, Some(false));
        assert_eq!(
            cmd(Control::Next, &off),
            None,
            "no skip while shuffle is off"
        );
        assert_eq!(
            cmd(Control::Shuffle, &off).as_deref(),
            Some("systemctl --user start kron-shuffle")
        );
        assert_eq!(
            cmd(Control::Autostart, &off).as_deref(),
            Some("systemctl --user enable kron-shuffle")
        );
        assert!(
            cmd(Control::PlayPause, &off)
                .unwrap()
                .ends_with("CosmicExtFlux1 Play")
        );
        assert_eq!(
            cmd(Control::PlayPause, &st(true, true, None)),
            None,
            "no Flux, no play/pause"
        );
        assert_eq!(
            cmd(Control::OpenFolder, &off).as_deref(),
            Some("cosmic-files /v")
        );
    }

    #[test]
    fn parses_busctl_and_config() {
        assert_eq!(busctl_value("b true"), Some("true"));
        assert_eq!(
            busctl_value("s \"/home/u/Videos/a b.mp4\""),
            Some("/home/u/Videos/a b.mp4")
        );
        assert_eq!(busctl_value(""), None);
        let home = Some(PathBuf::from("/home/u"));
        assert_eq!(
            config_folder(
                r#"{"folder": "~/Videos/anime", "recursive": true}"#,
                home.clone()
            ),
            Some(PathBuf::from("/home/u/Videos/anime"))
        );
        assert_eq!(
            config_folder(r#"{"folder": "/srv/v"}"#, home.clone()),
            Some(PathBuf::from("/srv/v"))
        );
        assert_eq!(config_folder("not json", home.clone()), None);
        assert_eq!(
            config_folder(r#"{"recursive":true,"folder":"/a \"b\""}"#, home),
            Some(PathBuf::from("/a \"b\""))
        );
    }

    #[test]
    fn short_names() {
        assert_eq!(short("frieren-dark-elf.mp4", 30), "frieren-dark-elf");
        assert_eq!(short("abcdefghij.mkv", 5), "abcd…");
    }
}
