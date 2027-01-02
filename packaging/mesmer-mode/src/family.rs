//! Which processes belong to a game. The compositor knows one, the one with the window; a Windows game has a dozen more
//! (wineserver does work for every thread of the game), and they all have to go to the same cores.

use crate::mode::Game;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    os::unix::ffi::OsStringExt,
    path::{Path, PathBuf},
};

/// Programs that start games and are none. Everything below them is the game's; they themselves stay where they are.
/// Names as the kernel keeps them, at most 15 letters.
const LAUNCHERS: &[&str] = &[
    "steam", "heroic", "lutris", "bottles", "bottles-cli", "itch", "minigalaxy", "prismlauncher", "minecraft-launc", "systemd",
    "cosmic-session", "cosmic-comp", "cosmic-panel", "cosmic-launcher", "cosmic-app-libr", "cosmic-app-list", "mesmerize-menu",
    "crate-app", "cage", "gnome-shell", "plasmashell", "Hyprland", "sway",
];

/// A Wine program's prefix: what Steam calls it, and what Wine does.
const PREFIXES: [&str; 2] = ["STEAM_COMPAT_DATA_PATH=", "WINEPREFIX="];

struct Process {
    name: String,
    parent: u32,
    group: String,
    /// The first process of a terminal: somebody types there.
    terminal: bool,
}

pub struct Processes {
    proc: PathBuf,
    all: BTreeMap<u32, Process>,
}

impl Processes {
    /// What runs now and belongs to this user.
    pub fn now() -> Self {
        Self::read(Path::new("/proc"), unsafe { libc::getuid() })
    }

    fn read(proc: &Path, user: u32) -> Self {
        let numbers = fs::read_dir(proc).into_iter().flatten().flatten().filter_map(|entry| entry.file_name().to_str()?.parse().ok());
        let all = numbers.filter_map(|pid: u32| Some((pid, process(&proc.join(pid.to_string()), pid, user)?))).collect();
        Self { proc: proc.into(), all }
    }

    /// The whole family of `pid`: up to the last one below the launcher, and everything from there down. `None` if
    /// there is no such process, or it is somebody else's.
    pub fn family(&self, pid: u32) -> Option<BTreeSet<u32>> {
        let group = &self.all.get(&pid)?.group;
        let mut top = pid;
        while let Some((parent, process)) = self.all.get_key_value(&self.all[&top].parent) {
            // another group is another program, and who also started a launcher is above all games
            if process.launcher() || process.terminal || process.group != *group || *parent == top || self.below([*parent].into()).iter().any(|pid| self.all[pid].launcher()) {
                break;
            }
            top = *parent;
        }
        let mut family = BTreeSet::from([top]);
        let same_group = || self.all.iter().filter(|(_, process)| process.group == *group);
        if !same_group().any(|(_, process)| process.launcher() || process.terminal) {
            // it has a group of its own, so all in there belong to it, also those whose parent is gone
            family.extend(same_group().map(|(pid, _)| *pid));
        }
        // wineserver lets go of its parent; the prefix still tells whose it is
        if let Some(prefix) = self.prefix(pid) {
            family.extend(same_group().filter(|(pid, process)| !process.launcher() && self.prefix(**pid).as_ref() == Some(&prefix)).map(|(pid, _)| *pid));
        }
        Some(self.below(family))
    }

    /// These and everything they started, and what that started.
    fn below(&self, mut family: BTreeSet<u32>) -> BTreeSet<u32> {
        loop {
            let before = family.len();
            for (pid, process) in &self.all {
                if family.contains(&process.parent) {
                    family.insert(*pid);
                }
            }
            if family.len() == before {
                return family;
            }
        }
    }

    /// Who was started by somebody in the group `unit` and is not there.
    pub fn left_behind(&self, unit: &str) -> Vec<u32> {
        let there = |process: &Process| process.group.split('/').any(|part| part == unit);
        let started_there = |process: &Process| self.all.get(&process.parent).is_some_and(there);
        self.all.iter().filter(|(_, process)| !there(process) && started_there(process)).map(|(pid, _)| *pid).collect()
    }

