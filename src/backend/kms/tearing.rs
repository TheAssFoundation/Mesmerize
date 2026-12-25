// SPDX-License-Identifier: GPL-3.0-only

//! Showing a game's frames at once instead of at the next vblank, for the lowest latency.
//!
//! The switch is `tearing` in the store `net.mesmerize.Display` (cosmic-config layout), written by
//! Settings > Displays, off by default. With it on, a frame may tear only if a fullscreen window
//! asked for it, and never while VRR sets the pace: then frames are shown when they are ready anyway.

use crate::{shell::CosmicSurface, wayland::protocols::tearing_control::may_tear};
use smithay::wayland::{
    compositor::{TraversalAction, with_surface_tree_downward},
    seat::WaylandFocus,
};
use std::{
    cell::Cell,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

/// The store is looked at again this long after the last look, at most.
const REFRESH: Duration = Duration::from_millis(500);

fn switch() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(config.join("cosmic/net.mesmerize.Display/v1/tearing"))
}

fn parse(value: &str) -> bool {
    value.trim() == "true"
}

/// Only asked for when a fullscreen window wants to tear, so an idle desktop never reads the file.
fn switched_on() -> bool {
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    if let Some((at, on)) = *last
        && at.elapsed() < REFRESH
    {
        return on;
    }
    let on = switch()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|value| parse(&value));
    *last = Some((Instant::now(), on));
    on
}

/// What a frame is made of, as far as tearing goes.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    /// The fullscreen window of the output asked to be shown at once.
    pub fullscreen_asks: bool,
    pub vrr: bool,
    /// The desktop itself is moving, or the output shows a copy of another one.
    pub desktop: bool,
}

impl Frame {
    fn allows(self) -> bool {
        self.fullscreen_asks && !self.vrr && !self.desktop
    }

    pub fn may_tear(self) -> bool {
        self.allows() && switched_on()
    }
}

/// Whether the window, or the part of it a game draws into, asked to be shown at once.
pub fn asks(window: &CosmicSurface) -> bool {
    // Xwayland passes the wish of its windows on with their Wayland surface
    let Some(surface) = window.wl_surface() else {
        return false;
    };
    let asks = Cell::new(false);
    with_surface_tree_downward(
        &surface,
        (),
        |_, _, _| TraversalAction::DoChildren(()),
        |_, states, _| asks.set(asks.get() || may_tear(states)),
        |_, _, _| !asks.get(),
    );
    asks.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fullscreen_wish_without_vrr_tears() {
        for bits in 0..8u8 {
            let frame = Frame {
                fullscreen_asks: bits & 1 != 0,
                vrr: bits & 2 != 0,
                desktop: bits & 4 != 0,
            };
            assert_eq!(frame.allows(), bits == 1, "{frame:?}");
        }
    }

    #[test]
    fn off_unless_switched_on() {
        assert!(parse("true"));
        assert!(parse("true\n"));
        for value in ["", "false", "1", "yes", "True", "true false"] {
            assert!(!parse(value), "{value:?}");
        }
    }
}
