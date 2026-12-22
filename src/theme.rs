// TODO later...
// If configured to, run scripts in XDG_DATA_DIR/dark-mode.d/ or XDG_DATA_DIR/light-mode.d/
// when the theme is set to auto-export color palette, write to gtk3 / gtk4 / kde / ... css files
// read config file for lat/long

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::bail;
use chrono::{DateTime, Days, Local};
use cosmic::config::CosmicTk;
use cosmic::theme::CosmicTheme;
use cosmic_config::{ConfigGet, CosmicConfigEntry};
use cosmic_theme::{Theme, ThemeMode};

use geonames::GeoPosition;
use sunrise::{Coordinates, SolarDay, SolarEvent};
use tokio::time::Instant;
use tokio_stream::StreamExt;

#[derive(Debug)]
pub struct SunriseSunset {
    last_update: DateTime<Local>,
    sunrise: Instant,
    sunset: Instant,
    lat: f64,
    long: f64,
}

pub enum ThemeMsg {
    ThemeMode(String),
    /// true if dark
    Theme(bool),
    Tk(String),
}

impl SunriseSunset {
    pub fn new(lat: f64, long: f64, t: Option<DateTime<Local>>) -> anyhow::Result<Self> {
        let (system_t, instant_t, t) = if let Some(t) = t {
            let system_t = SystemTime::from(t);
            let system_now = SystemTime::now();
            let delta_t = system_t.duration_since(system_now)?;
            let instant_t = Instant::now()
                .checked_add(delta_t)
                .ok_or(anyhow::anyhow!("Could not calculate instant"))?;

            (system_t, instant_t, t)
        } else {
            (SystemTime::now(), Instant::now(), Local::now())
        };

        let naive_date = t.date_naive();
        let coords = Coordinates::new(lat, long).unwrap();
        let solar_day = SolarDay::new(coords, naive_date);
        let sunrise = solar_day.event_time(SolarEvent::Sunrise).timestamp();
        let sunset = solar_day.event_time(SolarEvent::Sunset).timestamp();

        let Some(sunrise) =
            UNIX_EPOCH.checked_add(std::time::Duration::from_secs(u64::try_from(sunrise)?))
        else {
            bail!("Failed to calculate sunrise time");
        };

        let Some(sunset) =
            UNIX_EPOCH.checked_add(std::time::Duration::from_secs(u64::try_from(sunset)?))
        else {
            bail!("Failed to calculate sunset time");
        };

        let st_to_instant = |now: SystemTime, st: SystemTime| -> anyhow::Result<Instant> {
            Ok(if st > now {
                instant_t
                    .checked_add(st.duration_since(now)?)
                    .ok_or(anyhow::anyhow!("Failed to convert system time to instant"))?
            } else {
                instant_t
                    .checked_sub(now.duration_since(st)?)
                    .ok_or(anyhow::anyhow!("Failed to convert system time to instant"))?
            })
        };

        Ok(Self {
            last_update: t,
            sunrise: st_to_instant(system_t, sunrise)?,
            sunset: st_to_instant(system_t, sunset)?,
            lat,
            long,
        })
    }

    pub fn is_dark(&self) -> anyhow::Result<bool> {
        if self.last_update.date_naive() != Local::now().date_naive() {
            bail!("SunriseSunset out of date");
        }

        let now = Instant::now();
        Ok(now < self.sunrise || now >= self.sunset)
    }

    pub fn next(&self) -> anyhow::Result<Instant> {
        let now = Instant::now();
        if self.sunrise.checked_duration_since(now).is_some() {
            Ok(self.sunrise)
        } else if self.sunset.checked_duration_since(now).is_some() {
            Ok(self.sunset)
        } else {
            bail!("SunriseSunset instants have already passed...");
        }
    }

    pub fn update_next(&mut self) -> anyhow::Result<Instant> {
        match self.next() {
            Ok(i) => Ok(i),
            Err(_) => {
                let Some(tomorrow) = self.last_update.checked_add_days(Days::new(1)) else {
                    bail!("Failed to calculate next date for theme auto-switch.");
                };
                *self = Self::new(self.lat, self.long, Some(tomorrow))?;
                self.next()
            }
        }
    }
}

