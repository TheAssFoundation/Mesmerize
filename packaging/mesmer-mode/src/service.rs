//! The service: waits for games and for their end. All changes happen on one thread, one after the other.

use crate::{
    comfort::Comfort,
    cores::{self, Cores},
    gamemode::{self, Call},
    family::Processes,
    mode::{Game, Mode, Window},
    settings::{self, Known, Settings},
    systemd::{Systemd, connect},
};
use zbus::blocking::{Proxy, connection::Builder};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::mpsc::{RecvTimeoutError, Sender, channel},
    thread,
    time::{Duration, Instant},
};

pub const NAME: &str = "net.mesmerize.MesmerMode1";
pub const PATH: &str = "/net/mesmerize/MesmerMode1";

pub enum Event {
    Start(Game, Sender<Result<String, String>>),
    Removed(String),
    Windows(Vec<Window>),
    GameMode(Call, i32, i32, Sender<i32>),
    Status(Sender<Status>),
    /// Mesmer Mode on or off.
    Switch(bool, Sender<Result<(), String>>),
    /// A game's id and its cores. `None`: automatic.
    Choose(String, Option<settings::Cores>, Sender<Result<(), String>>),
}

/// What `mesmer-mode status` shows.
#[derive(Serialize, Deserialize)]
pub struct Status {
    /// The cores for games and for the others; none on a processor with one kind of core, and then why.
    pub cache: Option<String>,
    pub fast: Option<String>,
    pub why: String,
    /// Group, title, and whether it is in front.
    pub games: Vec<(String, String, bool)>,
    pub limited: bool,
    pub settings: Settings,
    /// Every game that was played here, by its id.
    pub known: BTreeMap<String, Known>,
}

pub struct Bus(pub Sender<Event>);

impl Bus {
    pub fn ask<T>(&self, event: impl FnOnce(Sender<T>) -> Event) -> zbus::fdo::Result<T> {
        let (answer, wait) = channel();
        let gone = |_| zbus::fdo::Error::Failed("Mesmer Mode is stopping".into());
        self.0.send(event(answer)).map_err(|_| gone(()))?;
        wait.recv().map_err(|_| gone(()))
    }
}

#[zbus::interface(name = "net.mesmerize.MesmerMode1")]
impl Bus {
    /// A process, and everything it starts from now on, is a game. Returns the name of its group.
    fn start(&self, process: u32, title: String) -> zbus::fdo::Result<String> {
        let game = Processes::now().game(process, title, "", vec![process]);
        self.ask(|answer| Event::Start(game, answer))?.map_err(zbus::fdo::Error::Failed)
    }

    /// Mesmer Mode as a whole, on or off. Counts at once and is kept.
    fn switch(&self, on: bool) -> zbus::fdo::Result<()> {
        self.ask(|answer| Event::Switch(on, answer))?.map_err(zbus::fdo::Error::Failed)
    }

    /// The cores of a game: `automatic`, `cache`, `fast` or `all`. Counts at once and is kept.
    fn choose(&self, game: String, cores: &str) -> zbus::fdo::Result<()> {
        let cores = match cores {
            "automatic" => None,
            "cache" => Some(settings::Cores::Cache),
            "fast" => Some(settings::Cores::Fast),
            "all" => Some(settings::Cores::All),
            _ => return Err(zbus::fdo::Error::InvalidArgs("automatic, cache, fast or all".into())),
        };
        self.ask(|answer| Event::Choose(game, cores, answer))?.map_err(zbus::fdo::Error::Failed)
    }

    /// What is running where, what was chosen, and which games there were, as JSON.
    fn status(&self) -> zbus::fdo::Result<String> {
        let status = self.ask(Event::Status)?;
        serde_json::to_string(&status).map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }
}

