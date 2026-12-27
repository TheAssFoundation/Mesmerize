// SPDX-License-Identifier: GPL-3.0-only
//! From the login screen to the desktop without a cut: a wipe with the edge of a pane of glass (the lens of liquidGL).
//!
//! `mesmer-login` runs the login screen with this same compositor, video wallpaper and clock, and leaves a note when
//! someone has logged in. A compositor that starts right after that
//! 1. draws nothing until the wallpaper goes on, so the login screen's last picture stays on the display,
//! 2. shows only the wallpaper and the clock, as the login screen did, while the desktop starts beneath,
//! 3. once the panel is there, takes the glass across the display; behind it is the desktop.
//!
//! Two elements do it. `Under` lies right above the wallpaper and the clock and draws nothing: it takes a picture of
//! them. `Over` lies on everything but the pointer and draws that picture where the glass has not been yet.

use std::{
    borrow::{Borrow, BorrowMut},
    collections::HashMap,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use smithay::{
    backend::renderer::{
        Frame, FrameContext, Offscreen, Renderer, Texture,
        element::{Element, Id, Kind, RenderElement},
        gles::{
            GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType,
            UniformValue, ffi,
        },
        utils::{CommitCounter, DamageSet, with_renderer_surface_state},
    },
    desktop::layer_map_for_output,
    output::Output,
    utils::{Buffer, Physical, Rectangle, Scale, Size, Transform, user_data::UserDataMap},
    wayland::shell::wlr_layer::Layer,
};
use tracing::{info, warn};

use super::{
    element::AsGlowRenderer,
    glass,
    wayland::blur_effect::{blit_from_active_fb, capture_format},
};

/// How long the glass takes across the display.
const WIPE: Duration = Duration::from_millis(1000);
/// The panel has been there this long: its applets and the desktop's cards are there too.
const SETTLE: Duration = Duration::from_millis(500);
/// Never wait longer than this for the wallpaper, and then for the panel.
const HOLD_AT_MOST: Duration = Duration::from_millis(4000);
const SCENE_AT_MOST: Duration = Duration::from_millis(6000);
/// Written by `mesmer-login` when someone has logged in: seconds since boot, and `video` or `still`.
const NOTE: &str = "/run/mesmer-login/state/handoff";
/// Older than this it is about another login.
const NOTE_LASTS: f64 = 20.0;
/// How wide the glass is, as a part of the display's height.
const BAR: f32 = 0.16;

/// The login screen: this compositor runs it (`mesmer-login greeter`), not a desktop.
pub fn is_greeter() -> bool {
    static GREETER: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| crate::utils::env::bool_var("MESMERIZE_GREETER").unwrap_or(false));
    *GREETER
}

type Shared = Arc<Mutex<Option<GlesTexture>>>;

struct Face {
    under: Id,
    over: Id,
    under_commit: CommitCounter,
    commit: CommitCounter,
    before: Shared,
}

struct Reveal {
    /// The login screen had a video: wait for it, not for the plain wallpaper that is there before it.
    video: bool,
    born: Instant,
    scene: Option<Instant>,
    ready: Option<Instant>,
    wipe: Option<Instant>,
    faces: HashMap<String, Face>,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static REVEAL: Mutex<Option<Reveal>> = Mutex::new(None);

/// Whether `note` was written within the last `NOTE_LASTS` seconds, and if so whether there is a video.
fn read_note(note: &str, uptime: f64) -> Option<bool> {
    let mut words = note.split_whitespace();
    let age = uptime - words.next()?.parse::<f64>().ok()?;
    (0.0..NOTE_LASTS).contains(&age).then(|| words.next() == Some("video"))
}

fn uptime() -> f64 {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `time` is a valid timespec to write to.
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) };
    time.tv_sec as f64 + time.tv_nsec as f64 / 1e9
}

/// Called once, before there is an output. `MESMERIZE_REVEAL=video` (or `still`) does it without a login screen.
pub fn start() {
    if is_greeter() {
        return;
    }
    let video = match std::env::var("MESMERIZE_REVEAL") {
        Ok(wanted) => Some(wanted == "video"),
        Err(_) => std::fs::read_to_string(Path::new(NOTE)).ok().and_then(|note| read_note(&note, uptime())),
    };
    let Some(video) = video else { return };
    info!(video, "The desktop appears from behind the login screen");
    *REVEAL.lock().unwrap() =
        Some(Reveal { video, born: Instant::now(), scene: None, ready: None, wipe: None, faces: HashMap::new() });
    ACTIVE.store(true, Ordering::Release);
}

/// Frames are needed although nothing else may move.
pub fn going() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

