// SPDX-License-Identifier: GPL-3.0-only
//! The glass clock: one small surface in the top middle of every screen, beneath windows and cards. It is the same
//! program on the login screen and on the desktop, so the digits are in the same place on both.
//!
//! The Clock widget of Mesmer Widgets is this clock too: its place, size and settings come from the desktop's layout
//! file (`mesmerize/widgets.json` in the config folder, the `clock` entry), which Mesmer Widgets writes when it is
//! moved or resized. Without that file the clock is where it always was. On the login screen the file is a copy that
//! `prepare` made from the last user's (see root.rs), so the clock there is where the desktop one is.

use crate::digits;
use serde_json::Value;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputInfo, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::{
    ffi::{CString, OsStr, OsString},
    os::{fd::AsRawFd, unix::ffi::OsStrExt, unix::net::UnixDatagram},
    path::PathBuf,
    process::Command,
    time::{Duration, SystemTime},
};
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
/// How often the layout file is looked at, and the clock is drawn again at the least.
const TICK: Duration = Duration::from_millis(1000);

/// What the clock shows and how, from the settings of the Clock widget (the defaults are the catalog's).
#[derive(Clone, Debug, PartialEq)]
struct Look {
    hours12: bool,
    /// AM or PM after the time: the widget's 12 hours do, the desktop's own clock does not.
    half: bool,
    seconds: bool,
    date: bool,
    /// An IANA zone such as `Asia/Tokyo`; empty for this computer's.
    zone: String,
    city: bool,
}

/// Where the widget is, as Mesmer Widgets keeps it: a corner (`top left` ...) and the distances from it, in px of the
/// screen, with the box's size.
#[derive(Clone, Debug, PartialEq)]
struct Spot {
    /// The screen's model name, as the widgets call it. Empty: the screen with the number `screen`.
    display: String,
    screen: u64,
    top: bool,
    left: bool,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// What the layout file says.
#[derive(Clone, Debug, PartialEq)]
enum Plan {
    /// No layout file: the clock is where it always was, on every screen.
    Default,
    /// The layout has no clock: none is drawn.
    Nothing,
    Spot(Spot, Look),
}

/// Where a screen's surface goes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// A screen that has no clock: a 1 x 1 clear surface.
    Hidden,
    /// Width, height and distance from the top, centred by the compositor.
    Default(u32, u32, i32),
    /// Width, height, distance from the top and from the left.
    Placed(u32, u32, i32, i32),
}

/// The box of a widget being dragged, as Mesmer Widgets sends it: its distances from the top left corner.
#[derive(Clone, Debug, PartialEq)]
struct Live {
    display: String,
    left: f64,
    top: f64,
    w: f64,
    h: f64,
}

struct Face {
    output: wl_output::WlOutput,
    /// Which screen this is, in the order they came: the number a layout file may use for it.
    number: u64,
    layer: LayerSurface,
    viewport: WpViewport,
    _fraction: WpFractionalScaleV1,
    size: (u32, u32),
    /// In 120ths, as the protocol has it. `None`: the compositor has not said yet.
    scale: Option<u32>,
    configured: bool,
    hidden: bool,
    shown: Option<(String, String, (u32, u32), u32)>,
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
    plan: Plan,
    /// What the desktop's clock (no widget) shows: the panel's hours, no seconds, date or city.
    panel: Look,
    /// The layout file as it was last read, to notice a change.
    stamp: Option<SystemTime>,
    /// The time zone this process was started with, to come back to when a widget has none.
    zone: Option<OsString>,
    /// The socket Mesmer Widgets sends drags and changes over (see `receive`).
    line: Option<UnixDatagram>,
    /// The box a drag said last. Until the layout file is read again, the clock is drawn there.
    live: Option<Live>,
}

/// The layout file: the one the desktop's widgets keep, in the config folder that applies here.
fn layout_path() -> Option<PathBuf> {
    let own = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(own.join("mesmerize/widgets.json"))
}

fn stamp() -> Option<SystemTime> {
    std::fs::metadata(layout_path()?).ok()?.modified().ok()
}

fn read_plan() -> Plan {
    let Some(path) = layout_path() else { return Plan::Default };
    match std::fs::read_to_string(&path) {
        Ok(text) => parse_plan(&text).unwrap_or(Plan::Default),
        Err(_) => Plan::Default,
    }
}