pub async fn watch_theme(
    theme_mode_rx: &mut tokio::sync::mpsc::Receiver<ThemeMsg>,
    theme_cancel_rx: &mut tokio::sync::mpsc::Receiver<()>,
) -> anyhow::Result<()> {
    let mut override_until_next = false;

    let helper = ThemeMode::config()?;
    let mut theme_mode = match ThemeMode::get_entry(&helper) {
        Ok(t) => t,
        Err((errs, t)) => {
            for why in errs {
                log::error!("{why}");
            }
            t
        }
    };

    let tk_helper = CosmicTk::config()?;
    let mut tk = match CosmicTk::get_entry(&tk_helper) {
        Ok(t) => t,
        Err((errs, t)) => {
            for why in errs {
                if let cosmic_config::Error::GetKey(_, err) = &why
                    && err.kind() == std::io::ErrorKind::NotFound
                {
                    // No system default config installed; don't error
                    continue;
                }
                log::error!("{why}");
            }
            t
        }
    };

    set_gnome_button_layout(tk.show_maximize, tk.show_minimize);

    let light_helper = CosmicTheme::light_config()?;
    let dark_helper = CosmicTheme::dark_config()?;

    let theme = load_theme(if theme_mode.is_dark {
        &dark_helper
    } else {
        &light_helper
    });
    set_gnome_theme_look(&theme);
    sync_gnome_cursor_size();

    if tk.apply_theme_global {
        // Write the exports for both themes in case they have changed in the meantime
        let dark = match Theme::get_entry(&dark_helper) {
            Ok(t) => t,
            Err((errs, t)) => {
                for why in errs {
                    log::error!("{why}");
                }
                t
            }
        };
        _ = dark.write_exports();
        let light = match Theme::get_entry(&light_helper) {
            Ok(t) => t,
            Err((errs, t)) => {
                for why in errs {
                    log::error!("{why}");
                }
                t
            }
        };
        _ = light.write_exports();
        set_flatpak_overrides();

        if !theme_mode.auto_switch {
            let t = if theme_mode.is_dark { dark } else { light };
            if let Err(err) = t.apply_exports() {
                log::error!("Failed to apply COSMIC theme exports. {err:?}");
            }
        }

        set_gnome_desktop_interface(theme_mode.is_dark);
    } else if let Err(err) = Theme::reset_exports() {
        log::error!("Failed to reset the cosmic theme exports. {err:?}");
    }

    // TODO allow preference for config file instead?
    let geodata = crate::location::decode_geodata();
    let (_location_handle, location_updates) = crate::location::receive_timezones();
    futures::pin_mut!(location_updates);

    let (_time_handle, time_changes) = crate::time::watch_time_changes().await?;
    futures::pin_mut!(time_changes);

    // Track the most-recent coordinates so we can recompute sunrise/sunset after suspend or
    // wall-clock changes.
    let mut coords: Option<(f64, f64)> = None;
    let mut sunrise_sunset: Option<SunriseSunset> = None;
    loop {
        let sunset_deadline =
            if let Some(Some(s)) = theme_mode.auto_switch.then_some(sunrise_sunset.as_mut()) {
                Some(s.update_next()?)
            } else {
                None
            };

        let sleep = async move {
            if !theme_mode.auto_switch {
                std::future::pending().await
            } else if let Some(s) = sunset_deadline {
                tokio::time::sleep_until(s).await
            } else {
                std::future::pending().await
            }
        };

        tokio::select! {
            _ = theme_cancel_rx.recv() => {
                return Ok(());
            }

            changes = theme_mode_rx.recv() => {
                let Some(changes) = changes else {
                    bail!("Theme mode changes failed");
                };

                match changes {
                    ThemeMsg::ThemeMode(changes) => {
                        let auto_switch_prev = theme_mode.auto_switch;

                        let (errs, _) = theme_mode.update_keys(&helper, &[changes]);

                        for err in errs {
                            log::error!("Error updating the theme mode {err:?}");
                        }

                        override_until_next = sunrise_sunset.as_ref().is_some_and(|s| s.is_dark().is_ok_and(|s_is_dark| s_is_dark != theme_mode.is_dark));

                        if theme_mode.auto_switch && !auto_switch_prev {
                            let Some(is_dark) = sunrise_sunset.as_ref().and_then(|s| s.is_dark().ok()) else {
                                continue;
                            };

                            if let Err(err) = theme_mode.set_is_dark(&helper, is_dark) {
                                log::error!("Failed to update theme mode {err:?}");
                            }
                        }

                        let theme = load_theme(if theme_mode.is_dark {
                            &dark_helper
                        } else {
                            &light_helper
                        });
                        set_gnome_theme_look(&theme);

                        if tk.apply_theme_global {
                            if let Err(err) = theme.apply_exports() {
                                log::error!("Failed to apply COSMIC theme exports. {err:?}");
                            }

                            set_gnome_desktop_interface(theme_mode.is_dark);
                        }
                    },
                    ThemeMsg::Tk(changes) => {
                        let (errs, changes) = tk.update_keys(&tk_helper, &[changes]);

                        for err in errs {
                            log::error!("Error updating the theme toolkit config {err:?}");
                        }

                        if changes.contains(&"show_maximize") || changes.contains(&"show_minimize") {
                            set_gnome_button_layout(tk.show_maximize, tk.show_minimize);
                        }

                        if !changes.contains(&"apply_theme_global") {
                            continue;
                        }

                        if tk.apply_theme_global {
                            // Write the exports for both themes in case they have changed in the meantime
                            let dark = match Theme::get_entry(&dark_helper) {
                                Ok(t) => t,
                                Err((errs, t)) => {
                                    for why in errs {
                                        log::error!("{why}");
                                    }
                                    t
                                }
                            };
                            _ = dark.write_exports();
                            let light = match Theme::get_entry(&light_helper) {
                                Ok(t) => t,
                                Err((errs, t)) => {
                                    for why in errs {
                                        log::error!("{why}");
                                    }
                                    t
                                }
                            };
                            _ = light.write_exports();
                            set_flatpak_overrides();

                            let t = if theme_mode.is_dark { dark } else { light };
                            if let Err(err) = t.apply_exports() {
                                log::error!("Failed to apply COSMIC theme exports. {err:?}");
                            }

                            set_gnome_desktop_interface(theme_mode.is_dark);
                        } else if let Err(err) = Theme::reset_exports() {
                            log::error!("Failed to reset the cosmic theme exports. {err:?}");
                        }
                    },
                    ThemeMsg::Theme(is_dark) => {
                        let t = match Theme::get_entry(if is_dark {
                                &dark_helper
                            } else {
                                &light_helper
                            }) {
                                Ok(t) => t,
                                Err((errs, t)) => {
                                    for err in errs {
                                        log::error!("Failed to load the theme. {err:?}");
                                    }
                                    t
                                },
                            };
                        if theme_mode.is_dark == is_dark {
                            set_gnome_theme_look(&t);
                        }
                        if tk.apply_theme_global {
                            if let Err(err) = t.write_exports() {
                                log::error!("Failed to write COSMIC theme exports. {err:?}");
                            }
                            let theme_mode = match ThemeMode::get_entry(&helper) {
                                Ok(t) => t,
                                Err((errs, t)) => {
                                    for err in errs {
                                        log::error!("Failed to load the theme mode. {err:?}");
                                    }
                                    t
                                },
                            };
                            if theme_mode.is_dark == is_dark
                                && let Err(err) = t.apply_exports() {
                                    log::error!("Failed to apply COSMIC theme exports. {err:?}");
                                }

                            set_gnome_desktop_interface(theme_mode.is_dark);
                        }
                    }
                }


            }
            _ = sleep => {
                if !theme_mode.auto_switch || override_until_next {
                    override_until_next = false;
                    continue;
                }
                // update the theme mode
                let Some(is_dark) = sunrise_sunset.as_ref().and_then(|s| s.is_dark().ok()) else {
                    continue;
                };

                if let Err(err) = theme_mode.set_is_dark(&helper, is_dark) {
                    log::error!("Failed to update theme mode {err:?}");
                }
                set_gnome_theme_look(&load_theme(if theme_mode.is_dark {
                    &dark_helper
                } else {
                    &light_helper
                }));
                if tk.apply_theme_global {
                    let theme = match if theme_mode.is_dark {
                        Theme::get_entry(&dark_helper)
                    } else {
                        Theme::get_entry(&light_helper)
                    } {
                        Ok(t) => t,
                        Err((errs, t)) => {
                            for err in errs {
                                log::error!("{err}");
                            }
                            t
                        }
                    };
                    if let Err(err) = theme.apply_exports() {
                        log::error!("Failed to apply COSMIC theme exports. {err:?}");
                    }

                    set_gnome_desktop_interface(theme_mode.is_dark);
                }
            }
            location_update = location_updates.next() => {
                if override_until_next {
                    continue;
                }
                // set the next timer
                // update the theme if necessary
                let Some(location_result) = location_update else {
                    continue;
                };

                let Ok(new_timezone) = location_result else {
                    continue;
                };

                let Some(&GeoPosition { latitude, longitude }) = geodata.get(&new_timezone) else {
                    log::error!("no matching geodata for {new_timezone}");
                    continue;
                };

                coords = Some((latitude, longitude));
                match SunriseSunset::new(latitude, longitude, None) {
                    Ok(s) => {
                        sunrise_sunset = Some(s);
                    },
                    Err(err) => {
                        log::error!("Failed to calculate sunrise and sunset for current location {err:?}");
                        sunrise_sunset = None;
                        continue;
                    },
                };

                if !theme_mode.auto_switch {
                    continue;
                }

                let Some(is_dark) = sunrise_sunset.as_ref().unwrap().is_dark().ok() else {
                    continue;
                };

                if let Err(err) = theme_mode.set_is_dark(&helper, is_dark) {
                    log::error!("Failed to update theme mode {err:?}");
                }
                set_gnome_theme_look(&load_theme(if theme_mode.is_dark {
                    &dark_helper
                } else {
                    &light_helper
                }));
                if tk.apply_theme_global {
                    let theme = match if theme_mode.is_dark {
                        Theme::get_entry(&dark_helper)
                    } else {
                        Theme::get_entry(&light_helper)
                    } {
                        Ok(t) => t,
                        Err((errs, t)) => {
                            for err in errs {
                                log::error!("{err}");
                            }
                            t
                        }
                    };
                    if let Err(err) = theme.apply_exports() {
                        log::error!("Failed to apply COSMIC theme exports. {err:?}");
                    }

                    set_gnome_desktop_interface(theme_mode.is_dark);
                }
            }
            time_change = time_changes.next() => {
                let Some(time_change) = time_change else {
                    continue;
                };

                // Suspend/resume and wall-clock steps (NTP, manual) do not advance tokio's
                // monotonic `Instant` the same way. Recompute sunrise/sunset instants so the next
                // sleep deadline and current day/night evaluation match wall-clock time.
                let Some((latitude, longitude)) = coords else {
                    continue;
                };

                match SunriseSunset::new(latitude, longitude, None) {
                    Ok(s) => sunrise_sunset = Some(s),
                    Err(err) => {
                        log::error!("Failed to recalculate sunrise/sunset after {time_change:?}: {err:?}");
                        sunrise_sunset = None;
                        continue;
                    }
                };

                // If auto-switch isn't enabled, keep the timer state fresh and bail.
                if !theme_mode.auto_switch {
                    continue;
                }

                let Some(is_dark) = sunrise_sunset.as_ref().and_then(|s| s.is_dark().ok()) else {
                    continue;
                };

                // Expire manual override once the schedule catches up (important if we slept
                // across the boundary).
                if override_until_next && is_dark == theme_mode.is_dark {
                    override_until_next = false;
                }

                if override_until_next {
                    continue;
                }

                if theme_mode.is_dark != is_dark {
                    if let Err(err) = theme_mode.set_is_dark(&helper, is_dark) {
                        log::error!("Failed to update theme mode after {time_change:?}: {err:?}");
                        continue;
                    }

                    set_gnome_theme_look(&load_theme(if theme_mode.is_dark {
                        &dark_helper
                    } else {
                        &light_helper
                    }));
                    if tk.apply_theme_global {
                        let theme = match if theme_mode.is_dark {
                            Theme::get_entry(&dark_helper)
                        } else {
                            Theme::get_entry(&light_helper)
                        } {
                            Ok(t) => t,
                            Err((errs, t)) => {
                                for err in errs {
                                    log::error!("{err}");
                                }
                                t
                            }
                        };
                        if let Err(err) = Theme::apply_gtk(theme.is_dark) {
                            log::error!("Failed to apply the theme to gtk. {err:?}");
                        }

                        set_gnome_desktop_interface(theme_mode.is_dark);
                    }
                }
            }

        }
    }
}