fn has_picture(output: &Output, wanted: impl Fn(&str) -> bool, layer: Layer) -> bool {
    layer_map_for_output(output).layers_on(layer).any(|surface| {
        wanted(surface.namespace())
            && with_renderer_surface_state(surface.wl_surface(), |state| state.buffer().is_some()).unwrap_or(false)
    })
}

/// Whether `output` keeps what the login screen left on it, and when to ask again.
pub fn hold(output: &Output) -> Option<Duration> {
    if !going() {
        return None;
    }
    let (video, waited, showing) = {
        let guard = REVEAL.lock().unwrap();
        let reveal = guard.as_ref()?;
        (reveal.video, reveal.born.elapsed(), reveal.faces.contains_key(&output.name()))
    };
    if showing || waited > HOLD_AT_MOST {
        return None;
    }
    let wallpaper = has_picture(output, |name| !video || name != "wallpaper", Layer::Background);
    let clock = has_picture(output, |name| name == glass::CLOCK, Layer::Bottom);
    // the clock is a moment later than the wallpaper at most, and not everyone has it
    if wallpaper && (clock || waited > HOLD_AT_MOST / 2) {
        info!(output = output.name(), ?waited, clock, "The wallpaper goes on");
        return None;
    }
    Some(Duration::from_millis(4))
}

/// Gentle at both ends, never in a hurry in between.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    0.4 * t + 0.6 * t * t * (3.0 - 2.0 * t)
}

/// The two elements for this frame of `output`: what goes over everything, and what goes on the wallpaper and the
/// clock. `None` when there is nothing to reveal (any more).
pub fn elements<R: AsGlowRenderer>(renderer: &R, output: &Output) -> Option<(RevealElement, RevealElement)> {
    // Reconfiguring displays asks too, long before there is a wallpaper. That is not the scene's first frame.
    if !going() || hold(output).is_some() {
        return None;
    }
    let panel = has_picture(output, |_| true, Layer::Top);
    let mut guard = REVEAL.lock().unwrap();
    let reveal = guard.as_mut()?;
    let now = Instant::now();
    let scene = *reveal.scene.get_or_insert(now);
    if panel {
        reveal.ready.get_or_insert(now);
    }
    if reveal.wipe.is_none()
        && (reveal.ready.is_some_and(|at| now - at > SETTLE) || now - scene > SCENE_AT_MOST)
    {
        info!(after = ?(now - scene), panel = reveal.ready.is_some(), "The desktop appears");
        reveal.wipe = Some(now);
    }
    let progress = reveal.wipe.map(|at| (now - at).as_secs_f32() / WIPE.as_secs_f32());
    if progress.is_some_and(|t| t >= 1.0) {
        *guard = None;
        ACTIVE.store(false, Ordering::Release);
        return None;
    }
    let mode = output.current_mode()?.size;
    let size = output.current_transform().transform_size(mode);
    let face = reveal.faces.entry(output.name()).or_insert_with(|| Face {
        under: Id::new(),
        over: Id::new(),
        under_commit: CommitCounter::default(),
        commit: CommitCounter::default(),
        before: Shared::default(),
    });
    face.commit.increment();
    let gles = Borrow::<GlesRenderer>::borrow(renderer.glow_renderer());
    let program = gles.egl_context().user_data().get::<RevealShader>().and_then(|shader| shader.0.clone());
    let element = |id: &Id, commit, over| RevealElement {
        id: id.clone(),
        commit,
        size,
        before: face.before.clone(),
        over,
        program: program.clone(),
    };
    let wipe = progress.map_or(0.0, ease);
    Some((element(&face.over, face.commit, Some(wipe)), element(&face.under, face.under_commit, None)))
}

/// `None`: it does not compile here, and the desktop is simply there.
pub struct RevealShader(Option<GlesTexProgram>);

impl RevealShader {
    pub fn compile(renderer: &mut GlesRenderer) -> Self {
        let names = [
            ("before", UniformType::_1i),
            ("size", UniformType::_2f),
            ("front", UniformType::_1f),
            ("bar", UniformType::_1f),
            ("fringe", UniformType::_1f),
        ]
        .map(|(name, ty)| UniformName::new(name, ty));
        RevealShader(
            renderer
                .compile_custom_texture_shader(include_str!("shaders/reveal.frag"), &names)
                .inspect_err(|err| warn!("The desktop appears without a wipe: {err}"))
                .ok(),
        )
    }
}

pub struct RevealElement {
    id: Id,
    commit: CommitCounter,
    size: Size<i32, Physical>,
    before: Shared,
    /// `None`: takes the picture. Otherwise draws it, with the glass this far.
    over: Option<f32>,
    program: Option<GlesTexProgram>,
}

impl RevealElement {
    fn whole(&self) -> Rectangle<i32, Physical> {
        Rectangle::from_size(self.size)
    }
}

