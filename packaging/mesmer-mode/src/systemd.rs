//! The groups, through the user's own systemd. No root: the user's manager may limit what belongs to the user
//! (`Delegate=cpu cpuset …` in mesmerize-tuning lets it do so with cores).

use crate::{
    cores::Cpus,
    family::{self, Processes},
    mode::{Game, Groups},
    settings,
};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use zbus::{
    blocking::{Connection, Proxy, connection::Builder},
    zvariant::{OwnedObjectPath, Value},
};

/// Everybody who steps aside. Not session.slice: the sound is there. The compositor is outside all of this.
const OTHERS: [&str; 2] = ["app.slice", "background.slice"];
const GAMES: &str = "mesmer-game.slice";
const ALLOWED: &str = "AllowedCPUs";

pub struct Systemd {
    bus: Connection,
    /// The user's own part of the group tree, `/sys/fs/cgroup/user.slice/…/user@1000.service`.
    root: PathBuf,
}

pub fn connect() -> zbus::Result<Connection> {
    // a game must not wait for ever for an answer
    Builder::session()?.method_timeout(Duration::from_secs(5)).build()
}

impl Systemd {
    pub fn new() -> Result<Self, String> {
        let bus = connect().map_err(|error| format!("no session bus: {error}"))?;
        let root: String = manager(&bus)
            .and_then(|manager| manager.get_property("ControlGroup"))
            .map_err(|error| format!("the user's systemd does not answer: {error}"))?;
        Ok(Self { bus, root: Path::new("/sys/fs/cgroup").join(root.trim_start_matches('/')) })
    }

    /// Calls `removed` with the name of every unit that is gone. Comes back only when the bus is lost.
    pub fn watch(&self, mut removed: impl FnMut(String)) -> zbus::Result<()> {
        let manager = manager(&self.bus)?;
        let signals = manager.receive_signal("UnitRemoved")?;
        manager.call::<_, _, ()>("Subscribe", &())?;
        for signal in signals {
            if let Ok((unit, _)) = signal.body().deserialize::<(String, OwnedObjectPath)>() {
                removed(unit);
            }
        }
        Ok(())
    }

    pub fn exists(&self, unit: &str) -> bool {
        manager(&self.bus).is_ok_and(|manager| manager.call::<_, _, OwnedObjectPath>("GetUnit", &unit).is_ok())
    }

    /// Where the groups of the others are, for `status`.
    pub fn others(&self) -> impl Iterator<Item = (&'static str, PathBuf)> + '_ {
        OTHERS.into_iter().map(|slice| (slice, self.root.join(slice))).filter(|(_, group)| group.is_dir())
    }

    /// Where a game's group is, for `status`. The slice is inside another: systemd reads the dash that way.
    pub fn game(&self, unit: &str) -> Option<PathBuf> {
        Some(self.root.join("mesmer.slice").join(GAMES).join(unit)).filter(|group| group.is_dir())
    }

    /// Whether this systemd may hand out cores at all.
    pub fn may(&self) -> Result<(), String> {
        let controllers = fs::read_to_string(self.root.join("cgroup.controllers")).unwrap_or_default();
        match controllers.split_whitespace().any(|controller| controller == "cpuset") {
            true => Ok(()),
            false => Err("your systemd may not hand out cores (Delegate= without cpuset; mesmerize-tuning sets it)".into()),
        }
    }

    fn allowed(&self, slice: &str) -> zbus::Result<Vec<u8>> {
        let unit: OwnedObjectPath = manager(&self.bus)?.call("LoadUnit", &slice)?;
        Proxy::new(&self.bus, "org.freedesktop.systemd1", unit, "org.freedesktop.systemd1.Slice")?.get_property(ALLOWED)
    }

    /// For this session only (`--runtime`): a reboot or a new login starts without it in any case.
    fn allow(&self, slice: &str, cpus: Vec<u8>) -> zbus::Result<()> {
        manager(&self.bus)?.call("SetUnitProperties", &(slice, true, vec![(ALLOWED, Value::from(cpus))]))
    }
}

fn manager(bus: &Connection) -> zbus::Result<Proxy<'static>> {
    Proxy::new(bus, "org.freedesktop.systemd1", "/org/freedesktop/systemd1", "org.freedesktop.systemd1.Manager")
}

/// What the others were allowed before, kept in a file: whoever cleans up may be another process than the one that
/// limited them.
fn before() -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(|| format!("/run/user/{}", unsafe { libc::getuid() }).into(), PathBuf::from);
    runtime.join("mesmer-mode/before.json")
}

/// A dying process gives its memory back first, its command line with it, and closes its windows after that.
fn alive(process: u32) -> bool {
    fs::read(format!("/proc/{process}/cmdline")).is_ok_and(|line| !line.is_empty())
}

/// The group of a process, `/sys/fs/cgroup/…`.
pub fn group_of(process: u32) -> Option<PathBuf> {
    let text = fs::read_to_string(format!("/proc/{process}/cgroup")).ok()?;
    let path = text.lines().find_map(|line| line.strip_prefix("0::/"))?;
    Some(Path::new("/sys/fs/cgroup").join(path))
}

/// The cores a group really has, whatever was asked for. One that never had a limit has no file for it: then it has what
/// the group above has.
pub fn cores_of(group: &Path) -> Option<Cpus> {
    group.ancestors().find_map(|group| fs::read_to_string(group.join("cpuset.cpus.effective")).ok()).and_then(|text| Cpus::parse(&text))
}

/// systemd answers before the kernel's files have changed.
fn soon(what: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        if what() {
            return true;
        }
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A name systemd takes, and a person still reads.
fn unit_name(game: &Game) -> String {
    let title: String = game.title.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).take(40).collect();
    format!("mesmer-game-{title}-{}.scope", game.processes[0])
}

