// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! Talking to pacman. pacman itself is asked what it would do (everything up to its last question), so the answer
//! is always that of the pacman that will do the work. No libalpm here: a program linked to it stops starting when pacman
//! gets a new library version, and the updater is the one program that must survive that.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// One line of pacman's list. No new version: it is removed. No old version: it is new here.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Change {
    pub name: String,
    pub repo: Option<String>,
    pub old: Option<String>,
    pub new: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub changes: Vec<Change>,
    /// (what goes, what comes in its place as repo/name)
    pub replaces: Vec<(String, String)>,
    /// MiB
    pub download: f64,
    pub installed: f64,
}

impl Plan {
    /// The fingerprint of exactly this set. It is what the window hands back to say "install that".
    pub fn id(&self) -> String {
        let mut all: Vec<String> = self.changes.iter().map(|c| format!("{c:?}")).collect();
        all.sort();
        Sha256::digest(all.join("\n").as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
    }
    pub fn same(&self, other: &Plan) -> bool {
        self.id() == other.id()
    }
    pub fn removed(&self) -> impl Iterator<Item = &Change> {
        self.changes.iter().filter(|c| c.new.is_none())
    }
    pub fn replacement_of(&self, name: &str) -> Option<&str> {
        self.replaces.iter().find(|(old, _)| old == name).map(|(_, new)| new.as_str())
    }
}

/// A question pacman can ask. Everything it may say that is not in this list is `Unknown`, and then nothing is changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    Replace { old: String, new: String },
    Conflict { remove: String },
    Proceed,
    DeleteDamaged,
    Key(String),
    Unknown(String),
}

/// `text` is what stands on the line pacman waits behind, `before` the line above it.
pub fn question(text: &str, before: &str) -> Question {
    let t = text.trim().trim_start_matches(":: ").trim();
    let body = t.trim_end_matches("[Y/n]").trim_end_matches("[y/N]").trim();
    let unknown = || Question::Unknown(if body.len() < 12 { format!("{} {body}", before.trim()) } else { body.to_string() });
    if body == "Proceed with installation?" || body == "Proceed with download?" {
        return Question::Proceed;
    }
    if let Some((old, new)) = body.strip_prefix("Replace ").and_then(|r| r.strip_suffix('?')).and_then(|r| r.split_once(" with ")) {
        if name_ok(old) && new.split_once('/').is_some_and(|(r, n)| name_ok(r) && name_ok(n)) {
            return Question::Replace { old: old.into(), new: new.into() };
        }
    }
    if body.contains(" are in conflict") {
        if let Some(name) = body.rsplit_once(" Remove ").and_then(|(_, r)| r.strip_suffix('?')) {
            if name_ok(name) {
                return Question::Conflict { remove: name.into() };
            }
        }
    }
    if body == "Do you want to delete it?" {
        return Question::DeleteDamaged;
    }
    if body.starts_with("Import PGP key") {
        return Question::Key(body.to_string());
    }
    unknown()
}

pub fn name_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "@._+-".contains(c))
}

/// Does pacman wait behind this unfinished line?
pub fn asks(tail: &str) -> bool {
    let t = tail.trim_end();
    t.ends_with("[Y/n]") || t.ends_with("[y/N]") || (t.starts_with("Enter a ") && t.ends_with(':'))
}