/// `sys`: where the kernel's facts are; `compositor`: another bus where the compositor is. Both are for tests.
pub fn run(sys: &Path, other: Option<String>) -> Result<(), String> {
    let systemd = Systemd::new()?;
    let watching = Systemd::new()?;
    let (events, queue) = channel();
    let cores = cores::find(sys);
    println!("{cores:?}");
    let mut mode = Mode::new(systemd, cores);
    mode.settings = settings::load(&settings::chosen());
    mode.known = settings::load(&settings::known());
    let mut kept = mode.known.clone();

    let removed = events.clone();
    thread::spawn(move || {
        let end = watching.watch(|unit| {
            if unit.starts_with("mesmer-game-") {
                let _ = removed.send(Event::Removed(unit));
            }
        });
        // without it nobody would notice the end of a game: stop, and let systemd put everything back
        eprintln!("the session bus is gone: {end:?}");
        std::process::exit(1);
    });
    let windows = events.clone();
    thread::spawn(move || {
        let end = compositor(other.as_deref(), |games| drop(windows.send(Event::Windows(games))));
        eprintln!("the compositor tells nothing about games: {end:?}");
    });
    let (clients, lists) = channel();
    let asked = events.clone();
    thread::spawn(move || {
        if let Err(error) = gamemode::run(asked, lists) {
            eprintln!("GameMode answers itself: {error}");
        }
    });
    // A connection of its own, set up beside the loop below: the first call can arrive before the setup is finished (it may be what
    // started us), and it is answered by the loop. On the same thread each would wait for the other.
    thread::spawn(move || {
        let bus = Builder::session()
            .and_then(|builder| builder.serve_at(PATH, Bus(events)))
            .and_then(|builder| builder.name(NAME))
            .and_then(Builder::build);
        match bus {
            Ok(_bus) => loop {
                thread::park();
            },
            Err(error) => {
                eprintln!("{NAME}: {error}");
                std::process::exit(1);
            }
        }
    });

    let mut comfort = Comfort::default();
    loop {
        comfort.set(mode.settings.on && mode.games.values().any(|game| game.front));
        if mode.known != kept {
            kept.clone_from(&mode.known);
            if let Err(error) = settings::save(&settings::known(), &kept) {
                eprintln!("the list of games was not saved: {error}");
            }
        }
        mode.bury();
        let _ = clients.send(mode.clients.values().cloned().collect());
        let wait = mode.until.map_or(Duration::MAX, |until| until.saturating_duration_since(Instant::now()));
        let event = match queue.recv_timeout(wait) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => {
                mode.time(Instant::now());
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        match event {
            Event::Start(game, answer) => {
                let result = mode.start(game);
                if let Ok(group) = &result {
                    // it can have ended before anybody was listening for it
                    if !mode.groups.exists(group) {
                        mode.ended(group, Instant::now());
                    }
                }
                if let Err(error) = &result {
                    eprintln!("{error}");
                }
                let _ = answer.send(result);
            }
            Event::Removed(group) => mode.ended(&group, Instant::now()),
            Event::Windows(games) => {
                if let Err(error) = mode.windows(games, Instant::now()) {
                    eprintln!("{error}");
                }
                let gone: Vec<String> = mode.games.keys().filter(|group| !mode.groups.exists(group)).cloned().collect();
                gone.iter().for_each(|group| mode.ended(group, Instant::now()));
            }
            Event::GameMode(call, process, requester, answer) => {
                let _ = answer.send(mode.gamemode(call, process, requester, Instant::now()));
            }
            Event::Status(answer) => {
                let (cache, fast, why) = match &mode.cores {
                    Cores::Split { cache, fast } => (Some(cache.to_string()), Some(fast.to_string()), String::new()),
                    Cores::Same(why) => (None, None, why.to_string()),
                };
                let games = mode.games.iter().map(|(group, game)| (group.clone(), game.title.clone(), game.front)).collect();
                let _ = answer.send(Status { cache, fast, why, games, limited: mode.limited.is_some(), settings: mode.settings.clone(), known: mode.known.clone() });
            }
            Event::Switch(on, answer) => {
                let settings = Settings { on, ..mode.settings.clone() };
                let _ = answer.send(chosen(&mut mode, settings));
            }
            Event::Choose(game, cores, answer) => {
                let mut settings = mode.settings.clone();
                match cores {
                    Some(cores) => settings.cores.insert(game, cores),
                    None => settings.cores.remove(&game),
                };
                let _ = answer.send(chosen(&mut mode, settings));
            }
        }
    }
}

/// Keeps what was chosen and does it.
fn chosen(mode: &mut Mode<Systemd>, settings: Settings) -> Result<(), String> {
    let file = settings::chosen();
    settings::save(&file, &settings).map_err(|error| format!("{}: {error}", file.display()))?;
    mode.choose(settings, Instant::now())
}

/// Calls `games` with the compositor's list, now and whenever it changes. Comes back when there is no such compositor: then
/// Mesmer Mode still works for games that are started with it.
fn compositor(other: Option<&str>, mut games: impl FnMut(Vec<Window>)) -> zbus::Result<()> {
    let bus = match other {
        Some(address) => Builder::address(address)?.build()?,
        None => connect()?,
    };
    let proxy = Proxy::new(&bus, "com.system76.CosmicComp", "/net/mesmerize/Games1", "net.mesmerize.Games1")?;
    let changes = proxy.receive_property_changed::<Vec<Window>>("Windows");
    games(proxy.get_property("Windows")?);
    for change in changes {
        if let Ok(list) = change.get() {
            games(list);
        }
    }
    Ok(())
}
