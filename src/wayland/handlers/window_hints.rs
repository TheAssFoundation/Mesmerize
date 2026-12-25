// SPDX-License-Identifier: GPL-3.0-only

//! Three small things windows can tell us: ring the bell, show this icon, and what they are for.

use crate::state::State;
use cosmic::widget::icon;
use smithay::{
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel::XdgToplevel,
        wayland_server::protocol::{wl_buffer::WlBuffer, wl_shm, wl_surface::WlSurface},
    },
    wayland::{
        compositor::with_states,
        shm::with_buffer_contents,
        xdg_system_bell::XdgSystemBellHandler,
        xdg_toplevel_icon::{ToplevelIconCachedState, XdgToplevelIconHandler},
        xdg_toplevel_tag::XdgToplevelTagHandler,
    },
};
use std::{
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

const BELL_SOUND: &str = "/usr/share/sounds/freedesktop/stereo/bell.oga";
/// A program ringing in a loop must not become a drone, or a pile of players.
const BELL_PAUSE: Duration = Duration::from_millis(200);

static LAST_BELL: Mutex<Option<Instant>> = Mutex::new(None);

fn may_ring(last: &mut Option<Instant>, now: Instant) -> bool {
    if last.is_some_and(|last| now.saturating_duration_since(last) < BELL_PAUSE) {
        return false;
    }
    *last = Some(now);
    true
}

fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    command
        .env_remove("COSMIC_SESSION_SOCK")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    unsafe {
        command.pre_exec(|| {
            crate::utils::rlimit::restore_nofile_limit();
            Ok(())
        })
    };
    command
}

impl XdgSystemBellHandler for State {
    fn ring(&mut self, _surface: Option<WlSurface>) {
        if !may_ring(&mut LAST_BELL.lock().unwrap(), Instant::now()) {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("system-bell".into())
            .spawn(|| {
                // The switch GTK programs already follow for their own bell.
                let muted = command("gsettings")
                    .args(["get", "org.gnome.desktop.wm.preferences", "audible-bell"])
                    .output()
                    .is_ok_and(|out| out.stdout.starts_with(b"false"));
                if muted {
                    return;
                }
                if let Err(err) = command("pw-play")
                    .arg(BELL_SOUND)
                    .stdout(Stdio::null())
                    .status()
                {
                    tracing::debug!(?err, "No bell sound");
                }
            });
    }
}

impl XdgToplevelIconHandler for State {}

/// The icon a window chose for itself, for as long as it has one.
pub fn window_icon(surface: &WlSurface) -> Option<icon::Handle> {
    let (name, buffers) = with_states(surface, |states| {
        if !states.cached_state.has::<ToplevelIconCachedState>() {
            return None;
        }
        let mut state = states.cached_state.get::<ToplevelIconCachedState>();
        let icon = state.current();
        Some((icon.icon_name().map(str::to_owned), icon.buffers().to_vec()))
    })?;

    if let Some(name) = name
        && icon::from_name(name.as_str()).size(16).path().is_some()
    {
        return Some(icon::from_name(name).size(16).handle());
    }
    icon_from_buffers(&buffers)
}

fn icon_from_buffers(buffers: &[(WlBuffer, i32)]) -> Option<icon::Handle> {
    buffers
        .iter()
        .filter_map(|(buffer, _)| {
            with_buffer_contents(buffer, |ptr, len, data| {
                // SAFETY: smithay hands out a mapping of `len` bytes for the time of this call.
                let pool = unsafe { std::slice::from_raw_parts(ptr, len) };
                let opaque = match data.format {
                    wl_shm::Format::Argb8888 => false,
                    wl_shm::Format::Xrgb8888 => true,
                    _ => return None,
                };
                let pixels = straight_rgba(
                    pool,
                    usize::try_from(data.offset).ok()?,
                    usize::try_from(data.width).ok()?,
                    usize::try_from(data.height).ok()?,
                    usize::try_from(data.stride).ok()?,
                    opaque,
                )?;
                Some((data.width as u32, data.height as u32, pixels))
            })
            .ok()
            .flatten()
        })
        // Tabs show 16 points, so 48 pixels are sharp up to a scale of 300 %.
        .min_by_key(|(width, _, _)| (*width < 48, width.abs_diff(48)))
        .map(|(width, height, pixels)| icon::from_raster_pixels(width, height, pixels))
}

/// Shared memory holds premultiplied BGRA, icons are drawn from straight RGBA.
fn straight_rgba(
    pool: &[u8],
    offset: usize,
    width: usize,
    height: usize,
    stride: usize,
    opaque: bool,
) -> Option<Vec<u8>> {
    let row_len = width.checked_mul(4)?;
    // More than any icon needs, and small enough to convert while drawing a tab.
    if width == 0 || height == 0 || width > 1024 || height > 1024 || stride < row_len {
        return None;
    }
    let mut pixels = Vec::with_capacity(row_len * height);
    for y in 0..height {
        let start = offset.checked_add(y.checked_mul(stride)?)?;
        let row = pool.get(start..start.checked_add(row_len)?)?;
        for bgra in row.chunks_exact(4) {
            let alpha = if opaque { 255 } else { bgra[3] };
            let straight = |c: u8| match alpha {
                0 => 0,
                a => ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8,
            };
            pixels.extend([
                straight(bgra[2]),
                straight(bgra[1]),
                straight(bgra[0]),
                alpha,
            ]);
        }
    }
    Some(pixels)
}

impl XdgToplevelTagHandler for State {
    // smithay keeps it with the surface, nothing in the desktop reads it yet
    fn set_tag(&mut self, _toplevel: XdgToplevel, tag: String) {
        tracing::debug!(tag, "Window tag");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ringing_loop_is_thinned_out() {
        let start = Instant::now();
        let mut last = None;
        let rung = (0..100)
            .filter(|i| may_ring(&mut last, start + Duration::from_millis(i * 10)))
            .count();
        assert_eq!(rung, 5);
    }

    #[test]
    fn icon_pixels_become_straight_rgba() {
        // one row of padding in front, one pixel of padding behind each row
        let mut pool = vec![9u8; 12];
        pool.extend([0, 0, 128, 128, 255, 0, 0, 255, 9, 9, 9, 9]);
        pool.extend([0, 0, 0, 0, 10, 20, 30, 0, 9, 9, 9, 9]);
        let pixels = straight_rgba(&pool, 12, 2, 2, 12, false).unwrap();
        assert_eq!(pixels[..8], [255, 0, 0, 128, 0, 0, 255, 255]);
        assert_eq!(pixels[8..], [0; 8]);
        let pixels = straight_rgba(&pool, 12, 2, 2, 12, true).unwrap();
        assert_eq!(pixels[12..], [30, 20, 10, 255]);
    }

    #[test]
    fn icons_reaching_outside_their_memory_are_refused() {
        let pool = vec![0u8; 4 * 4 * 4];
        assert!(straight_rgba(&pool, 0, 4, 4, 16, false).is_some());
        assert!(straight_rgba(&pool, 4, 4, 4, 16, false).is_none());
        assert!(straight_rgba(&pool, 0, 4, 4, 8, false).is_none());
        assert!(straight_rgba(&pool, usize::MAX, 4, 4, 16, false).is_none());
    }
}
