// SPDX-License-Identifier: GPL-3.0-only

//! Which adaptive sync modes an output accepts, kept apart from presentation
//! scheduling (`surface::timings`).
//!
//! `VrrSupport` comes from the kernel: Smithay test-commits a `VRR_ENABLED`
//! toggle without a modeset. Some displays blank on such a toggle even though
//! the kernel accepts it, which software can not see; the owner marks those
//! with `MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET` (connector or model names,
//! comma separated), and they are then treated as needing a modeset.
//!
//! Automatic (`AdaptiveSync::Enabled`) toggles VRR whenever a fullscreen
//! game comes or goes, never with a modeset, so it needs `Supported`. It is
//! never turned into On or Off behind the caller's back: a request that can
//! not be met is refused with its reason.
//!
//! Only a game sets the refresh rate (see [`Follow`]). A browser, a film or a menu in fullscreen redraws at uneven
//! times, and many displays (TVs above all) change their brightness with the refresh rate: that is the flicker people
//! see. Everything that is not a game is shown at the top rate, steadily.

use crate::shell::CosmicSurface;
use cosmic_comp_config::output::comp::AdaptiveSync;
use smithay::{
    backend::drm::VrrSupport,
    output::Output,
    reexports::wayland_protocols::wp::content_type::v1::server::wp_content_type_v1::Type as ContentType,
    wayland::{
        compositor::with_states, content_type::ContentTypeSurfaceCachedState, seat::WaylandFocus,
    },
};
use std::{collections::BTreeMap, path::PathBuf, time::Duration};

pub const OVERRIDE_ENV: &str = "MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET";

/// Support after the owner's override for this output.
pub fn effective_support(
    kernel: Option<VrrSupport>,
    connector: &str,
    model: &str,
    marked: Option<&str>,
) -> Option<VrrSupport> {
    let is_marked = marked.is_some_and(|list| {
        list.split(',')
            .map(str::trim)
            .any(|name| !name.is_empty() && (name == connector || name == model))
    });
    match kernel {
        Some(VrrSupport::Supported) if is_marked => Some(VrrSupport::RequiresModeset),
        other => other,
    }
}

/// [`effective_support`] for `output`, with the override from the environment.
pub fn effective_for(output: &Output, kernel: Option<VrrSupport>) -> Option<VrrSupport> {
    effective_support(
        kernel,
        &output.name(),
        &output.physical_properties().model,
        std::env::var(OVERRIDE_ENV).ok().as_deref(),
    )
}

/// Whether `requested` can be used on an output with `support`. `Err` carries
/// the reason, for the log and for the client that asked.
pub fn vrr_request(
    support: Option<VrrSupport>,
    requested: AdaptiveSync,
) -> Result<(), &'static str> {
    match (support, requested) {
        (_, AdaptiveSync::Disabled) => Ok(()),
        (Some(VrrSupport::NotSupported), _) => Err("the display does not support variable refresh"),
        (Some(VrrSupport::RequiresModeset), AdaptiveSync::Enabled) => Err(
            "Automatic toggles VRR on every fullscreen change, and this display \
             needs a modeset to toggle it",
        ),
        // Unknown support keeps upstream's behaviour: try it.
        _ => Ok(()),
    }
}

/// Short name of a mode for logs and errors, as cosmic-randr spells it.
pub fn mode_name(mode: AdaptiveSync) -> &'static str {
    match mode {
        AdaptiveSync::Force => "true",
        AdaptiveSync::Enabled => "automatic",
        AdaptiveSync::Disabled => "false",
    }
}

/// Why the support is what it is, for the log.
pub fn support_reason(kernel: Option<VrrSupport>, effective: Option<VrrSupport>) -> &'static str {
    match (kernel, effective) {
        (Some(VrrSupport::Supported), Some(VrrSupport::RequiresModeset)) => {
            "marked by MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET"
        }
        (_, Some(VrrSupport::Supported)) => "kernel accepts toggling VRR without a modeset",
        (_, Some(VrrSupport::RequiresModeset)) => {
            "kernel refused a VRR toggle without a modeset, or it could not be tested"
        }
        (_, Some(VrrSupport::NotSupported)) => "connector is not vrr_capable",
        (_, None) => "unknown",
    }
}

/// Windows of games that need not come from a store's folder. Lower case; `*` at the end matches any ending, one at the
/// start any beginning.
const GAMES: &[&str] = &[
    "steam_app_*",
    "gamescope",
    "*.exe",
    "org.libretro.retroarch",
    "retroarch",
    "minecraft*",
    "net.minecraft*",
    "dolphin-emu",
    "org.dolphinemu.dolphin-emu",
    "pcsx2*",
    "net.pcsx2.pcsx2",
    "rpcs3",
    "net.rpcs3.rpcs3",
    "org.duckstation.duckstation",
    "cemu*",
    "info.cemu.cemu",
];

/// Folders whose programs are games: Steam, Heroic, GOG, Lutris, itch.
const GAME_FOLDERS: &[&str] = &["/steamapps/", "/heroic/", "/gog games/", "/lutris/", "/itch/"];