fn load_theme(helper: &cosmic_config::Config) -> Theme {
    match Theme::get_entry(helper) {
        Ok(theme) => theme,
        Err((errs, theme)) => {
            for why in errs {
                log::error!("{why}");
            }
            theme
        }
    }
}

fn set_gnome_theme_look(theme: &Theme) {
    set_gnome_gtk_theme_for(theme.name.clone(), theme.is_dark);
    set_gnome_icon_theme(theme.icon_theme.clone());
    set_kde_icon_theme(theme.icon_theme.clone());
    set_gnome_font_name(theme.font.family.clone(), "font-name");
    set_gnome_font_name(theme.mono_font.family.clone(), "monospace-font-name");
}

/// Mirror cosmic-comp's `cursor_size` to GTK, for apps that draw their own cursor.
pub fn sync_gnome_cursor_size() {
    let size = cosmic_config::Config::new(crate::locale::COSMIC_COMP_ID, 1)
        .ok()
        .and_then(|config| config.get::<Option<u32>>(COSMIC_COMP_CURSOR_SIZE_KEY).ok())
        .flatten();

    tokio::spawn(async move {
        let size = size.map(|size| size.to_string());
        // `None` resets to the session default.
        let args = match &size {
            Some(size) => vec!["set", "org.gnome.desktop.interface", "cursor-size", size],
            None => vec!["reset", "org.gnome.desktop.interface", "cursor-size"],
        };

        let _res = tokio::process::Command::new("gsettings")
            .args(args)
            .status()
            .await;
    });
}

