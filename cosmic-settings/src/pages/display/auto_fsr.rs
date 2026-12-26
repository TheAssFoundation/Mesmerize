// SPDX-License-Identifier: GPL-3.0-only
//! Mesmerize Auto FSR: fullscreen games and films smaller than the screen are enlarged by AMD FSR 4.
//!
//! The store is the cosmic-config entry `net.mesmerize.AutoFsr` (v1), read live by the compositor
//! (`cosmic-comp/src/backend/render/auto_fsr.rs`), which tells what it is doing in the state key `status`.

use std::{collections::BTreeMap, path::Path};

use cosmic::cosmic_config::{self, ConfigGet, ConfigSet};
use serde::Deserialize;

pub use super::auto_hdr::Choice;

pub const CONFIG_ID: &str = "net.mesmerize.AutoFsr";
const VERSION: u64 = 1;
/// The upscaler and AMD's library as the package installs them, and the variables the compositor's tests name others with.
const PARTS: [(&str, &str); 2] = [
    ("MESMERIZE_UPSCALER", "/usr/lib/cosmic-hdr/mesmerize-upscaler"),
    ("MESMERIZE_FSR_LIBRARY", "/usr/lib/cosmic-hdr/fsr/amd_fidelityfx_upscaler_vk.dll"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub games: bool,
    pub media: bool,
    /// Percent.
    pub sharpness: u32,
    /// app id (lower case) -> always (true) or never (false).
    pub apps: BTreeMap<String, bool>,
}

impl Settings {
    pub fn on(&self) -> bool {
        self.games || self.media
    }

    /// The switches are the user's and stay.
    pub fn recommended(&self) -> Settings {
        Settings { games: self.games, media: self.media, ..Settings::default() }
    }

    pub fn is_recommended(&self) -> bool {
        *self == self.recommended()
    }

    pub fn choose(&mut self, app_id: &str, choice: Choice) {
        let key = app_id.to_lowercase();
        match choice {
            Choice::Automatic => self.apps.remove(&key),
            Choice::Always => self.apps.insert(key, true),
            Choice::Never => self.apps.insert(key, false),
        };
    }

    /// The applications to list: those with a choice, and those with a window on screen.
    pub fn rows(&self, open: &BTreeMap<String, bool>) -> Vec<(String, Choice)> {
        let mut names: BTreeMap<String, String> =
            self.apps.keys().map(|app_id| (app_id.clone(), app_id.clone())).collect();
        names.extend(open.keys().map(|app_id| (app_id.to_lowercase(), app_id.clone())));
        names
            .into_iter()
            .map(|(key, name)| {
                let choice = match self.apps.get(&key) {
                    None => Choice::Automatic,
                    Some(true) => Choice::Always,
                    Some(false) => Choice::Never,
                };
                (name, choice)
            })
            .collect()
    }
}

fn config() -> Option<cosmic_config::Config> {
    cosmic_config::Config::new(CONFIG_ID, VERSION).ok()
}

fn load_from(config: &cosmic_config::Config) -> Settings {
    Settings {
        games: config.get("games").unwrap_or_default(),
        media: config.get("media").unwrap_or_default(),
        sharpness: config.get::<u32>("sharpness").unwrap_or_default().min(100),
        apps: config.get("apps").unwrap_or_default(),
    }
}

fn save_to(config: &cosmic_config::Config, s: &Settings) -> Result<(), cosmic_config::Error> {
    config.set("sharpness", s.sharpness)?;
    config.set("apps", s.apps.clone())?;
    config.set("games", s.games)?;
    config.set("media", s.media)
}

pub fn load() -> Settings {
    config().map(|config| load_from(&config)).unwrap_or_default()
}

pub fn save(settings: &Settings) {
    if let Some(Err(why)) = config().map(|config| save_to(&config, settings)) {
        tracing::error!(?why, "Auto FSR settings could not be saved");
    }
}

/// Whether what does the work is there.
pub fn installed() -> bool {
    PARTS.iter().all(|(variable, path)| match std::env::var_os(variable) {
        Some(path) => Path::new(&path).exists(),
        None => Path::new(path).exists(),
    })
}

/// What the compositor says it is doing (`status::Text` there).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Status {
    /// `active`, `idle`, `native`, `colour`, `own` or `failed`; empty: nothing yet.
    pub state: String,
    pub detail: String,
    pub app: String,
    pub source: (u32, u32),
    pub target: (u32, u32),
    pub gpu_ms: f32,
    pub memory_mib: u32,
}

pub fn status() -> Status {
    cosmic_config::Config::new_state(CONFIG_ID, VERSION)
        .and_then(|state| state.get("status"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_and_neutral_until_chosen() {
        let s = Settings::default();
        assert!(!s.on() && s.is_recommended());
        assert!(Settings { games: true, ..Settings::default() }.is_recommended());
        assert!(!Settings { sharpness: 20, ..Settings::default() }.is_recommended());
    }

    #[test]
    fn choices_are_kept_in_lower_case_and_can_be_taken_back() {
        let mut s = Settings::default();
        s.choose("Steam_App_1", Choice::Never);
        assert_eq!(s.apps, BTreeMap::from([("steam_app_1".into(), false)]));
        let open = BTreeMap::from([("Steam_App_1".into(), true), ("mpv".into(), false)]);
        assert_eq!(s.rows(&open), [("mpv".into(), Choice::Automatic), ("Steam_App_1".into(), Choice::Never)]);
        s.choose("steam_app_1", Choice::Automatic);
        assert!(s.apps.is_empty());
    }

    /// The text the compositor's test `the_status_is_what_settings_reads` produces.
    #[test]
    fn reads_what_the_compositor_writes() {
        let text = "(state:\"active\",detail:\"\",app:\"a \\\"game\\\"\",source:(1920,1080),target:(3840,2160),gpu_ms:6.0,memory_mib:301)";
        let status: Status = ron::from_str(text).unwrap();
        assert_eq!((status.state.as_str(), status.app.as_str()), ("active", "a \"game\""));
        assert_eq!((status.source, status.target, status.gpu_ms), ((1920, 1080), (3840, 2160), 6.0));
    }

    #[test]
    fn what_is_saved_is_loaded() {
        let dir = std::env::temp_dir().join(format!("auto-fsr-test-{}", std::process::id()));
        let config = cosmic_config::Config::with_custom_path(CONFIG_ID, VERSION, dir.clone()).unwrap();
        let s = Settings { games: true, media: false, sharpness: 30, apps: BTreeMap::from([("mpv".into(), true)]) };
        save_to(&config, &s).unwrap();
        assert_eq!(load_from(&config), s);
        // plain values in the files, as the compositor reads them
        let file = |key: &str| std::fs::read_to_string(dir.join(format!("cosmic/{CONFIG_ID}/v1/{key}"))).unwrap();
        assert_eq!((file("games").trim(), file("sharpness").trim()), ("true", "30"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