fn matches(pattern: &str, name: &str) -> bool {
    if let Some(start) = pattern.strip_suffix('*') {
        name.starts_with(start)
    } else if let Some(end) = pattern.strip_prefix('*') {
        name.ends_with(end)
    } else {
        name == pattern
    }
}

/// Whether a fullscreen window is a game. `chosen`: the user's own word for this program, which wins.
/// `program` is where its executable is, asked only when nothing else tells.
fn is_game(
    chosen: Option<bool>,
    content: ContentType,
    wants_tearing: bool,
    app_id: &str,
    program: impl FnOnce() -> Option<String>,
) -> bool {
    if let Some(chosen) = chosen {
        return chosen;
    }
    match content {
        ContentType::Game => return true,
        ContentType::Video | ContentType::Photo => return false,
        _ => {}
    }
    let app_id = app_id.to_lowercase();
    if wants_tearing || GAMES.iter().any(|pattern| matches(pattern, &app_id)) {
        return true;
    }
    program().is_some_and(|path| {
        let path = path.to_lowercase();
        GAME_FOLDERS.iter().any(|folder| path.contains(folder))
            // an Unreal game that was packaged here; the editor is a desktop program
            || (path.contains("/binaries/linux/") && !path.contains("unrealeditor"))
    })
}

/// The user's list of programs, `vrr_apps` in the store `net.mesmerize.Display`: `{"app id": true}` lets that program
/// set the refresh rate, `false` never does. There is no page for it in Settings.
fn chosen_apps() -> BTreeMap<String, bool> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
        .and_then(|dir| std::fs::read_to_string(dir.join("cosmic/net.mesmerize.Display/v1/vrr_apps")).ok())
        .and_then(|text| ron::from_str::<BTreeMap<String, bool>>(&text).ok())
        .map(|apps| apps.into_iter().map(|(app, on)| (app.to_lowercase(), on)).collect())
        .unwrap_or_default()
}

/// Remembers whether the fullscreen window of an output is a game, so that this is not worked out for every frame.
#[derive(Debug, Default)]
pub struct Follow {
    window: Option<(CosmicSurface, String)>,
    /// What the window says about itself can come after its first frame.
    said: (ContentTypeKey, bool),
    game: bool,
}

/// [`ContentType`] as a number: it has no default of its own.
type ContentTypeKey = u32;

impl Follow {
    /// Whether `window`, the fullscreen window of the output, is a game.
    pub fn game(&mut self, window: Option<&CosmicSurface>, wants_tearing: bool) -> bool {
        let Some(window) = window else {
            *self = Follow::default();
            return false;
        };
        let content = window.wl_surface().map_or(ContentType::None, |surface| {
            with_states(&surface, |states| {
                *states.cached_state.get::<ContentTypeSurfaceCachedState>().current().content_type()
            })
        });
        let app_id = window.app_id();
        let said = (content as ContentTypeKey, wants_tearing);
        let same = self.window.as_ref().is_some_and(|(last, name)| last == window && *name == app_id);
        if !same || self.said != said {
            self.game = is_game(
                chosen_apps().get(&app_id.to_lowercase()).copied(),
                content,
                // a game that once asked for its frames at once stays one
                wants_tearing || (same && self.said.1),
                &app_id,
                || {
                    let path = std::fs::read_link(format!("/proc/{}/exe", window.pid()?)).ok()?;
                    Some(path.to_string_lossy().into_owned())
                },
            );
            tracing::info!(target: "cosmic_comp::vrr", app = app_id, game = self.game, "Fullscreen window");
            self.window = Some((window.clone(), app_id));
            self.said = said;
        }
        self.game
    }
}