    /// The first of these settings a process was started with. Only the few that are named in this file are ever looked for, and only
    /// Steam's number of the game is kept.
    fn setting(&self, pid: u32, names: &[&str]) -> Option<Vec<u8>> {
        let environment = fs::read(self.proc.join(pid.to_string()).join("environ")).ok()?;
        names.iter().find_map(|name| {
            environment.split(|byte| *byte == 0).find_map(|line| line.strip_prefix(name.as_bytes())).filter(|value| !value.is_empty()).map(<[u8]>::to_vec)
        })
    }

    fn prefix(&self, pid: u32) -> Option<Vec<u8>> {
        self.setting(pid, &PREFIXES)
    }

    /// Steam's number for the game, and the folder where Steam keeps what it knows about it.
    fn steam(&self, pid: u32) -> Option<(u32, Option<PathBuf>)> {
        let number = String::from_utf8(self.setting(pid, &["SteamAppId="])?).ok()?.parse().ok().filter(|number| *number != 0)?;
        // …/steamapps/common/Game
        let path = self.setting(pid, &["STEAM_COMPAT_INSTALL_PATH="]).map(|path| PathBuf::from(OsString::from_vec(path)));
        Some((number, path.and_then(|path| Some(path.ancestors().nth(2)?.to_path_buf()))))
    }

    /// Who this is, next time as well, and under every name its windows may have.
    pub fn game(&self, pid: u32, title: String, window: &str, processes: Vec<u32>) -> Game {
        let windows = title.to_lowercase().ends_with(".exe");
        let short = if windows { &title[..title.len() - 4] } else { &title };
        let (mut id, mut name) = (title.to_lowercase(), short.to_string());
        let mut names = vec![window.to_lowercase()];
        if windows {
            // this is what it is called on Wayland, whatever it is called now
            names.push(title.to_lowercase());
        }
        if let Some((number, folder)) = self.steam(pid) {
            id = format!("steam:{number}");
            names.push(format!("steam_app_{number}"));
            let about = folder.and_then(|folder| fs::read_to_string(folder.join(format!("appmanifest_{number}.acf"))).ok());
            if let Some(found) = about.as_deref().and_then(steams_name) {
                name = found.to_string();
            }
        }
        names.retain(|name| !name.is_empty());
        names.sort_unstable();
        names.dedup();
        Game { id, name, title, windows: names, processes }
    }

    /// What to call it: a Windows program's own file name, or the name its window has.
    pub fn title(&self, pid: u32, window: &str) -> String {
        let line = fs::read(self.proc.join(pid.to_string()).join("cmdline")).unwrap_or_default();
        line.split(|byte| *byte == 0).map(String::from_utf8_lossy).find(|part| !part.starts_with('-') && part.to_lowercase().ends_with(".exe")).map_or_else(
            || if window.is_empty() { self.all.get(&pid).map_or_else(String::new, |process| process.name.clone()) } else { window.to_string() },
            |path| path.rsplit(['/', '\\']).next().unwrap_or(&path).to_string(),
        )
    }
}

/// `"name"  "Clair Obscur: Expedition 33"`
fn steams_name(about: &str) -> Option<&str> {
    let line = about.lines().find_map(|line| line.trim().strip_prefix("\"name\""))?;
    line.trim().strip_prefix('"')?.strip_suffix('"').filter(|name| !name.is_empty())
}

/// A publisher's own launcher is a window of the game as far as Steam goes, but nobody plays it.
pub fn is_launcher(title: &str) -> bool {
    const NAMES: &[&str] = &[
        "eadesktop.exe", "origin.exe", "upc.exe", "ubisoftconnect.exe", "battle.net.exe", "galaxyclient.exe", "socialclubhelper.exe",
        "explorer.exe", "steamwebhelper.exe", "iexplore.exe", "winedbg.exe", "crashreportclient.exe", "unrealcefsubprocess.exe",
    ];
    let title = title.to_lowercase();
    NAMES.contains(&title.as_str()) || title.contains("launcher") || title.contains("setup")
}

