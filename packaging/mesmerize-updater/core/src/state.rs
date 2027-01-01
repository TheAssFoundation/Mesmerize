// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! The record that root's half writes and everyone may read. The window never asks a running program how the update is
//! doing: it reads this, so closing it, or losing either side, cannot change what is true.

use crate::judge::{Kind, Local, Reason};
use crate::pacman::{Change, Plan};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::fs;
use std::time::Duration;
use std::path::{Path, PathBuf};

/// Where things are. Only tests use other places; nothing a normal user starts as root can set them.
#[derive(Clone, Debug)]
pub struct Paths {
    pub state: PathBuf,
    pub run: PathBuf,
    pub db: PathBuf,
}

impl Default for Paths {
    fn default() -> Self {
        Self { state: "/var/lib/mesmerize-updater".into(), run: "/run/mesmerize-updater".into(), db: "/var/lib/pacman".into() }
    }
}

impl Paths {
    /// For the window and the icon, which only read: a picture test shows them records of its own.
    pub fn reader() -> Self {
        match std::env::var_os("MESMERIZE_UPDATER_RECORDS") {
            Some(d) => { let d = PathBuf::from(d); Self { run: d.join("run"), db: d.join("db"), state: d } }
            None => Self::default(),
        }
    }
}

/// Why something did not work, in kinds that have a plain sentence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Problem {
    Offline,
    Busy,
    /// The place updates come from did not have what it lists.
    Source(String),
    NoSpace,
    Damaged(String),
    /// The copy to go back to could not be made.
    NoCopy,
    /// What pacman wanted to do was no longer what had been checked.
    Changed,
    Other(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub when: i64,
    pub problem: Option<Problem>,
    /// The last time it could be found out at all.
    pub good: i64,
    pub id: String,
    pub plan: Plan,
    pub kind: Kind,
    pub reasons: Vec<Reason>,
    pub restart: bool,
    /// Is there a way back after an update (a snapshot)?
    pub way_back: bool,
    pub downloaded: bool,
    /// Could the news be read? Without them a set may be installed by a click, never by itself.
    pub news_known: bool,
    /// Programs (source/name) that are already in from an update that was cut off. pacman's closing steps, the boot
    /// image above all, were never done for them, so finishing means installing them once more.
    pub again: Vec<String>,
    /// Of those, the ones pacman's own record was lost for: their files are there and may be written over.
    #[serde(default)]
    pub lost: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    Done,
    /// Nothing was changed; checked, not assumed.
    Untouched,
    /// Some of it is in, some is not.
    HalfWay,
    /// All of it is in, but the files the computer starts from were not built.
    BootTrouble,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub when: i64,
    pub id: String,
    pub end: End,
    pub problem: Option<Problem>,
    pub restart: bool,
    /// The start of the computer during which this happened.
    pub boot: String,
    pub changes: Vec<Change>,
    /// Settings files of which a new version was put beside the person's own.
    pub new_settings: Vec<String>,
    pub log: String,
}

/// Written before anything is touched, removed when the end is known.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Running {
    pub when: i64,
    pub id: String,
    pub pid: u32,
    /// Start time of that process, so a number that is used again is not mistaken for it.
    pub born: String,
    pub plan: Plan,
    pub restart: bool,
    pub boot: String,
    /// How much of the plan was in already when it began.
    pub before: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// 0 to 1000
    pub at: u32,
}

/// Names and versions of what is installed, from the names of pacman's folders.
pub fn installed(db: &Path) -> HashMap<String, String> {
    fs::read_dir(db.join("local")).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().into_string().ok()?;
        let (rest, rel) = n.rsplit_once('-')?;
        let (name, ver) = rest.rsplit_once('-')?;
        Some((name.to_string(), format!("{ver}-{rel}")))
    }).collect()
}

pub fn local(db: &Path, name: &str, version: &str) -> Option<Local> {
    let d = db.join("local").join(format!("{name}-{version}"));
    let desc = fs::read_to_string(d.join("desc")).ok()?;
    let value = |k: &str| desc.split_once(&format!("%{k}%\n")).map(|(_, r)| r.lines().next().unwrap_or("").to_string());
    let files = fs::read_to_string(d.join("files")).unwrap_or_default();
    Some(Local {
        version: version.into(),
        chosen: value("REASON").is_none_or(|r| r == "0"),
        arch: value("PACKAGER").is_some_and(|p| p.to_lowercase().contains("archlinux.org")) && value("VALIDATION").is_none_or(|v| v != "none"),
        kernel: files.lines().any(|f| f.starts_with("usr/lib/modules/") && f.ends_with("/vmlinuz")),
    })
}

/// Records of pacman that were cut off while being written: a folder without its description or its list of files. (An
/// empty list is right for a program that only brings others along; it has no size either.)
pub fn broken_records(db: &Path) -> Vec<PathBuf> {
    fs::read_dir(db.join("local")).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| d.is_dir())
        .filter(|d| {
            let desc = fs::read_to_string(d.join("desc")).unwrap_or_default();
            desc.is_empty() || fs::metadata(d.join("files")).map_or(true, |m| m.len() == 0 && desc.contains("%SIZE%"))
        }).collect()
}

