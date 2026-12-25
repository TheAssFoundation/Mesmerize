// SPDX-License-Identifier: GPL-3.0-only

//! Tabs that become windows while they are dragged.
//!
//! The drag itself is an ordinary drag and drop. The window that follows it is held by the same
//! [`MoveGrab`] that moves windows by their title bar, only that here it is not the seat's grab:
//! the drag feeds it positions and lets go of it at the end. While it is held, the window isn't
//! on any workspace, so what lies below it stays the target of the drag.

use crate::{
    shell::{
        ModalBehavior, PendingWindow,
        grabs::{GrabStartData, MoveGrab, ReleaseMode, SeatMoveGrabState, ToplevelDragGrab},
    },
    state::State,
    wayland::protocols::toplevel_drag::{ToplevelDragHandler, ToplevelDragState},
};
use smithay::{
    input::{
        Seat,
        dnd::{DnDGrab, DndAction, GrabType, Source, SourceMetadata},
        pointer::Focus,
    },
    reexports::wayland_server::{
        Resource,
        protocol::{wl_data_source::WlDataSource, wl_surface::WlSurface},
    },
    utils::{IsAlive, Logical, Point, Serial},
};
use std::{
    os::fd::OwnedFd,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// The drag that is going on right now, if it may carry a window.
pub struct ActiveToplevelDrag {
    source: WlDataSource,
    seat: Seat<State>,
    start_data: GrabStartData,
    serial: Serial,
    location: Point<f64, Logical>,
    window: Option<HeldWindow>,
}

impl std::fmt::Debug for ActiveToplevelDrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActiveToplevelDrag")
            .field("source", &self.source)
            .field("window", &self.window.as_ref().map(|held| &held.surface))
            .finish_non_exhaustive()
    }
}

struct HeldWindow {
    surface: WlSurface,
    grab: MoveGrab,
}

/// A data source whose drags always end in a drop.
///
/// Letting go over the empty desktop is how a tab becomes a window, but for ordinary drag and drop
/// that is a failure, reported as `cancelled`. Browsers would take the tab back. So they hear
/// `dnd_drop_performed` first, like from KWin.
#[derive(Debug, Clone)]
pub struct ToplevelDragSource {
    source: WlDataSource,
    released: Arc<AtomicBool>,
}

impl ToplevelDragSource {
    pub fn new(source: WlDataSource) -> Self {
        Self {
            source,
            released: Arc::default(),
        }
    }

    pub fn set_released(&self, released: bool) {
        self.released.store(released, Ordering::Relaxed);
    }
}

impl IsAlive for ToplevelDragSource {
    fn alive(&self) -> bool {
        self.source.alive()
    }
}

impl Source for ToplevelDragSource {
    fn metadata(&self) -> Option<SourceMetadata> {
        Source::metadata(&self.source)
    }

    fn accepted(&self, mime_type: Option<String>) {
        Source::accepted(&self.source, mime_type);
    }

    fn choose_action(&self, action: DndAction) {
        self.source.choose_action(action);
    }

    fn send(&self, mime_type: &str, fd: OwnedFd) {
        Source::send(&self.source, mime_type, fd);
    }

    fn drop_performed(&self) {
        self.source.drop_performed();
    }

    fn cancel(&self) {
        if self.released.load(Ordering::Relaxed) {
            self.source.drop_performed();
        }
        self.source.cancel();
    }

    fn finished(&self) {
        self.source.finished();
    }
}

impl ToplevelDragHandler for State {
    fn toplevel_drag_state(&mut self) -> &mut ToplevelDragState {
        &mut self.common.toplevel_drag_state
    }

    fn drag_ongoing(&self, source: &WlDataSource) -> bool {
        self.common
            .active_toplevel_drag
            .as_ref()
            .is_some_and(|drag| &drag.source == source)
    }