impl Process {
    fn launcher(&self) -> bool {
        LAUNCHERS.contains(&self.name.as_str())
    }
}

fn process(folder: &Path, pid: u32, user: u32) -> Option<Process> {
    let status = fs::read_to_string(folder.join("status")).ok()?;
    let line = |name: &str| status.lines().find_map(|line| line.strip_prefix(name)).map(str::trim);
    if line("Uid:")?.split_whitespace().next()?.parse() != Ok(user) {
        return None;
    }
    // "pid (name) state parent group session terminal …", and the name may contain anything
    let stat = fs::read_to_string(folder.join("stat")).ok()?;
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    Some(Process {
        name: line("Name:")?.to_string(),
        parent: fields.get(1)?.parse().ok()?,
        terminal: fields.get(3)?.parse() == Ok(pid) && *fields.get(4)? != "0",
        group: fs::read_to_string(folder.join("cgroup")).ok()?.trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up /proc: number, name, parent, group, terminal, environment, command line.
    fn proc(name: &str, processes: &[(u32, &str, u32, &str, bool, &str, &str)]) -> Processes {
        let folder = std::env::temp_dir().join(format!("mesmer-mode-proc-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        for (pid, name, parent, group, terminal, environment, line) in processes {
            let own = folder.join(pid.to_string());
            fs::create_dir_all(&own).unwrap();
            let (session, tty) = if *terminal { (*pid, 34816) } else { (1, 0) };
            fs::write(own.join("status"), format!("Name:\t{name}\nUid:\t1000\t1000\n")).unwrap();
            fs::write(own.join("stat"), format!("{pid} ({name}) S {parent} 1 {session} {tty} 0")).unwrap();
            fs::write(own.join("cgroup"), format!("0::/user/{group}\n")).unwrap();
            fs::write(own.join("environ"), environment.replace(' ', "\0")).unwrap();
            fs::write(own.join("cmdline"), line.replace('|', "\0")).unwrap();
        }
        let all = Processes::read(&folder, 1000);
        assert!(Processes::read(&folder, 1001).all.is_empty(), "somebody else's");
        all
    }

    const PREFIX: &str = "A=1 STEAM_COMPAT_DATA_PATH=/s/compatdata/5 B=2";

    #[test]
    fn a_windows_game_from_steam() {
        let all = proc(
            "steam",
            &[
                (1, "systemd", 0, "init", false, "", ""),
                (10, "steam", 1, "app-steam", false, "", ""),
                (11, "steamwebhelper", 10, "app-steam", false, "", ""),
                (20, "reaper", 10, "app-steam", false, "", ""),
                (21, "pv-adverb", 20, "app-steam", false, PREFIX, ""),
                (22, "wineserver", 1, "app-steam", false, PREFIX, ""),
                (23, "Game-Main", 21, "app-steam", false, PREFIX, "Z:\\games\\Game.exe|-windowed"),
                (24, "helper", 22, "app-steam", false, "", ""),
                // the next game, started from the same Steam
                (30, "reaper", 10, "app-steam", false, "", ""),
                (31, "other", 30, "app-steam", false, "STEAM_COMPAT_DATA_PATH=/s/compatdata/6", ""),
                // a terminal
                (40, "bash", 1, "app-term", true, "", ""),
            ],
        );
        assert_eq!(all.family(23).unwrap(), BTreeSet::from([20, 21, 22, 23, 24]));
        assert_eq!(all.family(31).unwrap(), BTreeSet::from([30, 31]));
        assert_eq!(all.family(99), None);
        assert_eq!(all.title(23, "steam_app_5"), "Game.exe");
        assert_eq!(all.title(31, "steam_app_6"), "steam_app_6");
        assert_eq!(all.title(31, ""), "other");
    }

    #[test]
    fn who_it_is_next_time_too() {
        let steam = std::env::temp_dir().join(format!("mesmer-mode-steamapps-{}", std::process::id()));
        fs::create_dir_all(steam.join("common/Five")).unwrap();
        fs::write(steam.join("appmanifest_5.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"5\"\n\t\"name\"\t\t\"Game: The Fifth\"\n}\n").unwrap();
        let from_steam = format!("SteamAppId=5 STEAM_COMPAT_INSTALL_PATH={}/common/Five", steam.display());
        let all = proc(
            "identity",
            &[
                (20, "Game-Main", 1, "a", false, &from_steam, "Z:\\games\\Game-Shipping.exe"),
                (21, "other", 1, "b", false, "SteamAppId=6", ""),
                (22, "added", 1, "c", false, "SteamAppId=0", "C:\\Old.EXE"),
                (23, "native", 1, "d", false, "", "/g/native"),
            ],
        );
        let game = |pid, window: &str| {
            let game = all.game(pid, all.title(pid, window), window, vec![pid]);
            (game.id, game.name, game.windows.join(" "))
        };
        let is = |id: &str, name: &str, windows: &str| (id.to_string(), name.to_string(), windows.to_string());
        assert_eq!(game(20, "steam_app_5"), is("steam:5", "Game: The Fifth", "game-shipping.exe steam_app_5"));
        assert_eq!(game(20, "game-shipping.exe"), game(20, "steam_app_5"), "on Wayland and on X11");
        assert_eq!(game(21, "other"), is("steam:6", "other", "other steam_app_6"));
        assert_eq!(game(22, "Old.EXE"), is("old.exe", "Old", "old.exe"));
        assert_eq!(game(23, "Native"), is("native", "Native", "native"));
        fs::remove_dir_all(steam).unwrap();
    }

    #[test]
    fn a_group_of_its_own_is_the_game() {
        let all = proc(
            "own",
            &[
                (1, "systemd", 0, "init", false, "", ""),
                (5, "cosmic-panel", 1, "panel", false, "", ""),
                (20, "game.sh", 5, "app-game", false, "", ""),
                (21, "game", 20, "app-game", false, "", ""),
                (22, "left alone", 1, "app-game", false, "", ""),
            ],
        );
        assert_eq!(all.family(21).unwrap(), BTreeSet::from([20, 21, 22]));
    }

    #[test]
    fn a_script_that_started_the_desktop_too() {
        let all = proc(
            "script",
            &[
                (1, "systemd", 0, "init", false, "", ""),
                (10, "start.sh", 1, "one", false, "", ""),
                (11, "cosmic-comp", 10, "one", false, "", ""),
                (20, "wrapper", 10, "one", false, "", ""),
                (21, "game", 20, "one", false, "", ""),
            ],
        );
        assert_eq!(all.family(21).unwrap(), BTreeSet::from([20, 21]));
    }

    #[test]
    fn born_while_it_was_moved() {
        let all = proc(
            "born",
            &[
                (20, "game", 1, "mesmer-game.slice/mesmer-game-a-20.scope", false, "", ""),
                (21, "there", 20, "mesmer-game.slice/mesmer-game-a-20.scope", false, "", ""),
                (22, "late", 21, "app-steam", false, "", ""),
                (30, "other", 1, "app-steam", false, "", ""),
            ],
        );
        assert_eq!(all.left_behind("mesmer-game-a-20.scope"), [22]);
    }

    #[test]
    fn typed_in_a_terminal() {
        let all = proc(
            "typed",
            &[
                (1, "systemd", 0, "init", false, "", ""),
                (4, "cosmic-term", 1, "app-term", false, "", ""),
                (5, "bash", 4, "app-term", true, "", ""),
                (6, "make", 5, "app-term", false, "", ""),
                (20, "game", 5, "app-term", false, "", ""),
                (21, "helper", 20, "app-term", false, "", ""),
            ],
        );
        assert_eq!(all.family(21).unwrap(), BTreeSet::from([20, 21]), "not the compile beside it");
    }

    #[test]
    fn launchers_are_not_played() {
        for name in ["Launcher.exe", "EADesktop.exe", "minecraft-launcher", "upc.exe", "EpicGamesLauncher.exe"] {
            assert!(is_launcher(name), "{name}");
        }
        for name in ["SandFall-Win64-Shipping.exe", "steam_app_1", "hl2_linux", "UnrealGame"] {
            assert!(!is_launcher(name), "{name}");
        }
    }
}