/// The clock entry of a layout file, or `None` when the text is not a layout file.
fn parse_plan(text: &str) -> Option<Plan> {
    let data: Value = serde_json::from_str(text).ok()?;
    let widgets = data.get("widgets")?.as_array()?;
    let entry = widgets
        .iter()
        .find(|one| one.get("id").and_then(Value::as_str) == Some("clock-1"))
        .or_else(|| widgets.iter().find(|one| one.get("kind").and_then(Value::as_str) == Some("clock")));
    let Some(entry) = entry else { return Some(Plan::Nothing) };
    let text_of = |key: &str| entry.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let number = |key: &str| entry.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let anchor = text_of("anchor");
    let settings = entry.get("settings");
    let flag = |key: &str| settings.and_then(|s| s.get(key)).and_then(Value::as_bool).unwrap_or(false);
    let hours12 = settings.and_then(|s| s.get("hours")).and_then(Value::as_str) == Some("12");
    let look = Look {
        hours12,
        half: hours12,
        seconds: flag("seconds"),
        date: flag("date"),
        zone: settings.and_then(|s| s.get("zone")).and_then(Value::as_str).unwrap_or_default().to_string(),
        city: flag("city"),
    };
    let spot = Spot {
        display: text_of("display"),
        screen: entry.get("screen").and_then(Value::as_u64).unwrap_or(0),
        top: anchor.starts_with("top"),
        left: anchor.ends_with("left"),
        x: number("x"),
        y: number("y"),
        w: number("w").max(1.0),
        h: number("h").max(1.0),
    };
    Some(Plan::Spot(spot, look))
}

/// The desktop's own clock settings: the panel's 12 or 24 hours.
fn panel_look() -> Look {
    let military = crate::config_text("com.system76.CosmicAppletTime/v1/military_time").is_some_and(|t| t.trim() == "true");
    Look { hours12: !military, half: false, seconds: false, date: false, zone: String::new(), city: false }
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

/// The time the clock shows, the line under it (date, city) and how long until it must be drawn again.
fn now(look: &Look) -> (String, String, Duration) {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut t);
        libc::localtime_r(&t.tv_sec, &mut tm);
    }
    let millis = t.tv_nsec as u64 / 1_000_000;
    let second = tm.tm_sec.clamp(0, 59) as u64;
    let left = if look.seconds { 1000 - millis } else { 60_000 - (second * 1000 + millis) };
    let hour = tm.tm_hour;
    let mut time = digits::text(hour, tm.tm_min, !look.hours12);
    if look.seconds {
        time += &format!(":{second:02}");
    }
    if look.half {
        time += if hour < 12 { " AM" } else { " PM" };
    }
    let mut parts = Vec::new();
    if look.date {
        parts.push(date_text(&tm));
    }
    if look.city && !look.zone.is_empty() {
        parts.push(look.zone.rsplit('/').next().unwrap_or_default().replace('_', " "));
    }
    (time, parts.join(" · "), Duration::from_millis(left.max(1) + 5))
}

/// Such as "Thursday, December 31", in the language of the system.
fn date_text(tm: &libc::tm) -> String {
    let mut buffer = [0u8; 80];
    let format = c"%A, %B %-d";
    let n = unsafe { libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), format.as_ptr(), tm) };
    String::from_utf8_lossy(&buffer[..n]).into_owned()
}

