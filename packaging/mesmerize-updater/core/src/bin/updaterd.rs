// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! Root's half of Mesmerize Update. Started by its systemd units only.
//!
//!   updaterd check [--no-download]   look for updates, decide which kind they are, write it down. Changes nothing of the
//!                                    system: its unit may write to its own folder and pacman's download folder only.
//!   updaterd install FINGERPRINT     install exactly the set with that fingerprint
//!   updaterd finish                  at start, before the desktop: finish an installation that was cut off (the power
//!                                    went). Somebody asked for it already, and the programs a click needs may be the broken ones.
//!   updaterd decisions               (anyone) what was decided when, beside what pacman's log says happened next

use chrono::{DateTime, Local, Utc};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::{fs::MetadataExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use updater_core::{judge::{self, Kind, Reason}, news, pacman::{self, Plan, Question, command, question, talk}, state::*};

struct Here {
    p: Paths,
    conf: PathBuf,
    upgrade: PathBuf,
    log: PathBuf,
    news: String,
    /// Not the real system: a folder of a test.
    test: bool,
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut h = Here { p: Paths::default(), conf: "/usr/share/mesmerize-updater/pacman.conf".into(), upgrade: "/usr/lib/mesmerize/update-lib/system-upgrade".into(),
        log: "/var/log/pacman.log".into(), news: "https://archlinux.org/feeds/news/".into(), test: false };
    if args.first().is_some_and(|a| a == "--test") && args.len() > 1 {
        let t = PathBuf::from(&args[1]);
        h = Here { p: Paths { state: t.join("state"), run: t.join("run"), db: t.join("root/var/lib/pacman") }, conf: t.join("pacman.conf"), upgrade: t.join("upgrade"),
            log: t.join("root/pacman.log"), news: format!("file://{}/news.xml", t.display()), test: true };
        args.drain(..2);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["check"] => h.exclusive().and_then(|_l| h.check(true, true)),
        ["check", "--no-download"] => h.exclusive().and_then(|_l| h.check(false, true)),
        ["install", id] => h.exclusive().and_then(|_l| h.install(id, false)),
        ["finish"] => h.exclusive().and_then(|_l| h.finish()),
        ["decisions"] => { h.decisions(); Ok(()) }
        _ => { eprintln!("usage: updaterd check [--no-download] | install FINGERPRINT | finish | decisions"); std::process::exit(2) }
    };
    if let Err(e) = done { eprintln!("updaterd: {e}"); std::process::exit(1) }
}

fn now() -> i64 { Utc::now().timestamp() }

fn bad(e: &str) -> std::io::Error { std::io::Error::other(e.to_string()) }

/// A question with the lines that led to it: on its own it says nothing.
fn whole(lines: &[String], text: &str) -> String {
    let from = lines.len().saturating_sub(12);
    lines[from..].iter().map(String::as_str).chain([text]).collect::<Vec<_>>().join("\n")
}

fn free(path: &str) -> Option<(u64, bool)> {
    let c = std::ffi::CString::new(path).ok()?;
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statfs(c.as_ptr(), &mut s) } == 0).then(|| (s.f_bavail * s.f_bsize as u64 / 1048576, s.f_type as u64 == 0x9123_683E))
}

fn why(lines: &[String]) -> Problem {
    let has = |w: &[&str]| lines.iter().find(|l| w.iter().any(|w| l.to_lowercase().contains(w))).cloned();
    if has(&["unable to lock database"]).is_some() { return Problem::Busy }
    if has(&["no space left", "not enough free disk space"]).is_some() { return Problem::NoSpace }
    if let Some(l) = has(&["invalid or corrupted", "signature from", "is corrupted", "unrecognized archive", "invalid signature"]) { return Problem::Damaged(l) }
    if has(&["could not resolve host", "failed to connect", "couldn't connect", "network is unreachable", "connection timed out", "could not connect"]).is_some() { return Problem::Offline }
    if let Some(l) = has(&["failed retrieving file", "failed to synchronize", "failed to retrieve", "error: 404"]) { return Problem::Source(l) }
    Problem::Other(lines.iter().filter(|l| l.starts_with("error")).cloned().collect::<Vec<_>>().join("\n"))
}