/// How long something drawn over a game that sets the refresh rate (its menu, a tooltip, the pointer) waits for the
/// game's next frame, to be shown together with it. Shown at once it would be a frame of its own between two of the
/// game's: the display would hold them for uneven times, which is seen as flicker, most of all in dark scenes.
/// `None`: show it now. The game drew something itself, or it is slow or stopped and nothing would come soon.
pub fn wait_for_game(game_drew: bool, game_frame: Option<Duration>) -> Option<Duration> {
    const SLOWEST: Duration = Duration::from_nanos(1_000_000_000 / 30);
    if game_drew {
        return None;
    }
    game_frame.filter(|frame| *frame <= SLOWEST).map(|frame| frame * 3 / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use AdaptiveSync::*;
    use VrrSupport::*;

    #[test]
    fn every_mode_against_every_support() {
        // (support, Disabled, Enabled = Automatic, Force = On)
        let table = [
            (None, true, true, true),
            (Some(NotSupported), true, false, false),
            (Some(RequiresModeset), true, false, true),
            (Some(Supported), true, true, true),
        ];
        for (support, off, auto, on) in table {
            assert_eq!(
                vrr_request(support, Disabled).is_ok(),
                off,
                "{support:?} off"
            );
            assert_eq!(
                vrr_request(support, Enabled).is_ok(),
                auto,
                "{support:?} automatic"
            );
            assert_eq!(vrr_request(support, Force).is_ok(), on, "{support:?} on");
        }
    }

    #[test]
    fn automatic_is_refused_with_a_reason_not_aliased() {
        let err = vrr_request(Some(RequiresModeset), Enabled).unwrap_err();
        assert!(err.contains("Automatic") && err.contains("modeset"));
    }

    #[test]
    fn owner_override_marks_only_listed_displays() {
        let list = Some(" Beyond TV , DP-2");
        assert_eq!(
            effective_support(Some(Supported), "HDMI-A-1", "Beyond TV", list),
            Some(RequiresModeset)
        );
        assert_eq!(
            effective_support(Some(Supported), "DP-2", "Monitor", list),
            Some(RequiresModeset)
        );
        assert_eq!(
            effective_support(Some(Supported), "HDMI-A-1", "Beyond TVX", list),
            Some(Supported)
        );
        assert_eq!(
            effective_support(Some(Supported), "HDMI-A-1", "Beyond TV", None),
            Some(Supported)
        );
        assert_eq!(
            effective_support(Some(Supported), "", "", Some(",,")),
            Some(Supported)
        );
        // never upgrades
        assert_eq!(
            effective_support(Some(NotSupported), "HDMI-A-1", "Beyond TV", list),
            Some(NotSupported)
        );
        assert_eq!(
            support_reason(Some(Supported), Some(RequiresModeset)),
            "marked by MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET"
        );
    }

    #[test]
    fn names_match_cosmic_randr() {
        assert_eq!(mode_name(Force), "true");
        assert_eq!(mode_name(Enabled), "automatic");
        assert_eq!(mode_name(Disabled), "false");
    }

    #[test]
    fn what_is_drawn_over_a_game_waits_for_its_next_frame() {
        let ms = Duration::from_millis;
        assert_eq!(wait_for_game(true, Some(ms(10))), None, "the game's own frame is shown at once");
        assert_eq!(wait_for_game(false, Some(ms(10))), Some(ms(15)));
        assert_eq!(wait_for_game(false, Some(ms(33))), Some(Duration::from_micros(49_500)));
        // a loading screen or a frozen game must not hold up the pointer
        assert_eq!(wait_for_game(false, Some(ms(40))), None);
        assert_eq!(wait_for_game(false, Some(Duration::MAX)), None);
        assert_eq!(wait_for_game(false, None), None);
    }

    /// A 60 fps game with a pointer moved 500 times a second: frames are shown when the game draws, never in between.
    #[test]
    fn a_moving_pointer_adds_no_frames_between_those_of_a_game() {
        let (game, mut shown, mut timer, mut last_game) = (16_667u64, Vec::new(), None::<u64>, 0u64);
        for t in (0..2_000_000u64).step_by(1) {
            let drew = t % game == 0;
            if drew {
                last_game = t;
            }
            if drew || t % 2_000 == 0 {
                match wait_for_game(drew, Some(Duration::from_micros(game.max(t - last_game)))) {
                    None => {
                        timer = None;
                        shown.push(t);
                    }
                    Some(wait) => timer = timer.or(Some(t + wait.as_micros() as u64)),
                }
            }
            if timer == Some(t) {
                timer = None;
                shown.push(t);
            }
        }
        assert!(shown.windows(2).all(|w| w[1] - w[0] == game), "{:?}", &shown[..8]);
    }

    #[test]
    fn only_games_set_the_refresh_rate() {
        let game = |content, tearing, app: &str, path: &str| {
            is_game(None, content, tearing, app, || (!path.is_empty()).then(|| path.to_string()))
        };
        // the desktop: browsers, players, terminals, the Steam client, the editor
        for (app, path) in [
            ("brave-browser", "/opt/brave-bin/brave"),
            ("firefox", "/usr/lib/firefox/firefox"),
            ("mpv", "/usr/bin/mpv"),
            ("com.system76.CosmicTerm", "/usr/bin/cosmic-term"),
            ("steam", "/home/me/.local/share/Steam/ubuntu12_32/steam"),
            ("UnrealEditor", "/home/me/UE/Engine/Binaries/Linux/UnrealEditor"),
            ("", ""),
        ] {
            assert!(!game(ContentType::None, false, app, path), "{app}");
        }
        for (app, path) in [
            ("steam_app_1794680", ""),
            ("Game.EXE", ""),
            ("gamescope", "/usr/bin/gamescope"),
            ("hl2_linux", "/home/me/.local/share/Steam/steamapps/common/Half-Life 2/hl2_linux"),
            ("Mine", "/home/me/Mine/Binaries/Linux/Mine-Linux-Shipping"),
        ] {
            assert!(game(ContentType::None, false, app, path), "{app}");
        }
    }

    #[test]
    fn what_a_window_says_and_the_user_chooses_wins() {
        let none = || None;
        assert!(is_game(None, ContentType::Game, false, "firefox", none), "a game in a browser that says so");
        assert!(!is_game(None, ContentType::Video, false, "steam_app_1", none), "a film in a game's window");
        assert!(is_game(None, ContentType::None, true, "unknown", none), "asks for its frames at once");
        assert!(!is_game(Some(false), ContentType::Game, true, "steam_app_1", none));
        assert!(is_game(Some(true), ContentType::None, false, "mpv", none));
    }
}