/// pacman's table (VerbosePkgLists), read by the places of its headings: an empty cell must stay empty.
pub fn table(lines: &[String]) -> Option<Plan> {
    let at = lines.iter().rposition(|l| l.starts_with("Package (") && l.contains("Net Change"))?;
    let head: Vec<char> = lines[at].chars().collect();
    let head: String = head.iter().collect();
    let place = |h: &str| head.find(h);
    let (old, new, net) = (place("Old Version"), place("New Version"), place("Net Change")?);
    let cut = |line: &[char], from: usize, to: usize| -> String {
        line.iter().skip(from).take(to.saturating_sub(from)).collect::<String>().trim().to_string()
    };
    let first = old.or(new).unwrap_or(net);
    let mut plan = Plan::default();
    let mut body = false;
    for l in &lines[at + 1..] {
        if l.trim().is_empty() {
            if body { break } else { continue }
        }
        body = true;
        let c: Vec<char> = l.chars().collect();
        let full = cut(&c, 0, first);
        let (repo, name) = match full.split_once('/') {
            Some((r, n)) => (Some(r.to_string()), n.to_string()),
            None => (None, full),
        };
        if !name_ok(&name) || repo.as_deref().is_some_and(|r| !name_ok(r)) { return None }
        let some = |s: String| (!s.is_empty()).then_some(s);
        plan.changes.push(Change {
            name, repo,
            old: old.and_then(|o| some(cut(&c, o, new.unwrap_or(net)))),
            new: new.and_then(|n| some(cut(&c, n, net))),
        });
    }
    let said: usize = head.split(['(', ')']).nth(1)?.parse().ok()?;
    if said != plan.changes.len() || plan.changes.iter().any(|c| c.old.is_none() && c.new.is_none()) {
        return None; // not read completely: never act on a list that is only partly understood
    }
    for l in &lines[at..] {
        let size = |h: &str| l.strip_prefix(h).map(|v| v.trim().trim_end_matches(" MiB").parse().unwrap_or(f64::MAX));
        if let Some(v) = size("Total Download Size:") { plan.download = v }
        if let Some(v) = size("Total Installed Size:") { plan.installed = v }
    }
    Some(plan)
}

/// What came out of one conversation.
#[derive(Debug, Default)]
pub struct Talk {
    pub lines: Vec<String>,
    pub status: Option<i32>,
}

pub fn command(program: &str) -> Command {
    let mut c = Command::new(program);
    c.env_clear().env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/bin").env("LC_ALL", "C.UTF-8").env("HOME", "/root");
    // tests/scenarios.py runs under fakeroot, which lives in these; root's own units never have them
    for k in ["FAKEROOTKEY", "LD_PRELOAD", "LD_LIBRARY_PATH"] {
        if let (Some(v), true) = (std::env::var_os(k), std::env::var_os("FAKEROOTKEY").is_some()) { c.env(k, v); }
    }
    c
}

