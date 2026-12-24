// SPDX-License-Identifier: GPL-3.0-only
//! Mesmerize Auto HDR: which SDR surfaces are expanded into the headroom of an HDR output, and how far.
//!
//! The settings are the store `net.mesmerize.AutoHdr` (cosmic-config layout, one file per key under
//! `$XDG_CONFIG_HOME/cosmic/net.mesmerize.AutoHdr/v1/`), written by Settings > Displays and read here
//! the way the glass store is. The expansion itself is the colour stage of the surface shader
//! (`cosmic_comp_color::expand`, `clipped_surface.frag`): one implementation, per surface, in linear
//! light, before anything is blended. So a surface with HDR content never passes through it, and glass
//! over an expanded surface refracts the expanded picture once.
//!
//! What a surface belongs to is known where its elements are made, many layers above the code that
//! asks ([`request`]); the owner is therefore set for the thread while they are made ([`OwnerGuard`]).

use std::{
    cell::Cell,
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use smithay::{
    reexports::wayland_protocols::wp::content_type::v1::server::wp_content_type_v1::Type as ContentType,
    wayland::{compositor::SurfaceData, content_type::ContentTypeSurfaceCachedState},
};

use super::color::ExpandRequest;

/// The store is looked at again this long after the last look, at most.
const REFRESH: Duration = Duration::from_millis(200);
/// The recommended highlight intensity: white is shown three quarters of the way (in stops) from SDR
/// white to the peak. A game's white menu or a snow field at the full peak is harsh; this leaves the
/// last quarter to the user.
pub const INTENSITY: f32 = 0.75;

/// Windows that show a game or a film also when they are not fullscreen and do not say so themselves
/// (`wp_content_type_v1`). Lower case; a `*` at the end matches any ending, one at the start any beginning.
const MEDIA_APPS: &[&str] = &[
    // games: Steam (Proton and native), Gamescope, Wine
    "steam_app_*",
    "gamescope",
    "*.exe",
    "org.libretro.retroarch",
    // players
    "mpv",
    "io.mpv.mpv",
    "vlc",
    "org.videolan.vlc",
    "com.system76.cosmicplayer",
    "io.github.celluloid_player.celluloid",
    "org.gnome.totem",
    "org.gnome.showtime",
    "org.kde.haruna",
    "org.kde.dragonplayer",
    "info.smplayer.smplayer",
    "smplayer",
    "tv.kodi.kodi",
    "kodi",
    "com.github.iwalton3.jellyfin-media-player",
    "org.jellyfin.jellyfindesktop",
    "tv.plex.plexdesktop",
    "com.stremio.stremio",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    /// Fullscreen windows, known games and players, and surfaces that say they show a game or a video.
    #[default]
    Media,
    /// Every SDR surface of every application, panels and widgets included.
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub enabled: bool,
    pub scope: Scope,
    /// 0 to 1.
    pub intensity: f32,
    /// cd/m² the content's white is taken to be shown at; 0: the output's SDR white.
    pub reference_nits: u32,
    /// cd/m² white may be expanded to; 0: the output's peak.
    pub peak_nits: u32,
    /// The wallpaper (background layer) too.
    pub wallpaper: bool,
    /// Per application (app id or X11 class, lower case): `true` always, `false` never.
    pub apps: BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: false,
            scope: Scope::Media,
            intensity: INTENSITY,
            reference_nits: 0,
            peak_nits: 0,
            wallpaper: false,
            apps: BTreeMap::new(),
        }
    }
}

/// What the surfaces being made on this thread belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Expanded.
    Yes,
    /// Expanded if the surface itself says it shows a game or a video.
    Content,
}

impl Settings {
    fn request(&self) -> ExpandRequest {
        let nits = |value: u32| (value > 0).then_some(f64::from(value));
        ExpandRequest {
            intensity: f64::from(self.intensity),
            ref_nits: nits(self.reference_nits),
            peak_nits: nits(self.peak_nits),
        }
    }

