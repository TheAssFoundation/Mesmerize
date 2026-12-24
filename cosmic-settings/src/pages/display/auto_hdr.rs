// SPDX-License-Identifier: GPL-3.0-only
//! Mesmerize Auto HDR: the settings the compositor expands SDR content by on an HDR display.
//!
//! The store is the cosmic-config entry `net.mesmerize.AutoHdr` (v1); the compositor reads the same
//! files a fifth of a second later at most (`cosmic-comp/src/backend/render/auto_hdr.rs`), so every
//! change here is live. The compositor in turn lists the applications with windows on screen in the
//! state key `windows`, which is what the per-application list offers.

use std::collections::BTreeMap;

use cosmic::cosmic_config::{self, ConfigGet, ConfigSet};

pub const CONFIG_ID: &str = "net.mesmerize.AutoHdr";
const VERSION: u64 = 1;

/// Recommended highlight intensity in percent (the compositor's `INTENSITY`).
pub const INTENSITY: u32 = 75;
pub const INTENSITY_RANGE: std::ops::RangeInclusive<u32> = 0..=100;
/// cd/m² a reference white or a target peak can be set to by hand.
pub const REFERENCE_MIN: u32 = 80;
pub const PEAK_MIN: u32 = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    /// Every SDR surface instead of games and media.
    pub all: bool,
    pub intensity: u32,
    /// 0: the display's SDR brightness.
    pub reference_nits: u32,
    /// 0: the display's peak brightness.
    pub peak_nits: u32,
    pub wallpaper: bool,
    /// app id (lower case) -> always (true) or never (false).
    pub apps: BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: false,
            all: false,
            intensity: INTENSITY,
            reference_nits: 0,
            peak_nits: 0,
            wallpaper: false,
            apps: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// The recommended values. The switch itself and the per-application choices are the user's and stay.
    pub fn recommended(&self) -> Settings {
        Settings { enabled: self.enabled, apps: self.apps.clone(), ..Settings::default() }
    }

    pub fn is_recommended(&self) -> bool {
        *self == self.recommended()
    }
}

/// What the user chose for one application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Automatic,
    Always,
    Never,
}

impl Choice {
    pub const ALL: [Choice; 3] = [Choice::Automatic, Choice::Always, Choice::Never];
}

fn config() -> Option<cosmic_config::Config> {
    cosmic_config::Config::new(CONFIG_ID, VERSION).ok()
}

pub fn load_from(config: &cosmic_config::Config) -> Settings {
    let d = Settings::default();
    Settings {
        enabled: config.get("enabled").unwrap_or(d.enabled),
        all: config.get::<String>("scope").is_ok_and(|scope| scope == "all"),
        intensity: config.get::<u32>("intensity").map_or(d.intensity, |v| v.min(100)),
        reference_nits: config.get("reference_nits").unwrap_or(0),
        peak_nits: config.get("peak_nits").unwrap_or(0),
        wallpaper: config.get("wallpaper").unwrap_or(d.wallpaper),
        apps: config.get("apps").unwrap_or_default(),
    }
}

pub fn save_to(config: &cosmic_config::Config, s: &Settings) -> Result<(), cosmic_config::Error> {
    // the switch last: the compositor may look between two of these
    config.set("scope", if s.all { "all" } else { "media" }.to_string())?;
    config.set("intensity", s.intensity)?;
    config.set("reference_nits", s.reference_nits)?;
    config.set("peak_nits", s.peak_nits)?;
    config.set("wallpaper", s.wallpaper)?;
    config.set("apps", s.apps.clone())?;
    config.set("enabled", s.enabled)
}

pub fn load() -> Settings {
    config().map(|config| load_from(&config)).unwrap_or_default()
}

pub fn save(settings: &Settings) {
    match config() {
        Some(config) => {
            if let Err(why) = save_to(&config, settings) {
                tracing::error!(?why, "Auto HDR settings could not be saved");
            }
        }
        None => tracing::error!("no config directory for the Auto HDR settings"),
    }
}

/// The applications with windows on screen, as the compositor lists them: app id -> expanded now.
pub fn open_windows() -> BTreeMap<String, bool> {
    cosmic_config::Config::new_state(CONFIG_ID, VERSION)
        .and_then(|state| state.get("windows"))
        .unwrap_or_default()
}

/// One row of the per-application list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRow {
    /// As the compositor reports it (the stored choice is under its lower-case form).
    pub app_id: String,
    pub choice: Choice,
    /// `Some(expanded)` while it has a window on screen.
    pub open: Option<bool>,
}

/// The applications to list: those with a choice, and those with a window on screen.
pub fn app_rows(settings: &Settings, open: &BTreeMap<String, bool>) -> Vec<AppRow> {
    let mut rows: BTreeMap<String, AppRow> = BTreeMap::new();
    for (app_id, expanded) in open {
        let key = app_id.to_lowercase();
        let row = rows.entry(key).or_insert_with(|| AppRow {
            app_id: app_id.clone(),
            choice: Choice::Automatic,
            open: Some(false),
        });
        row.open = Some(row.open.unwrap_or(false) || *expanded);
    }
    for (app_id, always) in &settings.apps {
        let row = rows.entry(app_id.to_lowercase()).or_insert_with(|| AppRow {
            app_id: app_id.clone(),
            choice: Choice::Automatic,
            open: None,
        });
        row.choice = if *always { Choice::Always } else { Choice::Never };
    }
    rows.into_values().collect()
}