pub const COSMIC_COMP_CURSOR_SIZE_KEY: &str = "cursor_size";

fn set_gnome_button_layout(show_maximize: bool, show_minimize: bool) {
    tokio::spawn(async move {
        let layout = match (show_maximize, show_minimize) {
            (true, true) => ":minimize,maximize,close",
            (true, false) => ":maximize,close",
            (false, true) => ":minimize,close",
            (false, false) => ":close",
        };

        let _res = tokio::process::Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.wm.preferences",
                "button-layout",
                layout,
            ])
            .status()
            .await;
    });
}

fn set_gnome_desktop_interface(is_dark: bool) {
    let color_scheme = if is_dark {
        "prefer-dark"
    } else {
        "prefer-light"
    };

    tokio::spawn(async move {
        let _res = tokio::process::Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.interface",
                "color-scheme",
                color_scheme,
            ])
            .status()
            .await;

        // Follow the mode with the GTK theme too: adw-gtk3 as before, and any theme installed as a
        // "-Dark"/"-Light" pair (for example Mineral-Glass-Dark and Mineral-Glass-Light) switches to its twin.
        // Other themes are left alone.
        let current = gnome_gtk_theme().await;
        if let Some(theme) = gtk_theme_for_mode(&current, is_dark, gtk_theme_installed) {
            if theme != current {
                let _res = tokio::process::Command::new("gsettings")
                    .args(["set", "org.gnome.desktop.interface", "gtk-theme", &theme])
                    .status()
                    .await;
            }
        }

        set_kde_color_scheme(is_dark).await;
    });
}

