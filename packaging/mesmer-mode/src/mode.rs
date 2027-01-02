//! What happens when: games come and go, and everybody else is limited exactly as long as one is played.
//! The machine itself is behind [`Groups`], so that every order of events can be tested without one.

use crate::{
    cores::{Cores, Cpus},
    gamemode::{Call, Client, DONE, FAILED},
    settings::{self, Known, Settings},
};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

/// Somebody who only looks something up comes back in less. Everybody else stays limited for that long.
pub const GRACE: Duration = Duration::from_secs(5);

/// The groups (cgroups) of the running system.
pub trait Groups {
    /// Puts a game into a group of its own, on `cpus` if given, and makes sure that it is there. Returns the group's name.
    fn move_game(&mut self, game: &Game, cpus: Option<&Cpus>) -> Result<String, String>;
    /// Other cores for a game that plays already.
    fn confine(&mut self, group: &str, cpus: &Cpus) -> Result<(), String>;
    /// Keeps everybody else on `cpus`, and makes sure that it holds.
    fn limit_others(&mut self, cpus: &Cpus) -> Result<(), String>;
    /// The game's group a process is in, if it is in one.
    fn group_of(&self, process: u32) -> Option<String>;
    /// The whole family of a process with a window, and what to call it. `None`: nobody plays this one (it is gone,
    /// somebody else's, or a publisher's launcher).
    fn family(&self, process: u32, window: &str) -> Option<Game>;
    fn alive(&self, process: u32) -> bool;
    /// Gives everybody all cores back. Harmless when there is nothing to give back.
    fn put_back(&mut self) -> Result<(), String>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    /// The same whenever it is played: `steam:1903340`, or the name of its program.
    pub id: String,
    /// What people call it.
    pub name: String,
    pub title: String,
    /// What its windows are called, as far as that is known.
    pub windows: Vec<String>,
    pub processes: Vec<u32>,
}

/// A window of a game, as the compositor tells it: process, application, whether it is in front.
pub type Window = (u32, String, bool);

pub struct Playing {
    pub id: String,
    pub title: String,
    /// Whether everybody else makes room for it now.
    pub front: bool,
    /// Whose window it had last. Until it had one, a game that was started by hand counts as in front.
    window: Option<u32>,
}

pub struct Mode<G> {
    pub groups: G,
    pub cores: Cores,
    /// By the name of their group.
    pub games: BTreeMap<String, Playing>,
    /// What everybody else is limited to.
    pub limited: Option<Cpus>,
    /// When the limit ends, if no game is in front again by then.
    pub until: Option<Instant>,
    windows: Vec<Window>,
    /// Who registered with what GameMode was.
    pub clients: BTreeMap<i32, Client>,
    pub settings: Settings,
    /// Every game there ever was, by its id.
    pub known: BTreeMap<String, Known>,
}

impl<G: Groups> Mode<G> {
    /// Starts from a clean table: whatever a run before this one left behind is undone.
    pub fn new(mut groups: G, cores: Cores) -> Self {
        if let Err(error) = groups.put_back() {
            eprintln!("could not undo what was left over: {error}");
        }
        Self { groups, cores, games: BTreeMap::new(), limited: None, until: None, windows: Vec::new(), clients: BTreeMap::new(), settings: Settings::default(), known: BTreeMap::new() }
    }

    /// A game starts, by hand or because its window was seen. Order matters: games are started from inside the very group
    /// that gets limited, and a group never has more cores than the one above it. So the game moves out first, and only
    /// when it has arrived are the others limited. If it does not arrive, nobody is.
    pub fn start(&mut self, game: Game) -> Result<String, String> {
        if !self.settings.on {
            return Err("Mesmer Mode is switched off in Settings".into());
        }
        let group = self.take(game, true)?;
        self.limit()?;
        Ok(group)
    }

    fn take(&mut self, game: Game, front: bool) -> Result<String, String> {
        let cpus = self.divide(&game.id).map(|(own, _)| own);
        let group = self.groups.move_game(&game, cpus.as_ref())?;
        settings::meet(&mut self.known, &game);
        println!("{} plays in {group}", game.title);
        self.games.insert(group.clone(), Playing { id: game.id, title: game.title, front, window: None });
        Ok(group)
    }