impl Systemd {
    /// Moves the rest of a family after its first process. Each by itself: one that has ended meanwhile is no reason to leave the
    /// others where they are. A game that runs already goes on starting processes, so it is looked at again until nobody is missing.
    fn follow(&self, unit: &str, family: &[u32]) -> Result<(), String> {
        let manager = manager(&self.bus).map_err(|error| error.to_string())?;
        let mut left = family.to_vec();
        for _ in 0..20 {
            if left.is_empty() {
                return Ok(());
            }
            for process in left {
                if let Err(error) = manager.call::<_, _, ()>("AttachProcessesToUnit", &(unit, "", vec![process])) {
                    if alive(process) {
                        return Err(format!("process {process} did not come along: {error}"));
                    }
                }
            }
            left = Processes::now().left_behind(unit);
        }
        Err("the game starts processes faster than they can be moved".into())
    }
}

impl Groups for Systemd {
    fn group_of(&self, process: u32) -> Option<String> {
        let group = group_of(process)?;
        let below = group.strip_prefix(self.root.join("mesmer.slice").join(GAMES)).ok()?;
        Some(below.iter().next()?.to_str()?.to_string())
    }

    fn family(&self, process: u32, window: &str) -> Option<Game> {
        let processes = Processes::now();
        let title = processes.title(process, window);
        if family::is_launcher(&title) {
            return None;
        }
        // the one with the window first: it names the group
        let mut family = processes.family(process)?;
        family.remove(&process);
        Some(processes.game(process, title, window, std::iter::once(process).chain(family).collect()))
    }

    fn move_game(&mut self, game: &Game, cpus: Option<&Cpus>) -> Result<String, String> {
        let unit = unit_name(game);
        let mut properties = vec![
            ("Description", Value::from(format!("{} (Mesmer Mode)", game.title))),
            ("Slice", Value::from(GAMES)),
            ("PIDs", Value::from(vec![game.processes[0]])),
            // gone as soon as it is empty, also when its last process crashed
            ("CollectMode", Value::from("inactive-or-failed")),
            // without it systemd takes no more processes in after the first ones
            ("Delegate", Value::from(true)),
        ];
        if let Some(cpus) = cpus {
            self.may()?;
            // on the game's own group and not on the slice: one game may want other cores than the next
            properties.push((ALLOWED, Value::from(cpus.bits())));
        }
        manager(&self.bus)
            .and_then(|manager| {
                let none: Vec<(&str, Vec<(&str, Value)>)> = Vec::new();
                manager.call::<_, _, OwnedObjectPath>("StartTransientUnit", &(&unit, "fail", properties, none))
            })
            .map_err(|error| format!("systemd did not take the game: {error}"))?;
        // the cores count for the group as a whole, so the first one is enough to see that they are there
        let arrived = || {
            group_of(game.processes[0]).is_none_or(|group| {
                group.ends_with(Path::new(GAMES).join(&unit))
                    && cpus.is_none_or(|cpus| cores_of(&group).is_some_and(|cores| !cores.is_empty() && cores.within(cpus)))
            })
        };
        if !soon(arrived) {
            return Err("the game did not arrive on its cores".into());
        }
        self.follow(&unit, &game.processes[1..])?;
        Ok(unit)
    }

    fn confine(&mut self, group: &str, cpus: &Cpus) -> Result<(), String> {
        self.may()?;
        self.allow(group, cpus.bits()).map_err(|error| format!("{group}: {error}"))?;
        // one that ended meanwhile needs no cores
        match soon(|| self.game(group).is_none_or(|group| cores_of(&group).is_some_and(|cores| cores == *cpus))) {
            true => Ok(()),
            false => Err(format!("{group} did not go to its other cores")),
        }
    }

    fn alive(&self, process: u32) -> bool {
        alive(process)
    }

    fn limit_others(&mut self, cpus: &Cpus) -> Result<(), String> {
        let file = before();
        // still there means: never put back. Then that is what counts, not what is set now.
        if !file.exists() {
            let mut was = BTreeMap::new();
            for slice in OTHERS {
                was.insert(slice, self.allowed(slice).map_err(|error| format!("{slice}: {error}"))?);
            }
            settings::save(&file, &was).map_err(|error| format!("{}: {error}", file.display()))?;
        }
        for slice in OTHERS {
            self.allow(slice, cpus.bits()).map_err(|error| format!("{slice}: {error}"))?;
        }
        match soon(|| self.others().all(|(_, group)| cores_of(&group).is_some_and(|cores| cores.within(cpus)))) {
            true => Ok(()),
            false => Err("the limit did not take".into()),
        }
    }

    fn put_back(&mut self) -> Result<(), String> {
        let file = before();
        let text = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(format!("{}: {error}", file.display())),
        };
        // a file that cannot be read must not leave anybody limited: then it is "no limit"
        let was: BTreeMap<String, Vec<u8>> = serde_json::from_str(&text).unwrap_or_default();
        for slice in OTHERS {
            self.allow(slice, was.get(slice).cloned().unwrap_or_default()).map_err(|error| format!("{slice}: {error}"))?;
        }
        fs::remove_file(&file).map_err(|error| format!("{}: {error}", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_groups() {
        let game = Game { title: "Clair Obscur: Expedition 33.exe".into(), processes: vec![42], ..Game::default() };
        assert_eq!(unit_name(&game), "mesmer-game-clair_obscur__expedition_33_exe-42.scope");
        // no "/", no "-" that would mean something to systemd, and not longer than a file name may be
        let game = Game { title: "../-é".repeat(100), processes: vec![1], ..Game::default() };
        assert!(unit_name(&game).len() < 80 && !unit_name(&game).contains('/'));
    }
}