/// Mesmerize's "KDE and Qt apps follow the theme" switch in COSMIC Settings > Appearance.
fn kde_follow() -> bool {
    dirs::config_dir()
        .map(|dir| dir.join("cosmic/net.mesmerize.Theme/v1/kde_follow"))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|value| value.trim() == "true")
}

async fn kde_config(file: &str, group: &str, key: &str) -> String {
    tokio::process::Command::new("kreadconfig6")
        .args(["--file", file, "--group", group, "--key", key])
        .output()
        .await
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_default()
}

/// Whether a KDE colour scheme of this name is installed.
fn kde_color_scheme_installed(name: &str) -> bool {
    if name.is_empty() || name.contains('/') {
        return false;
    }
    let file = format!("color-schemes/{name}.colors");
    let mut dirs: Vec<std::path::PathBuf> = dirs::data_dir().into_iter().collect();
    let data_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(
        data_dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(std::path::PathBuf::from),
    );
    dirs.iter().any(|dir| dir.join(&file).is_file())
}

/// The KDE colour scheme to use in this mode: the twin of a "-Dark"/"-Light" (or "Dark"/"Light") scheme, and
/// Breeze when nothing is set. `None` leaves the scheme alone.
fn kde_color_scheme_for_mode(
    current: &str,
    is_dark: bool,
    installed: impl Fn(&str) -> bool,
) -> Option<String> {
    if current.is_empty() {
        let breeze = if is_dark { "BreezeDark" } else { "BreezeLight" };
        return installed(breeze).then(|| breeze.to_owned());
    }
    twin_for_mode(current, is_dark).filter(|twin| installed(twin))
}

/// With the switch on, KDE and Qt apps switch colour scheme with the COSMIC mode.
async fn set_kde_color_scheme(is_dark: bool) {
    if !kde_follow() {
        return;
    }
    let current = kde_config("kdeglobals", "General", "ColorScheme").await;
    let Some(scheme) = kde_color_scheme_for_mode(&current, is_dark, kde_color_scheme_installed)
    else {
        return;
    };
    if scheme != current {
        // plasma-apply-colorscheme writes the colours into kdeglobals and tells running KDE apps.
        let _res = tokio::process::Command::new("plasma-apply-colorscheme")
            .arg(&scheme)
            .status()
            .await;
    }
}

/// With the switch on, KDE and Qt apps use COSMIC's icon theme.
fn set_kde_icon_theme(theme: String) {
    if theme.is_empty() || !kde_follow() {
        return;
    }
    tokio::spawn(async move {
        if kde_config("kdeglobals", "Icons", "Theme").await != theme {
            let _res = tokio::process::Command::new("kwriteconfig6")
                .args([
                    "--file",
                    "kdeglobals",
                    "--group",
                    "Icons",
                    "--key",
                    "Theme",
                    &theme,
                ])
                .status()
                .await;
        }
    });
}

