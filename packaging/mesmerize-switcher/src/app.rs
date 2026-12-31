//! The running program: it keeps the open windows in the order they were last used (asleep between changes) and shows
//! the carousel while Alt or Super is held.
//!
//! How windows are followed and copied (ext-foreign-toplevel-list, COSMIC's toplevel protocols,
//! ext-image-copy-capture) comes from Pivot, Copyright (c) 2026 Sigma Studios, MIT (LICENSE.pivot).

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::os::fd::AsFd;
use std::os::unix::net::UnixListener;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use resvg::tiny_skia::Pixmap;
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use wayland_client::backend::{ObjectId, WaylandError};
use wayland_client::globals::{registry_queue_init, GlobalList, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer::WlBuffer,
    wl_callback::{self, WlCallback},
    wl_compositor::WlCompositor,
    wl_keyboard::{self, WlKeyboard},
    wl_pointer::{self, WlPointer},
    wl_registry::{self, WlRegistry},
    wl_seat::{self, WlSeat},
    wl_shm::{self, WlShm},
    wl_shm_pool::WlShmPool,
    wl_surface::{self, WlSurface},
};
use wayland_client::{
    delegate_noop, event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
};

use cosmic_protocols::toplevel_info::v1::client::{
    zcosmic_toplevel_handle_v1::{self, ZcosmicToplevelHandleV1},
    zcosmic_toplevel_info_v1::{self, ZcosmicToplevelInfoV1},
};
use cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1::ZcosmicToplevelManagerV1;
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
};
use wayland_protocols::ext::image_capture_source::v1::client::{
    ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
    ext_image_capture_source_v1::ExtImageCaptureSourceV1,
};
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1::{self, ExtImageCopyCaptureFrameV1},
    ext_image_copy_capture_manager_v1::{self, ExtImageCopyCaptureManagerV1},
    ext_image_copy_capture_session_v1::{self, ExtImageCopyCaptureSessionV1},
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{self, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1::{self, ZwpLinuxBufferParamsV1},
    zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1,
    zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{self, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, ZwlrLayerSurfaceV1},
};

use crate::buffers::{self, GbmAllocator, Mmap};
use crate::carousel;
use crate::gl::{Gl, Texture, Window};
use crate::icons::Icons;
use crate::ipc;
use crate::text::Text;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// A quick Alt+Tab is over before this: it changes the window and shows nothing.
const SHOW_AFTER: Duration = Duration::from_millis(130);
/// Copies are kept for windows this near to the middle of the row (three on each side are drawn).
const NEAR: f32 = 4.0;

// evdev key codes: the same on every keyboard layout
const KEY_ESC: u32 = 1;
const KEY_TAB: u32 = 15;
const KEY_LEFT: u32 = 105;
const KEY_RIGHT: u32 = 106;
const KEYS_SHIFT: [u32; 2] = [42, 54];
/// Ctrl, Alt and Super, left and right.
const KEYS_HELD: [u32; 6] = [29, 97, 56, 100, 125, 126];
const MOD_SHIFT: u32 = 1;
const MODS_HELD: u32 = 1 << 2 | 1 << 3 | 1 << 6;
const BTN_LEFT: u32 = 0x110;

/// A window, by the id of its ext_foreign_toplevel_handle_v1.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub ObjectId);

struct Toplevel {
    ext: ExtForeignToplevelHandleV1,
    cosmic: ZcosmicToplevelHandleV1,
    title: String,
    app_id: String,
    activated: bool,
    size: Option<(i32, i32)>,
}

/// What the compositor asks a window's copy to look like.
#[derive(Clone, Default, PartialEq)]
struct Shape {
    width: u32,
    height: u32,
    shm_formats: Vec<wl_shm::Format>,
    device: Option<u64>,
    dmabuf_formats: Vec<(u32, Vec<u64>)>,
}

/// One buffer the compositor copies the window into, and the same memory as a texture.
struct Slot {
    buffer: WlBuffer,
    tex: Texture,
    /// Only for shared memory: it has to be uploaded after each copy.
    map: Option<Mmap>,
    width: u32,
    height: u32,
    /// Nothing is in it yet.
    empty: bool,
}

impl Capture {
    /// Whether the next copy may be asked for; before the row is shown one is enough.
    fn wants_copy(&self, visible: bool) -> bool {
        !self.stopped && self.frame.is_none() && self.shape.is_some() && (visible || self.shown.is_none())
    }
}

struct Capture {
    source: ExtImageCaptureSourceV1,
    session: ExtImageCopyCaptureSessionV1,
    incoming: Shape,
    shape: Option<Shape>,
    /// One is used: the compositor writes only what changed since its last copy, so taking turns would leave old patches in
    /// each. The other takes over when the window has a new size, and until then the old picture stays.
    slots: [Option<Slot>; 2],
    /// The copy being made (the protocol allows one at a time) and where it goes.
    frame: Option<(ExtImageCopyCaptureFrameV1, usize)>,
    shown: Option<usize>,
    /// Not before: the compositor answers at once, changed or not, so the pace is set here.
    again_at: Option<Instant>,
    /// The copy being made has something new in it.
    changed: bool,
    failures: u32,
    stopped: bool,
    no_dmabuf: bool,
}

struct Entry {
    key: Key,
    cap: Option<Capture>,
    icon: Option<Option<Texture>>,
    title: Option<Option<(Texture, f32, f32)>>,
}

