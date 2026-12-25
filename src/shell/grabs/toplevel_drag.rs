// SPDX-License-Identifier: GPL-3.0-only

//! The drag and drop grab, with a window moving along (see `wayland/handlers/toplevel_drag.rs`).

use smithay::{
    backend::input::ButtonState,
    input::{
        dnd::DnDGrab,
        pointer::{
            AxisFrame, ButtonEvent, GestureHoldBeginEvent, GestureHoldEndEvent,
            GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent,
            GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent,
            GrabStartData as PointerGrabStartData, MotionEvent as PointerMotionEvent, PointerGrab,
            PointerInnerHandle, RelativeMotionEvent,
        },
        touch::{
            DownEvent, GrabStartData as TouchGrabStartData, MotionEvent as TouchMotionEvent,
            OrientationEvent, ShapeEvent, TouchGrab, TouchInnerHandle, UpEvent,
        },
    },
    utils::{Logical, Point},
};

use crate::{
    shell::focus::target::PointerFocusTarget, state::State,
    wayland::handlers::toplevel_drag::ToplevelDragSource,
};

type Dnd = DnDGrab<State, ToplevelDragSource, PointerFocusTarget>;

pub struct ToplevelDragGrab {
    pub dnd: Dnd,
    pub source: ToplevelDragSource,
}

impl PointerGrab<State> for ToplevelDragGrab {
    fn motion(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        focus: Option<(PointerFocusTarget, Point<f64, Logical>)>,
        event: &PointerMotionEvent,
    ) {
        PointerGrab::motion(&mut self.dnd, data, handle, focus, event);
        data.toplevel_drag_motion(event.location);
    }

    fn relative_motion(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        focus: Option<(PointerFocusTarget, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        self.dnd.relative_motion(data, handle, focus, event);
    }

    fn button(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &ButtonEvent,
    ) {
        self.source
            .set_released(event.state == ButtonState::Released);
        self.dnd.button(data, handle, event);
        self.source.set_released(false);
    }

    fn axis(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        details: AxisFrame,
    ) {
        self.dnd.axis(data, handle, details);
    }

    fn frame(&mut self, data: &mut State, handle: &mut PointerInnerHandle<'_, State>) {
        PointerGrab::frame(&mut self.dnd, data, handle);
    }

    fn gesture_swipe_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeBeginEvent,
    ) {
        self.dnd.gesture_swipe_begin(data, handle, event);
    }

    fn gesture_swipe_update(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeUpdateEvent,
    ) {
        self.dnd.gesture_swipe_update(data, handle, event);
    }

    fn gesture_swipe_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeEndEvent,
    ) {
        self.dnd.gesture_swipe_end(data, handle, event);
    }

    fn gesture_pinch_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchBeginEvent,
    ) {
        self.dnd.gesture_pinch_begin(data, handle, event);
    }

    fn gesture_pinch_update(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchUpdateEvent,
    ) {
        self.dnd.gesture_pinch_update(data, handle, event);
    }

    fn gesture_pinch_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchEndEvent,
    ) {
        self.dnd.gesture_pinch_end(data, handle, event);
    }

    fn gesture_hold_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureHoldBeginEvent,
    ) {
        self.dnd.gesture_hold_begin(data, handle, event);
    }

    fn gesture_hold_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureHoldEndEvent,
    ) {
        self.dnd.gesture_hold_end(data, handle, event);
    }

    fn start_data(&self) -> &PointerGrabStartData<State> {
        PointerGrab::start_data(&self.dnd)
    }

    fn unset(&mut self, data: &mut State) {
        PointerGrab::unset(&mut self.dnd, data);
    }
}

impl TouchGrab<State> for ToplevelDragGrab {
    fn down(
        &mut self,
        data: &mut State,
        handle: &mut TouchInnerHandle<'_, State>,
        focus: Option<(PointerFocusTarget, Point<f64, Logical>)>,
        event: &DownEvent,
    ) {
        self.dnd.down(data, handle, focus, event);
    }

    fn up(&mut self, data: &mut State, handle: &mut TouchInnerHandle<'_, State>, event: &UpEvent) {
        self.source.set_released(true);
        self.dnd.up(data, handle, event);
        self.source.set_released(false);
    }

    fn motion(
        &mut self,
        data: &mut State,
        handle: &mut TouchInnerHandle<'_, State>,
        focus: Option<(PointerFocusTarget, Point<f64, Logical>)>,
        event: &TouchMotionEvent,
    ) {
        let ours = event.slot == TouchGrab::start_data(&self.dnd).slot;
        TouchGrab::motion(&mut self.dnd, data, handle, focus, event);
        if ours {
            data.toplevel_drag_motion(event.location);
        }
    }

    fn frame(&mut self, data: &mut State, handle: &mut TouchInnerHandle<'_, State>) {
        TouchGrab::frame(&mut self.dnd, data, handle);
    }

    fn cancel(&mut self, data: &mut State, handle: &mut TouchInnerHandle<'_, State>) {
        TouchGrab::cancel(&mut self.dnd, data, handle);
    }

    fn shape(
        &mut self,
        data: &mut State,
        handle: &mut TouchInnerHandle<'_, State>,
        event: &ShapeEvent,
    ) {
        self.dnd.shape(data, handle, event);
    }

    fn orientation(
        &mut self,
        data: &mut State,
        handle: &mut TouchInnerHandle<'_, State>,
        event: &OrientationEvent,
    ) {
        self.dnd.orientation(data, handle, event);
    }

    fn start_data(&self) -> &TouchGrabStartData<State> {
        TouchGrab::start_data(&self.dnd)
    }

    fn unset(&mut self, data: &mut State) {
        TouchGrab::unset(&mut self.dnd, data);
    }
}