    /// The cores of a game and of everybody else. `None`: there is nothing to divide here.
    fn divide(&self, id: &str) -> Option<(Cpus, Option<Cpus>)> {
        let Cores::Split { cache, fast } = &self.cores else { return None };
        Some(settings::Cores::divide(self.settings.cores.get(id).copied(), cache, fast))
    }

    fn limit(&mut self) -> Result<(), String> {
        self.until = None;
        let mut others: Vec<Cpus> = self.games.values().filter(|game| game.front).filter_map(|game| self.divide(&game.id)?.1).collect();
        others.sort_unstable();
        others.dedup();
        // one game that wants all cores, or two that want different halves: then there is no room to make
        let [others] = &others[..] else {
            self.release();
            return Ok(());
        };
        if self.limited.as_ref() == Some(others) {
            return Ok(());
        }
        // also when it fails half way: then there is something to put back
        self.limited = Some(others.clone());
        if let Err(error) = self.groups.limit_others(others) {
            self.release();
            return Err(format!("the game has its cores, but the others could not be limited: {error}"));
        }
        println!("everybody else is on {others}");
        Ok(())
    }

    /// The compositor's list of games, whenever it changes. One that is not in it any more has closed its window.
    pub fn windows(&mut self, windows: Vec<Window>, now: Instant) -> Result<(), String> {
        if !self.settings.on {
            self.windows = windows;
            return Ok(());
        }
        let mut result = Ok(());
        let mut front = BTreeMap::<String, (bool, u32)>::new();
        for window @ (process, name, in_front) in &windows {
            let group = match self.groups.group_of(*process) {
                Some(group) => group,
                // what was there before and is no game of ours stays that way: it was looked at already
                None if self.windows.iter().any(|(known, title, _)| known == process && title == name) => continue,
                None => match self.groups.family(*process, name).map(|game| self.take(game, *in_front)) {
                    Some(Ok(group)) => group,
                    Some(Err(error)) => {
                        result = Err(format!("{}: {error}", window.1));
                        continue;
                    }
                    None => continue,
                },
            };
            // Mesmer Mode was started anew while the game went on
            if !self.games.contains_key(&group) {
                let (id, title) = self.groups.family(*process, name).map_or_else(|| (name.to_lowercase(), name.clone()), |game| (game.id, game.title));
                self.games.insert(group.clone(), Playing { id, title, front: false, window: None });
            }
            // a launcher that was started by hand is in the game's group, and still nobody plays it
            let game = self.groups.family(*process, name).filter(|_| *in_front);
            let in_front = game.is_some();
            if let Some(game) = game {
                // started by hand it may have another name than its window tells
                let id = self.games.get(&group).map_or_else(|| game.id.clone(), |playing| playing.id.clone());
                settings::meet(&mut self.known, &Game { id, ..game });
            }
            let seen = front.entry(group).or_insert((in_front, *process));
            if in_front {
                *seen = (true, *process);
            }
        }
        self.windows = windows;
        let mut crashed = false;
        for (group, game) in &mut self.games {
            match front.get(group) {
                Some((in_front, process)) => (game.front, game.window) = (*in_front, Some(*process)),
                None => {
                    let Some(process) = game.window else { continue };
                    // it did not close its window to open another one: it is dead, and only its helpers are still there
                    crashed |= game.front && !self.groups.alive(process);
                    game.front = false;
                }
            }
        }
        result = result.and(self.settle(now));
        if crashed && self.until.is_some() {
            self.release();
        }
        result
    }