/// A COSMIC theme with a GTK theme of the same name (spaces as dashes, so "Mineral Glass Dark" ->
/// "Mineral-Glass-Dark") sets that GTK theme when installed. The name it set is remembered, so picking a theme
/// without one afterwards puts GTK back to adw-gtk3 (or leaves it alone when adw-gtk3 is not installed);
/// a GTK theme the user chose is never replaced by this.
fn set_gnome_gtk_theme_for(theme_name: String, is_dark: bool) {
    tokio::spawn(async move {
        let current = gnome_gtk_theme().await;
        let marker =
            dirs::state_dir().map(|dir| dir.join("cosmic-settings-daemon/gtk-theme-followed"));
        let followed = marker
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|name| name.trim().to_owned());
        let Some(choice) = gtk_theme_for_name(
            &theme_name,
            &current,
            is_dark,
            followed.as_deref(),
            gtk_theme_installed,
        ) else {
            return;
        };
        if let Some(path) = &marker {
            match &choice {
                GtkChoice::Follow(name) => {
                    _ = path.parent().map(std::fs::create_dir_all);
                    _ = std::fs::write(path, name);
                }
                GtkChoice::Revert(_) => _ = std::fs::remove_file(path),
            }
        }
        let (GtkChoice::Follow(name) | GtkChoice::Revert(name)) = choice;
        if name != current {
            let _res = tokio::process::Command::new("gsettings")
                .args(["set", "org.gnome.desktop.interface", "gtk-theme", &name])
                .status()
                .await;
        }
    });
}

async fn gnome_gtk_theme() -> String {
    tokio::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .output()
        .await
        .ok()
        .filter(|output| output.status.success())
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .trim_matches('\'')
                .to_owned()
        })
        .unwrap_or_default()
}

#[derive(Debug, PartialEq)]
enum GtkChoice {
    /// The GTK theme named like the COSMIC theme.
    Follow(String),
    /// Back to adw-gtk3 after leaving a theme that was followed by name.
    Revert(String),
}

fn gtk_theme_for_name(
    theme_name: &str,
    current: &str,
    is_dark: bool,
    followed: Option<&str>,
    installed: impl Fn(&str) -> bool,
) -> Option<GtkChoice> {
    let named = theme_name.split_whitespace().collect::<Vec<_>>().join("-");
    if !named.is_empty() && installed(&named) {
        return Some(GtkChoice::Follow(named));
    }
    if followed.is_some_and(|name| !name.is_empty() && name == current) {
        let adw = if is_dark { "adw-gtk3-dark" } else { "adw-gtk3" };
        return installed(adw).then(|| GtkChoice::Revert(adw.to_owned()));
    }
    None
}

/// Whether a GTK theme of this name is installed in any theme folder GTK searches.
fn gtk_theme_installed(name: &str) -> bool {
    if name.is_empty() || name.contains('/') {
        return false;
    }
    let mut dirs = Vec::new();
    if let Some(home) = std::env::home_dir() {
        dirs.push(home.join(".themes"));
    }
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".local/share")));
    dirs.extend(data_home.map(|dir| dir.join("themes")));
    let data_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(
        data_dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(|d| Path::new(d).join("themes")),
    );
    dirs.iter().any(|dir| dir.join(name).is_dir())
}

/// The GTK theme to use in this mode, given the current one. `None` leaves the setting alone.
fn gtk_theme_for_mode(
    current: &str,
    is_dark: bool,
    installed: impl Fn(&str) -> bool,
) -> Option<String> {
    let adw = if is_dark { "adw-gtk3-dark" } else { "adw-gtk3" };
    if current.is_empty() || current == "adw-gtk3" || current == "adw-gtk3-dark" {
        return installed(adw).then(|| adw.to_owned());
    }
    twin_for_mode(current, is_dark).filter(|twin| installed(twin))
}

/// "<base><sep><Dark|Light>" in any letter case, with "-", "_" or no separator: the same name for `is_dark`.
/// `None` when the name has no such suffix.
fn twin_for_mode(current: &str, is_dark: bool) -> Option<String> {
    let lower = current.to_ascii_lowercase();
    let (stem_len, suffix) = ["dark", "light"].iter().find_map(|s| {
        lower
            .strip_suffix(s)
            .map(|rest| (rest.len(), &current[rest.len()..]))
    })?;
    let base = &current[..stem_len];
    if base.is_empty() {
        return None;
    }
    let want = if is_dark { "dark" } else { "light" };
    let cased = if suffix.chars().all(|c| c.is_ascii_uppercase()) {
        want.to_ascii_uppercase()
    } else if suffix.starts_with(|c: char| c.is_ascii_uppercase()) {
        let mut w = want.to_owned();
        w[..1].make_ascii_uppercase();
        w
    } else {
        want.to_owned()
    };
    Some(format!("{base}{cased}"))
}

fn set_gnome_icon_theme(theme: String) {
    tokio::spawn(async move {
        let _res = tokio::process::Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.interface",
                "icon-theme",
                theme.as_str(),
            ])
            .status()
            .await;
    });
}