impl Element for RevealElement {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        self.commit
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size(Size::from((self.size.w as f64, self.size.h as f64)))
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.whole()
    }

    fn damage_since(&self, _scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        if self.commit.distance(commit).is_none_or(|d| d > 0) {
            DamageSet::from_slice(&[self.whole()])
        } else {
            DamageSet::default()
        }
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }

    fn is_framebuffer_effect(&self) -> bool {
        true
    }
}

impl<R> RenderElement<R> for RevealElement
where
    R: Renderer + AsGlowRenderer,
    R::TextureId: Send + 'static,
{
    fn capture_framebuffer(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), R::Error> {
        let transform = frame.transformation();
        let glow_frame = <R as AsGlowRenderer>::glow_frame_mut(frame);
        let gles_frame = BorrowMut::<GlesFrame<'_, '_>>::borrow_mut(glow_frame);
        let format = capture_format();
        let size = Size::<i32, Buffer>::from((self.size.w, self.size.h));
        let target = if self.over.is_some() {
            cache.get_or_insert_threadsafe(Shared::default).clone()
        } else {
            self.before.clone()
        };
        let mut target = target.lock().unwrap();
        if target.as_ref().is_some_and(|tex| tex.size() != size || tex.format() != Some(format)) {
            target.take();
        }
        if target.is_none() {
            let mut renderer = gles_frame.renderer();
            *target = Some(renderer.as_mut().create_buffer(format, size).map_err(R::from_gles_error)?);
        }
        let texture = target.as_mut().unwrap();
        let sync = blit_from_active_fb(gles_frame, src, dst, transform, texture).map_err(R::from_gles_error)?;
        gles_frame.wait(&sync).map_err(R::from_gles_error)
    }

    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), R::Error> {
        let (Some(wipe), Some(program)) = (self.over, self.program.as_ref()) else { return Ok(()) };
        let desktop = cache.and_then(|cache| cache.get::<Shared>()).and_then(|tex| tex.lock().unwrap().clone());
        let before = self.before.lock().unwrap().clone();
        let (Some(desktop), Some(before)) = (desktop, before) else { return Ok(()) };
        let gles_frame = BorrowMut::<GlesFrame<'_, '_>>::borrow_mut(<R as AsGlowRenderer>::glow_frame_mut(frame));
        gles_frame
            .with_context(|gl| unsafe {
                gl.ActiveTexture(ffi::TEXTURE1);
                gl.BindTexture(ffi::TEXTURE_2D, before.tex_id());
                for (what, value) in [
                    (ffi::TEXTURE_MIN_FILTER, ffi::LINEAR),
                    (ffi::TEXTURE_MAG_FILTER, ffi::LINEAR),
                    (ffi::TEXTURE_WRAP_S, ffi::CLAMP_TO_EDGE),
                    (ffi::TEXTURE_WRAP_T, ffi::CLAMP_TO_EDGE),
                ] {
                    gl.TexParameteri(ffi::TEXTURE_2D, what, value as i32);
                }
                gl.ActiveTexture(ffi::TEXTURE0);
            })
            .map_err(R::from_gles_error)?;
        let (w, h) = (self.size.w as f32, self.size.h as f32);
        let bar = BAR * h;
        gles_frame
            .render_texture_from_to(
                &desktop,
                src,
                dst,
                damage,
                opaque_regions,
                Transform::Normal,
                1.0,
                Some(program),
                &[
                    Uniform::new("before", UniformValue::_1i(1)),
                    Uniform::new("size", (w, h)),
                    // at 0 nothing of the glass or of its shadow is on the display, at 1 it has left it
                    Uniform::new("front", -0.45 * bar + wipe * (w + 1.75 * bar)),
                    Uniform::new("bar", bar),
                    Uniform::new("fringe", glass::current().aberration.max(0.25)),
                ],
            )
            .map_err(R::from_gles_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fresh_note_counts() {
        assert_eq!(read_note("100.5 video\n", 103.0), Some(true));
        assert_eq!(read_note("100.5 still\n", 103.0), Some(false));
        assert_eq!(read_note("100.5 video", 121.0), None);
        // from before the last start of the computer
        assert_eq!(read_note("5000 video", 30.0), None);
        assert_eq!(read_note("", 30.0), None);
    }

    #[test]
    fn the_glass_starts_and_ends_slowly() {
        assert_eq!((ease(0.0), ease(0.5), ease(1.0), ease(2.0)), (0.0, 0.5, 1.0, 1.0));
        assert!(ease(0.1) < 0.06 && ease(0.9) > 0.94);
        assert!((1..100).all(|i| ease(i as f32 / 100.0) >= ease((i - 1) as f32 / 100.0)));
    }
}