    /// What GameMode would answer.
    pub fn gamemode(&mut self, call: Call, process: i32, requester: i32, now: Instant) -> i32 {
        self.bury();
        let Ok(number) = u32::try_from(process) else { return FAILED };
        match call {
            Call::Query if self.clients.contains_key(&process) => 2,
            Call::Query => i32::from(!self.clients.is_empty() || self.games.values().any(|game| game.front)),
            Call::Register => {
                if number < 2 || !self.groups.alive(number) {
                    return FAILED;
                }
                if !self.settings.on {
                    // it is told that all is well, as GameMode does when it has nothing to switch
                } else if let Some(group) = self.groups.group_of(number) {
                    // it signed off and comes back, or Mesmer Mode was started anew while it went on
                    let game = self.games.entry(group).or_insert_with(|| {
                        let Game { id, title, .. } = self.groups.family(number, "").unwrap_or_default();
                        Playing { id, title, front: false, window: None }
                    });
                    game.front |= game.window.is_none();
                    if let Err(error) = self.settle(now) {
                        eprintln!("{error}");
                    }
                } else {
                    // `gamemoderun steam` speeds nothing up, and it is no mistake either
                    if let Some(Err(error)) = self.groups.family(number, "").map(|game| self.start(game)) {
                        eprintln!("{error}");
                        return FAILED;
                    }
                }
                self.clients.entry(process).or_insert_with(|| Client::new(process, requester));
                DONE
            }
            Call::Unregister => {
                if self.clients.remove(&process).is_none() {
                    return FAILED;
                }
                // a game without a window we know of is in front for as long as somebody says so
                if let Some(group) = self.groups.group_of(number) {
                    let others = self.clients.keys().any(|client| self.groups.group_of(client.unsigned_abs()).as_ref() == Some(&group));
                    if let Some(game) = self.games.get_mut(&group).filter(|game| game.window.is_none() && !others) {
                        game.front = false;
                    }
                }
                if let Err(error) = self.settle(now) {
                    eprintln!("{error}");
                }
                DONE
            }
        }
    }

    /// Clients that ended without saying so.
    pub fn bury(&mut self) {
        let groups = &self.groups;
        self.clients.retain(|process, _| groups.alive(process.unsigned_abs()));
    }

    /// Limits at once, and gives back after a while.
    fn settle(&mut self, now: Instant) -> Result<(), String> {
        if self.settings.on && self.games.values().any(|game| game.front) {
            return self.limit();
        }
        if self.games.is_empty() || !self.settings.on {
            self.release();
        } else if self.limited.is_some() && self.until.is_none() {
            self.until = Some(now + GRACE);
        }
        Ok(())
    }

    /// Somebody chose something else. It counts at once, also for a game that is being played.
    pub fn choose(&mut self, settings: Settings, now: Instant) -> Result<(), String> {
        let before = std::mem::replace(&mut self.settings, settings);
        let mut result = Ok(());
        if let Cores::Split { cache, fast } = &self.cores {
            for (group, game) in &self.games {
                let own = |settings: &Settings| match settings.on {
                    true => settings::Cores::divide(settings.cores.get(&game.id).copied(), cache, fast).0,
                    false => cache.with(fast),
                };
                let cpus = own(&self.settings);
                if cpus != own(&before) {
                    result = result.and(self.groups.confine(group, &cpus));
                }
            }
        }
        if self.settings.on && !before.on {
            // what is open now was never looked at
            let windows = std::mem::take(&mut self.windows);
            return result.and(self.windows(windows, now));
        }
        result.and(self.settle(now))
    }

    /// The time in `until` has come.
    pub fn time(&mut self, now: Instant) {
        if self.until.is_some_and(|until| until <= now) {
            println!("no game is in front");
            self.release();
        }
    }

    /// A group is gone: every process in it has ended, however that came about.
    pub fn ended(&mut self, group: &str, now: Instant) {
        let Some(game) = self.games.remove(group) else { return };
        println!("{} has ended", game.title);
        if let Err(error) = self.settle(now) {
            eprintln!("{error}");
        }
    }

