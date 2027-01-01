// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! One plain sentence and at most two buttons for every state. All words of the main page are here, so that a test can
//! read all of them: none may need technical knowledge.

use crate::judge::{Kind, Reason};
use crate::pacman::Plan;
use crate::state::{Check, End, Problem, Status};
use chrono::{DateTime, Datelike, Local, TimeZone};

/// Updates that only the person's own session can see.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Extras {
    /// Flatpak: (name, new version)
    pub apps: Vec<(String, String)>,
    /// AUR: (name, old, new)
    pub others: Vec<(String, String, String)>,
}

/// What the extra part is doing, in this session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExtraRun {
    #[default]
    No,
    Working,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Check,
    Install { id: String, other: bool },
    Apps,
    Others,
    OthersLater,
    Restart,
    Later,
    Read(String),
    Details,
}

/// States differ by shape, not only by colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Good,
    Ready,
    Question,
    Working,
    Trouble,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub mark: Mark,
    pub say: String,
    pub more: String,
    /// The first is the main one.
    pub buttons: Vec<(String, Act)>,
    /// 0 to 1; Some(None) moves without saying how far.
    pub bar: Option<Option<f32>>,
}

/// What the person did in this window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// An update ended while the window was open.
    pub ended: bool,
    pub later: bool,
    pub others_later: bool,
    pub checking: bool,
}

pub fn day(when: i64, now: DateTime<Local>) -> String {
    let Some(t) = Local.timestamp_opt(when, 0).single() else { return String::new() };
    let days = now.num_days_from_ce() - t.num_days_from_ce();
    let time = t.format("%H:%M");
    match days {
        0 => format!("today at {time}"),
        1 => format!("yesterday at {time}"),
        2..=6 => format!("on {} at {time}", t.format("%A")),
        _ => format!("on {}", t.format("%-d %B %Y")),
    }
}

pub fn problem(p: &Problem) -> &'static str {
    match p {
        Problem::Offline => "Couldn't reach the internet.",
        Problem::Busy => "Another program is installing something. Try again when it is done.",
        Problem::Source(_) => "The place updates come from has a problem right now. It usually works again after a few hours.",
        Problem::NoSpace => "There isn't enough free space.",
        Problem::Damaged(_) => "A download was damaged, so it was not used.",
        Problem::NoCopy => "The copy to go back to could not be made, so nothing was installed.",
        Problem::Changed => "The updates changed in the meantime. Please look again.",
        Problem::Other(_) => "Something unexpected happened. Details shows what.",
    }
}