    /// For a window of the application `app_id` (or X11 class).
    fn window(&self, app_id: &str, fullscreen: bool) -> Option<Verdict> {
        if !self.enabled || self.intensity <= 0.0 {
            return None;
        }
        let app_id = app_id.to_lowercase();
        match self.apps.get(&app_id) {
            Some(true) => return Some(Verdict::Yes),
            Some(false) => return None,
            None => {}
        }
        if self.scope == Scope::All || fullscreen || is_media_app(&app_id) {
            Some(Verdict::Yes)
        } else {
            Some(Verdict::Content)
        }
    }

    /// For a layer surface: the wallpaper, or a panel, dock, widget or notification.
    fn layer(&self, background: bool) -> Option<Verdict> {
        if !self.enabled || self.intensity <= 0.0 {
            return None;
        }
        if background {
            self.wallpaper.then_some(Verdict::Yes)
        } else {
            (self.scope == Scope::All).then_some(Verdict::Yes)
        }
    }
}

fn is_media_app(app_id: &str) -> bool {
    MEDIA_APPS.iter().any(|pattern| {
        if let Some(start) = pattern.strip_suffix('*') {
            app_id.starts_with(start)
        } else if let Some(end) = pattern.strip_prefix('*') {
            app_id.ends_with(end)
        } else {
            app_id == *pattern
        }
    })
}

fn parse(read: impl Fn(&str) -> Option<String>) -> Settings {
    let d = Settings::default();
    let flag = |key: &str, default: bool| match read(key).as_deref().map(str::trim) {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    };
    let number = |key: &str| read(key).and_then(|text| text.trim().parse::<f32>().ok()).filter(|v| v.is_finite());
    let nits = |key: &str| number(key).map_or(0, |v| if v < 1.0 { 0 } else { v.clamp(40.0, 10000.0) as u32 });
    Settings {
        enabled: flag("enabled", d.enabled),
        scope: match read("scope").as_deref().map(|text| text.trim().trim_matches('"')) {
            Some("all" | "All") => Scope::All,
            _ => Scope::Media,
        },
        // Settings writes percent
        intensity: number("intensity").map_or(d.intensity, |v| (v / 100.0).clamp(0.0, 1.0)),
        reference_nits: nits("reference_nits"),
        peak_nits: nits("peak_nits"),
        wallpaper: flag("wallpaper", d.wallpaper),
        apps: read("apps")
            .and_then(|text| ron::from_str::<BTreeMap<String, bool>>(&text).ok())
            .map(|apps| apps.into_iter().map(|(app, always)| (app.to_lowercase(), always)).collect())
            .unwrap_or_default(),
    }
}

fn store() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config.join("cosmic/net.mesmerize.AutoHdr/v1"))
}

/// The settings as they are now. Cheap: the files are read at most every `REFRESH`.
pub fn current() -> Arc<Settings> {
    static CACHE: Mutex<Option<(Instant, Arc<Settings>)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, settings)) = cache.as_ref()
        && at.elapsed() < REFRESH
    {
        return settings.clone();
    }
    let settings = match store() {
        Some(dir) => parse(|key| std::fs::read_to_string(dir.join(key)).ok()),
        None => Settings::default(),
    };
    // the same allocation while nothing changed
    let settings = match cache.take() {
        Some((_, old)) if *old == settings => old,
        _ => Arc::new(settings),
    };
    *cache = Some((Instant::now(), settings.clone()));
    settings
}

thread_local! {
    static OWNER: Cell<Option<(Verdict, ExpandRequest)>> = const { Cell::new(None) };
}

/// While this lives, the surfaces whose elements are made on this thread belong to one window or one
/// layer surface. Without one (the pointer, drag icons, the lock screen) nothing is expanded.
#[must_use]
pub struct OwnerGuard(Option<(Verdict, ExpandRequest)>);

impl OwnerGuard {
    fn set(settings: &Settings, verdict: Option<Verdict>) -> Self {
        OwnerGuard(OWNER.replace(verdict.map(|verdict| (verdict, settings.request()))))
    }

    /// A window (and its popups) of the application `app_id`, or with that X11 class.
    pub fn window(app_id: &str, fullscreen: bool) -> Self {
        let settings = current();
        let verdict = settings.window(app_id, fullscreen);
        windows::seen(app_id, verdict == Some(Verdict::Yes));
        Self::set(&settings, verdict)
    }