    fn release(&mut self) {
        self.until = None;
        if self.limited.is_none() {
            return;
        }
        match self.groups.put_back() {
            Ok(()) => {
                self.limited = None;
                println!("everybody has all cores again");
            }
            // `limited` stays, so that the next game's end tries again
            Err(error) => eprintln!("could not give the cores back: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        log: Vec<String>,
        move_fails: bool,
        limit_fails: bool,
        put_back_fails: bool,
    }

    /// Process 10 and up is a game of its own, 1 to 9 nobody plays, and whoever was moved is in a group.
    fn title(process: u32) -> String {
        format!("g{}", process / 10)
    }

    impl Groups for Fake {
        fn move_game(&mut self, game: &Game, cpus: Option<&Cpus>) -> Result<String, String> {
            self.log.push(format!("move {} {}", game.title, cpus.map_or("-".into(), |cpus| cpus.to_string())));
            if self.move_fails { Err("no".into()) } else { Ok(format!("{}.scope", game.title)) }
        }
        fn confine(&mut self, group: &str, cpus: &Cpus) -> Result<(), String> {
            self.log.push(format!("confine {group} {cpus}"));
            Ok(())
        }
        fn limit_others(&mut self, cpus: &Cpus) -> Result<(), String> {
            self.log.push(format!("limit {cpus}"));
            if self.limit_fails { Err("no".into()) } else { Ok(()) }
        }
        fn group_of(&self, process: u32) -> Option<String> {
            let moved = self.log.iter().any(|line| line.starts_with(&format!("move {} ", title(process))));
            (moved && !self.move_fails).then(|| format!("{}.scope", title(process)))
        }
        fn family(&self, process: u32, window: &str) -> Option<Game> {
            (process >= 10 && window != "launcher").then(|| Game { id: title(process), name: title(process), title: title(process), windows: vec![window.into()], processes: vec![process] })
        }
        fn alive(&self, process: u32) -> bool {
            process % 10 != 9
        }
        fn put_back(&mut self) -> Result<(), String> {
            self.log.push("put back".into());
            if self.put_back_fails { Err("no".into()) } else { Ok(()) }
        }
    }

    fn split() -> Cores {
        Cores::Split { cache: Cpus::parse("0-7").unwrap(), fast: Cpus::parse("8-15").unwrap() }
    }

    fn mode(cores: Cores) -> Mode<Fake> {
        let mut mode = Mode::new(Fake::default(), cores);
        assert_eq!(std::mem::take(&mut mode.groups.log), ["put back"], "leftovers go first");
        mode
    }

    fn game(title: &str) -> Game {
        Game { id: title.into(), title: title.into(), processes: vec![1], ..Game::default() }
    }

    #[test]
    fn the_game_moves_before_the_others_are_limited() {
        let mut mode = mode(split());
        mode.start(game("a")).unwrap();
        assert_eq!(mode.groups.log, ["move a 0-7", "limit 8-15"]);
        mode.ended("a.scope", Instant::now());
        assert_eq!(mode.groups.log[2..], ["put back"]);
        assert!(mode.limited.is_none());
    }

    #[test]
    fn a_game_that_did_not_move_limits_nobody() {
        let mut mode = mode(split());
        mode.groups.move_fails = true;
        assert!(mode.start(game("a")).is_err());
        assert_eq!(mode.groups.log, ["move a 0-7"]);
        assert!(mode.games.is_empty() && mode.limited.is_none());
    }

    #[test]
    fn a_limit_that_fails_half_way_is_put_back() {
        let mut mode = mode(split());
        mode.groups.limit_fails = true;
        assert!(mode.start(game("a")).is_err());
        assert_eq!(mode.groups.log, ["move a 0-7", "limit 8-15", "put back"]);
        assert!(mode.limited.is_none());
    }

    #[test]
    fn two_games_and_the_last_one_counts() {
        let mut mode = mode(split());
        mode.start(game("a")).unwrap();
        mode.start(game("b")).unwrap();
        mode.ended("a.scope", Instant::now());
        mode.ended("a.scope", Instant::now());
        mode.ended("something else.scope", Instant::now());
        assert_eq!(mode.groups.log, ["move a 0-7", "limit 8-15", "move b 0-7"]);
        mode.ended("b.scope", Instant::now());
        assert_eq!(mode.groups.log[3..], ["put back"]);
    }

    #[test]
    fn giving_back_is_tried_again() {
        let mut mode = mode(split());
        mode.start(game("a")).unwrap();
        mode.groups.put_back_fails = true;
        mode.ended("a.scope", Instant::now());
        assert!(mode.limited.is_some());
        mode.groups.put_back_fails = false;
        mode.start(game("b")).unwrap();
        mode.ended("b.scope", Instant::now());
        assert!(mode.limited.is_none());
    }

    #[test]
    fn one_kind_of_core_limits_nobody() {
        let mut mode = mode(Cores::Same("all alike"));
        mode.start(game("a")).unwrap();
        mode.ended("a.scope", Instant::now());
        assert_eq!(mode.groups.log, ["move a -"]);
    }

    fn seen(process: u32, front: bool) -> Window {
        (process, "window".into(), front)
    }

    #[test]
    fn by_its_window() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.windows(vec![seen(10, true)], now).unwrap();
        assert_eq!(mode.groups.log, ["move g1 0-7", "limit 8-15"]);
        // a second window of the same game
        mode.windows(vec![seen(10, false), seen(11, true)], now).unwrap();
        assert_eq!((mode.groups.log.len(), mode.until), (2, None));
        // looked away and back again within five seconds
        mode.windows(vec![seen(10, false)], now).unwrap();
        mode.time(now + GRACE / 2);
        assert!(mode.limited.is_some());
        mode.windows(vec![seen(10, true)], now + GRACE / 2).unwrap();
        mode.time(now + GRACE * 2);
        assert!(mode.limited.is_some(), "it is in front again");
        // for longer
        mode.windows(vec![seen(10, false)], now).unwrap();
        mode.windows(vec![seen(10, false), seen(11, false)], now + GRACE / 2).unwrap();
        mode.time(now + GRACE);
        assert!(mode.limited.is_none(), "five seconds from the first moment");
        assert_eq!(mode.groups.log[2..], ["put back"]);
        // and back: at once, and it is not moved again
        mode.windows(vec![seen(10, true)], now).unwrap();
        assert_eq!(mode.groups.log[3..], ["limit 8-15"]);
        // the window closes, the process is still there
        mode.windows(vec![], now).unwrap();
        mode.time(now + GRACE);
        assert!(mode.limited.is_none() && mode.games.len() == 1);
        mode.ended("g1.scope", now);
        assert!(mode.games.is_empty() && mode.until.is_none());
    }

    #[test]
    fn a_game_in_the_back_is_ready_and_limits_nobody() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.windows(vec![seen(10, false)], now).unwrap();
        assert_eq!(mode.groups.log, ["move g1 0-7"]);
        assert!(mode.limited.is_none() && mode.until.is_none());
    }