/// How much of a plan is really installed: (in, all of it).
pub fn applied(plan: &Plan, now: &HashMap<String, String>) -> (usize, usize) {
    (plan.changes.iter().filter(|c| now.get(&c.name) == c.new.as_ref()).count(), plan.changes.len())
}

pub fn boot() -> String {
    fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().into()
}

pub fn born(pid: u32) -> Option<String> {
    let s = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    s.rsplit_once(')')?.1.split_whitespace().nth(19).map(String::from)
}

impl Running {
    /// Going on: its program runs, or that one is gone but pacman still works (it is never stopped with it).
    pub fn alive(&self, db: &Path) -> bool {
        born(self.pid).is_some_and(|b| b == self.born) || (self.boot == boot() && db.join("db.lck").exists())
    }
}

/// pacman's lock from before the computer was switched on: whatever held it is gone (owner's decision, 1 Jan 2027). Any
/// other lock is left alone, always.
pub fn stale_lock(p: &Paths) -> Option<PathBuf> {
    let made = |f: &Path| fs::symlink_metadata(f).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok();
    let lock = p.db.join("db.lck");
    let on: u64 = fs::read_to_string("/proc/stat").ok()?.lines().find_map(|l| l.strip_prefix("btime "))?.trim().parse().ok()?;
    before_start(made(&lock)?, made(&p.run.join("started"))?, on).then_some(lock)
}

/// `mark` is made at every start (data/mesmerize-updater.conf), `on` is what the system says today about when that was.
/// Both, because the clock is set right some time after the start: forwards, and a lock made before that seems older than
/// `on`; backwards, and one made after that seems older than `mark`.
fn before_start(lock: Duration, mark: Duration, on: u64) -> bool {
    lock < mark && lock.as_secs() < on
}

pub fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(file).ok()?).ok()
}

/// Whole or not at all, also when the power goes.
pub fn write<T: Serialize>(file: &Path, what: &T) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    let new = file.with_extension("new");
    let mut f = fs::File::create(&new)?;
    f.write_all(&serde_json::to_vec_pretty(what)?)?;
    f.set_permissions(fs::Permissions::from_mode(0o644))?;
    f.sync_all()?;
    fs::rename(new, file)?;
    fs::File::open(file.parent().unwrap_or(Path::new("/")))?.sync_all()
}

/// Everything a reader needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub check: Option<Check>,
    pub last: Option<Outcome>,
    /// The latest one that went well.
    pub good: Option<i64>,
    pub working: Option<Progress>,
    /// An update was going on and its program is gone (power cut, crash): how much is in.
    pub cut: Option<(usize, usize)>,
    pub boot: String,
}

pub fn history(p: &Paths) -> Vec<Outcome> {
    let mut all: Vec<Outcome> = fs::read_to_string(p.state.join("history.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    all.reverse();
    all
}

pub fn status(p: &Paths) -> Status {
    let running: Option<Running> = read(&p.state.join("running.json"));
    let alive = running.as_ref().is_some_and(|r| r.alive(&p.db));
    let cut = running.filter(|_| !alive).map(|r| applied(&r.plan, &installed(&p.db)));
    Status {
        check: read(&p.state.join("check.json")),
        last: read(&p.state.join("result.json")),
        good: history(p).iter().find(|o| o.end == End::Done).map(|o| o.when),
        working: alive.then(|| read(&p.run.join("progress.json")).unwrap_or_default()),
        cut,
        boot: boot(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dead_or_reused_number_is_not_alive() {
        let me = std::process::id();
        let mut r = Running { when: 0, id: String::new(), pid: me, born: born(me).unwrap(), plan: Plan::default(), restart: false, boot: boot(), before: 0 };
        let no = Path::new("/nonexistent");
        assert!(r.alive(no));
        r.born = "1".into();
        assert!(!r.alive(no));
    }
    #[test]
    fn only_a_lock_from_before_the_start_is_stale() {
        let s = Duration::from_secs;
        assert!(before_start(s(1000), s(1006), 1003)); // the power was back at once
        assert!(!before_start(s(1010), s(1006), 1003));
        assert!(!before_start(s(1010), s(1006), 4603)); // the clock went an hour forwards since
        assert!(!before_start(s(700), s(4606), 699)); // or backwards
    }
    #[test]
    fn counts_what_is_in() {
        let c = |n: &str, old: Option<&str>, new: Option<&str>| Change { name: n.into(), repo: None, old: old.map(Into::into), new: new.map(Into::into) };
        let p = Plan { changes: vec![c("a", Some("1-1"), Some("2-1")), c("b", Some("1-1"), None), c("d", None, Some("1-1"))], ..Default::default() };
        let now = |l: &[(&str, &str)]| l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        assert_eq!(applied(&p, &now(&[("a", "1-1"), ("b", "1-1")])), (0, 3));
        assert_eq!(applied(&p, &now(&[("a", "2-1"), ("b", "1-1")])), (1, 3));
        assert_eq!(applied(&p, &now(&[("a", "2-1"), ("d", "1-1")])), (3, 3));
    }
}