struct Overlay {
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    viewport: WpViewport,
    fractional: Option<WpFractionalScaleV1>,
    /// Every key comes here while the row is open: with Super held, Esc would lock the screen instead of closing it.
    all_keys: Option<ZwpKeyboardShortcutsInhibitorV1>,
    window: Option<Window>,
    entries: Vec<Entry>,
    /// Logical pixels, 0 until the compositor has said how large the screen is.
    size: (i32, i32),
    scale120: u32,
    selected: usize,
    /// The row's position and speed; it runs after `goal`.
    pos: f32,
    speed: f32,
    goal: f32,
    /// 0 to 1 while the row appears.
    open: f32,
    opened: Instant,
    visible: bool,
    dirty: bool,
    /// When the last picture was handed over, until the compositor asks for the next.
    waiting: Option<Instant>,
    drawn: Option<Instant>,
    has_focus: bool,
    pressed: HashSet<u32>,
    mods: u32,
}

impl Overlay {
    fn scale(&self) -> f32 {
        self.scale120 as f32 / 120.0
    }

    fn pixels(&self) -> (i32, i32) {
        let f = |v: i32| (v as f32 * self.scale()).round() as i32;
        (f(self.size.0), f(self.size.1))
    }

    fn held(&self) -> bool {
        self.mods & MODS_HELD != 0 || KEYS_HELD.iter().any(|k| self.pressed.contains(k))
    }

    fn step(&mut self, by: isize) {
        let n = self.entries.len();
        self.select((self.selected as isize + by).rem_euclid(n as isize) as usize);
    }

    fn select(&mut self, i: usize) {
        self.selected = i;
        self.goal = carousel::target(self.goal, i, self.entries.len());
        self.dirty = true;
    }

    fn cards(&self, aspects: &[f32]) -> Vec<carousel::Card> {
        let (w, h) = self.pixels();
        let open = 1.0 - (1.0 - self.open).powi(3);
        carousel::cards(w as f32, h as f32, aspects, self.pos, open)
    }
}

pub struct App {
    qh: QueueHandle<App>,
    compositor: WlCompositor,
    shm: WlShm,
    viewporter: WpViewporter,
    layer_shell: ZwlrLayerShellV1,
    fractional_mgr: Option<WpFractionalScaleManagerV1>,
    dmabuf: Option<ZwpLinuxDmabufV1>,
    cursor_mgr: Option<WpCursorShapeManagerV1>,
    keys_mgr: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    seat: WlSeat,
    keyboard: Option<WlKeyboard>,
    pointer: Option<WlPointer>,
    cursor: Option<WpCursorShapeDeviceV1>,
    pointer_at: Option<(f32, f32)>,
    _list: ExtForeignToplevelListV1,
    info: ZcosmicToplevelInfoV1,
    manager: ZcosmicToplevelManagerV1,
    capture_mgr: Option<ExtImageCopyCaptureManagerV1>,
    source_mgr: Option<ExtForeignToplevelImageCaptureSourceManagerV1>,

    toplevels: HashMap<Key, Toplevel>,
    /// Last used first.
    order: Vec<Key>,

    // the overlay goes before the drawing it uses
    overlay: Option<Overlay>,
    gbm: HashMap<u64, Option<GbmAllocator>>,
    icons: Icons,
    icon_cache: HashMap<(String, u32), Option<Pixmap>>,
    text: Text,
    gl: Gl,
    guard: Guard,
}

/// The open switcher holds the keyboard. Should this program ever hang then, it ends itself, which gives the keyboard
/// back (and the session starts it again). Asleep while the switcher is closed.
struct Guard {
    beat: Arc<AtomicU64>,
    thread: std::thread::Thread,
}

impl Guard {
    fn now() -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
    }

    fn new() -> Self {
        let beat = Arc::new(AtomicU64::new(0));
        let seen = beat.clone();
        let thread = std::thread::spawn(move || loop {
            match seen.load(Ordering::Relaxed) {
                0 => std::thread::park(),
                t if Self::now().saturating_sub(t) > 3000 => {
                    eprintln!("mesmerize-switcher: no answer for 3 s with the keyboard held, giving up");
                    std::process::abort();
                }
                _ => std::thread::sleep(Duration::from_millis(500)),
            }
        });
        Self { beat, thread: thread.thread().clone() }
    }

    fn beat(&self, open: bool) {
        let before = self.beat.swap(if open { Self::now() } else { 0 }, Ordering::Relaxed);
        if open && before == 0 {
            self.thread.unpark();
        }
    }
}

