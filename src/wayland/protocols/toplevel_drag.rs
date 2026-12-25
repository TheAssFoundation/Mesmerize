// SPDX-License-Identifier: GPL-3.0-only

//! `xdg_toplevel_drag_v1`: a window that follows the pointer during a drag and drop, which is how
//! browsers let a tab be torn off into its own window and put back into another one.
//!
//! This file is only the protocol. What happens to the window is up to [`ToplevelDragHandler`].

use smithay::{
    reexports::{
        wayland_protocols::xdg::{
            shell::server::xdg_toplevel::XdgToplevel,
            toplevel_drag::v1::server::{
                xdg_toplevel_drag_manager_v1::{self, XdgToplevelDragManagerV1},
                xdg_toplevel_drag_v1::{self, XdgToplevelDragV1},
            },
        },
        wayland_server::{
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
            backend::{ClientId, GlobalId},
            protocol::wl_data_source::WlDataSource,
        },
    },
    utils::{IsAlive, Logical, Point},
    wayland::{Dispatch2, GlobalDispatch2},
};
use std::sync::Mutex;

/// The window a client asked us to move along with a drag.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachedToplevel {
    pub toplevel: XdgToplevel,
    /// Where the pointer sits in the window, counted from the corner of its geometry.
    pub offset: Point<i32, Logical>,
}

#[derive(Debug)]
pub struct ToplevelDragManagerData;

#[derive(Debug)]
pub struct ToplevelDragData {
    source: WlDataSource,
    attached: Mutex<Option<AttachedToplevel>>,
}

pub trait ToplevelDragHandler: 'static {
    fn toplevel_drag_state(&mut self) -> &mut ToplevelDragState;
    /// Whether a drag of this source is still going on.
    fn drag_ongoing(&self, source: &WlDataSource) -> bool;
    /// A window was attached to the drag of `source`, which may not have started yet.
    fn toplevel_attached(&mut self, source: &WlDataSource);
    /// The client is done with the drag object.
    fn toplevel_drag_destroyed(&mut self, source: &WlDataSource);
}

#[derive(Debug)]
pub struct ToplevelDragState {
    global: GlobalId,
    drags: Vec<XdgToplevelDragV1>,
}

impl ToplevelDragState {
    pub fn new<D>(dh: &DisplayHandle) -> Self
    where
        D: GlobalDispatch<XdgToplevelDragManagerV1, ToplevelDragManagerData> + 'static,
    {
        Self {
            global: dh.create_global::<D, XdgToplevelDragManagerV1, _>(1, ToplevelDragManagerData),
            drags: Vec::new(),
        }
    }

    pub fn global_id(&self) -> GlobalId {
        self.global.clone()
    }

    fn data_for(&self, source: &WlDataSource) -> Option<&ToplevelDragData> {
        self.drags
            .iter()
            .filter_map(|drag| drag.data::<ToplevelDragData>())
            .find(|data| &data.source == source)
    }

    /// Whether the client wants to move a window along with drags of this source.
    pub fn is_toplevel_drag(&self, source: &WlDataSource) -> bool {
        self.data_for(source).is_some()
    }

    pub fn attached(&self, source: &WlDataSource) -> Option<AttachedToplevel> {
        self.data_for(source)?
            .attached
            .lock()
            .unwrap()
            .clone()
            .filter(|attached| attached.toplevel.is_alive())
    }

    pub fn detach(&self, source: &WlDataSource) {
        if let Some(data) = self.data_for(source) {
            data.attached.lock().unwrap().take();
        }
    }
}

impl<D> GlobalDispatch2<XdgToplevelDragManagerV1, D> for ToplevelDragManagerData
where
    D: Dispatch<XdgToplevelDragManagerV1, ToplevelDragManagerData> + 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<XdgToplevelDragManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, ToplevelDragManagerData);
    }
}

impl<D> Dispatch2<XdgToplevelDragManagerV1, D> for ToplevelDragManagerData
where
    D: Dispatch<XdgToplevelDragV1, ToplevelDragData> + ToplevelDragHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        manager: &XdgToplevelDragManagerV1,
        request: xdg_toplevel_drag_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            xdg_toplevel_drag_manager_v1::Request::GetXdgToplevelDrag { id, data_source } => {
                let used = state.toplevel_drag_state().is_toplevel_drag(&data_source)
                    || state.drag_ongoing(&data_source);
                let drag = data_init.init(
                    id,
                    ToplevelDragData {
                        source: data_source,
                        attached: Mutex::new(None),
                    },
                );
                if used {
                    manager.post_error(
                        xdg_toplevel_drag_manager_v1::Error::InvalidSource,
                        "data_source already used for toplevel drag",
                    );
                    return;
                }
                state.toplevel_drag_state().drags.push(drag);
            }
            xdg_toplevel_drag_manager_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}

impl<D> Dispatch2<XdgToplevelDragV1, D> for ToplevelDragData
where
    D: ToplevelDragHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        drag: &XdgToplevelDragV1,
        request: xdg_toplevel_drag_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            xdg_toplevel_drag_v1::Request::Attach {
                toplevel,
                x_offset,
                y_offset,
            } => {
                {
                    let mut attached = self.attached.lock().unwrap();
                    // The same window again only moves the offset, Chromium does that.
                    if attached
                        .as_ref()
                        .is_some_and(|old| old.toplevel.is_alive() && old.toplevel != toplevel)
                    {
                        drag.post_error(
                            xdg_toplevel_drag_v1::Error::ToplevelAttached,
                            "valid toplevel already attached",
                        );
                        return;
                    }
                    *attached = Some(AttachedToplevel {
                        toplevel,
                        offset: (x_offset, y_offset).into(),
                    });
                }
                state.toplevel_attached(&self.source);
            }
            xdg_toplevel_drag_v1::Request::Destroy => {
                // A client ends a drag early by destroying its source, so only a living one counts.
                if self.source.alive() && state.drag_ongoing(&self.source) {
                    drag.post_error(
                        xdg_toplevel_drag_v1::Error::OngoingDrag,
                        "drag has not ended",
                    );
                }
            }
            _ => unreachable!(),
        }
    }

    fn destroyed(&self, state: &mut D, _client: ClientId, resource: &XdgToplevelDragV1) {
        state
            .toplevel_drag_state()
            .drags
            .retain(|drag| drag != resource);
        state.toplevel_drag_destroyed(&self.source);
    }
}
