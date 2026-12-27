// SPDX-License-Identifier: GPL-3.0-only
//! The glass clock: one small surface in the top middle of every screen, beneath windows and cards. It is the same
//! program on the login screen and on the desktop, so the digits are in the same place on both.

use crate::digits;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::{os::fd::AsRawFd, process::Command, time::Duration};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::registry_queue_init,
    protocol::{wl_output, wl_shm, wl_surface},
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::{wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::{self, WpFractionalScaleV1}},
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};

/// The compositor knows the clock by this name (`glass::CLOCK`).
const NAMESPACE: &str = "mesmer-clock";
/// Font size, height of the surface and distance from the top, as parts of the screen's height.
const SIZE: f64 = 0.20;
const HEIGHT: f64 = 0.19;
const TOP: f64 = 0.055;

struct Face {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    viewport: WpViewport,
    _fraction: WpFractionalScaleV1,
    size: (u32, u32),
    /// In 120ths, as the protocol has it. `None`: the compositor has not said yet.
    scale: Option<u32>,
    configured: bool,
    shown: Option<(String, (u32, u32), u32)>,
}

struct Clock {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layers: LayerShell,
    shm: Shm,
    pool: SlotPool,
    viewporter: WpViewporter,
    fractions: WpFractionalScaleManagerV1,
    faces: Vec<Face>,
    font: Vec<u8>,
    index: u32,
}

/// The font chosen for the desktop. The outlined system font is Open Sans with a line around each letter: glass has
/// an edge of its own.
fn font() -> Result<(Vec<u8>, u32), String> {
    let chosen = crate::config_text("com.system76.CosmicTheme.Dark/v2/font")
        .and_then(|text| Some(text.split_once("family:")?.1.split('"').nth(1)?.to_string()))
        .unwrap_or_default();
    let family = if chosen.is_empty() || chosen.starts_with("Mesmerize Sans") { "Open Sans".to_string() } else { chosen };
    for name in [family.as_str(), "Open Sans", "sans-serif"] {
        let found = Command::new("fc-match").args(["-f", "%{file}\n%{index}", &format!("{}:bold", name.replace([':', ',', '-'], " "))]).output();
        let Ok(found) = found else { continue };
        let text = String::from_utf8_lossy(&found.stdout).into_owned();
        let mut lines = text.lines();
        let (Some(file), index) = (lines.next(), lines.next().and_then(|i| i.parse::<u32>().ok()).unwrap_or(0)) else { continue };
        // the high half names an instance of a variable font; its weight is set by hand
        if let Ok(data) = std::fs::read(file)
            && digits::Font2::new(&data, index & 0xffff).is_some()
        {
            return Ok((data, index & 0xffff));
        }
    }
    Err("no font with digits".into())
}

fn now() -> (String, Duration) {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut t);
        libc::localtime_r(&t.tv_sec, &mut tm);
    }
    let military = crate::config_text("com.system76.CosmicAppletTime/v1/military_time").is_some_and(|t| t.trim() == "true");
    let left = 60_000 - (tm.tm_sec.min(59) as u64 * 1000 + t.tv_nsec as u64 / 1_000_000);
    (digits::text(tm.tm_hour, tm.tm_min, military), Duration::from_millis(left + 5))
}

/// Whether the compositor is still there. Nothing to read after all, or no room to write now, is no error.
fn alive<T>(result: Result<T, wayland_client::backend::WaylandError>) -> Result<bool, String> {
    use std::io::ErrorKind::{BrokenPipe, ConnectionReset, Interrupted, WouldBlock};
    match result {
        Ok(_) => Ok(true),
        Err(wayland_client::backend::WaylandError::Io(e)) if matches!(e.kind(), WouldBlock | Interrupted) => Ok(true),
        Err(wayland_client::backend::WaylandError::Io(e)) if matches!(e.kind(), BrokenPipe | ConnectionReset) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

pub fn run() -> Result<(), String> {
    let conn = crate::connect(Duration::from_secs(20)).ok_or("no compositor")?;
    let (globals, mut queue) = registry_queue_init::<Clock>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let (font, index) = font()?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| e.to_string())?;
    let mut clock = Clock {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh).map_err(|e| e.to_string())?,
        layers: LayerShell::bind(&globals, &qh).map_err(|e| e.to_string())?,
        pool: SlotPool::new(4096, &shm).map_err(|e| e.to_string())?,
        shm,
        viewporter: globals.bind(&qh, 1..=1, ()).map_err(|e| e.to_string())?,
        fractions: globals.bind(&qh, 1..=1, ()).map_err(|e| e.to_string())?,
        faces: Vec::new(),
        font,
        index,
    };
    loop {
        let (text, wait) = now();
        for i in 0..clock.faces.len() {
            clock.draw(i, &text);
        }
        if !alive(queue.flush())? {
            return Ok(());
        }
        if let Some(guard) = queue.prepare_read() {
            // Not longer than 20 s: the clock may be set, or the computer may have slept.
            let mut fd = libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 };
            let ready = unsafe { libc::poll(&mut fd, 1, wait.as_millis().min(20_000) as i32) };
            if ready > 0 && !alive(guard.read())? {
                return Ok(());
            }
        }
        queue.dispatch_pending(&mut clock).map_err(|e| e.to_string())?;
    }
}