    #[test]
    fn a_launcher_waits_for_its_game() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.windows(vec![(20, "launcher".into(), true)], now).unwrap();
        assert!(mode.groups.log.is_empty());
        mode.windows(vec![(20, "launcher".into(), false), seen(30, true)], now).unwrap();
        assert_eq!(mode.groups.log, ["move g3 0-7", "limit 8-15"]);
        // started by hand, so that it is in the game's group: when its window comes, nobody plays yet
        let mut mode = self::mode(split());
        mode.start(game("g2")).unwrap();
        mode.windows(vec![(20, "launcher".into(), true)], now).unwrap();
        mode.time(now + GRACE);
        assert!(mode.limited.is_none());
        mode.windows(vec![(20, "launcher".into(), false), seen(21, true)], now).unwrap();
        assert!(mode.limited.is_some());
    }

    #[test]
    fn started_by_hand_counts_until_its_window_says_more() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.start(game("g1")).unwrap();
        mode.windows(vec![], now).unwrap();
        mode.windows(vec![seen(5, true)], now).unwrap();
        assert!(mode.limited.is_some() && mode.until.is_none(), "loading");
        mode.windows(vec![seen(10, true)], now).unwrap();
        mode.windows(vec![seen(10, false)], now).unwrap();
        assert!(mode.until.is_some());
    }

    #[test]
    fn started_anew_during_a_game() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.groups.log.push("move g1 0-7".into());
        mode.windows(vec![seen(10, true)], now).unwrap();
        assert_eq!(mode.groups.log[1..], ["limit 8-15"], "it is where it belongs");
        assert_eq!(mode.games["g1.scope"].title, "g1");
    }

    #[test]
    fn killed_while_its_helpers_go_on() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.windows(vec![seen(19, true)], now).unwrap();
        mode.windows(vec![], now).unwrap();
        assert!(mode.limited.is_none() && mode.games.len() == 1, "nobody comes back to a dead game");
    }

    #[test]
    fn in_gamemodes_place() {
        let (mut mode, now) = (mode(split()), Instant::now());
        assert_eq!(mode.gamemode(Call::Query, 10, 10, now), 0);
        assert_eq!(mode.gamemode(Call::Register, 10, 10, now), DONE);
        assert_eq!(mode.groups.log, ["move g1 0-7", "limit 8-15"]);
        // every program a wrapper starts registers itself
        assert_eq!(mode.gamemode(Call::Register, 11, 11, now), DONE);
        assert_eq!((mode.groups.log.len(), mode.clients.len()), (2, 2));
        assert_eq!(mode.gamemode(Call::Query, 11, 11, now), 2);
        assert_eq!(mode.gamemode(Call::Query, 50, 50, now), 1);
        assert_eq!(mode.gamemode(Call::Unregister, 10, 10, now), DONE);
        assert!(mode.until.is_none(), "one is left");
        assert_eq!(mode.gamemode(Call::Unregister, 11, 11, now), DONE);
        assert_eq!(mode.gamemode(Call::Unregister, 11, 11, now), FAILED);
        mode.time(now + GRACE);
        assert!(mode.limited.is_none());
        // it signs on again, also to a Mesmer Mode that was started anew
        assert_eq!(mode.gamemode(Call::Register, 10, 10, now), DONE);
        assert!(mode.limited.is_some() && mode.until.is_none());
        (mode.games, mode.clients, mode.limited) = Default::default();
        assert_eq!(mode.gamemode(Call::Register, 10, 10, now), DONE);
        assert!(mode.limited.is_some() && mode.games["g1.scope"].title == "g1");
        assert_eq!(mode.gamemode(Call::Unregister, 10, 10, now), DONE);
        mode.time(now + GRACE);
        // the first process is nobody's game
        assert_eq!((mode.gamemode(Call::Query, 1, 1, now), mode.gamemode(Call::Register, 1, 1, now)), (0, FAILED));
        // dead, nobody, and a launcher
        assert_eq!(mode.gamemode(Call::Register, 19, 19, now), FAILED);
        assert_eq!(mode.gamemode(Call::Register, -4, 1, now), FAILED);
        assert_eq!(mode.gamemode(Call::Register, 5, 5, now), DONE);
        assert!(mode.limited.is_none() && mode.clients.len() == 1);
    }

    #[test]
    fn two_games_by_their_windows() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.windows(vec![seen(10, true)], now).unwrap();
        mode.windows(vec![seen(10, false), seen(20, true)], now).unwrap();
        assert_eq!(mode.groups.log, ["move g1 0-7", "limit 8-15", "move g2 0-7"]);
        // the one in front ends, the other one waits in the back
        mode.ended("g2.scope", now);
        mode.time(now + GRACE);
        assert!(mode.limited.is_none() && mode.games.len() == 1);
    }

    #[test]
    fn one_that_does_not_move_is_not_tried_for_ever() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.groups.move_fails = true;
        assert!(mode.windows(vec![seen(10, true)], now).is_err());
        assert!(mode.windows(vec![seen(10, false)], now).is_ok());
        assert_eq!(mode.groups.log, ["move g1 0-7"]);
        assert!(mode.limited.is_none());
    }

    #[test]
    fn what_was_chosen_for_a_game() {
        use settings::Cores::*;
        let (mut mode, now) = (mode(split()), Instant::now());
        let chosen = |list: &[(&str, settings::Cores)]| Settings { on: true, cores: list.iter().map(|(id, cores)| (id.to_string(), *cores)).collect() };
        mode.choose(chosen(&[("g1", Fast), ("g2", All)]), now).unwrap();
        mode.windows(vec![seen(10, true)], now).unwrap();
        assert_eq!(mode.groups.log, ["move g1 8-15", "limit 0-7"]);
        // the next one wants all: nobody has to make room
        mode.windows(vec![seen(10, false), seen(20, true)], now).unwrap();
        assert_eq!(mode.groups.log[2..], ["move g2 0-15", "put back"]);
        mode.windows(vec![seen(10, true), seen(20, false)], now).unwrap();
        // another choice while it is played
        mode.groups.log.truncate(3);
        mode.choose(chosen(&[("g2", All)]), now).unwrap();
        assert_eq!(mode.groups.log[3..], ["confine g1.scope 0-7", "limit 8-15"]);
        assert_eq!(mode.known.keys().collect::<Vec<_>>(), ["g1", "g2"]);
    }

    #[test]
    fn switched_off_and_on_during_a_game() {
        let (mut mode, now) = (mode(split()), Instant::now());
        mode.windows(vec![seen(10, true)], now).unwrap();
        let off = Settings { on: false, ..Settings::default() };
        mode.choose(off.clone(), now).unwrap();
        assert_eq!(mode.groups.log[2..], ["confine g1.scope 0-15", "put back"]);
        // nothing happens any more, and what comes is only noted
        mode.windows(vec![seen(10, true), seen(20, false)], now).unwrap();
        assert!(mode.start(game("g3")).is_err());
        assert_eq!(mode.gamemode(Call::Register, 30, 30, now), DONE);
        assert_eq!((mode.groups.log.len(), mode.limited.is_none()), (4, true));
        mode.choose(Settings::default(), now).unwrap();
        assert_eq!(mode.groups.log[4..], ["confine g1.scope 0-7", "move g2 0-7", "limit 8-15"]);
    }
}