    /// A layer surface; `background`: it is on the background layer, a wallpaper.
    pub fn layer(background: bool) -> Self {
        let settings = current();
        Self::set(&settings, settings.layer(background))
    }
}

impl Drop for OwnerGuard {
    fn drop(&mut self) {
        OWNER.set(self.0);
    }
}

/// Auto HDR for the surface whose element is being made, going by its owner and by what the surface
/// says it shows. Whether the content is SDR at all is the caller's to check.
pub fn request(states: &SurfaceData) -> Option<ExpandRequest> {
    let (verdict, request) = OWNER.get()?;
    match verdict {
        Verdict::Yes => Some(request),
        Verdict::Content => {
            let content = *states.cached_state.get::<ContentTypeSurfaceCachedState>().current().content_type();
            matches!(content, ContentType::Game | ContentType::Video).then_some(request)
        }
    }
}

/// The applications with windows on screen, for Settings to offer: the state key `windows` of
/// `net.mesmerize.AutoHdr` (`$XDG_STATE_HOME/cosmic/net.mesmerize.AutoHdr/v1/windows`), a RON map from
/// app id to whether its windows are expanded as things are. Written when the list changes, looked at
/// every two seconds at most.
mod windows {
    use std::{
        collections::BTreeMap,
        path::PathBuf,
        sync::Mutex,
        time::{Duration, Instant},
    };

    const EVERY: Duration = Duration::from_secs(2);
    /// A window not drawn for this long is gone (or on another workspace).
    const GONE: Duration = Duration::from_secs(6);

    struct Seen {
        apps: BTreeMap<String, (Instant, bool)>,
        written: Option<BTreeMap<String, bool>>,
        checked: Instant,
    }

    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