fn list(names: &[String]) -> String {
    match names {
        [] => "a program".into(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

fn gigabytes(mib: u64) -> String {
    let g = mib as f64 * 1.048576 / 1000.0;
    if g < 1.0 { format!("{} MB", (g * 1000.0).round()) } else { format!("{g:.1} GB") }
}

fn ready(n: usize) -> String {
    if n == 1 { "1 update is ready.".into() } else { format!("{n} updates are ready.") }
}

fn b(label: &str, act: Act) -> (String, Act) {
    (label.into(), act)
}

/// The one question of a set that needs a person. What cannot be answered with yes comes first.
fn ask(c: &Check) -> Screen {
    let r = c.reasons.iter().min_by_key(|r| (r.can_go_on(), matches!(r, Reason::Other(_)))).cloned().unwrap_or(Reason::Question(String::new()));
    let other = c.reasons.iter().any(|r| matches!(r, Reason::Other(_)));
    let go = Act::Install { id: c.id.clone(), other };
    let more_questions = c.reasons.iter().filter(|x| **x != r && x.can_go_on()).count();
    let (say, mut more, buttons) = match &r {
        Reason::News(n) => (
            if n.about.is_empty() { "The makers of this system ask you to read something before you update.".to_string() } else { format!("{} needs something done by hand before you update.", list(&n.about)) },
            format!("They wrote: “{}”", n.title),
            vec![b("Read it", Act::Read(n.link.clone())), b("I did it, update now", go)]),
        Reason::Removes(l) => {
            let names: Vec<String> = l.iter().map(|x| x.0.clone()).collect();
            match l.as_slice() {
                [(a, Some(by))] => (format!("Updating replaces {a} with {by}."), "You installed the old one yourself, so you decide.".into(),
                    vec![b("Replace and update", go), b("Not now", Act::Later)]),
                _ => (format!("Updating removes {}.", list(&names)), "It can't stay beside the new versions.".into(),
                    vec![b("Remove and update", go), b("Not now", Act::Later)]),
            }
        }
        Reason::Other(l) => {
            let n: Vec<String> = l.iter().map(|x| x.1.clone()).collect();
            (format!("{} {} from someone other than the makers of this system.", list(&n), if n.len() == 1 { "comes" } else { "come" }),
             format!("The source is called “{}”. You will be asked for your password.", l[0].0),
             vec![b("Update all", go), b("Not now", Act::Later)])
        }
        Reason::Key(_) => ("An update is signed by someone this computer doesn't know yet.".into(), "Nothing was changed. This usually solves itself within a day.".into(),
            vec![b("Check again", Act::Check), b("Details", Act::Details)]),
        Reason::Question(_) => ("These updates need a decision this window can't make for you.".into(), "Nothing was changed. Details shows the question.".into(),
            vec![b("Check again", Act::Check), b("Details", Act::Details)]),
        Reason::Space { need, have, .. } => ("There isn't enough free space to update.".into(), format!("It needs {}, and {} is free.", gigabytes(*need), gigabytes(*have)),
            vec![b("Check again", Act::Check), b("Details", Act::Details)]),
        Reason::Blocked(n, _) => (format!("{} can't work with the new versions yet, so the updates wait.", list(n)),
            "Nothing was changed. It usually works once that program has its own update.".into(), vec![b("Check again", Act::Check), b("Details", Act::Details)]),
    };
    if more_questions > 0 { more += " Details shows what else is special." }
    Screen { mark: Mark::Question, say, more, buttons, bar: None }
}

fn is_hard(c: &Check) -> bool {
    c.reasons.iter().any(|r| !r.can_go_on())
}

/// The restart a finished update still waits for.
pub fn restart_waits(s: &Status) -> bool {
    s.last.as_ref().is_some_and(|l| l.restart && l.boot == s.boot && matches!(l.end, End::Done))
}

pub fn count(s: &Status, x: &Extras) -> usize {
    s.check.as_ref().map_or(0, |c| c.plan.changes.iter().filter(|c| c.new.is_some()).count()) + x.apps.len() + x.others.len()
}

pub fn screen(s: &Status, x: &Extras, run: ExtraRun, seen: Seen, now: DateTime<Local>) -> Screen {
    let plain = |mark, say: &str, more: &str, buttons| Screen { mark, say: say.into(), more: more.into(), buttons, bar: None };
    if let Some(p) = s.working {
        return Screen { bar: Some(Some(p.at as f32 / 1000.0)), ..plain(Mark::Working, "Updating. You can keep using your computer.", "You can close this window, the update goes on.", vec![]) };
    }
    if run == ExtraRun::Working {
        return Screen { bar: Some(None), ..plain(Mark::Working, "Updating your extra apps. You can keep using your computer.", "This can take a while.", vec![]) };
    }
    if seen.checking {
        return Screen { bar: Some(None), ..plain(Mark::Working, "Looking for updates.", "", vec![]) };
    }
    // What went wrong comes before anything new.
    let again = |c: &Option<Check>| match c {
        Some(c) if c.kind != Kind::Nothing && !is_hard(c) && c.problem.is_none() => Act::Install { id: c.id.clone(), other: c.reasons.iter().any(|r| matches!(r, Reason::Other(_))) },
        _ => Act::Check,
    };
    if let Some((done, all)) = s.cut {
        return if done == 0 {
            plain(Mark::Trouble, "The computer went off before the update began. Nothing was changed.", "", vec![b("Try again", Act::Check)])
        } else {
            plain(Mark::Trouble, "The computer went off during an update.", &format!("{done} of {all} updates are in. Finish it before you restart."), vec![b("Finish the update", Act::Check), b("Details", Act::Details)])
        };
    }
    if let Some(l) = &s.last {
        let why = l.problem.as_ref().map_or("", problem);
        match l.end {
            End::BootTrouble => return plain(Mark::Trouble, "Don't restart yet.", "The updates are in, but the part your computer starts with could not be finished. Details shows why.", vec![b("Try again", again(&s.check)), b("Details", Act::Details)]),
            End::HalfWay => return plain(Mark::Trouble, "The update stopped half way.", &format!("{why} Finish it before you restart.").trim_start().to_string(), vec![b("Finish the update", again(&s.check)), b("Details", Act::Details)]),
            End::Untouched if !seen.later && s.check.as_ref().is_none_or(|c| c.id == l.id || c.problem.is_some()) =>
                return plain(Mark::Trouble, "The update didn't work. Nothing is broken, your computer is as it was.", why, vec![b("Try again", again(&s.check)), b("Details", Act::Details)]),
            _ => {}
        }
    }
    let restart = restart_waits(s);
    let Some(c) = &s.check else {
        return plain(Mark::Ready, "Let's see if there are updates.", "", vec![b("Check now", Act::Check)]);
    };
    let n = c.plan.changes.iter().filter(|c| c.new.is_some()).count();
    if c.kind == Kind::Ask && !(seen.later && !is_hard(c)) { return ask(c) }
    if c.kind != Kind::Nothing && !seen.later {
        let mut more = if c.restart { "You'll need to restart after.".to_string() } else { String::new() };
        if !c.way_back { more += if more.is_empty() { "" } else { " " }; more += "This computer can't keep a copy to go back to." }
        return plain(Mark::Ready, &ready(n + x.apps.len()), &more, vec![b("Update now", Act::Install { id: c.id.clone(), other: false })]);
    }
    if run == ExtraRun::Failed {
        return plain(Mark::Trouble, "Some extra apps could not be updated.", "The old versions are still there and work as before.", vec![b("Try again", Act::Check), b("Details", Act::Details)]);
    }
    if c.kind == Kind::Nothing && !x.apps.is_empty() {
        return plain(Mark::Ready, &ready(x.apps.len()), "", vec![b("Update now", Act::Apps)]);
    }
    if restart && !seen.later {
        return plain(Mark::Good, "All done. Restart when you like.", "The new versions start working after that.", vec![b("Restart now", Act::Restart), b("Later", Act::Later)]);
    }
    if !x.others.is_empty() && !seen.others_later {
        let k = x.others.len();
        return plain(Mark::Question, &if k == 1 { "1 extra app, built by other people, has an update.".to_string() } else { format!("{k} extra apps, built by other people, have updates.") },
            "Nobody checks these for you, and building them can take a while. You will be asked for your password.", vec![b("Update them too", Act::Others), b("Not now", Act::OthersLater)]);
    }
    if let Some(p) = &c.problem {
        return plain(Mark::Trouble, "Couldn't look for updates.", problem(p), vec![b("Try again", Act::Check)]);
    }
    let last = s.good.map(|g| format!("Last updated {}.", day(g, now))).unwrap_or_else(|| format!("Last checked {}.", day(c.when, now)));
    if c.kind != Kind::Nothing {
        return plain(Mark::Ready, &ready(n + x.apps.len()), "They wait until you are ready.", vec![b("Check again", Act::Check)]);
    }
    if seen.ended { return plain(Mark::Good, "All done.", "You're up to date.", vec![b("Check again", Act::Check)]) }
    plain(Mark::Good, "You're up to date.", &(last + if restart { " Restart when you like." } else { "" }), vec![b("Check again", Act::Check)])
}

/// The set in lines for Details.
pub fn lines(p: &Plan) -> Vec<(String, String)> {
    p.changes.iter().map(|c| (c.name.clone(), match (&c.old, &c.new) {
        (Some(o), Some(n)) => format!("{o} → {n}"),
        (None, Some(n)) => format!("new, {n}"),
        (Some(o), None) => format!("goes away ({o})"),
        _ => String::new(),
    })).collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::news::News;
    use crate::pacman::Change;
    use crate::state::{Outcome, Progress};

    pub fn check(kind: Kind, reasons: Vec<Reason>) -> Check {
        let changes = if kind == Kind::Nothing { vec![] } else { (0..14).map(|i| Change { name: format!("p{i}"), repo: Some("extra".into()), old: Some("1-1".into()), new: Some("2-1".into()) }).collect() };
        Check { when: 0, problem: None, good: 0, id: "aa".into(), plan: Plan { changes, ..Default::default() }, kind, reasons, restart: kind == Kind::Restart, way_back: true, downloaded: true, news_known: true, again: vec![], lost: vec![] }
    }
    pub fn outcome(end: End, problem: Option<Problem>, restart: bool) -> Outcome {
        Outcome { when: 0, id: "aa".into(), end, problem, restart, boot: "b".into(), changes: vec![], new_settings: vec![], log: String::new() }
    }
    fn all() -> Vec<Screen> {
        let s = |c: Option<Check>, l: Option<Outcome>| Status { check: c, last: l, boot: "b".into(), ..Default::default() };
        let news = |about: Vec<String>| Reason::News(News { title: "kea needs care".into(), link: "https://archlinux.org/x".into(), when: 0, about });
        let mut v = vec![];
        let none = Extras::default();
        let many = Extras { apps: vec![("Blender".into(), "5".into())], others: vec![("x".into(), "1".into(), "2".into())] };
        let mut add = |st: Status, x: &Extras, r: ExtraRun, seen: Seen| v.push(screen(&st, x, r, seen, Local::now()));
        for r in [news(vec![]), news(vec!["kea".into()]), Reason::Removes(vec![("foo".into(), None)]), Reason::Removes(vec![("foo".into(), Some("bar".into()))]),
                  Reason::Other(vec![("chaotic".into(), "foo".into())]), Reason::Key("k".into()), Reason::Question("q".into()),
                  Reason::Space { need: 9000, have: 100, place: "/".into() }, Reason::Blocked(vec!["foo".into()], "x".into())] {
            add(s(Some(check(Kind::Ask, vec![r])), None), &none, ExtraRun::No, Seen::default());
        }
        for k in [Kind::Nothing, Kind::Routine, Kind::Restart] {
            for x in [&none, &many] { for r in [ExtraRun::No, ExtraRun::Working, ExtraRun::Failed] { for seen in [Seen::default(), Seen { later: true, ..Default::default() }, Seen { checking: true, ..Default::default() }, Seen { ended: true, others_later: true, ..Default::default() }] {
                add(s(Some(Check { way_back: false, ..check(k, vec![]) }), None), x, r, seen);
            } } }
        }
        for p in [Problem::Offline, Problem::Busy, Problem::Source("".into()), Problem::NoSpace, Problem::Damaged("".into()), Problem::NoCopy, Problem::Changed, Problem::Other("".into())] {
            add(s(Some(Check { problem: Some(p.clone()), ..check(Kind::Nothing, vec![]) }), None), &none, ExtraRun::No, Seen::default());
            for e in [End::Done, End::Untouched, End::HalfWay, End::BootTrouble] { add(s(Some(check(Kind::Routine, vec![])), Some(outcome(e, Some(p.clone()), false))), &none, ExtraRun::No, Seen::default()) }
        }
        add(s(Some(check(Kind::Nothing, vec![])), Some(outcome(End::Done, None, true))), &none, ExtraRun::No, Seen::default());
        add(s(None, None), &none, ExtraRun::No, Seen::default());
        add(Status { working: Some(Progress { at: 400 }), ..Default::default() }, &none, ExtraRun::No, Seen::default());
        for c in [(0, 5), (2, 5)] { add(Status { cut: Some(c), ..Default::default() }, &none, ExtraRun::No, Seen::default()) }
        v
    }

    #[test]
    fn no_word_needs_technical_knowledge() {
        for sc in all() {
            let text = format!("{} {} {}", sc.say, sc.more, sc.buttons.iter().map(|b| b.0.as_str()).collect::<Vec<_>>().join(" ")).to_lowercase();
            for w in ["package", "pacman", "mirror", "aur", "dependency", "dependencies", "kernel", "daemon", "orphan", "sync", "root", "flatpak", "database", "transaction", "snapshot", "repository"] {
                assert!(!text.split(|c: char| !c.is_alphanumeric()).any(|t| t == w || t == format!("{w}s")), "“{w}” in: {text}");
            }
            assert!(sc.buttons.len() <= 2, "{sc:?}");
            assert!(!sc.say.is_empty() && !sc.say.contains("  ") && !sc.more.contains("  "), "{sc:?}");
        }
    }
    #[test]
    fn nothing_is_broken_is_only_said_when_it_was_checked() {
        for sc in all() { if sc.say.contains("Nothing is broken") { assert!(sc.buttons.iter().any(|b| b.0 == "Try again")) } }
        let st = Status { check: Some(check(Kind::Routine, vec![])), last: Some(outcome(End::HalfWay, None, false)), ..Default::default() };
        let sc = screen(&st, &Extras::default(), ExtraRun::No, Seen::default(), Local::now());
        assert!(sc.say.contains("half way") && !format!("{sc:?}").contains("Nothing is broken"));
    }
    #[test]
    fn a_question_without_an_answer_cannot_be_clicked_away() {
        for r in [Reason::Key("k".into()), Reason::Question("q".into()), Reason::Space { need: 1, have: 0, place: "/".into() }, Reason::Blocked(vec![], "".into())] {
            let st = Status { check: Some(check(Kind::Ask, vec![Reason::Removes(vec![("a".into(), None)]), r])), ..Default::default() };
            for later in [false, true] {
                let sc = screen(&st, &Extras::default(), ExtraRun::No, Seen { later, ..Default::default() }, Local::now());
                assert!(!sc.buttons.iter().any(|b| matches!(b.1, Act::Install { .. })), "{sc:?}");
            }
        }
    }
    #[test]
    fn ready_says_how_many() {
        let st = Status { check: Some(check(Kind::Restart, vec![])), ..Default::default() };
        let sc = screen(&st, &Extras::default(), ExtraRun::No, Seen::default(), Local::now());
        assert_eq!((sc.say.as_str(), sc.more.as_str()), ("14 updates are ready.", "You'll need to restart after."));
    }
}
