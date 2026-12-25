// SPDX-License-Identifier: GPL-3.0-only

//! `wp_fifo_v1` and `wp_commit_timing_v1`: a client says "show this after the previous one was shown" and "not
//! before this time" instead of waiting for frame callbacks. Mesa's Vulkan layer and SDL 3 use both.
//!
//! After pop-os/cosmic-comp#2797 by skygrango and #1549 by Ian Douglas Scott (GPL-3.0-only): barriers wait with the
//! output instead of being looked up through every kind of surface. Different here: a barrier is only released by a
//! frame that was started after the commit, so an update that lands while a frame is being drawn is not skipped;
//! a hidden window goes on at [`HIDDEN`] instead of as fast as it can; an output that shows nothing for a while
//! (switched off, suspended) cannot hold a client for ever; and nested sessions work.

use std::{collections::HashMap, sync::Mutex, time::Duration};

use calloop::timer::{TimeoutAction, Timer};
use smithay::{
    output::Output,
    reexports::wayland_server::{Client, Resource, protocol::wl_surface::WlSurface},
    utils::{Monotonic, Time},
    wayland::{
        commit_timing::CommitTimerStateUserData,
        compositor::{Barrier, CompositorHandler, add_blocker, with_states},
        fifo::FifoBarrierCachedState,
    },
};

use crate::state::{Common, State};

/// Pace of a window nobody can see.
const HIDDEN: Duration = Duration::from_millis(33);
/// An output that has not shown a frame for this long no longer holds anyone up.
const STALLED: Duration = Duration::from_millis(250);

struct Waiting {
    barrier: Barrier,
    client: Client,
    since: Time<Monotonic>,
}

#[derive(Default)]
struct OutputPacing {
    waiting: Vec<Waiting>,
    watched: bool,
    /// How long drawing a frame takes on this output.
    frame_time: Option<Duration>,
}

fn with_pacing<T>(output: &Output, f: impl FnOnce(&mut OutputPacing) -> T) -> T {
    f(&mut output
        .user_data()
        .get_or_insert_threadsafe(Mutex::<OutputPacing>::default)
        .lock()
        .unwrap())
}

/// Takes the entries a frame started at `latched` has shown.
fn take_shown(waiting: &mut Vec<Waiting>, latched: Time<Monotonic>) -> Vec<Waiting> {
    let (shown, later) = std::mem::take(waiting)
        .into_iter()
        .partition(|w| shows(w.since, latched));
    *waiting = later;
    shown
}

fn shows(since: Time<Monotonic>, latched: Time<Monotonic>) -> bool {
    Duration::from(since) <= Duration::from(latched)
}

/// How long to hold back a commit that asked for `target`, if at all: long enough that the frame with it is not
/// finished before that time.
fn hold(now: Duration, target: Duration, frame_time: Duration) -> Option<Duration> {
    let wait = target.saturating_sub(now).saturating_sub(frame_time);
    (!wait.is_zero()).then_some(wait)
}

pub fn set_frame_time(output: &Output, frame_time: Option<Duration>) {
    with_pacing(output, |p| p.frame_time = frame_time);
}

impl State {
    fn release(&mut self, shown: Vec<Waiting>) {
        let mut clients = HashMap::new();
        for w in shown {
            w.barrier.signal();
            clients.insert(w.client.id(), w.client);
        }
        let dh = self.common.display_handle.clone();
        for client in clients.into_values() {
            self.client_compositor_state(&client)
                .blocker_cleared(self, &dh);
        }
    }

    /// A frame of `output` that was started at `latched` is on its way to the display.
    pub fn frame_shown(&mut self, output: &Output, latched: Time<Monotonic>) {
        let shown = with_pacing(output, |p| take_shown(&mut p.waiting, latched));
        if !shown.is_empty() {
            self.release(shown);
        }
    }

