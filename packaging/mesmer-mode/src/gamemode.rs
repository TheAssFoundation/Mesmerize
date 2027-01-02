//! GameMode's place on the session bus (`com.feralinteractive.GameMode`). Programs that know GameMode ask it to speed a game up; they
//! ask Mesmer Mode now, and notice no difference. The calls and their answers are those of GameMode 1.8.2 by Feral Interactive and
//! the GameMode contributors (BSD-3-Clause, https://github.com/FeralInteractive/gamemode); no code of its daemon is in here.

use crate::service::{Bus, Event};
use std::{
    collections::BTreeMap,
    fs,
    os::fd::AsRawFd,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use zbus::{
    block_on,
    blocking::connection::Builder,
    object_server::SignalEmitter,
    zvariant::{OwnedFd, OwnedObjectPath},
};

const NAME: &str = "com.feralinteractive.GameMode";
const PATH: &str = "/com/feralinteractive/GameMode";

/// What GameMode's own answers are called in its `gamemode_client.h`.
pub const DONE: i32 = 0;
pub const FAILED: i32 = -1;

/// A program that registered itself, or that somebody registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub process: i32,
    pub requester: i32,
    pub executable: String,
    /// Seconds since 1970.
    pub since: u64,
}

impl Client {
    pub fn new(process: i32, requester: i32) -> Self {
        let executable = fs::read_link(format!("/proc/{process}/exe")).map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        Self { process, requester, executable, since }
    }

    fn path(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(format!("{PATH}/Games/{}", self.process.unsigned_abs())).expect("digits are a path")
    }
}

pub enum Call {
    Register,
    Unregister,
    Query,
}

struct GameMode {
    bus: Bus,
    clients: Arc<Mutex<Vec<Client>>>,
}

impl GameMode {
    fn call(&self, call: Call, process: i32, requester: i32) -> i32 {
        self.bus.ask(|answer| Event::GameMode(call, process, requester, answer)).unwrap_or(FAILED)
    }

    fn by_fd(&self, call: Call, process: &OwnedFd, requester: &OwnedFd) -> i32 {
        match (process_of(process), process_of(requester)) {
            (Some(process), Some(requester)) => self.call(call, process, requester),
            _ => FAILED,
        }
    }
}

/// The process a pidfd stands for, as we see it: this is how a program in a container names one.
fn process_of(fd: &OwnedFd) -> Option<i32> {
    let about = fs::read_to_string(format!("/proc/self/fdinfo/{}", fd.as_raw_fd())).ok()?;
    about.lines().find_map(|line| line.strip_prefix("Pid:"))?.trim().parse().ok().filter(|process| *process > 0)
}

#[zbus::interface(name = "com.feralinteractive.GameMode")]
impl GameMode {
    fn register_game(&self, process: i32) -> i32 {
        self.call(Call::Register, process, process)
    }

    fn unregister_game(&self, process: i32) -> i32 {
        self.call(Call::Unregister, process, process)
    }

    fn query_status(&self, process: i32) -> i32 {
        self.call(Call::Query, process, process)
    }

    #[zbus(name = "RegisterGameByPID")]
    fn register_game_by_pid(&self, caller: i32, game: i32) -> i32 {
        self.call(Call::Register, game, caller)
    }

    #[zbus(name = "UnregisterGameByPID")]
    fn unregister_game_by_pid(&self, caller: i32, game: i32) -> i32 {
        self.call(Call::Unregister, game, caller)
    }

    #[zbus(name = "QueryStatusByPID")]
    fn query_status_by_pid(&self, caller: i32, game: i32) -> i32 {
        self.call(Call::Query, game, caller)
    }

    // the other way round than by number: GameMode reads the game first here
    #[zbus(name = "RegisterGameByPIDFd")]
    fn register_game_by_pidfd(&self, game: OwnedFd, caller: OwnedFd) -> i32 {
        self.by_fd(Call::Register, &game, &caller)
    }

    #[zbus(name = "UnregisterGameByPIDFd")]
    fn unregister_game_by_pidfd(&self, game: OwnedFd, caller: OwnedFd) -> i32 {
        self.by_fd(Call::Unregister, &game, &caller)
    }

    #[zbus(name = "QueryStatusByPIDFd")]
    fn query_status_by_pidfd(&self, game: OwnedFd, caller: OwnedFd) -> i32 {
        self.by_fd(Call::Query, &game, &caller)
    }

    /// There is no configuration to read again.
    fn refresh_config(&self) -> i32 {
        DONE
    }

    fn list_games(&self) -> Vec<(i32, OwnedObjectPath)> {
        self.clients.lock().unwrap().iter().map(|client| (client.process, client.path())).collect()
    }

    #[zbus(property)]
    fn client_count(&self) -> i32 {
        self.clients.lock().unwrap().len().try_into().unwrap_or(i32::MAX)
    }

    #[zbus(signal)]
    async fn game_registered(emitter: &SignalEmitter<'_>, process: i32, path: OwnedObjectPath) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn game_unregistered(emitter: &SignalEmitter<'_>, process: i32, path: OwnedObjectPath) -> zbus::Result<()>;
}

#[zbus::interface(name = "com.feralinteractive.GameMode.Game")]
impl Client {
    #[zbus(property)]
    fn process_id(&self) -> i32 {
        self.process
    }

    #[zbus(property)]
    fn executable(&self) -> String {
        self.executable.clone()
    }

    #[zbus(property)]
    fn requester(&self) -> i32 {
        self.requester
    }

    #[zbus(property)]
    fn timestamp(&self) -> u64 {
        self.since
    }
}

/// Answers for GameMode and tells who came and went. Comes back when there is no place: as long as GameMode itself is installed and runs,
/// both go on side by side.
pub fn run(events: Sender<Event>, lists: Receiver<Vec<Client>>) -> zbus::Result<()> {
    let clients = Arc::new(Mutex::new(Vec::new()));
    let gamemode = GameMode { bus: Bus(events), clients: clients.clone() };
    let bus = Builder::session()?.serve_at(PATH, gamemode)?.name(NAME)?.build()?;
    let here = bus.object_server().interface::<_, GameMode>(PATH)?;
    for list in lists {
        let old: BTreeMap<i32, Client> = clients.lock().unwrap().iter().map(|client| (client.process, client.clone())).collect();
        let new: BTreeMap<i32, Client> = list.iter().map(|client| (client.process, client.clone())).collect();
        for client in old.values().filter(|client| !new.contains_key(&client.process)) {
            let _ = bus.object_server().remove::<Client, _>(client.path());
            let _ = block_on(GameMode::game_unregistered(here.signal_emitter(), client.process, client.path()));
        }
        *clients.lock().unwrap() = list;
        for client in new.values().filter(|client| !old.contains_key(&client.process)) {
            let _ = bus.object_server().at(client.path(), client.clone());
            let _ = block_on(GameMode::game_registered(here.signal_emitter(), client.process, client.path()));
        }
        if old.len() != new.len() {
            let _ = block_on(here.get().client_count_changed(here.signal_emitter()));
        }
    }
    Ok(())
}