pub fn run(listener: UnixListener) -> Res<()> {
    let conn = Connection::connect_to_env().map_err(|e| format!("cannot connect to Wayland: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<App>(&conn)?;
    let qh = queue.handle();
    let mut app = App::new(&conn, &globals, &qh)?;
    queue.roundtrip(&mut app)?;
    app.event_loop(&conn, &mut queue, &listener)
}

fn need<I: Proxy + 'static>(globals: &GlobalList, qh: &QueueHandle<App>, versions: std::ops::RangeInclusive<u32>) -> Res<I>
where
    App: Dispatch<I, ()>,
{
    globals.bind::<I, App, ()>(qh, versions, ()).map_err(|e| format!("the compositor has no {}: {e}", I::interface().name).into())
}

impl App {
    fn new(conn: &Connection, globals: &GlobalList, qh: &QueueHandle<App>) -> Res<Self> {
        Ok(Self {
            qh: qh.clone(),
            compositor: need(globals, qh, 4..=6)?,
            shm: need(globals, qh, 1..=1)?,
            viewporter: need(globals, qh, 1..=1)?,
            layer_shell: need(globals, qh, 3..=4)?,
            fractional_mgr: globals.bind(qh, 1..=1, ()).ok(),
            dmabuf: globals.bind(qh, 3..=4, ()).ok(),
            cursor_mgr: globals.bind(qh, 1..=1, ()).ok(),
            keys_mgr: globals.bind(qh, 1..=1, ()).ok(),
            seat: need(globals, qh, 1..=8)?,
            keyboard: None,
            pointer: None,
            cursor: None,
            pointer_at: None,
            info: need(globals, qh, 2..=3)?,
            manager: need(globals, qh, 1..=4)?,
            _list: need(globals, qh, 1..=1)?,
            capture_mgr: globals.bind(qh, 1..=1, ()).ok(),
            source_mgr: globals.bind(qh, 1..=1, ()).ok(),
            toplevels: HashMap::new(),
            order: Vec::new(),
            overlay: None,
            gbm: HashMap::new(),
            icons: Icons::new(),
            icon_cache: HashMap::new(),
            text: Text::new(),
            gl: Gl::new(conn)?,
            guard: Guard::new(),
        })
    }

    fn event_loop(&mut self, conn: &Connection, queue: &mut EventQueue<App>, listener: &UnixListener) -> Res<()> {
        listener.set_nonblocking(true)?;
        loop {
            queue.dispatch_pending(self)?;
            self.update()?;
            self.guard.beat(self.overlay.is_some());
            conn.flush()?;
            let Some(guard) = queue.prepare_read() else { continue };
            let timeout = self.wake_at().map(|d| {
                let d = d.saturating_duration_since(Instant::now());
                Timespec { tv_sec: d.as_secs() as _, tv_nsec: d.subsec_nanos() as _ }
            });
            let (wayland, command) = {
                let fd = guard.connection_fd();
                let mut fds = [PollFd::new(&fd, PollFlags::IN), PollFd::new(listener, PollFlags::IN)];
                match poll(&mut fds, timeout.as_ref()) {
                    Ok(_) => {}
                    Err(rustix::io::Errno::INTR) => continue,
                    Err(e) => return Err(e.into()),
                }
                (!fds[0].revents().is_empty(), !fds[1].revents().is_empty())
            };
            if wayland {
                match guard.read() {
                    Ok(_) => {}
                    Err(WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(e) => return Err(format!("the desktop is gone: {e}").into()),
                }
            } else {
                drop(guard);
            }
            if command {
                self.commands(listener);
            }
        }
    }

    fn commands(&mut self, listener: &UnixListener) {
        while let Ok((stream, _)) = listener.accept() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
            let mut word = String::new();
            let _ = stream.take(32).read_to_string(&mut word);
            if let Some(by) = word.lines().next().and_then(ipc::parse) {
                match self.overlay.as_mut() {
                    Some(ov) => ov.step(by),
                    None => self.show(by),
                }
            }
        }
    }

    /// The next moment something is due without an event.
    fn wake_at(&self) -> Option<Instant> {
        let ov = self.overlay.as_ref()?;
        let now = Instant::now();
        let mut at = now + Duration::from_secs(1); // the guard's beat
        if !ov.visible {
            at = at.min(ov.opened + SHOW_AFTER);
        }
        if let Some(t) = ov.waiting {
            at = at.min(t + Duration::from_millis(100));
        }
        for t in ov.entries.iter().filter_map(|e| e.cap.as_ref().filter(|c| c.wants_copy(ov.visible))?.again_at) {
            at = at.min(t);
        }
        Some(at.max(now))
    }

    // ---- open and close

    fn show(&mut self, by: isize) {
        if self.order.is_empty() {
            return;
        }
        if self.icons.refresh() {
            self.icon_cache.clear();
        }
        let qh = &self.qh;
        let surface = self.compositor.create_surface(qh, ());
        // a namespace of its own: the compositor puts glass behind some names, and this one is to be clear
        let layer =
            self.layer_shell.get_layer_surface(&surface, None, zwlr_layer_shell_v1::Layer::Overlay, "mesmerize-switcher".into(), qh, ());
        use zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity};
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        let viewport = self.viewporter.get_viewport(&surface, qh, ());
        let fractional = self.fractional_mgr.as_ref().map(|m| m.get_fractional_scale(&surface, qh, ()));
        let all_keys = self.keys_mgr.as_ref().map(|m| m.inhibit_shortcuts(&surface, &self.seat, qh, ()));
        surface.commit();
        let entries = self.order.iter().map(|k| Entry { key: k.clone(), cap: None, icon: None, title: None }).collect();
        let mut ov = Overlay {
            surface,
            layer,
            viewport,
            fractional,
            all_keys,
            window: None,
            entries,
            size: (0, 0),
            scale120: 120,
            selected: 0,
            pos: 0.0,
            speed: 0.0,
            goal: 0.0,
            open: 0.0,
            opened: Instant::now(),
            visible: false,
            dirty: true,
            waiting: None,
            drawn: None,
            has_focus: false,
            pressed: HashSet::new(),
            mods: 0,
        };
        // the row starts at the window in use and slides on to the one before it
        ov.step(by);
        self.overlay = Some(ov);
    }

    fn hide(&mut self) {
        let Some(ov) = self.overlay.take() else { return };
        for e in ov.entries {
            self.drop_entry(e);
        }
        if let Some(w) = ov.window {
            self.gl.close(w);
        }
        if let Some(f) = ov.fractional {
            f.destroy();
        }
        if let Some(k) = ov.all_keys {
            k.destroy();
        }
        ov.viewport.destroy();
        ov.layer.destroy();
        ov.surface.destroy();
        self.text.trim();
    }

    /// Goes to the chosen window, on whichever workspace and also when it is minimized.
    fn choose(&mut self) {
        let key = self.overlay.as_ref().map(|ov| ov.entries[ov.selected].key.clone());
        self.hide();
        let Some(key) = key else { return };
        if let Some(t) = self.toplevels.get(&key) {
            self.manager.activate(&t.cosmic, &self.seat);
            self.used(&key);
        }
    }

    fn used(&mut self, key: &Key) {
        if let Some(i) = self.order.iter().position(|k| k == key) {
            self.order[..=i].rotate_right(1);
        }
    }

    fn drop_entry(&self, e: Entry) {
        if let Some(c) = e.cap {
            self.drop_capture(c);
        }
        for t in [e.icon.flatten(), e.title.flatten().map(|t| t.0)].into_iter().flatten() {
            self.gl.free(t);
        }
    }

    fn drop_slot(&self, s: Slot) {
        self.gl.free(s.tex);
        s.buffer.destroy();
    }

    fn drop_capture(&self, c: Capture) {
        if let Some((f, _)) = c.frame {
            f.destroy();
        }
        c.session.destroy();
        c.source.destroy();
        for s in c.slots.into_iter().flatten() {
            self.drop_slot(s);
        }
    }

    // ---- each round of the loop

    fn update(&mut self) -> Res<()> {
        let Some(mut ov) = self.overlay.take() else { return Ok(()) };
        let now = Instant::now();
        // something else holds the keyboard (the lock screen): there is no Alt to let go of
        if !ov.has_focus && now > ov.opened + Duration::from_millis(1500) {
            self.overlay = Some(ov);
            self.hide();
            return Ok(());
        }
        if !ov.visible && now >= ov.opened + SHOW_AFTER {
            ov.visible = true;
            ov.dirty = true;
        }
        self.copy_windows(&mut ov, now);
        let free = ov.waiting.is_none_or(|t| now >= t + Duration::from_millis(100));
        let r = if ov.dirty && free && ov.size.0 > 0 { self.draw(&mut ov, now) } else { Ok(()) };
        self.overlay = Some(ov);
        r
    }

    fn aspects(&self, ov: &Overlay) -> Vec<f32> {
        let of = |e: &Entry| {
            let shape = e.cap.as_ref().and_then(|c| c.shape.as_ref()).map(|s| (s.width as f32, s.height as f32));
            let size = || self.toplevels.get(&e.key)?.size.map(|s| (s.0 as f32, s.1 as f32));
            shape.or_else(size).filter(|s| s.0 > 0.0 && s.1 > 0.0).map_or(1.6, |s| s.0 / s.1)
        };
        ov.entries.iter().map(of).collect()
    }

    fn draw(&mut self, ov: &mut Overlay, now: Instant) -> Res<()> {
        let (w, h) = ov.pixels();
        match &ov.window {
            Some(win) => self.gl.resize(win, w, h),
            None => ov.window = Some(self.gl.window(&ov.surface, w, h)?),
        }
        ov.dirty = false;
        if ov.visible {
            let dt = ov.drawn.map_or(1.0 / 120.0, |t| (now - t).as_secs_f32()).min(0.05);
            ov.drawn = Some(now);
            let moving = carousel::spring(&mut ov.pos, &mut ov.speed, ov.goal, dt);
            ov.open = (ov.open + dt / 0.16).min(1.0);
            ov.dirty = moving || ov.open < 1.0;
        }
        self.gl.begin(w, h, 0.42 * ov.open);
        let screen = (w as f32, h as f32);
        // the cards are a share of the screen, so on a large one icons and titles grow with them
        let s = ov.scale().max(screen.1.min(screen.0) / 1100.0);
        let aspects = self.aspects(ov);
        // icons and titles are made while the switcher is still waiting to be shown
        let cards = ov.cards(&aspects);
        for c in &cards {
            self.make_labels(&mut ov.entries[c.index], s, screen.0);
        }
        if ov.visible {
            for c in &cards {
                let e = &ov.entries[c.index];
                let copy = e.cap.as_ref().and_then(|k| k.slots[k.shown?].as_ref()).map(|s| &s.tex);
                self.gl.card(screen, c, copy, s);
                let icon = e.icon.as_ref().and_then(|i| i.as_ref());
                if let (None, Some(icon)) = (copy, icon) {
                    let (x, y, k) = c.project(0.0, 0.0);
                    self.gl.picture(screen, icon, x, y, 96.0 * s / k, 96.0 * s / k, c.light, c.alpha);
                }
                let (x, y, k) = c.project(0.0, c.half_h + 38.0 * s);
                if let Some(icon) = icon {
                    self.gl.picture(screen, icon, x.round(), y.round(), 48.0 * s / k, 48.0 * s / k, c.light, c.alpha);
                }
                if let Some(Some((t, tw, th))) = &e.title {
                    let near = (1.0 - 2.2 * c.off.abs()).max(0.0) * c.alpha;
                    if near > 0.0 {
                        // on whole pixels, or the letters blur
                        let at = |mid: f32, size: f32| (mid - size / 2.0).round() + size / 2.0;
                        self.gl.picture(screen, t, at(x, *tw), at(y + 48.0 * s, *th), *tw, *th, 1.0, near);
                    }
                }
            }
        }
        ov.viewport.set_destination(ov.size.0, ov.size.1);
        ov.surface.frame(&self.qh, ());
        ov.waiting = Some(now);
        self.gl.swap(ov.window.as_ref().unwrap())
    }

    fn make_labels(&mut self, e: &mut Entry, scale: f32, screen_w: f32) {
        let Some(t) = self.toplevels.get(&e.key) else { return };
        if e.icon.is_none() {
            let px = (96.0 * scale).round() as u32;
            let pm = self.icon_cache.entry((t.app_id.clone(), px)).or_insert_with(|| {
                self.icons.load(&t.app_id, px).or_else(|| self.icons.load("application-x-executable", px))
            });
            e.icon = Some(pm.as_ref().and_then(|p| self.gl.pixmap(p).ok()));
        }
        if e.title.is_none() {
            let text = if t.title.trim().is_empty() { &t.app_id } else { &t.title };
            let pm = self.text.draw(text, (18.0 * scale).round(), screen_w * 0.6);
            e.title = Some(pm.and_then(|p| Some((self.gl.pixmap(&p).ok()?, p.width() as f32, p.height() as f32))));
        }
    }

    // ---- copies of the windows

    fn copy_windows(&mut self, ov: &mut Overlay, now: Instant) {
        let n = ov.entries.len();
        for i in 0..n {
            let near = |pos: f32| (carousel::target(pos, i, n) - pos).abs() <= NEAR;
            if !near(ov.pos) && !near(ov.goal) {
                if let Some(c) = ov.entries[i].cap.take() {
                    self.drop_capture(c);
                }
                continue;
            }
            let key = ov.entries[i].key.clone();
            if ov.entries[i].cap.is_none() {
                ov.entries[i].cap = self.start_capture(&key);
            }
            let Some(cap) = ov.entries[i].cap.as_mut() else { continue };
            if !cap.wants_copy(ov.visible) || cap.again_at.is_some_and(|t| now < t) {
                continue;
            }
            // the card in front is live, those beside it change now and then
            cap.again_at = Some(now + Duration::from_millis(if i == ov.selected { 16 } else { 66 }));
            let Some(shape) = cap.shape.clone().filter(|s| s.width > 0 && s.height > 0) else { continue };
            let fits = |s: &Option<Slot>| s.as_ref().is_some_and(|s| (s.width, s.height) == (shape.width, shape.height));
            let to = match cap.shown {
                Some(i) if !fits(&cap.slots[i]) => 1 - i,
                Some(i) => i,
                None => 0,
            };
            if !fits(&cap.slots[to]) {
                if let Some(old) = cap.slots[to].take() {
                    self.drop_slot(old);
                }
            }
            if cap.slots[to].is_none() {
                cap.slots[to] = self.make_slot(&key, &shape, cap.no_dmabuf);
            }
            cap.changed = false;
            let Some(slot) = &cap.slots[to] else {
                cap.stopped = true;
                continue;
            };
            let frame = cap.session.create_frame(&self.qh, key.clone());
            frame.attach_buffer(&slot.buffer);
            // the compositor knows what has changed since a buffer was last filled; a new one needs everything
            if slot.empty {
                frame.damage_buffer(0, 0, slot.width as i32, slot.height as i32);
            }
            frame.capture();
            cap.frame = Some((frame, to));
        }
    }

    fn start_capture(&self, key: &Key) -> Option<Capture> {
        let source = self.source_mgr.as_ref()?.create_source(&self.toplevels.get(key)?.ext, &self.qh, ());
        let options = ext_image_copy_capture_manager_v1::Options::empty();
        let session = self.capture_mgr.as_ref()?.create_session(&source, options, &self.qh, key.clone());
        Some(Capture {
            source,
            session,
            incoming: Shape::default(),
            shape: None,
            slots: [None, None],
            frame: None,
            shown: None,
            again_at: None,
            changed: false,
            failures: 0,
            stopped: false,
            no_dmabuf: false,
        })
    }

    fn make_slot(&mut self, key: &Key, c: &Shape, no_dmabuf: bool) -> Option<Slot> {
        let (width, height) = (c.width, c.height);
        if let (false, Some(dmabuf), Some(dev)) = (no_dmabuf, self.dmabuf.as_ref(), c.device) {
            let gbm = self.gbm.entry(dev).or_insert_with(|| {
                GbmAllocator::open(dev).map_err(|e| eprintln!("mesmerize-switcher: no video memory for previews: {e}")).ok()
            });
            if let (Some(gbm), Some((format, mods))) = (gbm.as_ref(), buffers::pick_dmabuf_format(&c.dmabuf_formats)) {
                let made = gbm.alloc(width, height, *format, mods).map_err(|e| e.to_string());
                match made.and_then(|d| Ok((self.gl.dmabuf(&d, width, height, *format).map_err(|e| e.to_string())?, d))) {
                    Ok((tex, d)) => {
                        let params = dmabuf.create_params(&self.qh, key.clone());
                        for (i, p) in d.planes.iter().enumerate() {
                            params.add(p.fd.as_fd(), i as u32, p.offset, p.stride, (d.modifier >> 32) as u32, d.modifier as u32);
                        }
                        let none = zwp_linux_buffer_params_v1::Flags::empty();
                        let buffer = params.create_immed(width as i32, height as i32, *format, none, &self.qh, ());
                        params.destroy();
                        return Some(Slot { buffer, tex, map: None, width, height, empty: true });
                    }
                    Err(e) => eprintln!("mesmerize-switcher: {width}x{height} preview in shared memory instead: {e}"),
                }
            }
        }
        use wl_shm::Format as F;
        let (format, bgr, opaque) = [
            (F::Argb8888, true, false),
            (F::Xrgb8888, true, true),
            (F::Abgr8888, false, false),
            (F::Xbgr8888, false, true),
        ]
        .into_iter()
        .find(|f| c.shm_formats.contains(&f.0))?;
        let size = width as usize * height as usize * 4;
        let (fd, map) = buffers::shm_file(size).ok()?;
        let pool = self.shm.create_pool(fd.as_fd(), size as i32, &self.qh, ());
        let buffer = pool.create_buffer(0, width as i32, height as i32, width as i32 * 4, format, &self.qh, ());
        pool.destroy();
        Some(Slot { buffer, tex: self.gl.shared(bgr, opaque).ok()?, map: Some(map), width, height, empty: true })
    }

    fn capture_of(&mut self, key: &Key) -> Option<&mut Capture> {
        self.overlay.as_mut()?.entries.iter_mut().find(|e| &e.key == key)?.cap.as_mut()
    }

    fn redraw(&mut self) {
        if let Some(ov) = self.overlay.as_mut() {
            ov.dirty = true;
        }
    }

    fn window_gone(&mut self, key: &Key) {
        self.order.retain(|k| k != key);
        if let Some(mut ov) = self.overlay.take() {
            if let Some(i) = ov.entries.iter().position(|e| &e.key == key) {
                let e = ov.entries.remove(i);
                self.drop_entry(e);
                // the row closes up; the chosen card stays chosen, else its successor is
                let n = ov.entries.len();
                let sel = if ov.selected > i { ov.selected - 1 } else { ov.selected.min(n.saturating_sub(1)) };
                let away = ov.pos - ov.goal;
                ov.selected = sel;
                ov.goal = sel as f32;
                ov.pos = ov.goal + away;
                ov.dirty = true;
            }
            let empty = ov.entries.is_empty();
            self.overlay = Some(ov);
            if empty {
                self.hide();
            }
        }
        if let Some(t) = self.toplevels.remove(key) {
            t.cosmic.destroy();
            t.ext.destroy();
        }
    }

    // ---- keys and mouse

    fn key_pressed(&mut self, k: u32) {
        let Some(ov) = self.overlay.as_mut() else { return };
        ov.pressed.insert(k);
        let shift = ov.mods & MOD_SHIFT != 0 || KEYS_SHIFT.iter().any(|k| ov.pressed.contains(k));
        match k {
            KEY_ESC => self.hide(),
            KEY_TAB => ov.step(if shift { -1 } else { 1 }),
            KEY_LEFT => ov.step(-1),
            KEY_RIGHT => ov.step(1),
            _ => {}
        }
    }

    fn let_go(&mut self) {
        if self.overlay.as_ref().is_some_and(|ov| ov.has_focus && !ov.held()) {
            self.choose();
        }
    }

    fn clicked(&mut self) {
        let Some(ov) = self.overlay.as_ref().filter(|ov| ov.visible) else { return };
        let Some((x, y)) = self.pointer_at.map(|(x, y)| (x * ov.scale(), y * ov.scale())) else { return };
        let hit = ov.cards(&self.aspects(ov)).iter().rev().find(|c| c.contains(x, y)).map(|c| c.index);
        match hit {
            Some(i) => {
                self.overlay.as_mut().unwrap().selected = i;
                self.choose();
            }
            None => self.hide(),
        }
    }
}

// ---- what the compositor says

impl Dispatch<WlRegistry, GlobalListContents> for App {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

delegate_noop!(App: ignore WlCompositor);
delegate_noop!(App: ignore WlShm);
delegate_noop!(App: ignore WlShmPool);
delegate_noop!(App: ignore WlBuffer);
delegate_noop!(App: ignore ZwpKeyboardShortcutsInhibitManagerV1);
delegate_noop!(App: ignore ZwpKeyboardShortcutsInhibitorV1);
delegate_noop!(App: ignore WpViewporter);
delegate_noop!(App: ignore WpViewport);
delegate_noop!(App: ignore ZwlrLayerShellV1);
delegate_noop!(App: ignore WpFractionalScaleManagerV1);
delegate_noop!(App: ignore WpCursorShapeManagerV1);
delegate_noop!(App: ignore WpCursorShapeDeviceV1);
delegate_noop!(App: ignore ZwpLinuxDmabufV1);
delegate_noop!(App: ignore ExtImageCopyCaptureManagerV1);
delegate_noop!(App: ignore ExtForeignToplevelImageCaptureSourceManagerV1);
delegate_noop!(App: ignore ExtImageCaptureSourceV1);
delegate_noop!(App: ignore ZcosmicToplevelManagerV1);

impl Dispatch<ZwpLinuxBufferParamsV1, Key> for App {
    fn event(state: &mut Self, _: &ZwpLinuxBufferParamsV1, event: zwp_linux_buffer_params_v1::Event, key: &Key, _: &Connection, _: &QueueHandle<Self>) {
        if let zwp_linux_buffer_params_v1::Event::Failed = event {
            if let Some(c) = state.capture_of(key) {
                c.no_dmabuf = true;
            }
        }
    }
}

impl Dispatch<WlCallback, ()> for App {
    fn event(state: &mut Self, _: &WlCallback, event: wl_callback::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let (wl_callback::Event::Done { .. }, Some(ov)) = (event, state.overlay.as_mut()) {
            ov.waiting = None;
        }
    }
}

impl Dispatch<WlSurface, ()> for App {
    fn event(state: &mut Self, surface: &WlSurface, event: wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_surface::Event::PreferredBufferScale { factor } = event {
            if state.fractional_mgr.is_none() && state.overlay.as_ref().is_some_and(|ov| &ov.surface == surface) {
                state.rescale(factor.max(1) as u32 * 120);
            }
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for App {
    fn event(state: &mut Self, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.rescale(scale);
        }
    }
}

impl App {
    fn rescale(&mut self, scale120: u32) {
        let Some(mut ov) = self.overlay.take() else { return };
        if ov.scale120 != scale120 {
            ov.scale120 = scale120;
            ov.dirty = true;
            for e in &mut ov.entries {
                for t in [e.icon.take().flatten(), e.title.take().flatten().map(|t| t.0)].into_iter().flatten() {
                    self.gl.free(t);
                }
            }
        }
        self.overlay = Some(ov);
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for App {
    fn event(state: &mut Self, layer: &ZwlrLayerSurfaceV1, event: zwlr_layer_surface_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let ours = state.overlay.as_mut().filter(|ov| &ov.layer == layer);
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                if let Some(ov) = ours {
                    ov.size = (width.max(1) as i32, height.max(1) as i32);
                    ov.dirty = true;
                }
            }
            zwlr_layer_surface_v1::Event::Closed if ours.is_some() => state.hide(),
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for App {
    fn event(state: &mut Self, seat: &WlSeat, event: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(caps) } = event {
            if caps.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            }
            if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                let p = seat.get_pointer(qh, ());
                state.cursor = state.cursor_mgr.as_ref().map(|m| m.get_pointer(&p, qh, ()));
                state.pointer = Some(p);
            }
        }
    }
}

impl Dispatch<WlKeyboard, ()> for App {
    fn event(state: &mut Self, _: &WlKeyboard, event: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_keyboard::Event::Enter { surface, keys, .. } => {
                if let Some(ov) = state.overlay.as_mut().filter(|ov| ov.surface == surface) {
                    ov.has_focus = true;
                    ov.pressed = buffers::ne_u32s(&keys).collect();
                }
            }
            // the keyboard went elsewhere (the screen was locked): nothing is chosen
            wl_keyboard::Event::Leave { surface, .. } => {
                if state.overlay.as_ref().is_some_and(|ov| ov.has_focus && ov.surface == surface) {
                    state.hide();
                }
            }
            wl_keyboard::Event::Modifiers { mods_depressed, .. } => {
                if let Some(ov) = state.overlay.as_mut() {
                    ov.mods = mods_depressed;
                }
                state.let_go();
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } => state.key_pressed(key),
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Released), .. } => {
                if let Some(ov) = state.overlay.as_mut() {
                    ov.pressed.remove(&key);
                }
                state.let_go();
            }
            _ => {}
        }
    }
}

impl Dispatch<WlPointer, ()> for App {
    fn event(state: &mut Self, _: &WlPointer, event: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_pointer::Event::Enter { serial, surface_x, surface_y, .. } => {
                if let Some(d) = &state.cursor {
                    d.set_shape(serial, wp_cursor_shape_device_v1::Shape::Default);
                }
                state.pointer_at = Some((surface_x as f32, surface_y as f32));
            }
            wl_pointer::Event::Leave { .. } => state.pointer_at = None,
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => state.pointer_at = Some((surface_x as f32, surface_y as f32)),
            wl_pointer::Event::Button { button: BTN_LEFT, state: WEnum::Value(wl_pointer::ButtonState::Pressed), .. } => state.clicked(),
            _ => {}
        }
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for App {
    fn event(state: &mut Self, _: &ExtForeignToplevelListV1, event: ext_foreign_toplevel_list_v1::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            let key = Key(toplevel.id());
            let cosmic = state.info.get_cosmic_toplevel(&toplevel, qh, key.clone());
            let t = Toplevel { ext: toplevel, cosmic, title: String::new(), app_id: String::new(), activated: false, size: None };
            state.toplevels.insert(key.clone(), t);
            state.order.push(key);
        }
    }

    event_created_child!(App, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for App {
    fn event(state: &mut Self, handle: &ExtForeignToplevelHandleV1, event: ext_foreign_toplevel_handle_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use ext_foreign_toplevel_handle_v1::Event as E;
        let key = Key(handle.id());
        let Some(t) = state.toplevels.get_mut(&key) else { return };
        match event {
            E::Title { title } if t.title != title => {
                t.title = title;
                if let Some(mut ov) = state.overlay.take() {
                    if let Some(e) = ov.entries.iter_mut().find(|e| e.key == key) {
                        if let Some((old, ..)) = e.title.take().flatten() {
                            state.gl.free(old);
                        }
                        ov.dirty = true;
                    }
                    state.overlay = Some(ov);
                }
            }
            E::AppId { app_id } => t.app_id = app_id,
            E::Closed => state.window_gone(&key),
            _ => {}
        }
    }
}

impl Dispatch<ZcosmicToplevelInfoV1, ()> for App {
    fn event(_: &mut Self, _: &ZcosmicToplevelInfoV1, _: zcosmic_toplevel_info_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}

    // Only sent to version 1; named so that a stray one cannot stop the program.
    event_created_child!(App, ZcosmicToplevelInfoV1, [
        zcosmic_toplevel_info_v1::EVT_TOPLEVEL_OPCODE => (ZcosmicToplevelHandleV1, Key(ObjectId::null())),
    ]);
}

impl Dispatch<ZcosmicToplevelHandleV1, Key> for App {
    fn event(state: &mut Self, _: &ZcosmicToplevelHandleV1, event: zcosmic_toplevel_handle_v1::Event, key: &Key, _: &Connection, _: &QueueHandle<Self>) {
        use zcosmic_toplevel_handle_v1::{Event as E, State};
        let Some(t) = state.toplevels.get_mut(key) else { return };
        match event {
            E::State { state: raw } => {
                let active = buffers::ne_u32s(&raw).any(|s| State::try_from(s) == Ok(State::Activated));
                let newly = active && !t.activated;
                t.activated = active;
                if newly {
                    state.used(key);
                }
            }
            E::Geometry { width, height, .. } => t.size = Some((width, height)),
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureSessionV1, Key> for App {
    fn event(state: &mut Self, session: &ExtImageCopyCaptureSessionV1, event: ext_image_copy_capture_session_v1::Event, key: &Key, _: &Connection, _: &QueueHandle<Self>) {
        use ext_image_copy_capture_session_v1::Event as E;
        let Some(cap) = state.capture_of(key).filter(|c| &c.session == session) else { return };
        match event {
            E::BufferSize { width, height } => (cap.incoming.width, cap.incoming.height) = (width, height),
            E::ShmFormat { format: WEnum::Value(f) } => cap.incoming.shm_formats.push(f),
            E::DmabufDevice { device } => cap.incoming.device = buffers::dev_t_from_bytes(&device),
            E::DmabufFormat { format, modifiers } => cap.incoming.dmabuf_formats.push((format, buffers::ne_u64s(&modifiers).collect())),
            E::Done => {
                cap.shape = Some(std::mem::take(&mut cap.incoming));
                state.redraw();
            }
            E::Stopped => cap.stopped = true,
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, Key> for App {
    fn event(state: &mut Self, frame: &ExtImageCopyCaptureFrameV1, event: ext_image_copy_capture_frame_v1::Event, key: &Key, _: &Connection, _: &QueueHandle<Self>) {
        use ext_image_copy_capture_frame_v1::{Event as E, FailureReason as R};
        if let E::Damage { .. } = event {
            if let Some(c) = state.capture_of(key).filter(|c| c.frame.as_ref().is_some_and(|(f, _)| f == frame)) {
                c.changed = true;
            }
        }
        if !matches!(event, E::Ready | E::Failed { .. }) {
            return;
        }
        let Some(mut ov) = state.overlay.take() else { return };
        let cap = ov.entries.iter_mut().find(|e| &e.key == key).and_then(|e| e.cap.as_mut());
        if let Some((cap, (f, slot))) = cap.and_then(|c| c.frame.take_if(|(f, _)| f == frame).map(|f| (c, f))) {
            f.destroy();
            match event {
                E::Ready => {
                    cap.failures = 0;
                    if let Some(s) = cap.slots[slot].as_mut().filter(|s| cap.changed || s.empty) {
                        s.empty = false;
                        if let Some(map) = &s.map {
                            state.gl.fill_shared(&s.tex, s.width, s.height, map.as_slice());
                        }
                        cap.shown = Some(slot);
                        ov.dirty = true;
                        if let Some(old) = cap.slots[1 - slot].take() {
                            state.drop_slot(old);
                        }
                    }
                }
                E::Failed { reason: WEnum::Value(R::Stopped) } => cap.stopped = true,
                _ => {
                    cap.failures += 1;
                    cap.stopped = cap.failures > 8;
                    cap.again_at = Some(Instant::now() + Duration::from_millis(20 * cap.failures as u64));
                    // it is made anew in the shape the window has by then
                    if let Some(s) = cap.slots[slot].take() {
                        state.drop_slot(s);
                    }
                    cap.shown = cap.shown.filter(|i| *i != slot);
                }
            }
        }
        state.overlay = Some(ov);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hang with the row open ends the program; with it closed nothing happens.
    #[test]
    fn guard_ends_a_hang() {
        if let Ok(open) = std::env::var("MZ_TEST_HANG") {
            let g = Guard::new();
            g.beat(true);
            g.beat(open == "1");
            std::thread::sleep(Duration::from_secs(5));
            std::process::exit(0);
        }
        let run = |open: &str| {
            let t = Instant::now();
            let mut c = std::process::Command::new(std::env::current_exe().unwrap());
            c.args(["guard_ends_a_hang", "--nocapture"]).env("MZ_TEST_HANG", open);
            (c.stderr(std::process::Stdio::null()).stdout(std::process::Stdio::null()).status().unwrap(), t.elapsed().as_secs_f32())
        };
        let (s, t) = run("1");
        assert!(!s.success() && (3.0..4.5).contains(&t), "{s} after {t} s");
        assert!(run("0").0.success());
    }
}