/// The zone the clock shows: the widget's, else the one this process started with. The process keeps one zone.
fn set_zone(zone: &str, own: Option<&OsStr>) {
    unsafe {
        if !zone.is_empty() {
            let value = CString::new(zone).unwrap_or_default();
            libc::setenv(c"TZ".as_ptr(), value.as_ptr(), 1);
        } else if let Some(value) = own {
            let value = CString::new(value.as_bytes()).unwrap_or_default();
            libc::setenv(c"TZ".as_ptr(), value.as_ptr(), 1);
        } else {
            libc::unsetenv(c"TZ".as_ptr());
        }
        libc::tzset();
    }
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

/// The socket Mesmer Widgets tells drags over: in its runtime folder, the same as the widgets' own (desk.runtime).
fn bind_line() -> Option<UnixDatagram> {
    use std::os::unix::fs::DirBuilderExt;
    let base = match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(format!("/tmp/mesmerize-widgets-{}", unsafe { libc::getuid() })),
    };
    let folder = base.join("mesmerize-widgets");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder).ok()?;
    let path = folder.join("mesmerize-clock.sock");
    let _ = std::fs::remove_file(&path);
    let line = UnixDatagram::bind(&path).ok()?;
    line.set_nonblocking(true).ok()?;
    Some(line)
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
        plan: read_plan(),
        panel: panel_look(),
        stamp: stamp(),
        zone: std::env::var_os("TZ"),
        line: bind_line(),
        live: None,
    };
    loop {
        let changed = stamp();
        if changed != clock.stamp {
            clock.stamp = changed;
            clock.plan = read_plan();
            for i in 0..clock.faces.len() {
                clock.arrange(i);
            }
        }
        let look = match &clock.plan {
            Plan::Spot(_, look) => look.clone(),
            _ => clock.panel.clone(),
        };
        set_zone(&look.zone, clock.zone.as_deref());
        let (text, line, wait) = now(&look);
        for i in 0..clock.faces.len() {
            clock.draw(i, &text, &line);
        }
        if !alive(queue.flush())? {
            return Ok(());
        }
        if let Some(guard) = queue.prepare_read() {
            // Not longer than a tick: the layout file is looked at, and the clock may be set or the computer may have slept.
            // A drag from Mesmer Widgets wakes it at once, through the socket.
            let mut fds = [
                libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: clock.line.as_ref().map_or(-1, |line| line.as_raw_fd()), events: libc::POLLIN, revents: 0 },
            ];
            let ready = unsafe { libc::poll(fds.as_mut_ptr(), 2, wait.min(TICK).as_millis() as i32) };
            if ready > 0 && fds[0].revents != 0 && !alive(guard.read())? {
                return Ok(());
            }
            if ready > 0 {
                clock.receive();
            }
        }
        queue.dispatch_pending(&mut clock).map_err(|e| e.to_string())?;
    }
}

