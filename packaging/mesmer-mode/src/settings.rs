//! What the user chose, and which games there were. Settings shows both and changes the first, over the bus: nobody else writes here.

use crate::{cores::Cpus, mode::Game};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, env, fs, io, path::{Path, PathBuf}};

/// The cores a game gets. No choice is "automatic": the ones with the big cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cores {
    Cache,
    Fast,
    All,
}

impl Cores {
    /// For the game and for everybody else. `None`: nobody has to make room.
    pub fn divide(choice: Option<Self>, cache: &Cpus, fast: &Cpus) -> (Cpus, Option<Cpus>) {
        match choice {
            None | Some(Self::Cache) => (cache.clone(), Some(fast.clone())),
            Some(Self::Fast) => (fast.clone(), Some(cache.clone())),
            Some(Self::All) => (cache.with(fast), None),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub on: bool,
    /// By the game's id.
    pub cores: BTreeMap<String, Cores>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { on: true, cores: BTreeMap::new() }
    }
}

/// A game that was played here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub name: String,
    /// What its windows are called, in lower case: the refresh rate and the upscaling go by that, and it is not the same on Wayland and X11.
    pub windows: Vec<String>,
}

/// Returns whether that was news.
pub fn meet(known: &mut BTreeMap<String, Known>, game: &Game) -> bool {
    let entry = known.entry(game.id.clone()).or_default();
    let before = entry.clone();
    entry.name.clone_from(&game.name);
    for window in &game.windows {
        if !entry.windows.contains(window) {
            entry.windows.push(window.clone());
        }
    }
    *entry != before
}

/// `~/.config/mesmer-mode/settings.json`
pub fn chosen() -> PathBuf {
    folder("XDG_CONFIG_HOME", ".config").join("settings.json")
}

/// `~/.local/state/mesmer-mode/games.json`
pub fn known() -> PathBuf {
    folder("XDG_STATE_HOME", ".local/state").join("games.json")
}

fn folder(variable: &str, home: &str) -> PathBuf {
    let base = env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute());
    base.unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(home)).join("mesmer-mode")
}

/// What cannot be read counts as never written.
pub fn load<T: Default + DeserializeOwned>(file: &Path) -> T {
    match fs::read(file) {
        Ok(text) => serde_json::from_slice(&text).unwrap_or_else(|error| {
            eprintln!("{}: {error}", file.display());
            T::default()
        }),
        Err(_) => T::default(),
    }
}

/// Whole or not at all.
pub fn save(file: &Path, what: &impl Serialize) -> io::Result<()> {
    fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))?;
    let new = file.with_extension("new");
    fs::write(&new, serde_json::to_string_pretty(what)?)?;
    fs::rename(&new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_until_somebody_says_otherwise_and_kept() {
        let file = env::temp_dir().join(format!("mesmer-mode-settings-{}/a/settings.json", std::process::id()));
        assert!(load::<Settings>(&file).on);
        let settings = Settings { on: false, cores: [("steam:1".into(), Cores::Fast)].into() };
        save(&file, &settings).unwrap();
        assert_eq!(load::<Settings>(&file), settings);
        fs::write(&file, "{ broken").unwrap();
        assert!(load::<Settings>(&file).on);
        fs::write(&file, "{}").unwrap();
        assert!(load::<Settings>(&file).on);
        fs::remove_dir_all(file.ancestors().nth(2).unwrap()).unwrap();
    }

    #[test]
    fn one_game_two_windows() {
        let mut known = BTreeMap::new();
        let mut game = Game { id: "steam:5".into(), name: "Five".into(), windows: vec!["steam_app_5".into()], ..Game::default() };
        assert!(meet(&mut known, &game));
        assert!(!meet(&mut known, &game));
        game.windows = vec!["five.exe".into()];
        assert!(meet(&mut known, &game));
        assert_eq!(known["steam:5"].windows, ["steam_app_5", "five.exe"]);
    }

    #[test]
    fn who_gets_what() {
        let cpus = |text| Cpus::parse(text).unwrap();
        let (cache, fast) = (cpus("0-3"), cpus("4-7"));
        let divide = |choice| Cores::divide(choice, &cache, &fast);
        assert_eq!(divide(None), (cache.clone(), Some(fast.clone())));
        assert_eq!(divide(Some(Cores::Cache)), divide(None));
        assert_eq!(divide(Some(Cores::Fast)), (fast.clone(), Some(cache.clone())));
        assert_eq!(divide(Some(Cores::All)), (cpus("0-7"), None));
    }
}