impl Clock {
    fn draw(&mut self, i: usize, text: &str) {
        let face = &mut self.faces[i];
        let (true, Some(scale)) = (face.configured, face.scale) else { return };
        let state = (text.to_string(), face.size, scale);
        if face.shown.as_ref() == Some(&state) || face.size.0 == 0 || face.size.1 == 0 {
            return;
        }
        let pixels = |v: u32| ((u64::from(v) * u64::from(scale) + 60) / 120).max(1) as usize;
        let (w, h) = (pixels(face.size.0), pixels(face.size.1));
        let Some(font) = digits::Font2::new(&self.font, self.index) else { return };
        let map = digits::map(&font, text, (h as f64 * SIZE / HEIGHT) as f32, w, h);
        let made = self.pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888);
        let Ok((buffer, canvas)) = made else { return };
        canvas[..map.len()].copy_from_slice(&map);
        let surface = face.layer.wl_surface();
        face.viewport.set_destination(face.size.0 as i32, face.size.1 as i32);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffer.attach_to(surface).is_ok() {
            face.layer.commit();
            face.shown = Some(state);
        }
    }

    /// Width, height and distance from the top for a screen of this logical size.
    fn place((w, h): (i32, i32)) -> (u32, u32, i32) {
        let part = |p: f64| (f64::from(h) * p).round();
        (part(SIZE * 3.0).min(f64::from(w)) as u32, part(HEIGHT) as u32, part(TOP) as i32)
    }
}

impl OutputHandler for Clock {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let size = self.outputs.info(&output).and_then(|i| i.logical_size).unwrap_or((1920, 1080));
        let surface = self.compositor.create_surface(qh);
        let viewport = self.viewporter.get_viewport(&surface, qh, ());
        let fraction = self.fractions.get_fractional_scale(&surface, qh, surface.clone());
        let layer = self.layers.create_layer_surface(qh, surface, Layer::Bottom, Some(NAMESPACE), Some(&output));
        let (w, h, top) = Self::place(size);
        layer.set_anchor(Anchor::TOP);
        layer.set_size(w, h);
        layer.set_margin(top, 0, 0, 0);
        layer.set_exclusive_zone(-1); // panels do not push it aside
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        // clicks go to what is beneath
        if let Ok(nothing) = Region::new(&self.compositor) {
            layer.wl_surface().set_input_region(Some(nothing.wl_region()));
        }
        layer.commit();
        self.faces.push(Face { output, layer, viewport, _fraction: fraction, size: (w, h), scale: None, configured: false, shown: None });
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let Some(size) = self.outputs.info(&output).and_then(|i| i.logical_size) else { return };
        if let Some(face) = self.faces.iter_mut().find(|f| f.output == output) {
            let (w, h, top) = Self::place(size);
            face.layer.set_size(w, h);
            face.layer.set_margin(top, 0, 0, 0);
            face.layer.commit();
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.faces.retain(|f| f.output != output);
    }
}

impl LayerShellHandler for Clock {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.faces.retain(|f| f.layer.wl_surface() != layer.wl_surface());
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        if let Some(face) = self.faces.iter_mut().find(|f| f.layer.wl_surface() == layer.wl_surface()) {
            if configure.new_size.0 > 0 && configure.new_size.1 > 0 {
                face.size = configure.new_size;
            }
            face.configured = true;
        }
    }
}

impl CompositorHandler for Clock {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl Dispatch<WpFractionalScaleV1, wl_surface::WlSurface> for Clock {
    fn event(state: &mut Self, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, surface: &wl_surface::WlSurface, _: &Connection, _: &QueueHandle<Self>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let Some(face) = state.faces.iter_mut().find(|f| f.layer.wl_surface() == surface)
        {
            face.scale = Some(scale);
        }
    }
}

impl ShmHandler for Clock {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Clock {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_noop!(Clock: ignore WpViewporter);
delegate_noop!(Clock: ignore WpViewport);
delegate_noop!(Clock: ignore WpFractionalScaleManagerV1);
delegate_compositor!(Clock);
delegate_output!(Clock);
delegate_shm!(Clock);
delegate_layer!(Clock);
delegate_registry!(Clock);