impl Clock {
    fn draw(&mut self, i: usize, time: &str, line: &str) {
        let face = &mut self.faces[i];
        let (true, Some(scale)) = (face.configured, face.scale) else { return };
        let (time, line) = if face.hidden { ("", "") } else { (time, line) };
        let state = (time.to_string(), line.to_string(), face.size, scale);
        if face.shown.as_ref() == Some(&state) || face.size.0 == 0 || face.size.1 == 0 {
            return;
        }
        // the font is parsed only when something is drawn: a move of the surface must not parse it again
        let Some(font) = digits::Font2::new(&self.font, self.index) else { return };
        let pixels = |v: u32| ((u64::from(v) * u64::from(scale) + 60) / 120).max(1) as usize;
        let (w, h) = (pixels(face.size.0), pixels(face.size.1));
        let size = (h as f64 * SIZE / HEIGHT) as f32;
        let map = digits::layout(&font, time, line, size, w, h);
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

    fn model_of(&self, face: &Face) -> String {
        self.outputs.info(&face.output).map(|info| info.model).unwrap_or_default()
    }

    /// Whether the widget is on this screen. A layout that names a screen no longer there falls back to its number.
    fn is_mine(&self, spot: &Spot, face: &Face) -> bool {
        if spot.display.is_empty() || !self.faces.iter().any(|one| self.model_of(one) == spot.display) {
            return face.number == spot.screen;
        }
        self.model_of(face) == spot.display
    }

    fn shape(&self, i: usize) -> Shape {
        let face = &self.faces[i];
        let info: Option<OutputInfo> = self.outputs.info(&face.output);
        let logical = info.as_ref().and_then(|info| info.logical_size).unwrap_or((1920, 1080));
        match &self.plan {
            Plan::Default => {
                let (w, h, top) = Self::place(logical);
                Shape::Default(w, h, top)
            }
            Plan::Nothing => Shape::Hidden,
            Plan::Spot(stored, _) => {
                // while a drag is on, the box the drag says (the layout file is written only on the drop)
                let spot = match &self.live {
                    Some(live) => Spot { display: live.display.clone(), screen: stored.screen, top: true, left: true, x: live.left, y: live.top, w: live.w, h: live.h },
                    None => stored.clone(),
                };
                if !self.is_mine(&spot, face) {
                    return Shape::Hidden;
                }
                let (screen_w, screen_h) = (f64::from(logical.0), f64::from(logical.1));
                let (w, h) = (spot.w.round().max(1.0), spot.h.round().max(1.0));
                let left = if spot.left { spot.x } else { screen_w - spot.x - w };
                let top = if spot.top { spot.y } else { screen_h - spot.y - h };
                Shape::Placed(w as u32, h as u32, top.round() as i32, left.round() as i32)
            }
        }
    }

    /// What Mesmer Widgets sends: a box while its widget is dragged, or `reload` after a change (the file is read again).
    fn receive(&mut self) {
        let mut buffer = [0u8; 4096];
        loop {
            let Some(line) = self.line.as_ref() else { return };
            match line.recv(&mut buffer) {
                Ok(n) => self.hear(&buffer[..n]),
                Err(_) => return,
            }
        }
    }

    fn hear(&mut self, bytes: &[u8]) {
        let Ok(message) = serde_json::from_slice::<Value>(bytes) else { return };
        if message.get("reload").is_some() {
            self.live = None;
            self.stamp = stamp();
            self.plan = read_plan();
        } else if let Some(numbers) = message.get("box").and_then(Value::as_array) {
            let n: Vec<f64> = numbers.iter().filter_map(Value::as_f64).collect();
            if n.len() != 4 {
                return;
            }
            let display = message.get("display").and_then(Value::as_str).unwrap_or_default().to_string();
            self.live = Some(Live { display, left: n[0], top: n[1], w: n[2].max(1.0), h: n[3].max(1.0) });
        } else {
            return;
        }
        for i in 0..self.faces.len() {
            self.arrange(i);
        }
    }

    /// Puts a screen's surface where the layout says (or hides it).
    fn arrange(&mut self, i: usize) {
        let shape = self.shape(i);
        let face = &mut self.faces[i];
        match shape {
            Shape::Hidden => {
                face.layer.set_anchor(Anchor::TOP | Anchor::LEFT);
                face.layer.set_margin(0, 0, 0, 0);
                face.layer.set_size(1, 1);
                face.size = (1, 1);
                face.hidden = true;
            }
            Shape::Default(w, h, top) => {
                face.layer.set_anchor(Anchor::TOP);
                face.layer.set_margin(top, 0, 0, 0);
                face.layer.set_size(w, h);
                face.size = (w, h);
                face.hidden = false;
            }
            Shape::Placed(w, h, top, left) => {
                face.layer.set_anchor(Anchor::TOP | Anchor::LEFT);
                face.layer.set_margin(top, 0, 0, left);
                face.layer.set_size(w, h);
                face.size = (w, h);
                face.hidden = false;
            }
        }
        // no redraw here: the drawn state is kept by size, so a move only moves the surface
        face.layer.commit();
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
        let number = self.faces.len() as u64;
        self.faces.push(Face {
            output,
            number,
            layer,
            viewport,
            _fraction: fraction,
            size: (w, h),
            scale: None,
            configured: false,
            hidden: false,
            shown: None,
        });
        let last = self.faces.len() - 1;
        self.arrange(last);
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if let Some(i) = self.faces.iter().position(|f| f.output == output) {
            self.arrange(i);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widget_is_read_from_its_entry() {
        let text = r#"{"version":1,"widgets":[{"id":"calendar-1","kind":"calendar","screen":0,"anchor":"top right","x":1,"y":2,"w":3,"h":4},
            {"id":"clock-1","kind":"clock","screen":1,"display":"Beyond TV","anchor":"bottom right","x":16,"y":40,"w":440,"h":150,
             "settings":{"hours":"12","seconds":true,"zone":"Asia/Tokyo","city":true}}]}"#;
        let Some(Plan::Spot(spot, look)) = parse_plan(text) else { panic!("no clock") };
        assert_eq!((spot.display.as_str(), spot.screen, spot.top, spot.left), ("Beyond TV", 1, false, false));
        assert_eq!((spot.x, spot.y, spot.w, spot.h), (16.0, 40.0, 440.0, 150.0));
        assert_eq!(look, Look { hours12: true, half: true, seconds: true, date: false, zone: "Asia/Tokyo".into(), city: true });
    }

    #[test]
    fn no_clock_in_the_layout_draws_none_and_a_broken_file_is_the_default() {
        assert_eq!(parse_plan(r#"{"version":1,"widgets":[]}"#), Some(Plan::Nothing));
        assert_eq!(parse_plan("not json"), None);
    }
}
