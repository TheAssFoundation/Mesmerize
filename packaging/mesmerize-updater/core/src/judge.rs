// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! Which of the three kinds a set of updates is. The whole set is judged at once: one special package makes it special.

use crate::news::News;
use crate::pacman::Plan;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Nothing,
    /// Could install itself.
    Routine,
    /// The same, but the computer has to be restarted afterwards.
    Restart,
    /// A person has to decide.
    Ask,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reason {
    News(News),
    /// Programs the person installed that would go away: (program, what takes its place)
    Removes(Vec<(String, Option<String>)>),
    /// From a source that is not Arch's own: (source, programs)
    Other(Vec<(String, String)>),
    Key(String),
    Question(String),
    /// MiB
    Space { need: u64, have: u64, place: String },
    /// Programs that are in the way, and what pacman said
    Blocked(Vec<String>, String),
}

impl Reason {
    /// May the person say "do it anyway"?
    pub fn can_go_on(&self) -> bool {
        matches!(self, Reason::News(_) | Reason::Removes(_) | Reason::Other(_))
    }
}

pub const OFFICIAL: [&str; 3] = ["core", "extra", "multilib"];

/// What is known about an installed package.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Local {
    pub version: String,
    /// The person asked for it; it did not come along with something else.
    pub chosen: bool,
    /// Built by Arch (its packager signs with an archlinux.org address).
    pub arch: bool,
    pub kernel: bool,
}

/// Running programs keep the old one of these until the computer is restarted.
pub fn needs_restart(name: &str) -> bool {
    const EXACT: [&str; 21] = ["glibc", "systemd", "systemd-libs", "dbus", "dbus-broker", "dbus-units", "mesa", "lib32-mesa", "libdrm", "vulkan-radeon",
        "vulkan-intel", "vulkan-nouveau", "egl-wayland", "wayland", "libinput", "xorg-xwayland", "amd-ucode", "intel-ucode", "sddm", "greetd", "cryptsetup"];
    const START: [&str; 8] = ["nvidia", "linux-firmware", "cosmic-", "mesmerize-desktop", "mesmerize-login", "mesmerize-cosmic-", "mesmer-login", "mesmerize-auto-fsr"];
    EXACT.contains(&name) || START.iter().any(|s| name.starts_with(s))
}

pub fn judge(plan: &Plan, local: impl Fn(&str) -> Option<Local>, mut reasons: Vec<Reason>) -> (Kind, Vec<Reason>, bool) {
    let mut gone = vec![];
    for c in plan.removed() {
        let was = local(&c.name).unwrap_or_default();
        let by = plan.replacement_of(&c.name);
        let official = |r: &str| r.split_once('/').is_some_and(|(repo, _)| OFFICIAL.contains(&repo));
        // A rename by Arch itself is routine; a program the person chose, or one Arch never made, is not ours to take away.
        let fine = was.arch && (by.is_some_and(official) || (by.is_none() && !was.chosen));
        if !fine { gone.push((c.name.clone(), by.map(|b| b.rsplit('/').next().unwrap_or(b).to_string()))) }
    }
    if !gone.is_empty() { reasons.push(Reason::Removes(gone)) }
    let other: Vec<_> = plan.changes.iter().filter(|c| c.new.is_some())
        .filter_map(|c| c.repo.clone().filter(|r| !OFFICIAL.contains(&r.as_str())).map(|r| (r, c.name.clone()))).collect();
    if !other.is_empty() { reasons.push(Reason::Other(other)) }
    let restart = plan.changes.iter().any(|c| needs_restart(&c.name) || local(&c.name).is_some_and(|l| l.kernel));
    let kind = if !reasons.is_empty() { Kind::Ask } else if plan.changes.is_empty() { Kind::Nothing } else if restart { Kind::Restart } else { Kind::Routine };
    (kind, reasons, restart)
}

/// What stops a set, from pacman's own words: (programs in the way, the lines).
pub fn blocked(lines: &[String]) -> Option<Reason> {
    let said: Vec<&String> = lines.iter().filter(|l| l.contains("breaks dependency") || l.contains("unable to satisfy dependency")
        || l.contains("cannot resolve") || l.contains(" are in conflict")).collect();
    let error = lines.iter().any(|l| l.contains("failed to prepare transaction") || l.contains("unresolvable"));
    if !error { return None }
    let mut names: Vec<String> = said.iter().filter_map(|l| l.rsplit_once("required by ").map(|(_, n)| n.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_string())).collect();
    names.sort();
    names.dedup();
    Some(Reason::Blocked(names, said.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pacman::Change;
    fn c(repo: &str, name: &str, old: &str, new: &str) -> Change {
        let o = |s: &str| (!s.is_empty()).then(|| s.to_string());
        Change { name: name.into(), repo: o(repo), old: o(old), new: o(new) }
    }
    fn run(changes: Vec<Change>, replaces: Vec<(&str, &str)>) -> (Kind, Vec<Reason>, bool) {
        let plan = Plan { changes, replaces: replaces.into_iter().map(|(a, b)| (a.into(), b.into())).collect(), ..Default::default() };
        judge(&plan, |n| Some(Local { version: "1".into(), chosen: n.starts_with("my"), arch: !n.contains("aur"), kernel: n == "linux-zen" }), vec![])
    }
    #[test]
    fn the_three_kinds() {
        assert_eq!(run(vec![], vec![]).0, Kind::Nothing);
        assert_eq!(run(vec![c("extra", "curl", "1", "2")], vec![]).0, Kind::Routine);
        for n in ["mesa", "glibc", "linux-zen", "nvidia-open", "cosmic-comp", "systemd"] {
            assert_eq!(run(vec![c("extra", "curl", "1", "2"), c("core", n, "1", "2")], vec![]).0, Kind::Restart, "{n}");
        }
    }
    #[test]
    fn what_goes_away() {
        // Arch renames something: routine, also when the person had chosen it.
        assert_eq!(run(vec![c("", "myold", "1", ""), c("extra", "new", "", "1")], vec![("myold", "extra/new")]).0, Kind::Routine);
        // A helper that came along is dropped for another.
        assert_eq!(run(vec![c("", "helper", "1", ""), c("extra", "foo", "1", "2")], vec![]).0, Kind::Routine);
        // A chosen program goes: ask. One that Arch never made: ask, even if something takes its place.
        assert_eq!(run(vec![c("", "myapp", "1", ""), c("extra", "foo", "1", "2")], vec![]).1, [Reason::Removes(vec![("myapp".into(), None)])]);
        assert_eq!(run(vec![c("", "x-aur", "1", ""), c("extra", "x", "", "2")], vec![("x-aur", "extra/x")]).1, [Reason::Removes(vec![("x-aur".into(), Some("x".into()))])]);
    }
    #[test]
    fn other_sources_ask() {
        let (k, r, _) = run(vec![c("chaotic", "foo", "1", "2"), c("core", "curl", "1", "2")], vec![]);
        assert_eq!((k, r), (Kind::Ask, vec![Reason::Other(vec![("chaotic".into(), "foo".into())])]));
    }
    #[test]
    fn what_is_in_the_way() {
        let l = |s: &str| s.lines().map(String::from).collect::<Vec<_>>();
        let Some(Reason::Blocked(n, _)) = blocked(&l("error: failed to prepare transaction (could not satisfy dependencies)\n:: installing icu (80) breaks dependency 'libicuuc.so=78-64' required by my-aur-app")) else { panic!() };
        assert_eq!(n, ["my-aur-app"]);
        assert!(blocked(&l("resolving dependencies...")).is_none());
    }
}
