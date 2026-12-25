// SPDX-License-Identifier: GPL-3.0-only

//! `wp_tearing_control_v1`: a surface saying that it would rather be shown at once than whole.
//! Mesa sets it for games that turned vertical sync off, Xwayland for those that run through it.
//!
//! This is only what the client says. Whether it gets that is decided in `backend/kms/tearing.rs`.

use smithay::{
    reexports::{
        wayland_protocols::wp::tearing_control::v1::server::{
            wp_tearing_control_manager_v1::{self, WpTearingControlManagerV1},
            wp_tearing_control_v1::{self, PresentationHint, WpTearingControlV1},
        },
        wayland_server::{
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, WEnum, Weak,
            backend::{ClientId, GlobalId},
            protocol::wl_surface::WlSurface,
        },
    },
    wayland::{
        Dispatch2, GlobalDispatch2,
        compositor::{Cacheable, SurfaceData, with_states},
    },
};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug)]
pub struct TearingControlState {
    global: GlobalId,
}

impl TearingControlState {
    pub fn new<D>(dh: &DisplayHandle) -> Self
    where
        D: GlobalDispatch<WpTearingControlManagerV1, TearingControlManagerData> + 'static,
    {
        Self {
            global: dh
                .create_global::<D, WpTearingControlManagerV1, _>(1, TearingControlManagerData),
        }
    }

    pub fn global_id(&self) -> GlobalId {
        self.global.clone()
    }
}

#[derive(Debug)]
pub struct TearingControlManagerData;

#[derive(Debug)]
pub struct TearingControlData {
    surface: Weak<WlSurface>,
}

/// Set while a surface has a tearing control object, it may only have one.
#[derive(Default)]
struct HasTearingControl(AtomicBool);

#[derive(Debug, Default, Clone, Copy)]
struct TearingCachedState {
    may_tear: bool,
}

impl Cacheable for TearingCachedState {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        *self
    }

    fn merge_into(self, into: &mut Self, _dh: &DisplayHandle) {
        *into = self;
    }
}

/// Whether the client is fine with the current content of this surface being shown torn.
pub fn may_tear(states: &SurfaceData) -> bool {
    states.cached_state.has::<TearingCachedState>()
        && states
            .cached_state
            .get::<TearingCachedState>()
            .current()
            .may_tear
}

fn set_hint(surface: &WlSurface, may_tear: bool) {
    with_states(surface, |states| {
        states
            .cached_state
            .get::<TearingCachedState>()
            .pending()
            .may_tear = may_tear;
    });
}

impl<D> GlobalDispatch2<WpTearingControlManagerV1, D> for TearingControlManagerData
where
    D: Dispatch<WpTearingControlManagerV1, TearingControlManagerData> + 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<WpTearingControlManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, TearingControlManagerData);
    }
}

impl<D> Dispatch2<WpTearingControlManagerV1, D> for TearingControlManagerData
where
    D: Dispatch<WpTearingControlV1, TearingControlData> + 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        manager: &WpTearingControlManagerV1,
        request: wp_tearing_control_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_tearing_control_manager_v1::Request::GetTearingControl { id, surface } => {
                let taken = with_states(&surface, |states| {
                    states
                        .data_map
                        .get_or_insert_threadsafe(HasTearingControl::default)
                        .0
                        .swap(true, Ordering::AcqRel)
                });
                data_init.init(
                    id,
                    TearingControlData {
                        surface: surface.downgrade(),
                    },
                );
                if taken {
                    manager.post_error(
                        wp_tearing_control_manager_v1::Error::TearingControlExists,
                        "the surface already has a tearing object associated",
                    );
                }
            }
            wp_tearing_control_manager_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}

impl<D: 'static> Dispatch2<WpTearingControlV1, D> for TearingControlData {
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        _resource: &WpTearingControlV1,
        request: wp_tearing_control_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        let Ok(surface) = self.surface.upgrade() else {
            return;
        };
        match request {
            wp_tearing_control_v1::Request::SetPresentationHint { hint } => {
                set_hint(&surface, hint == WEnum::Value(PresentationHint::Async));
            }
            wp_tearing_control_v1::Request::Destroy => {
                set_hint(&surface, false);
                with_states(&surface, |states| {
                    if let Some(has) = states.data_map.get::<HasTearingControl>() {
                        has.0.store(false, Ordering::Release);
                    }
                });
            }
            _ => unreachable!(),
        }
    }

    fn destroyed(&self, _state: &mut D, _client: ClientId, _resource: &WpTearingControlV1) {}
}