    fn toplevel_attached(&mut self, source: &WlDataSource) {
        if self.drag_ongoing(source) {
            self.toplevel_drag_pick_up();
        }
    }

    fn toplevel_drag_destroyed(&mut self, source: &WlDataSource) {
        if self.drag_ongoing(source) {
            self.toplevel_drag_let_go();
        }
    }
}

impl State {
    pub(super) fn toplevel_drag_requested(
        &mut self,
        source: WlDataSource,
        seat: Seat<State>,
        serial: Serial,
        type_: GrabType,
    ) {
        let dh = self.common.display_handle.clone();
        let drag_source = ToplevelDragSource::new(source.clone());
        let start_data = match type_ {
            GrabType::Pointer => {
                let pointer = seat.get_pointer().unwrap();
                let start_data = pointer.grab_start_data().unwrap();
                let grab = ToplevelDragGrab {
                    dnd: DnDGrab::new_pointer(
                        &dh,
                        start_data.clone(),
                        drag_source.clone(),
                        seat.clone(),
                    ),
                    source: drag_source,
                };
                pointer.set_grab(self, grab, serial, Focus::Keep);
                GrabStartData::Pointer(start_data)
            }
            GrabType::Touch => {
                let touch = seat.get_touch().unwrap();
                let start_data = touch.grab_start_data().unwrap();
                let grab = ToplevelDragGrab {
                    dnd: DnDGrab::new_touch(
                        &dh,
                        start_data.clone(),
                        drag_source.clone(),
                        seat.clone(),
                    ),
                    source: drag_source,
                };
                touch.set_grab(self, grab, serial);
                GrabStartData::Touch(start_data)
            }
        };

        self.common.active_toplevel_drag = Some(ActiveToplevelDrag {
            location: start_data.location(),
            source,
            seat,
            start_data,
            serial,
            window: None,
        });
        self.toplevel_drag_pick_up();
    }

    pub fn toplevel_drag_motion(&mut self, location: Point<f64, Logical>) {
        let Some(drag) = self.common.active_toplevel_drag.as_mut() else {
            return;
        };
        drag.location = location;
        // A client may give up its drag by destroying the source.
        if !drag.source.is_alive() {
            self.toplevel_drag_let_go();
            return;
        }
        let Some(mut window) = drag.window.take() else {
            return;
        };
        window.grab.follow(self, location);
        if let Some(drag) = self.common.active_toplevel_drag.as_mut() {
            drag.window = Some(window);
        }
        self.schedule_drag_render();
    }

    fn schedule_drag_render(&mut self) {
        let outputs = self
            .common
            .shell
            .read()
            .outputs()
            .cloned()
            .collect::<Vec<_>>();
        for output in outputs {
            self.backend.schedule_render(&output);
        }
    }

    /// Takes the attached window off its workspace and into the drag. A window that isn't on
    /// screen yet is taken when it appears, see [`State::toplevel_drag_map`].
    fn toplevel_drag_pick_up(&mut self) {
        let Some(drag) = self.common.active_toplevel_drag.as_ref() else {
            return;
        };
        if drag.window.is_some() {
            return;
        }
        let Some(surface) = self
            .common
            .toplevel_drag_state
            .attached(&drag.source)
            .and_then(|attached| {
                self.common
                    .xdg_shell_state
                    .get_toplevel(&attached.toplevel)
                    .map(|toplevel| toplevel.wl_surface().clone())
            })
        else {
            return;
        };

        let (seat, serial, location) = (drag.seat.clone(), drag.serial, drag.location);
        let mut shell = self.common.shell.write();
        let Some(mapped) = shell.element_for_surface(&surface) else {
            return;
        };
        let in_stack = mapped.is_stack();
        let grab = shell.move_request(
            &surface,
            &seat,
            serial,
            ReleaseMode::NoMouseButtons,
            in_stack,
            &self.common.config,
            &self.common.event_loop_handle,
            false,
            ModalBehavior::Block,
        );
        // The windows below have to stay what they are, they are where the tab may be put.
        shell.set_overview_mode(None, self.common.event_loop_handle.clone());
        std::mem::drop(shell);

        if let Some((grab, _)) = grab {
            self.toplevel_drag_hold(surface, grab, location);
        }
    }