impl Here {
    /// One check or one installation at a time. Only root can open this file, so nobody else can hold it.
    fn exclusive(&self) -> std::io::Result<fs::File> {
        use std::os::unix::fs::OpenOptionsExt;
        for d in [&self.p.state, &self.p.run] { fs::create_dir_all(d)? }
        let f = fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(self.p.run.join("lock"))?;
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } != 0 { return Err(std::io::Error::last_os_error()) }
        Ok(f)
    }

    fn pacman(&self, args: &[&str]) -> std::process::Command {
        let mut c = command("/usr/bin/pacman");
        c.arg("--config").arg(&self.conf).args(["--color", "never"]).args(args);
        c
    }

    /// Against the copy of pacman's lists, which only this program uses.
    fn copy(&self, args: &[&str]) -> std::process::Command {
        let mut c = self.pacman(args);
        c.arg("--dbpath").arg(self.p.state.join("db")).args(["--logfile", "/dev/null"]);
        c
    }

    fn free_copy(&self) {
        let _ = fs::remove_file(self.p.state.join("db/db.lck")); // ours alone, and `exclusive` says nobody uses it
    }

    /// An update whose program is gone: find out what is true and write it down.
    fn settle(&self) -> std::io::Result<()> {
        let f = self.p.state.join("running.json");
        let Some(r) = read::<Running>(&f) else { return Ok(()) };
        self.old_lock();
        if r.alive(&self.p.db) { return Err(bad("an update is still going on")) }
        let (inside, all) = applied(&r.plan, &installed(&self.p.db));
        let end = if inside == r.before && inside < all { End::Untouched } else { End::HalfWay };
        self.finished(&r, end, Some(Problem::Other("The computer or the program went off during the update.".into())), vec![], String::new())
    }

    fn old_lock(&self) {
        if let Some(l) = stale_lock(&self.p) {
            // (the check cannot, it may not write there; the installation does)
            if fs::remove_file(l).is_ok() { println!("pacman's lock was older than this start of the computer, so nothing held it: removed") }
        }
    }

    fn finished(&self, r: &Running, end: End, problem: Option<Problem>, new_settings: Vec<String>, log: String) -> std::io::Result<()> {
        let o = Outcome { when: now(), id: r.id.clone(), end, problem, restart: r.restart && end == End::Done, boot: boot(), changes: r.plan.changes.clone(), new_settings, log };
        write(&self.p.state.join("result.json"), &o)?;
        self.append("history.jsonl", &serde_json::to_string(&o)?)?;
        fs::remove_file(self.p.state.join("running.json"))
    }

    fn append(&self, name: &str, line: &str) -> std::io::Result<()> {
        writeln!(fs::OpenOptions::new().create(true).append(true).open(self.p.state.join(name))?, "{line}")
    }

    /// Three tries in a row, then a person has to look: a start of the computer must not hang on this for ever.
    fn finish(&self) -> std::io::Result<()> {
        let Some(r) = read::<Running>(&self.p.state.join("running.json")) else { return Ok(()) };
        if r.alive(&self.p.db) { return Ok(()) }
        let tries = self.p.state.join("finish-tries.json");
        let n: u32 = read(&tries).unwrap_or(0);
        if n >= 3 { return Err(bad("an update could not be finished three times; the boot menu has the copy from before it")) }
        write(&tries, &(n + 1))?;
        println!("An update was cut off. Finishing it, please leave the computer on.");
        self.settle()?;
        let ours = |d: &Path| d.file_name().and_then(|n| n.to_str()).is_some_and(|n| r.plan.changes.iter().any(|c| [&c.old, &c.new].into_iter().flatten().any(|v| n == format!("{}-{v}", c.name))));
        for d in broken_records(&self.p.db).into_iter().filter(|d| ours(d)) {
            let aside = self.p.state.join("broken");
            fs::create_dir_all(&aside)?;
            let to = aside.join(format!("{}-{}", now(), d.file_name().unwrap_or_default().to_string_lossy()));
            println!("half written record put aside: {}", d.display());
            fs::create_dir_all(&to)?;
            for f in fs::read_dir(&d)?.flatten() { fs::copy(f.path(), to.join(f.file_name()))?; }
            fs::remove_dir_all(&d)?;
        }
        // The lists from then, and no network: everything was fetched before the installation began.
        self.check(false, false)?;
        let c: Check = read(&self.p.state.join("check.json")).ok_or_else(|| bad("no check"))?;
        if c.kind != Kind::Nothing { self.install(&c.id, true)? }
        if read::<Outcome>(&self.p.state.join("result.json")).is_some_and(|o| o.end != End::Done) { return Err(bad("the update could not be finished")) }
        fs::remove_file(tries)?;
        if r.restart || c.restart { self.start_afresh() } else { Ok(()) }
    }

    /// What runs since this start was exchanged under it, and a login could fail. The one restart nobody clicks: before
    /// anyone can log in, after all went well (owner's decision, 1 Jan 2027). Once, since nothing is left to finish then.
    fn start_afresh(&self) -> std::io::Result<()> {
        println!("The update is finished. The computer starts once more.");
        if self.test { return fs::write(self.p.run.join("restarted"), "") }
        // (not by way of the login service: that may be one of those exchanged)
        let s = std::process::Command::new("systemctl").args(["--no-block", "--job-mode=replace-irreversibly", "start", "reboot.target"]).status()?;
        if s.success() { Ok(()) } else { Err(bad("the restart was refused")) }
    }

    fn check(&self, download: bool, refresh: bool) -> std::io::Result<()> {
        self.settle()?;
        let file = self.p.state.join("check.json");
        let before: Option<Check> = read(&file);
        let db = self.p.state.join("db");
        fs::create_dir_all(db.join("sync"))?;
        if fs::read_link(db.join("local")).ok() != Some(self.p.db.join("local")) {
            let _ = fs::remove_file(db.join("local"));
            std::os::unix::fs::symlink(self.p.db.join("local"), db.join("local"))?;
        }
        self.free_copy();
        let (quiet, limit) = (Duration::from_secs(600), Duration::from_secs(3600));
        let t = if refresh { talk(self.copy(&["-Sy"]), quiet, Duration::from_secs(300), |_, _| String::new())? } else { pacman::Talk { status: Some(0), lines: vec![] } };
        if t.status != Some(0) {
            let problem = Some(why(&t.lines));
            let c = match before {
                Some(b) => Check { when: now(), problem, ..b },
                None => Check { when: now(), problem, good: 0, id: String::new(), plan: Plan::default(), kind: Kind::Nothing, reasons: vec![], restart: false, way_back: true, downloaded: false, news_known: false, again: vec![], lost: vec![] },
            };
            return write(&file, &c);
        }
        // What an update that was cut off left: see Check::again.
        let have = installed(&self.p.db);
        let mut lost = vec![];
        let again: Vec<String> = match read::<Outcome>(&self.p.state.join("result.json")) {
            Some(o) if matches!(o.end, End::HalfWay | End::BootTrouble) => o.changes.iter().filter(|c| c.new.is_some()).filter(|c| match have.get(&c.name) {
                    Some(v) => c.new.as_ref() == Some(v),
                    None => c.old.is_some() && { lost.push(c.name.clone()); true }, // it was here before: cut off while it was exchanged
                }).filter_map(|c| c.repo.as_ref().map(|r| format!("{r}/{}", c.name))).collect(),
            _ => vec![],
        };
        let mut args = vec!["-Su"];
        args.extend(again.iter().map(String::as_str));
        let (mut plan, mut replaces, mut reasons) = (None, vec![], vec![]);
        let t = talk(self.copy(&args), Duration::from_secs(5), limit, |lines, text| match question(text, lines.last().map_or("", |l| l)) {
            Question::Replace { old, new } => { replaces.push((old, new)); "y".into() }
            Question::Conflict { .. } => "y".into(), // what goes stands in the list, and is judged from there
            Question::Proceed => { plan = pacman::table(lines); if plan.is_none() { reasons.push(Reason::Question(lines.join("\n"))) } "n".into() }
            Question::Key(k) => { reasons.push(Reason::Key(k)); String::new() }
            Question::DeleteDamaged => "n".into(),
            Question::Unknown(_) => { reasons.push(Reason::Question(whole(lines, text))); String::new() }
        })?;
        let nothing = t.lines.iter().any(|l| l.trim() == "there is nothing to do");
        let mut problem = None;
        let mut plan = plan.unwrap_or_default();
        plan.replaces = replaces;
        if plan.changes.is_empty() && !nothing && reasons.is_empty() {
            match judge::blocked(&t.lines) { Some(r) => reasons.push(r), None => problem = Some(why(&t.lines)) }
        }
        let facts = |n: &str| have.get(n).and_then(|v| local(&self.p.db, n, v));
        let known: HashSet<String> = {
            let out = self.copy(&["-Slq"]).stdin(Stdio::null()).stderr(Stdio::null()).output()?;
            String::from_utf8_lossy(&out.stdout).lines().map(String::from).collect()
        };
        let feed = (!plan.changes.is_empty()).then(|| self.feed()).flatten();
        let news_known = feed.is_some() || plan.changes.is_empty();
        if let Some(f) = feed {
            let read_before: Vec<String> = read(&self.p.state.join("news-done.json")).unwrap_or_default();
            reasons.extend(news::relevant(news::read(&f), Utc::now(), self.last_update(), &read_before, |n| have.contains_key(n), |n| known.contains(n),
                |n| plan.changes.iter().any(|c| c.name == n)).into_iter().map(Reason::News));
        }
        let (mut kind, mut reasons, restart) = judge::judge(&plan, facts, reasons);
        if let Some(s) = self.space(&plan, plan.changes.iter().any(|c| facts(&c.name).is_some_and(|l| l.kernel))) { reasons.push(s); kind = Kind::Ask }
        let mut c = Check { when: now(), good: now(), id: plan.id(), kind, reasons, restart, way_back: self.way_back(), downloaded: false, news_known, again: again.clone(), lost, problem, plan };
        // Show what was found before the download, which can take long.
        write(&file, &c)?;
        if c.kind != Kind::Nothing && c.reasons.iter().all(Reason::can_go_on) {
            if download && !self.metered() {
                args[0] = "-Suw";
                let same = c.plan.clone();
                self.free_copy();
                let mut found = vec![];
                let t = talk(self.copy(&args), quiet, limit, |lines, text| match question(text, lines.last().map_or("", |l| l)) {
                    Question::Replace { old, new } if same.replaces.contains(&(old.clone(), new.clone())) => "y".into(),
                    Question::Conflict { remove } if same.removed().any(|c| c.name == remove) => "y".into(),
                    Question::Proceed | Question::DeleteDamaged => "y".into(),
                    Question::Key(k) => { found.push(Reason::Key(k)); String::new() }
                    _ => { found.push(Reason::Question(whole(lines, text))); String::new() }
                })?;
                c.downloaded = t.status == Some(0);
                if !found.is_empty() { c.kind = Kind::Ask; c.reasons.extend(found) } else if !c.downloaded { eprintln!("not downloaded: {:?}", why(&t.lines)) }
                for l in t.lines.iter().filter(|l| l.starts_with("error")) { eprintln!("{l}") }
            }
            write(&file, &c)?;
        }
        if before.as_ref().is_none_or(|b| (&b.id, b.kind, &b.reasons) != (&c.id, c.kind, &c.reasons)) {
            let names: Vec<&str> = c.plan.changes.iter().map(|c| c.name.as_str()).collect();
            self.append("decisions.jsonl", &serde_json::json!({ "when": c.when, "id": c.id, "kind": c.kind, "restart": c.restart, "reasons": c.reasons, "programs": names }).to_string())?;
        }
        println!("{:?}: {} programs, {} reasons", c.kind, c.plan.changes.len(), c.reasons.len());
        Ok(())
    }

    /// The news, fetched by a user that may do nothing.
    fn feed(&self) -> Option<String> {
        let mut c = command("/usr/bin/curl");
        c.args(["-sfL", "--max-time", "15", "--max-filesize", "4000000", &self.news]).stdin(Stdio::null()).stderr(Stdio::null());
        if !self.test { c.uid(65534).gid(65534).args(["--proto", "=https"]); }
        let out = c.output().ok()?;
        (out.status.success() && !out.stdout.is_empty()).then(|| String::from_utf8_lossy(&out.stdout).into())
    }

    fn last_update(&self) -> i64 {
        let log = fs::read(&self.log).unwrap_or_default();
        let log = String::from_utf8_lossy(&log);
        log.lines().rev().find(|l| l.contains("[PACMAN] starting full system upgrade")).and_then(stamp).unwrap_or(0)
    }

    fn way_back(&self) -> bool {
        self.test || free("/").is_some_and(|f| f.1) && Path::new("/etc/snapper/configs/root").exists() && Path::new("/usr/bin/snapper").exists() && Path::new("/.snapshots").is_dir()
    }

    fn space(&self, p: &Plan, kernel: bool) -> Option<Reason> {
        // An old version stays in the snapshot, so all of the new one is extra; 1 GiB stays free for everything else.
        let need = (p.download + p.installed) as u64 + 1024;
        let have = free("/").map_or(u64::MAX, |f| f.0);
        if !p.changes.is_empty() && have < need { return Some(Reason::Space { need, have, place: "/".into() }) }
        let boot = ["/boot", "/efi"].into_iter().filter(|d| fs::metadata(d).is_ok_and(|m| fs::metadata("/").is_ok_and(|r| r.dev() != m.dev()))).filter_map(|d| Some((d, free(d)?.0))).next();
        boot.filter(|(_, f)| kernel && *f < 200).map(|(d, have)| Reason::Space { need: 200, have, place: d.into() })
    }

    fn metered(&self) -> bool {
        let out = command("/usr/bin/busctl").args(["--system", "get-property", "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager", "Metered"])
            .stdin(Stdio::null()).stderr(Stdio::null()).output();
        !self.test && out.is_ok_and(|o| matches!(String::from_utf8_lossy(&o.stdout).trim(), "u 1" | "u 3"))
    }

    fn install(&self, id: &str, finishing: bool) -> std::io::Result<()> {
        self.settle()?;
        let c: Check = read(&self.p.state.join("check.json")).ok_or_else(|| bad("nothing was checked yet"))?;
        if c.id != id || c.kind == Kind::Nothing || !c.reasons.iter().all(Reason::can_go_on) { return Err(bad("this is not the set that was checked")) }
        // Shutting down waits for us (the unit has the time for it); nothing else ends an update.
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] { unsafe { libc::signal(s, libc::SIG_IGN); } }
        let me = std::process::id();
        let r = Running { when: now(), id: id.into(), pid: me, born: born(me).unwrap_or_default(), before: applied(&c.plan, &installed(&self.p.db)).0, plan: c.plan.clone(), restart: c.restart, boot: boot() };
        let progress = Meter::new(self.p.run.join("progress.json"), c.plan.changes.len());
        // Who chose what is part of pacman's record; kept here in case that one is lost.
        let chosen = self.p.state.join("chosen.json");
        if c.lost.is_empty() {
            let have = installed(&self.p.db);
            let all: Vec<String> = c.plan.changes.iter().filter(|x| have.get(&x.name).and_then(|v| local(&self.p.db, &x.name, v)).is_some_and(|l| l.chosen)).map(|x| x.name.clone()).collect();
            write(&chosen, &all)?;
        }
        write(&self.p.state.join("running.json"), &r)?;
        let (end, problem, settings, log) = self.work(&c, progress, finishing).unwrap_or_else(|e| (End::Untouched, Some(Problem::Other(e.to_string())), vec![], String::new()));
        self.finished(&r, end, problem, settings, log)?;
        let _ = fs::remove_file(self.p.run.join("progress.json"));
        if end == End::Done {
            let all: Vec<String> = read(&chosen).unwrap_or_default();
            let helpers: Vec<&str> = c.lost.iter().filter(|n| !all.contains(n)).map(String::as_str).collect();
            if !helpers.is_empty() { let _ = self.pacman(&["-D", "--asdeps"]).args(helpers).stdin(Stdio::null()).stdout(Stdio::null()).status(); }
            let news: Vec<String> = c.reasons.iter().filter_map(|r| if let Reason::News(n) = r { Some(n.link.clone()) } else { None }).collect();
            if !news.is_empty() {
                let f = self.p.state.join("news-done.json");
                let mut all: Vec<String> = read(&f).unwrap_or_default();
                all.extend(news);
                write(&f, &all)?;
            }
            if !self.test { let _ = command("/usr/bin/paccache").args(["-rk3"]).stdin(Stdio::null()).stdout(Stdio::null()).status(); }
        }
        println!("{end:?}");
        self.check(false, !finishing)
    }

    fn work(&self, c: &Check, mut meter: Meter, finishing: bool) -> std::io::Result<(End, Option<Problem>, Vec<String>, String)> {
        self.old_lock();
        if self.p.db.join("db.lck").exists() { return Ok((End::Untouched, Some(Problem::Busy), vec![], String::new())) }
        // The lists that were checked become pacman's lists, so that it decides the same again and needs no network.
        let (from, to, keep) = (self.p.state.join("db/sync"), self.p.db.join("sync"), self.p.state.join("lists-before"));
        let _ = fs::remove_dir_all(&keep);
        fs::create_dir_all(&keep)?;
        fs::create_dir_all(&to)?;
        let put = |from: &Path, to: &Path| -> std::io::Result<()> {
            let new = to.with_extension("new");
            fs::copy(from, &new)?;
            fs::File::open(&new)?.set_modified(fs::metadata(from)?.modified()?)?; // pacman compares it with the server's
            fs::rename(new, to)
        };
        let names: Vec<_> = fs::read_dir(&from)?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| e.file_name()).collect();
        for n in &names {
            if to.join(n).exists() { put(&to.join(n), &keep.join(n))? }
            put(&from.join(n), &to.join(n))?;
        }
        let events = self.p.run.join("events");
        let _ = fs::remove_file(&events);
        fs::write(&events, "")?;
        let log = self.p.state.join("log");
        fs::create_dir_all(&log)?;
        for old in fs::read_dir(&log)?.flatten() {
            if old.metadata().is_ok_and(|m| m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 90 * 86400))) { let _ = fs::remove_file(old.path()); }
        }
        let log = log.join(format!("{}.log", Local::now().format("%Y%m%d-%H%M%S")));
        let out = fs::File::create(&log)?;
        let mut cmd = if self.test || finishing { // at start nobody can switch it off by mistake, and fewer programs are needed
             command(self.upgrade.to_str().unwrap_or("")) } else {
            let mut i = command("/usr/bin/systemd-inhibit");
            i.args(["--what=shutdown:sleep", "--who=Mesmerize Update", "--why=Updates are being installed", "--mode=block"]).arg(&self.upgrade);
            i
        };
        cmd.arg("--events").arg(&events);
        if c.way_back && !finishing { cmd.arg("--need-snapshot"); }
        cmd.args(["-Su", "--color", "never", "--config"]).arg(&self.conf).args(&c.again);
        if !c.lost.is_empty() { cmd.args(["--overwrite", "*"]); }
        cmd.stdin(Stdio::piped()).stdout(out.try_clone()?).stderr(out);
        let mut child = cmd.spawn()?;
        let mut input = child.stdin.take();
        let (mut lines, mut at, mut partial, mut began, mut stop) = (Vec::<String>::new(), 0u64, String::new(), false, None);
        loop {
            let ended = child.try_wait()?;
            // the file is read after that look, so the last words are never missed
            use std::io::{Read, Seek, SeekFrom};
            let mut f = fs::File::open(&events)?;
            f.seek(SeekFrom::Start(at))?;
            let mut new = vec![];
            at += f.read_to_end(&mut new)? as u64;
            partial += &String::from_utf8_lossy(&new);
            while let Some(i) = partial.find('\n') {
                let l: String = partial.drain(..=i).collect();
                let Ok(e) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
                let text = e["text"].as_str().unwrap_or("").to_string();
                if e["event"] == "line" {
                    began |= text.starts_with(":: Processing package changes") || text.starts_with(":: Running pre-transaction hooks");
                    meter.line(&text);
                    lines.push(text);
                } else if !began && e["event"] == "waits" {
                    let answer = match question(&text, lines.last().map_or("", |l| l)) {
                        Question::Replace { old, new } if c.plan.replaces.contains(&(old.clone(), new.clone())) => "y",
                        Question::Conflict { remove } if c.plan.removed().any(|x| x.name == remove) => "y",
                        Question::Proceed => if pacman::table(&lines).is_some_and(|p| p.same(&c.plan)) { "y" } else { stop = Some(Problem::Changed); "n" },
                        Question::DeleteDamaged => "y", // pacman fetches it again the next time, and stops now by itself
                        Question::Key(k) => { stop = Some(Problem::Other(k)); "" }
                        q if pacman::asks(&text) => { stop = Some(Problem::Other(format!("{q:?}"))); "" }
                        _ => continue, // an unfinished line that is no question: the end of the download, a slow hook
                    };
                    match &mut input {
                        Some(i) if !answer.is_empty() => { let _ = writeln!(i, "{answer}"); }
                        _ => input = None,
                    }
                }
            }
            if let Some(s) = ended {
                let (inside, all) = applied(&c.plan, &installed(&self.p.db));
                let settings = lines.iter().filter_map(|l| l.split(" installed as ").nth(1)).map(|l| l.trim().to_string()).filter(|l| l.ends_with(".pacnew")).collect();
                let log = log.display().to_string();
                let _ = fs::write(self.p.state.join("log/last-lines.txt"), lines.join("\n"));
                // A step before the first change may refuse (the copy of the boot partition does, when it fails).
                let began = lines.iter().any(|l| l.starts_with(":: Processing package changes"));
                return Ok(match (inside == all && began, began) {
                    (true, _) if s.success() => (End::Done, None, settings, log),
                    (true, _) => (End::BootTrouble, Some(why(&lines)), settings, log),
                    (false, true) => (End::HalfWay, Some(why(&lines)), settings, log),
                    (false, false) => {
                        for n in &names { // nothing was installed: the old lists again, so a later "pacman -S" is no partial upgrade
                            if keep.join(n).exists() { put(&keep.join(n), &to.join(n))? } else { fs::remove_file(to.join(n))? }
                        }
                        (End::Untouched, Some(stop.unwrap_or_else(|| if s.code() == Some(3) { Problem::NoCopy } else { why(&lines) })), settings, log)
                    }
                });
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn decisions(&self) {
        let log = fs::read(&self.log).unwrap_or_default();
        let log = String::from_utf8_lossy(&log);
        let mut done: Vec<(i64, usize)> = vec![];
        for l in log.lines() {
            if l.contains("[ALPM] transaction started") { done.push((stamp(l).unwrap_or(0), 0)) }
            if ["[ALPM] upgraded ", "[ALPM] installed ", "[ALPM] removed "].iter().any(|w| l.contains(w)) { if let Some(d) = done.last_mut() { d.1 += 1 } }
        }
        for l in fs::read_to_string(self.p.state.join("decisions.jsonl")).unwrap_or_default().lines() {
            let Ok(d) = serde_json::from_str::<serde_json::Value>(l) else { continue };
            let when = d["when"].as_i64().unwrap_or(0);
            let t = |s: i64| DateTime::from_timestamp(s, 0).map(|t| t.with_timezone(&Local).format("%d %b %H:%M").to_string()).unwrap_or_default();
            let next = done.iter().find(|x| x.0 >= when).map_or("nothing installed since".into(), |x| format!("next change {}: {} programs", t(x.0), x.1));
            let kind = match d["kind"].as_str() { Some("Routine") => "would install itself", Some("Restart") => "asks for a click, restart after", Some("Ask") => "needs a person", _ => "nothing to do" };
            println!("{}  {} programs: {kind}. ({next})", t(when), d["programs"].as_array().map_or(0, Vec::len));
            for r in d["reasons"].as_array().into_iter().flatten() { println!("    because: {r}") }
        }
    }
}

fn stamp(line: &str) -> Option<i64> {
    DateTime::parse_from_str(line.strip_prefix('[')?.split_once(']')?.0, "%Y-%m-%dT%H:%M:%S%z").ok().map(|t| t.timestamp())
}

/// How far it is, never backwards. The parts take about this share of the time when the download was done before.
struct Meter { file: PathBuf, all: usize, done: usize, part: u8, at: u32, wrote: Instant }

impl Meter {
    fn new(file: PathBuf, all: usize) -> Self {
        let m = Self { file, all: all.max(1), done: 0, part: 0, at: 10, wrote: Instant::now() };
        m.put();
        m
    }
    fn put(&self) { let _ = write_quick(&self.file, &Progress { at: self.at }); }
    fn line(&mut self, l: &str) {
        for (i, w) in [":: Retrieving packages", "checking keyring", ":: Processing package changes", ":: Running post-transaction hooks"].iter().enumerate() {
            if l.contains(w) { self.part = i as u8 + 1; self.done = 0 }
        }
        let count = || { let (a, b) = l.strip_prefix('(')?.split_once(')')?.0.split_once('/')?; Some(a.trim().parse::<f32>().ok()? / b.trim().parse::<f32>().ok()?.max(1.0)) };
        let share = match self.part {
            1 if l.ends_with("downloading...") => { self.done += 1; self.done as f32 / self.all as f32 }
            3 if ["upgrading ", "installing ", "reinstalling ", "downgrading ", "removing "].iter().any(|w| l.starts_with(w)) => { self.done += 1; self.done as f32 / self.all as f32 }
            4 => count().unwrap_or(0.0),
            _ => 0.0,
        };
        let (from, to) = [(10, 50), (50, 250), (250, 300), (300, 800), (800, 990)][self.part as usize];
        let at = from + ((to - from) as f32 * share.min(1.0)) as u32;
        if at > self.at { self.at = at; if self.wrote.elapsed().as_millis() > 200 || share >= 1.0 { self.wrote = Instant::now(); self.put() } }
    }
}

fn write_quick(file: &Path, p: &Progress) -> std::io::Result<()> {
    let new = file.with_extension("new");
    fs::write(&new, serde_json::to_vec(p)?)?;
    fs::rename(new, file)
}