fn set_gnome_font_name(family: String, font_key: &str) {
    let font_key = font_key.to_owned();

    tokio::spawn(async move {
        // Retrieve the current font size for the given GNOME font key. Omitting
        // this may break apps that expect a full Pango font description like
        // VTE terminals.
        let size = get_gnome_font_size(&font_key).await;
        let font_name = format!("{family} {size}");

        let _res = tokio::process::Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.interface",
                &font_key,
                font_name.as_str(),
            ])
            .status()
            .await;
    });
}

async fn get_gnome_font_size(key: &str) -> String {
    let current = tokio::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", key])
        .output()
        .await
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned());

    current
        .as_deref()
        .and_then(font_description_size)
        // Fallback to default COSMIC text/interface font size (14px) converted
        // to Pango points at 96 DPI.
        .unwrap_or("10.5")
        .to_owned()
}

fn font_description_size(description: &str) -> Option<&str> {
    let (_, size) = description.trim().rsplit_once(' ')?;
    let number = size.strip_suffix("px").unwrap_or(size);
    let value: f64 = number.parse().ok()?;

    (value.is_finite() && value > 0.0).then_some(size)
}

fn set_flatpak_overrides() {
    let paths_to_expose = vec!["xdg-config/gtk-4.0:ro", "xdg-config/gtk-3.0:ro"];

    tokio::spawn(async {
        // Unset incorrectly-defined platform theme.
        if let Some(mut overrides_path) = std::env::home_dir() {
            overrides_path = overrides_path.join(".local/share/flatpak/overrides/global");
            if let Ok(mut overrides) = tokio::fs::read_to_string(&overrides_path).await {
                overrides = overrides.replace("\nQT_QPA_PLATFORMTHEME=kde", "");
                _ = tokio::fs::write(&overrides_path, overrides.as_bytes()).await;
            }
        }

        for path in paths_to_expose {
            _ = tokio::process::Command::new("flatpak")
                .arg("override")
                .arg("--user")
                .arg("--filesystem")
                .arg(path)
                .status()
                .await;
        }
    });
}

#[cfg(test)]
mod gtk_twin_tests {
    use super::gtk_theme_for_mode;

    fn has(names: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |name| names.contains(&name)
    }

    #[test]
    fn dark_light_pairs_switch_to_their_twin() {
        let installed = has(&[
            "Mineral-Glass-Dark",
            "Mineral-Glass-Light",
            "adw-gtk3",
            "adw-gtk3-dark",
        ]);
        assert_eq!(
            gtk_theme_for_mode("Mineral-Glass-Dark", false, &installed).as_deref(),
            Some("Mineral-Glass-Light")
        );
        assert_eq!(
            gtk_theme_for_mode("Mineral-Glass-Light", true, &installed).as_deref(),
            Some("Mineral-Glass-Dark")
        );
        assert_eq!(
            gtk_theme_for_mode("Mineral-Glass-Dark", true, &installed).as_deref(),
            Some("Mineral-Glass-Dark")
        );
    }

    #[test]
    fn adw_gtk3_keeps_the_old_behaviour() {
        let installed = has(&["adw-gtk3", "adw-gtk3-dark"]);
        assert_eq!(
            gtk_theme_for_mode("adw-gtk3", true, &installed).as_deref(),
            Some("adw-gtk3-dark")
        );
        assert_eq!(
            gtk_theme_for_mode("adw-gtk3-dark", false, &installed).as_deref(),
            Some("adw-gtk3")
        );
        assert_eq!(
            gtk_theme_for_mode("", true, &installed).as_deref(),
            Some("adw-gtk3-dark")
        );
        assert_eq!(gtk_theme_for_mode("", true, has(&[])), None);
    }

    #[test]
    fn other_themes_and_missing_twins_are_left_alone() {
        let installed = has(&["Some-Dark", "Breeze"]);
        assert_eq!(gtk_theme_for_mode("Breeze", true, &installed), None);
        assert_eq!(gtk_theme_for_mode("Some-Dark", false, &installed), None);
        assert_eq!(gtk_theme_for_mode("Dark", false, has(&["Light"])), None);
    }

    #[test]
    fn suffix_case_and_separator_are_kept() {
        let installed = has(&["Foo_light", "BAR-LIGHT", "BazLight"]);
        assert_eq!(
            gtk_theme_for_mode("Foo_dark", false, &installed).as_deref(),
            Some("Foo_light")
        );
        assert_eq!(
            gtk_theme_for_mode("BAR-DARK", false, &installed).as_deref(),
            Some("BAR-LIGHT")
        );
        assert_eq!(
            gtk_theme_for_mode("BazDark", false, &installed).as_deref(),
            Some("BazLight")
        );
    }
}