    /// After a commit took effect: keep its barrier until it was shown.
    pub fn keep_fifo_barrier(&mut self, surface: &WlSurface) {
        let Some(barrier) = with_states(surface, |states| {
            states
                .cached_state
                .get::<FifoBarrierCachedState>()
                .current()
                .barrier
                .take()
        }) else {
            return;
        };
        let Some(client) = surface.client() else {
            barrier.signal();
            return;
        };

        let output = self
            .common
            .shell
            .read()
            .visible_output_for_surface(surface)
            .cloned();
        let waiting = Waiting {
            barrier,
            client,
            since: self.common.clock.now(),
        };
        match output {
            Some(output) => {
                let watch = with_pacing(&output, |p| {
                    p.waiting.push(waiting);
                    !std::mem::replace(&mut p.watched, true)
                });
                if watch {
                    self.watch_stalled(output);
                }
            }
            None => {
                let mut waiting = Some(waiting);
                self.after(HIDDEN, move |state| {
                    state.release(waiting.take().into_iter().collect())
                });
            }
        }
    }

    /// One timer per output, only while somebody waits for it.
    fn watch_stalled(&self, output: Output) {
        let output = output.downgrade();
        let res = self.common.event_loop_handle.insert_source(
            Timer::from_duration(STALLED),
            move |_, _, state| {
                let Some(output) = output.upgrade() else {
                    return TimeoutAction::Drop;
                };
                let old = Duration::from(state.common.clock.now()).saturating_sub(STALLED);
                state.frame_shown(&output, old.into());
                // blocker_cleared above may have added new ones
                if with_pacing(&output, |p| {
                    p.watched = !p.waiting.is_empty();
                    p.watched
                }) {
                    TimeoutAction::ToDuration(STALLED)
                } else {
                    TimeoutAction::Drop
                }
            },
        );
        if let Err(err) = res {
            tracing::warn!(?err, "Failed to watch an output for stalled clients");
        }
    }

    fn after(&self, wait: Duration, mut f: impl FnMut(&mut State) + 'static) {
        let res = self.common.event_loop_handle.insert_source(
            Timer::from_duration(wait),
            move |_, _, state| {
                f(state);
                TimeoutAction::Drop
            },
        );
        if let Err(err) = res {
            tracing::warn!(?err, "Failed to start a timer for a client's frame");
        }
    }

    /// Before a commit: hold it back until the time the client asked for.
    pub fn hold_for_commit_timer(&mut self, surface: &WlSurface) {
        let Some(target) = with_states(surface, |states| {
            states
                .data_map
                .get::<CommitTimerStateUserData>()
                .and_then(|state| state.borrow_mut().timestamp.take())
        }) else {
            return;
        };
        let Some(client) = surface.client() else {
            return;
        };

        let frame_time = self
            .common
            .shell
            .read()
            .visible_output_for_surface(surface)
            .and_then(|output| with_pacing(output, |p| p.frame_time))
            .unwrap_or_default();
        let now = self.common.clock.now();
        let Some(wait) = hold(
            now.into(),
            Time::<Monotonic>::from(target).into(),
            frame_time,
        ) else {
            return;
        };

        let barrier = Barrier::new(false);
        add_blocker(surface, barrier.clone());
        self.after(wait, move |state| {
            state.release(vec![Waiting {
                barrier: barrier.clone(),
                client: client.clone(),
                since: now,
            }])
        });
    }
}

impl Common {
    /// For the nested backends, which draw on the main thread with only `Common` at hand.
    pub fn frame_shown_soon(&self, output: &Output, latched: Time<Monotonic>) {
        let output = output.clone();
        self.event_loop_handle
            .insert_idle(move |state| state.frame_shown(&output, latched));
    }

    /// `output` is going away and will not show anything any more.
    pub fn release_waiting(&self, output: &Output) {
        self.frame_shown_soon(output, self.clock.now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn a_frame_only_shows_what_was_committed_before_it_started() {
        let at = |ms: u32| Time::<Monotonic>::from(MS * ms);
        assert!(shows(at(10), at(12)));
        assert!(shows(at(12), at(12)));
        // committed while the frame was already being drawn: shown by the next one
        assert!(!shows(at(13), at(12)));
    }

    #[test]
    fn a_timed_commit_waits_for_its_time_less_the_drawing() {
        assert_eq!(hold(100 * MS, 116 * MS, 2 * MS), Some(14 * MS));
        assert_eq!(hold(100 * MS, 116 * MS, Duration::ZERO), Some(16 * MS));
        // late, or only the drawing left: at once
        assert_eq!(hold(100 * MS, 90 * MS, 2 * MS), None);
        assert_eq!(hold(100 * MS, 101 * MS, 2 * MS), None);
    }
}