/// Run a command and answer every question with what `answer` says ("" ends the conversation: pacman takes that as no).
/// A line that stays unfinished for `quiet` counts as a question too, in a form nobody foresaw.
pub fn talk(mut c: Command, quiet: Duration, limit: Duration, mut answer: impl FnMut(&[String], &str) -> String) -> std::io::Result<Talk> {
    let (mut out, w) = std::io::pipe()?;
    c.stdin(Stdio::piped()).stderr(w.try_clone()?).stdout(w);
    let mut child = c.spawn()?;
    drop(c); // it holds the writing ends
    let mut input = child.stdin.take();
    let (send, get) = mpsc::channel();
    std::thread::spawn(move || {
        let mut b = [0u8; 65536];
        while let Ok(n) = out.read(&mut b) {
            if n == 0 || send.send(b[..n].to_vec()).is_err() { break }
        }
    });
    let (mut talk, mut tail, begin, mut last) = (Talk::default(), Vec::new(), Instant::now(), Instant::now());
    let mut asked = false;
    loop {
        match get.recv_timeout(Duration::from_millis(50)) {
            Ok(d) => {
                last = Instant::now();
                asked = false;
                tail.extend(d);
                while let Some(i) = tail.iter().position(|b| *b == b'\n') {
                    let l: Vec<u8> = tail.drain(..=i).collect();
                    talk.lines.push(String::from_utf8_lossy(&l).trim_end().to_string());
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        let text = String::from_utf8_lossy(&tail).to_string();
        if !asked && !text.trim().is_empty() && (asks(&text) || last.elapsed() > quiet) {
            asked = true;
            let a = answer(&talk.lines, &text);
            if a.is_empty() {
                input = None;
            } else if let Some(i) = &mut input {
                let _ = i.write_all(format!("{a}\n").as_bytes());
            }
        }
        if begin.elapsed() > limit {
            unsafe { libc::kill(child.id() as i32, libc::SIGINT) };
            std::thread::sleep(Duration::from_secs(2));
            let _ = child.kill();
            break;
        }
        // A grandchild may keep the pipe open; the end of the command is what counts.
        if last.elapsed() > Duration::from_millis(500) && child.try_wait()?.is_some() { break }
    }
    if !tail.is_empty() { talk.lines.push(String::from_utf8_lossy(&tail).trim_end().to_string()) }
    talk.status = child.wait()?.code();
    Ok(talk)
}

#[cfg(test)]
mod tests {
    use super::*;
    const REAL: &str = ":: foo-2-1 and bar-1-1 are in conflict. Remove bar? [y/N] \n\nPackage (4)  Old Version  New Version  Net Change  Download Size\n\nbar          1-1                         0.00 MiB               \ncore/foo     1-1          2-1            0.00 MiB       0.00 MiB\ncore/new                  1-1            0.00 MiB       0.00 MiB\nold          1-1                         0.00 MiB               \n\nTotal Download Size:   12.50 MiB\nTotal Installed Size:  0.01 MiB\nNet Upgrade Size:      0.00 MiB\n";
    fn lines(s: &str) -> Vec<String> { s.lines().map(String::from).collect() }

    #[test]
    fn reads_the_real_table() {
        let p = table(&lines(REAL)).unwrap();
        assert_eq!(p.changes.len(), 4);
        assert_eq!(p.changes[0], Change { name: "bar".into(), repo: None, old: Some("1-1".into()), new: None });
        assert_eq!(p.changes[2], Change { name: "new".into(), repo: Some("core".into()), old: None, new: Some("1-1".into()) });
        assert_eq!(p.removed().count(), 2);
        assert_eq!(p.download, 12.5);
    }
    #[test]
    fn a_table_that_does_not_add_up_is_refused() {
        assert!(table(&lines(&REAL.replace("Package (4)", "Package (5)"))).is_none());
        assert!(table(&lines(&REAL.replace("core/foo ", "co re/foo"))).is_none());
        assert!(table(&[]).is_none());
    }
    #[test]
    fn knows_the_questions() {
        let q = |t| question(t, "above");
        assert_eq!(q(":: Replace old with core/new? [Y/n] "), Question::Replace { old: "old".into(), new: "core/new".into() });
        assert_eq!(q(":: foo-2-1 and bar-1-1 are in conflict. Remove bar? [y/N] "), Question::Conflict { remove: "bar".into() });
        assert_eq!(q(":: foo-2-1 and bar-1-1 are in conflict (virt). Remove bar? [y/N] "), Question::Conflict { remove: "bar".into() });
        assert_eq!(q(":: Proceed with installation? [Y/n] "), Question::Proceed);
        assert!(matches!(q(":: Import PGP key AB12, \"X <x@y>\"? [Y/n] "), Question::Key(_)));
        assert!(matches!(q("Enter a number (default=1): "), Question::Unknown(_)));
        assert!(matches!(q(":: Do you want to skip the above package for this upgrade? [y/N] "), Question::Unknown(_)));
        assert!(matches!(q(":: Replace everything? [Y/n] "), Question::Unknown(_)));
    }
    #[test]
    fn answers_and_stops() {
        let sh = |s: &str| { let mut c = command("/bin/sh"); c.args(["-c", s]); c };
        let t = talk(sh("printf ':: Proceed with installation? [Y/n] '; read a; echo got $a"), Duration::from_secs(2), Duration::from_secs(9), |_, _| "n".into()).unwrap();
        assert!(t.lines[0].ends_with("got n"));
        let mut seen = String::new();
        let t = talk(sh("printf 'Something nobody foresaw > '; read a || echo ended; exit 3"), Duration::from_millis(300), Duration::from_secs(9), |_, q| { seen = q.into(); String::new() }).unwrap();
        assert!(seen.contains("nobody foresaw") && t.status == Some(3) && t.lines[0].ends_with("ended"));
    }
    #[test]
    fn the_fingerprint_is_about_the_set() {
        let p = table(&lines(REAL)).unwrap();
        let mut q = p.clone();
        q.changes.reverse();
        assert!(p.same(&q));
        q.changes[0].old = Some("9".into());
        assert!(!p.same(&q));
    }
}