    fn toplevel_drag_hold(
        &mut self,
        surface: WlSurface,
        mut grab: MoveGrab,
        location: Point<f64, Logical>,
    ) {
        grab.keep_size();
        grab.follow(self, location);
        if let Some(drag) = self.common.active_toplevel_drag.as_mut() {
            drag.window = Some(HeldWindow { surface, grab });
        }
        self.schedule_drag_render();
    }

    /// Brings a new window on screen in the hand of the drag, if it was attached to it.
    pub(super) fn toplevel_drag_map(&mut self, surface: &WlSurface) -> bool {
        let Some(drag) = self.common.active_toplevel_drag.as_ref() else {
            return false;
        };
        if drag.window.is_some() || !drag.source.is_alive() {
            return false;
        }
        let Some(offset) = self
            .common
            .toplevel_drag_state
            .attached(&drag.source)
            .filter(|attached| {
                self.common
                    .xdg_shell_state
                    .get_toplevel(&attached.toplevel)
                    .is_some_and(|toplevel| toplevel.wl_surface() == surface)
            })
            .map(|attached| attached.offset)
        else {
            return false;
        };

        let mut start_data = drag.start_data.clone();
        start_data.set_location(drag.location);
        let (seat, location) = (drag.seat.clone(), drag.location);
        let grab = self.common.shell.write().map_dragged_window(
            surface,
            start_data,
            offset,
            &seat,
            &self.common.config,
            &mut self.common.toplevel_info_state,
            &mut self.common.workspace_state,
            &self.common.event_loop_handle,
        );
        let Some(grab) = grab else {
            return false;
        };
        self.toplevel_drag_hold(surface.clone(), grab, location);
        true
    }

    /// The window went away while it was held, usually because its tab joined another window.
    /// The drag goes on without it. Returns whether `surface` was that window.
    pub(super) fn toplevel_drag_lost(&mut self, surface: &WlSurface, unmapped: bool) -> bool {
        let Some(drag) = self.common.active_toplevel_drag.as_mut() else {
            return false;
        };
        let Some(held) = drag.window.take_if(|held| &held.surface == surface) else {
            return false;
        };
        let (seat, source) = (drag.seat.clone(), drag.source.clone());
        self.common.toplevel_drag_state.detach(&source);

        // Without this state the grab has nothing to put back on the workspace.
        let state = seat
            .user_data()
            .get::<SeatMoveGrabState>()
            .and_then(|state| state.lock().unwrap().take());
        std::mem::drop(held);

        if unmapped && let Some(state) = state {
            let window = state.window();
            self.common.toplevel_info_state.remove_toplevel(&window);
            self.common
                .shell
                .write()
                .pending_windows
                .push(PendingWindow {
                    surface: window,
                    seat,
                    fullscreen: None,
                    minimized: false,
                    maximized: false,
                    sticky: false,
                });
        }
        self.schedule_drag_render();
        true
    }

    /// Leaves the window where it is, but the drag goes on.
    fn toplevel_drag_let_go(&mut self) {
        if let Some(drag) = self.common.active_toplevel_drag.as_mut() {
            // Dropping the grab puts the window down.
            drag.window.take();
        }
    }

    /// The drag is over. Returns whether a window was put down.
    pub(super) fn toplevel_drag_ended(&mut self, seat: &Seat<State>) -> bool {
        let Some(drag) = self
            .common
            .active_toplevel_drag
            .take_if(|drag| &drag.seat == seat)
        else {
            return false;
        };
        self.common.toplevel_drag_state.detach(&drag.source);
        drag.window.is_some()
    }
}