#[cfg(test)]
mod gtk_name_tests {
    use super::{GtkChoice, gtk_theme_for_name};

    fn has(names: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |name| names.contains(&name)
    }
    const ALL: &[&str] = &[
        "Mineral-Glass-Dark",
        "Mineral-Glass-Light",
        "adw-gtk3",
        "adw-gtk3-dark",
    ];

    #[test]
    fn a_theme_named_like_a_gtk_theme_sets_it() {
        let pick = |name, dark| gtk_theme_for_name(name, "adw-gtk3-dark", dark, None, has(ALL));
        assert_eq!(
            pick("Mineral Glass Dark", true),
            Some(GtkChoice::Follow("Mineral-Glass-Dark".into()))
        );
        assert_eq!(
            pick("Mineral Glass Light", false),
            Some(GtkChoice::Follow("Mineral-Glass-Light".into()))
        );
        assert_eq!(
            pick("  Mineral  Glass Dark ", true),
            Some(GtkChoice::Follow("Mineral-Glass-Dark".into()))
        );
    }

    #[test]
    fn leaving_a_followed_theme_goes_back_to_adw_gtk3() {
        let followed = Some("Mineral-Glass-Dark");
        assert_eq!(
            gtk_theme_for_name(
                "COSMIC Dark",
                "Mineral-Glass-Dark",
                true,
                followed,
                has(ALL)
            ),
            Some(GtkChoice::Revert("adw-gtk3-dark".into()))
        );
        assert_eq!(
            gtk_theme_for_name(
                "COSMIC Light",
                "Mineral-Glass-Dark",
                false,
                followed,
                has(ALL)
            ),
            Some(GtkChoice::Revert("adw-gtk3".into()))
        );
        // adw-gtk3 not installed: leave it.
        assert_eq!(
            gtk_theme_for_name(
                "COSMIC Dark",
                "Mineral-Glass-Dark",
                true,
                followed,
                has(&["Mineral-Glass-Dark"])
            ),
            None
        );
    }

    #[test]
    fn a_users_own_gtk_choice_is_kept() {
        // not set by name (no marker), or changed by the user since then
        assert_eq!(
            gtk_theme_for_name("COSMIC Dark", "Orchis-Dark", true, None, has(ALL)),
            None
        );
        assert_eq!(
            gtk_theme_for_name(
                "COSMIC Dark",
                "Orchis-Dark",
                true,
                Some("Mineral-Glass-Dark"),
                has(ALL)
            ),
            None
        );
        // no GTK theme of that name installed
        assert_eq!(
            gtk_theme_for_name(
                "Mineral Glass Dark",
                "adw-gtk3-dark",
                true,
                None,
                has(&["adw-gtk3-dark"])
            ),
            None
        );
        assert_eq!(
            gtk_theme_for_name("", "adw-gtk3-dark", true, None, has(ALL)),
            None
        );
        // a name with a path in it is never treated as installed
        assert!(!super::gtk_theme_installed("../Mineral-Glass-Dark"));
    }
}

#[cfg(test)]
mod kde_scheme_tests {
    use super::kde_color_scheme_for_mode as pick;

    fn has(names: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |name| names.contains(&name)
    }

    #[test]
    fn twins_switch_with_the_mode() {
        let installed = has(&[
            "MineralGlassDark",
            "MineralGlassLight",
            "BreezeDark",
            "BreezeLight",
        ]);
        assert_eq!(
            pick("MineralGlassDark", false, &installed).as_deref(),
            Some("MineralGlassLight")
        );
        assert_eq!(
            pick("MineralGlassLight", true, &installed).as_deref(),
            Some("MineralGlassDark")
        );
        assert_eq!(
            pick("BreezeLight", true, &installed).as_deref(),
            Some("BreezeDark")
        );
        // already right: the same name, which the caller does not reapply
        assert_eq!(
            pick("BreezeDark", true, &installed).as_deref(),
            Some("BreezeDark")
        );
    }

    #[test]
    fn nothing_set_means_breeze() {
        assert_eq!(
            pick("", true, has(&["BreezeDark"])).as_deref(),
            Some("BreezeDark")
        );
        assert_eq!(pick("", false, has(&["BreezeDark"])), None);
    }

    #[test]
    fn schemes_without_a_twin_are_left_alone() {
        let installed = has(&["BlackGlass", "KvAdaptaDark", "BreezeClassic"]);
        assert_eq!(pick("BlackGlass", false, &installed), None);
        assert_eq!(pick("BreezeClassic", true, &installed), None);
        assert_eq!(pick("KvAdaptaDark", false, &installed), None);
    }
}