/// `settings` with the choice for one application changed.
pub fn choose(settings: &mut Settings, app_id: &str, choice: Choice) {
    let key = app_id.to_lowercase();
    match choice {
        Choice::Automatic => {
            settings.apps.remove(&key);
        }
        Choice::Always => {
            settings.apps.insert(key, true);
        }
        Choice::Never => {
            settings.apps.insert(key, false);
        }
    }
}

/// What the controls need to know of the displays: whether any shows HDR now, and the brightest SDR
/// white and peak among those that do (the range of the two sliders).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Displays {
    /// A display that can do HDR is connected.
    pub capable: bool,
    /// One is showing HDR now.
    pub active: bool,
    pub peak_nits: u32,
    pub sdr_nits: u32,
}

pub fn displays(
    state: Option<&super::hdr::HdrState>,
    sdr_nits_of: impl Fn(&str) -> u32,
) -> Displays {
    let mut d = Displays { capable: false, active: false, peak_nits: 0, sdr_nits: 0 };
    for (connector, output) in state.iter().flat_map(|state| state.outputs.iter()) {
        d.capable |= output.capable;
        if output.active {
            d.active = true;
            d.peak_nits = d.peak_nits.max(output.peak_nits);
            d.sdr_nits = d.sdr_nits.max(sdr_nits_of(connector));
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store of its own in the temporary folder, removed when dropped.
    struct Private(std::path::PathBuf);

    impl Drop for Private {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn private_config(name: &str) -> (Private, cosmic_config::Config) {
        let dir = std::env::temp_dir().join(format!("auto-hdr-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = cosmic_config::Config::with_custom_path(CONFIG_ID, VERSION, dir.clone()).unwrap();
        (Private(dir), config)
    }

    #[test]
    fn an_empty_store_is_the_recommended_settings_switched_off() {
        let (_dir, config) = private_config("empty");
        let s = load_from(&config);
        assert_eq!(s, Settings::default());
        assert!(!s.enabled && s.is_recommended());
    }

    #[test]
    fn what_is_saved_is_read_back_and_is_what_the_compositor_parses() {
        let (dir, config) = private_config("saved");
        let mut s = Settings { enabled: true, all: true, intensity: 60, reference_nits: 203, peak_nits: 1000, wallpaper: true, ..Settings::default() };
        choose(&mut s, "Firefox", Choice::Never);
        choose(&mut s, "my.game", Choice::Always);
        save_to(&config, &s).unwrap();
        assert_eq!(load_from(&config), s);
        // the files, as the compositor's parser expects them (cosmic-comp auto_hdr.rs `parse`)
        let read = |key: &str| std::fs::read_to_string(dir.0.join("cosmic").join(CONFIG_ID).join("v1").join(key)).unwrap();
        assert_eq!(read("enabled").trim(), "true");
        assert_eq!(read("scope").trim(), "\"all\"");
        assert_eq!(read("intensity").trim(), "60");
        assert_eq!(read("reference_nits").trim(), "203");
        assert_eq!(read("peak_nits").trim(), "1000");
        assert_eq!(read("wallpaper").trim(), "true");
        let apps: BTreeMap<String, bool> = ron::from_str(&read("apps")).unwrap();
        assert_eq!(apps, BTreeMap::from([("firefox".into(), false), ("my.game".into(), true)]));
    }

    #[test]
    fn reset_keeps_the_switch_and_the_applications() {
        let mut s = Settings { enabled: true, all: true, intensity: 20, reference_nits: 100, peak_nits: 600, wallpaper: true, ..Settings::default() };
        choose(&mut s, "mpv", Choice::Never);
        assert!(!s.is_recommended());
        let r = s.recommended();
        assert!(r.enabled && r.is_recommended());
        assert_eq!(r.apps, s.apps);
        assert_eq!((r.all, r.intensity, r.reference_nits, r.peak_nits, r.wallpaper), (false, INTENSITY, 0, 0, false));
    }

    #[test]
    fn the_list_has_open_windows_and_stored_choices() {
        let mut s = Settings::default();
        choose(&mut s, "mpv", Choice::Never);
        choose(&mut s, "closed.game", Choice::Always);
        let open = BTreeMap::from([("MPV".to_string(), false), ("firefox".to_string(), true)]);
        let rows = app_rows(&s, &open);
        let find = |id: &str| rows.iter().find(|row| row.app_id.eq_ignore_ascii_case(id)).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!((find("mpv").choice, find("mpv").open), (Choice::Never, Some(false)));
        assert_eq!((find("firefox").choice, find("firefox").open), (Choice::Automatic, Some(true)));
        assert_eq!((find("closed.game").choice, find("closed.game").open), (Choice::Always, None));
        choose(&mut s, "MPV", Choice::Automatic);
        assert!(!s.apps.contains_key("mpv"));
    }

    #[test]
    fn controls_follow_the_displays() {
        use super::super::hdr::{HdrOutputState, HdrState};
        let none = displays(None, |_| 0);
        assert!(!none.capable && !none.active);
        let mut state = HdrState::default();
        state.outputs.insert("HDMI-A-1".into(), HdrOutputState { capable: true, active: false, peak_nits: 1000, ..Default::default() });
        let off = displays(Some(&state), |_| 500);
        assert!(off.capable && !off.active);
        state.outputs.get_mut("HDMI-A-1").unwrap().active = true;
        state.outputs.insert("DP-1".into(), HdrOutputState::default());
        let on = displays(Some(&state), |connector| if connector == "HDMI-A-1" { 500 } else { 0 });
        assert_eq!(on, Displays { capable: true, active: true, peak_nits: 1000, sdr_nits: 500 });
    }
}