    fn file() -> Option<PathBuf> {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))?;
        Some(state.join("cosmic/net.mesmerize.AutoHdr/v1/windows"))
    }

    pub fn render(apps: &BTreeMap<String, bool>) -> String {
        ron::to_string(apps).unwrap_or_else(|_| String::from("{}"))
    }

    pub fn seen(app_id: &str, expanded: bool) {
        if app_id.is_empty() {
            return;
        }
        let now = Instant::now();
        let mut guard = SEEN.lock().unwrap();
        let seen = guard.get_or_insert_with(|| Seen { apps: BTreeMap::new(), written: None, checked: now });
        match seen.apps.get_mut(app_id) {
            Some(entry) => *entry = (now, expanded),
            None => {
                seen.apps.insert(app_id.to_string(), (now, expanded));
            }
        }
        if now.duration_since(seen.checked) < EVERY {
            return;
        }
        seen.checked = now;
        seen.apps.retain(|_, (at, _)| now.duration_since(*at) < GONE);
        let list: BTreeMap<String, bool> = seen.apps.iter().map(|(app, (_, expanded))| (app.clone(), *expanded)).collect();
        if seen.written.as_ref() == Some(&list) {
            return;
        }
        if let Some(path) = file() {
            // through a temporary file: a reader never sees half of it
            let tmp = path.with_extension("tmp");
            let _ = path.parent().map(std::fs::create_dir_all);
            if std::fs::write(&tmp, render(&list)).and_then(|()| std::fs::rename(&tmp, &path)).is_err() {
                return;
            }
        }
        seen.written = Some(list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_of(pairs: &[(&str, &str)]) -> Settings {
        let pairs: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        parse(move |key| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
    }

    #[test]
    fn off_until_switched_on() {
        let s = store_of(&[]);
        assert_eq!(s, Settings::default());
        assert!(!s.enabled);
        assert_eq!(s.window("mpv", true), None);
        assert_eq!(s.layer(true), None);
    }

    #[test]
    fn reads_what_settings_writes() {
        let s = store_of(&[
            ("enabled", "true"),
            ("scope", "\"all\""),
            ("intensity", "60"),
            ("reference_nits", "203"),
            ("peak_nits", "1000"),
            ("wallpaper", "true"),
            ("apps", "{\"Firefox\": false, \"my.game\": true}"),
        ]);
        assert!(s.enabled && s.wallpaper);
        assert_eq!(s.scope, Scope::All);
        assert!((s.intensity - 0.6).abs() < 1e-6);
        assert_eq!((s.reference_nits, s.peak_nits), (203, 1000));
        assert_eq!(s.apps.get("firefox"), Some(&false));
        assert_eq!(s.apps.get("my.game"), Some(&true));
        let r = s.request();
        assert_eq!((r.ref_nits, r.peak_nits), (Some(203.0), Some(1000.0)));
    }

    #[test]
    fn nonsense_in_the_store_is_the_default() {
        let s = store_of(&[("enabled", "maybe"), ("intensity", "NaN"), ("reference_nits", "-5"), ("apps", "{{{")]);
        assert_eq!(s, Settings::default());
        // out of range is brought into it
        let s = store_of(&[("intensity", "250"), ("peak_nits", "99999"), ("reference_nits", "12")]);
        assert_eq!((s.intensity, s.peak_nits, s.reference_nits), (1.0, 10000, 40));
        assert_eq!(s.request().ref_nits, Some(40.0));
        assert_eq!(store_of(&[]).request().ref_nits, None);
    }

    #[test]
    fn games_and_media_scope() {
        let s = store_of(&[("enabled", "true")]);
        // players and games, windowed
        for app in ["mpv", "steam_app_1245620", "Game.exe", "org.videolan.VLC", "gamescope"] {
            assert_eq!(s.window(app, false), Some(Verdict::Yes), "{app}");
        }
        // anything fullscreen
        assert_eq!(s.window("firefox", true), Some(Verdict::Yes));
        // the rest only where the surface says game or video
        for app in ["firefox", "com.system76.CosmicTerm", "", "steam", "exe"] {
            assert_eq!(s.window(app, false), Some(Verdict::Content), "{app}");
        }
        // desktop furniture and the wallpaper stay as they are
        assert_eq!(s.layer(false), None);
        assert_eq!(s.layer(true), None);
    }

    #[test]
    fn all_scope_and_wallpaper() {
        let s = store_of(&[("enabled", "true"), ("scope", "\"all\"")]);
        assert_eq!(s.window("com.system76.CosmicTerm", false), Some(Verdict::Yes));
        assert_eq!(s.layer(false), Some(Verdict::Yes));
        // the wallpaper has its own switch in both scopes
        assert_eq!(s.layer(true), None);
        let s = store_of(&[("enabled", "true"), ("wallpaper", "true")]);
        assert_eq!(s.layer(true), Some(Verdict::Yes));
        assert_eq!(s.layer(false), None);
    }

    #[test]
    fn per_application_overrides_win() {
        let s = store_of(&[("enabled", "true"), ("apps", "{\"mpv\": false, \"com.system76.CosmicTerm\": true}")]);
        assert_eq!(s.window("mpv", true), None);
        assert_eq!(s.window("MPV", false), None);
        assert_eq!(s.window("com.system76.CosmicTerm", false), Some(Verdict::Yes));
        let all = store_of(&[("enabled", "true"), ("scope", "\"all\""), ("apps", "{\"firefox\": false}")]);
        assert_eq!(all.window("firefox", true), None);
    }

    #[test]
    fn the_window_list_is_what_settings_reads() {
        let list = BTreeMap::from([(String::from("mpv"), true), (String::from("firefox"), false)]);
        let text = windows::render(&list);
        assert_eq!(ron::from_str::<BTreeMap<String, bool>>(&text).unwrap(), list);
    }

    #[test]
    fn intensity_zero_is_off() {
        let s = store_of(&[("enabled", "true"), ("intensity", "0")]);
        assert_eq!(s.window("mpv", true), None);
    }

    #[test]
    fn no_owner_no_expansion() {
        assert!(OWNER.get().is_none());
        {
            let settings = store_of(&[("enabled", "true")]);
            let _guard = OwnerGuard::set(&settings, settings.window("mpv", false));
            assert_eq!(OWNER.get().map(|(verdict, _)| verdict), Some(Verdict::Yes));
            {
                let _inner = OwnerGuard::set(&settings, settings.layer(false));
                assert!(OWNER.get().is_none());
            }
            assert!(OWNER.get().is_some());
        }
        assert!(OWNER.get().is_none());
    }
}
