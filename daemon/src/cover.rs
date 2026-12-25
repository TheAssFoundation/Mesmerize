// SPDX-License-Identifier: GPL-3.0-only

//! Whether the open windows hide the wallpaper, so that nobody would see it play.

/// The workspace a window is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// Tells workspaces apart.
    pub workspace: usize,
    /// It is the one its output shows now.
    pub shown: bool,
    /// New windows are tiled on it.
    pub tiling: bool,
}

/// What the compositor says about one window.
#[derive(Debug, Clone, Default)]
pub struct Window {
    pub fullscreen: bool,
    pub maximized: bool,
    pub minimized: bool,
    /// Empty when the compositor does not say; the window then counts as shown.
    pub places: Vec<Place>,
    /// Position and size on its output, in logical pixels.
    pub geometry: Option<[i32; 4]>,
    /// The logical size of that output.
    pub output: Option<(i32, i32)>,
}

/// The user's switches.
#[derive(Debug, Clone, Copy)]
pub struct Switches {
    pub fullscreen: bool,
    pub maximized: bool,
    pub single_tile: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    Fullscreen,
    Maximized,
    SingleTile,
}

impl Cover {
    pub fn reason(self) -> &'static str {
        match self {
            Cover::Fullscreen => "a fullscreen window",
            Cover::Maximized => "a maximized window",
            Cover::SingleTile => "a single tiled window",
        }
    }
}

/// A tile with a workspace to itself takes up at least this much of the output in both directions; panels and
/// gaps take the rest. A lone window that is smaller floats, with the wallpaper around it.
const FILLS: f64 = 0.75;

impl Window {
    fn seen(&self) -> bool {
        !self.minimized && (self.places.is_empty() || self.places.iter().any(|place| place.shown))
    }

    fn fills_output(&self) -> bool {
        match (self.geometry, self.output) {
            (Some([_, _, w, h]), Some((ow, oh))) => f64::from(w) >= f64::from(ow) * FILLS && f64::from(h) >= f64::from(oh) * FILLS,
            _ => true,
        }
    }

    fn tiled_on(&self) -> impl Iterator<Item = usize> + '_ {
        self.places.iter().filter(|place| place.shown && place.tiling).map(|place| place.workspace)
    }
}

/// What hides the wallpaper, if anything the user wants a pause for does. Windows that are minimized or on a
/// workspace that is not shown hide nothing.
pub fn cover(windows: &[Window], switches: Switches) -> Option<Cover> {
    let seen: Vec<&Window> = windows.iter().filter(|window| window.seen()).collect();
    if switches.fullscreen && seen.iter().any(|window| window.fullscreen) {
        return Some(Cover::Fullscreen);
    }
    if switches.maximized && seen.iter().any(|window| window.maximized) {
        return Some(Cover::Maximized);
    }
    let alone = |window: &Window| {
        window.tiled_on().any(|workspace| {
            // The windows of a stack share one tile and so one place.
            seen.iter()
                .filter(|other| other.tiled_on().any(|on| on == workspace))
                .all(|other| other.geometry == window.geometry && (window.geometry.is_some() || std::ptr::eq(*other, window)))
        })
    };
    (switches.single_tile && seen.iter().any(|window| window.fills_output() && alone(window))).then_some(Cover::SingleTile)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Switches = Switches { fullscreen: true, maximized: true, single_tile: true };
    const TILED: Place = Place { workspace: 1, shown: true, tiling: true };
    const FREE: Place = Place { workspace: 1, shown: true, tiling: false };
    const FULL: [i32; 4] = [8, 40, 2544, 1392];
    const LEFT: [i32; 4] = [8, 40, 1268, 1392];
    const RIGHT: [i32; 4] = [1284, 40, 1268, 1392];

    fn window(place: Place, geometry: [i32; 4]) -> Window {
        Window { places: vec![place], geometry: Some(geometry), output: Some((2560, 1440)), ..Window::default() }
    }

    #[test]
    fn one_tile_pauses_and_two_play() {
        assert_eq!(cover(&[], ALL), None);
        assert_eq!(cover(&[window(TILED, FULL)], ALL), Some(Cover::SingleTile));
        assert_eq!(cover(&[window(TILED, LEFT), window(TILED, RIGHT)], ALL), None);
        // even when one of the two is much the larger
        assert_eq!(cover(&[window(TILED, [8, 40, 2100, 1392]), window(TILED, [2116, 40, 436, 1392])], ALL), None);
    }

    #[test]
    fn the_switch_and_tiling_must_be_on() {
        assert_eq!(cover(&[window(TILED, FULL)], Switches { single_tile: false, ..ALL }), None);
        assert_eq!(cover(&[window(FREE, FULL)], ALL), None);
    }

    #[test]
    fn a_lone_floating_window_leaves_the_wallpaper_visible() {
        assert_eq!(cover(&[window(TILED, [600, 300, 900, 600])], ALL), None);
    }

    #[test]
    fn a_stack_is_one_tile() {
        assert_eq!(cover(&[window(TILED, FULL), window(TILED, FULL)], ALL), Some(Cover::SingleTile));
        assert_eq!(cover(&[window(TILED, LEFT), window(TILED, LEFT), window(TILED, RIGHT)], ALL), None);
    }

    #[test]
    fn minimized_windows_and_other_workspaces_hide_nothing() {
        let away = Place { workspace: 2, shown: false, tiling: true };
        let minimized = Window { minimized: true, ..window(TILED, FULL) };
        assert_eq!(cover(&[window(away, FULL)], ALL), None);
        assert_eq!(cover(&[Window { fullscreen: true, ..window(away, FULL) }], ALL), None);
        assert_eq!(cover(&[Window { maximized: true, ..minimized.clone() }], ALL), None);
        // and they are not counted as the second window
        assert_eq!(cover(&[window(TILED, FULL), window(away, FULL), minimized], ALL), Some(Cover::SingleTile));
    }

    #[test]
    fn fullscreen_and_maximized_pause_with_and_without_tiling() {
        for place in [TILED, FREE] {
            let big = window(place, FULL);
            let other = window(place, LEFT);
            assert_eq!(cover(&[Window { fullscreen: true, ..big.clone() }, other.clone()], ALL), Some(Cover::Fullscreen));
            assert_eq!(cover(&[Window { maximized: true, ..big.clone() }, other.clone()], ALL), Some(Cover::Maximized));
            let off = Switches { fullscreen: false, maximized: false, single_tile: false };
            assert_eq!(cover(&[Window { fullscreen: true, maximized: true, ..big }], off), None);
        }
    }

    #[test]
    fn a_compositor_that_says_little_still_pauses_for_fullscreen() {
        assert_eq!(cover(&[Window { fullscreen: true, ..Window::default() }], ALL), Some(Cover::Fullscreen));
        assert_eq!(cover(&[Window::default()], ALL), None);
    }
}
