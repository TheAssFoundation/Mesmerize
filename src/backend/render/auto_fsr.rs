// SPDX-License-Identifier: GPL-3.0-only
//! Mesmerize Auto FSR: fullscreen games and videos that are smaller than the screen are enlarged by AMD FSR 4
//! instead of being stretched.
//!
//! FSR runs in a process of its own, `mesmerize-upscaler` (MIT, `auto-fsr/` in the Mesmerize repository), one per
//! surface: AMD's library is closed, and whatever happens to it must not happen to the desktop. The two share GPU
//! images. When the surface has a new picture it is copied into one of them on the GPU, the upscaler is told, and
//! frames go on being drawn with the last finished picture; when the new one is finished the outputs are drawn
//! again. No thread that draws ever waits, and nothing runs while the surface does not change.
//!
//! The upscaled picture takes the place of the surface's texture (`ClippedSurfaceRenderElement`), so colour
//! management, Auto HDR and glass work on it as they do on the surface itself.
//!
//! Settings: the store `net.mesmerize.AutoFsr` (cosmic-config layout), written by Settings > Displays. What is
//! being done is told in the state key `status` of the same name.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use calloop::{LoopHandle, ping::Ping};
use cosmic_comp_color::{
    pipeline::SurfaceDecode,
    primaries::{BT2020, rgb_to_rgb},
    tf::TransferFunction,
};
use smithay::{
    backend::{
        allocator::{Fourcc, Modifier, dmabuf::Dmabuf},
        egl::EGLDevice,
        renderer::{
            Bind, Frame, ImportAll, ImportDma, Renderer,
            element::{
                Element,
                surface::{WaylandSurfaceRenderElement, WaylandSurfaceTexture},
            },
            gles::{
                GlesError, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType, UniformValue,
            },
            utils::CommitCounter,
        },
    },
    reexports::wayland_protocols::wp::content_type::v1::server::wp_content_type_v1::Type as ContentType,
    utils::{Buffer, Physical, Rectangle, Scale, Size, Transform},
    wayland::{compositor::SurfaceData, content_type::ContentTypeSurfaceCachedState},
};
use tracing::{debug, info, warn};

use super::element::AsGlowRenderer;
use crate::state::State;

mod protocol;
mod stream;
use stream::Stream;

const REFRESH: Duration = Duration::from_millis(200);
/// A size has to stay this long before an upscaler is started for it: animations and resizing pass through many.
const SETTLED: Duration = Duration::from_millis(250);
/// After a pause this long the picture has nothing to do with the last one.
const PAUSE: Duration = Duration::from_millis(400);
/// An upscaler that failed this often for a surface is not started again for it.
const ATTEMPTS: u32 = 2;
/// Upscalers at the same time. Each holds about half a gigabyte of video memory at 4K.
const STREAMS: usize = 2;
/// Commit counters of upscaled pictures start here, far above any surface's, so that a change between the
/// surface's own picture and an upscaled one is always seen as damage.
const COMMITS: usize = 1 << 40;

/// Programs that show films. Everything else that is fullscreen counts as a game, unless the surface says otherwise.
const MEDIA_APPS: &[&str] = &[
    "mpv", "io.mpv.mpv", "vlc", "org.videolan.vlc", "com.system76.cosmicplayer", "com.system76.cosmicplayer.*",
    "io.github.celluloid_player.celluloid", "org.gnome.totem", "org.gnome.showtime", "org.kde.haruna",
    "org.kde.dragonplayer", "info.smplayer.smplayer", "smplayer", "tv.kodi.kodi", "kodi",
    "com.github.iwalton3.jellyfin-media-player", "org.jellyfin.jellyfindesktop", "tv.plex.plexdesktop", "plex",
    "com.stremio.stremio", "org.kde.kdenlive", "com.obsproject.studio",
    // browsers: what they show fullscreen is a film far more often than a game
    "firefox", "org.mozilla.firefox", "librewolf", "zen", "app.zen_browser.zen", "waterfox", "floorp", "chromium",
    "chromium-browser", "google-chrome", "brave-browser", "vivaldi-stable", "microsoft-edge", "opera", "helium",
    "org.chromium.chromium", "com.google.chrome", "com.brave.browser",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Game,
    Media,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    pub games: bool,
    pub media: bool,
    /// 0 to 1.
    pub sharpness: f32,
    /// Per application (app id or X11 class, lower case): `true` always, `false` never.
    pub apps: BTreeMap<String, bool>,
}

fn matches(patterns: &[&str], app_id: &str) -> bool {
    patterns.iter().any(|pattern| match pattern.strip_suffix('*') {
        Some(start) => app_id.starts_with(start),
        None => app_id == *pattern,
    })
}

/// Folders of games that were bought or downloaded from a store.
const STORES: &[&str] = &["/steamapps/", "/heroic/", "/gog games/", "/lutris/", "/itch/"];

/// Whether the program at `path` is the Unreal editor, or an Unreal game that was built here rather than bought. Those
/// have FSR of their own, or are being worked on, and must be seen as they are.
fn is_own_unreal(path: &str) -> bool {
    let path = path.to_lowercase();
    path.contains("/binaries/linux/") && !STORES.iter().any(|store| path.contains(store))
}

impl Settings {
    fn parse(read: impl Fn(&str) -> Option<String>) -> Self {
        let flag = |key: &str| read(key).is_some_and(|text| text.trim() == "true");
        Settings {
            games: flag("games"),
            media: flag("media"),
            // Settings writes percent
            sharpness: read("sharpness")
                .and_then(|text| text.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .map_or(0.0, |v| (v / 100.0).clamp(0.0, 1.0)),
            apps: read("apps")
                .and_then(|text| ron::from_str::<BTreeMap<String, bool>>(&text).ok())
                .map(|apps| apps.into_iter().map(|(app, on)| (app.to_lowercase(), on)).collect())
                .unwrap_or_default(),
        }
    }

    /// Whether a fullscreen surface of `app_id` that says it shows `content` is enlarged.
    fn wants(&self, app_id: &str, own_unreal: bool, content: ContentType) -> bool {
        let app_id = app_id.to_lowercase();
        if let Some(on) = self.apps.get(&app_id) {
            return *on && (self.games || self.media);
        }
        if own_unreal {
            return false;
        }
        let kind = match content {
            ContentType::Game => Kind::Game,
            ContentType::Video => Kind::Media,
            _ if matches(MEDIA_APPS, &app_id) => Kind::Media,
            _ => Kind::Game,
        };
        match kind {
            Kind::Game => self.games,
            Kind::Media => self.media,
        }
    }
}

fn folder(variable: &str, home: &str) -> Option<PathBuf> {
    let base = std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|path| PathBuf::from(path).join(home)))?;
    Some(base.join("cosmic/net.mesmerize.AutoFsr/v1"))
}

static CACHE: Mutex<Option<(Instant, Arc<Settings>)>> = Mutex::new(None);
static WAKE: OnceLock<Ping> = OnceLock::new();

fn current() -> Arc<Settings> {
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, settings)) = cache.as_ref()
        && at.elapsed() < REFRESH
    {
        return settings.clone();
    }
    let settings = Arc::new(match folder("XDG_CONFIG_HOME", ".config") {
        Some(dir) => Settings::parse(|key| std::fs::read_to_string(dir.join(key)).ok()),
        None => Settings::default(),
    });
    *cache = Some((Instant::now(), settings.clone()));
    settings
}

/// Draw every output again when a picture is finished or the settings change.
pub fn watch(handle: LoopHandle<'_, State>) -> anyhow::Result<()> {
    fn redraw(state: &mut State) {
        let outputs: Vec<_> = state.common.shell.read().outputs().cloned().collect();
        for output in outputs {
            state.backend.schedule_render(&output);
        }
    }
    let (ping, source) = calloop::ping::make_ping()?;
    let _ = WAKE.set(ping);
    handle.insert_source(source, |_, (), state| redraw(state)).map_err(|err| anyhow::anyhow!("{err}"))?;
    let config = cosmic_config::Config::new("net.mesmerize.AutoFsr", 1)?;
    let source = cosmic_config::calloop::ConfigWatchSource::new(&config)?;
    handle
        .insert_source(source, |_, (), state| {
            *CACHE.lock().unwrap() = None;
            redraw(state);
        })
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    Ok(())
}

fn wake() {
    if let Some(ping) = WAKE.get() {
        ping.ping();
    }
}

thread_local! {
    static OWNER: RefCell<Option<Owner>> = const { RefCell::new(None) };
}

#[derive(Debug, Clone)]
struct Owner {
    app_id: String,
    own_unreal: bool,
}

/// While this lives, the surfaces whose elements are made on this thread belong to a fullscreen window.
#[must_use]
pub struct OwnerGuard(Option<Owner>);

impl OwnerGuard {
    /// `pid`: the process the window belongs to, asked only when it matters.
    pub fn window(app_id: &str, fullscreen: bool, pid: impl FnOnce() -> Option<u32>) -> Self {
        let owner = fullscreen.then(|| {
            let settings = current();
            let own_unreal = (settings.games || settings.media)
                && pid()
                    .and_then(|pid| std::fs::read_link(format!("/proc/{pid}/exe")).ok())
                    .is_some_and(|path| is_own_unreal(&path.to_string_lossy()));
            Owner { app_id: app_id.to_string(), own_unreal }
        });
        OwnerGuard(OWNER.replace(owner))
    }
}

impl Drop for OwnerGuard {
    fn drop(&mut self) {
        OWNER.set(self.0.take());
    }
}

/// The upscaled picture of a surface, for one element.
#[derive(Debug)]
pub struct Picture {
    pub texture: GlesTexture,
    pub commit: CommitCounter,
    /// The colour space the picture is in, where that is not the surface's.
    pub decode: Option<SurfaceDecode>,
}

impl Picture {
    /// The part of the picture that is where `src` is in a surface showing `whole`.
    pub fn src(&self, src: Rectangle<f64, Buffer>, whole: Rectangle<f64, Buffer>) -> Rectangle<f64, Buffer> {
        use smithay::backend::renderer::Texture;
        let size = self.texture.size().to_f64();
        let (x, y) = (size.w / whole.size.w, size.h / whole.size.h);
        Rectangle::new(
            ((src.loc.x - whole.loc.x) * x, (src.loc.y - whole.loc.y) * y).into(),
            (src.size.w * x, src.size.h * y).into(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Config {
    source: (u32, u32),
    target: (u32, u32),
    pq: bool,
}

/// What a surface keeps: gone with the surface, and with it the upscaler.
#[derive(Default)]
struct Slot {
    wanted: Option<(Config, Instant)>,
    stream: Option<Stream>,
    submitted: Option<(CommitCounter, Instant)>,
    failures: u32,
}

/// Whether enlarging `source` to `target` is worth an upscaler and within what it can do.
fn worth_it(source: (u32, u32), target: (u32, u32)) -> bool {
    let area = |(w, h): (u32, u32)| u64::from(w) * u64::from(h);
    let ((w, h), (tw, th)) = (source, target);
    w >= 320 && h >= 180 && tw >= 1280 && th >= 720 && tw >= w && th >= h
        && tw <= w * 4 && th <= h * 4 && tw <= 7680 && th <= 4320
        && area(target) * 5 >= area(source) * 6
}

/// Whether FSR gets the picture as PQ; `None`: it cannot take it.
fn encoding(decode: Option<SurfaceDecode>) -> Option<bool> {
    match decode.map(|decode| decode.tf) {
        None => Some(false),
        // light itself (scRGB) does not fit the shared images: it is copied into them as PQ, see `as_pq`
        Some(TransferFunction::St2084Pq | TransferFunction::Linear) => Some(true),
        Some(TransferFunction::Hlg) => None,
        Some(_) => Some(false),
    }
}

/// The colour space a surface in linear light is copied into.
fn as_pq(decode: Option<SurfaceDecode>) -> Option<SurfaceDecode> {
    decode
        .filter(|decode| decode.tf == TransferFunction::Linear)
        .map(|decode| SurfaceDecode { tf: TransferFunction::St2084Pq, primaries: BT2020, ..decode })
}

const PQ_SHADER: &str = include_str!("shaders/to_pq.frag");
struct PqShader(GlesTexProgram);

/// Compiled when the first such surface comes.
fn pq_shader(gles: &mut GlesRenderer) -> Result<GlesTexProgram, GlesError> {
    if gles.egl_context().user_data().get::<PqShader>().is_none() {
        let program = gles.compile_custom_texture_shader(
            PQ_SHADER,
            &[UniformName::new("to_pq", UniformType::Matrix3x3)],
        )?;
        gles.egl_context().user_data().insert_if_missing(|| PqShader(program));
    }
    Ok(gles.egl_context().user_data().get::<PqShader>().expect("inserted above").0.clone())
}

/// The upscaled picture to draw instead of `element`, when there is one. Also what keeps the upscaler of the
/// surface going, and what ends it. `whole`: the element is drawn unclipped.
pub fn picture<R>(
    renderer: &mut R,
    states: &SurfaceData,
    element: &WaylandSurfaceRenderElement<R>,
    scale: Scale<f64>,
    decode: Option<SurfaceDecode>,
) -> Option<Picture>
where
    R: Renderer + ImportAll + AsGlowRenderer,
    R::TextureId: 'static,
{
    let slot = states.data_map.get::<Mutex<Slot>>();
    let owner = OWNER.with_borrow(Clone::clone);
    let settings = owner.is_some().then(current);
    let wanted = owner.as_ref().zip(settings.as_deref()).is_some_and(|(owner, settings)| {
        let content = *states.cached_state.get::<ContentTypeSurfaceCachedState>().current().content_type();
        settings.wants(&owner.app_id, owner.own_unreal, content)
    });
    let release = |slot: Option<&Mutex<Slot>>| {
        if let Some(slot) = slot {
            *slot.lock().unwrap() = Slot::default();
        }
    };
    if !wanted {
        release(slot);
        if let Some(owner) = owner.filter(|owner| owner.own_unreal) {
            status::set(&owner.app_id, status::Now::Own, (0, 0), (0, 0));
        }
        return None;
    }
    let (app_id, settings) = (owner?.app_id, settings?);

    let src = element.src();
    let size: Size<i32, Physical> = element.geometry(scale).size;
    let source = (src.size.w.round().max(0.0) as u32, src.size.h.round().max(0.0) as u32);
    let target = (size.w.max(0) as u32, size.h.max(0) as u32);
    if !worth_it(source, target) {
        if target.0 >= 1280 && target.1 >= 720 && source.0 >= target.0 {
            status::set(&app_id, status::Now::Native, source, target);
        }
        // an overview shows the window small for a moment: that alone ends nothing
        if slot.is_some_and(|slot| slot.lock().unwrap().stream.as_ref().is_some_and(|s| s.config.source != source)) {
            release(slot);
        }
        return None;
    }
    let Some(pq) = encoding(decode) else {
        status::set(&app_id, status::Now::Colour, source, target);
        release(slot);
        return None;
    };
    // a surface one can see through is an overlay, and the upscaler has no alpha
    if element.transform() != Transform::Normal
        || !element.opaque_regions(scale).iter().any(|r| r.size.w >= size.w && r.size.h >= size.h)
    {
        return None;
    }
    let context = Renderer::context_id(renderer.glow_renderer());
    let texture = match element.texture() {
        WaylandSurfaceTexture::Texture(texture) => R::tex_to_gl(&context, texture)?,
        WaylandSurfaceTexture::SolidColor(_) => return None,
    };

    let mut slot = states.data_map.get_or_insert_threadsafe(|| Mutex::new(Slot::default())).lock().unwrap();
    let slot = &mut *slot;
    let config = Config { source, target, pq };
    let now = Instant::now();
    if slot.wanted.is_none_or(|(wanted, _)| wanted != config) {
        slot.wanted = Some((config, now));
    }
    let gles: &mut GlesRenderer = std::borrow::BorrowMut::borrow_mut(renderer.glow_renderer_mut());

    if slot.stream.as_ref().is_some_and(Stream::ended) {
        slot.stream = None;
        slot.submitted = None;
    }
    if let Some(stream) = &slot.stream
        && let Some(reason) = stream.failure()
    {
        slot.stream = None;
        slot.submitted = None;
        slot.failures += 1;
        warn!(app_id, reason, attempt = slot.failures, "Auto FSR: the upscaler stopped, the picture is stretched");
        status::set(&app_id, status::Now::Failed(reason), source, target);
    }
    let settled = slot.wanted.is_some_and(|(_, since)| since.elapsed() >= SETTLED);
    if slot.stream.as_ref().is_none_or(|stream| stream.config != config && settled) && slot.failures < ATTEMPTS {
        slot.stream = None;
        slot.submitted = None;
        if !settled {
            stream::wake_after(SETTLED);
            return None;
        }
        match start(gles, config, &app_id) {
            Ok(stream) => slot.stream = Some(stream),
            Err(reason) => {
                slot.failures = ATTEMPTS;
                info!(app_id, reason, "Auto FSR is not possible");
                status::set(&app_id, status::Now::Failed(reason), source, target);
            }
        }
        return None;
    }
    let stream = slot.stream.as_mut()?;
    if (stream.config.source, stream.config.pq) != (source, pq) {
        return None;
    }

    let commit = element.current_commit();
    if slot.submitted.is_none_or(|(submitted, _)| submitted != commit)
        && let Some((input, output, dmabuf)) = stream.free_images()
    {
        let elapsed = slot.submitted.map(|(_, at)| now.duration_since(at)).filter(|elapsed| *elapsed < PAUSE);
        match copy(gles, &texture, src, dmabuf, source, decode) {
            Ok(fence) => {
                stream.submit(input, output, elapsed, settings.sharpness, fence);
                slot.submitted = Some((commit, now));
            }
            Err(err) => stream.fail(format!("copying the picture: {err}")),
        }
    }

    let (dmabuf, serial) = stream.latest()?;
    status::active(&app_id, stream, source);
    match gles.import_dmabuf(&dmabuf, None) {
        Ok(texture) => {
            Some(Picture { texture, commit: CommitCounter::from(COMMITS + serial), decode: as_pq(decode) })
        },
        Err(err) => {
            stream.fail(format!("showing the picture: {err}"));
            None
        }
    }
}

fn start(gles: &GlesRenderer, config: Config, app_id: &str) -> Result<Stream, String> {
    let modifiers: Vec<u64> = gles
        .egl_context()
        .dmabuf_render_formats()
        .iter()
        .filter(|format| format.code == Fourcc::Abgr2101010 && format.modifier != Modifier::Invalid)
        .map(|format| format.modifier.into())
        .take(protocol::MAX_MODIFIERS)
        .collect();
    if modifiers.is_empty() {
        return Err("the desktop's driver cannot share 10-bit images".into());
    }
    let node = EGLDevice::device_for_display(gles.egl_context().display())
        .ok()
        .and_then(|device| device.try_get_render_node().ok().flatten())
        .ok_or("the desktop is not drawn by a GPU")?;
    debug!(app_id, ?config, "Auto FSR: starting an upscaler");
    Stream::start(config, modifiers, node)
}

/// The surface's picture into a shared image. Returns the fence it is finished with.
fn copy(
    gles: &mut GlesRenderer,
    texture: &GlesTexture,
    src: Rectangle<f64, Buffer>,
    mut dmabuf: Dmabuf,
    size: (u32, u32),
    decode: Option<SurfaceDecode>,
) -> Result<smithay::backend::renderer::sync::SyncPoint, GlesError> {
    let size = Size::<i32, Physical>::from((size.0 as i32, size.1 as i32));
    let whole = Rectangle::from_size(size);
    let encode = match decode.filter(|decode| decode.tf == TransferFunction::Linear) {
        Some(decode) => {
            // to BT.2020, in units of PQ's 10000 cd/m²
            let rows = rgb_to_rgb(&decode.primaries, &BT2020).0;
            let scale = decode.max_nits / 10_000.0;
            let mut matrix = [0.0; 9];
            for (i, value) in matrix.iter_mut().enumerate() {
                *value = (rows[i % 3][i / 3] * scale) as f32;
            }
            let uniform = Uniform::new("to_pq", UniformValue::Matrix3x3 { matrices: vec![matrix], transpose: false });
            Some((pq_shader(gles)?, [uniform]))
        }
        None => None,
    };
    let (program, uniforms) = match &encode {
        Some((program, uniforms)) => (Some(program), &uniforms[..]),
        None => (None, &[][..]),
    };
    let mut target = gles.bind(&mut dmabuf)?;
    let mut frame = gles.render(&mut target, size, Transform::Normal)?;
    // opaque: written as it is, not blended
    frame.render_texture_from_to(texture, src, whole, &[whole], &[whole], Transform::Normal, 1.0, program, uniforms)?;
    frame.finish()
}

/// What is going on, for Settings: the state key `status`, written when it changes and every two seconds at most
/// for the numbers.
mod status {
    use super::{Instant, Mutex, Stream, folder};
    use std::time::Duration;

    #[derive(Debug, Clone, PartialEq)]
    pub enum Now {
        /// The picture already has the size it is shown at.
        Native,
        /// A colour space FSR cannot take.
        Colour,
        /// The Unreal editor or a game built here.
        Own,
        Failed(String),
        Active { gpu_ms: f32, memory_mib: u32 },
        Idle { gpu_ms: f32, memory_mib: u32 },
    }

    #[derive(serde::Serialize)]
    struct Text<'a> {
        state: &'a str,
        detail: &'a str,
        app: &'a str,
        source: (u32, u32),
        target: (u32, u32),
        gpu_ms: f32,
        memory_mib: u32,
    }

    struct Last {
        at: Instant,
        app: String,
        now: Now,
        source: (u32, u32),
        target: (u32, u32),
    }
    static LAST: Mutex<Option<Last>> = Mutex::new(None);

    pub fn text(app: &str, now: &Now, source: (u32, u32), target: (u32, u32)) -> String {
        let (state, detail, gpu_ms, memory_mib) = match now {
            Now::Native => ("native", "", 0.0, 0),
            Now::Colour => ("colour", "", 0.0, 0),
            Now::Own => ("own", "", 0.0, 0),
            Now::Failed(reason) => ("failed", reason.as_str(), 0.0, 0),
            Now::Active { gpu_ms, memory_mib } => ("active", "", (gpu_ms * 10.0).round() / 10.0, *memory_mib),
            Now::Idle { gpu_ms, memory_mib } => ("idle", "", (gpu_ms * 10.0).round() / 10.0, *memory_mib),
        };
        ron::to_string(&Text { state, detail, app, source, target, gpu_ms, memory_mib }).unwrap_or_default()
    }

    pub fn set(app: &str, now: Now, source: (u32, u32), target: (u32, u32)) {
        let mut last = LAST.lock().unwrap();
        if let Some(Last { at, app: last_app, now: last_now, .. }) = last.as_ref() {
            let same = std::mem::discriminant(last_now) == std::mem::discriminant(&now) && last_app == app;
            let first_time = matches!(last_now, Now::Active { gpu_ms, .. } if *gpu_ms <= 0.0);
            if same && (*last_now == now || !first_time && at.elapsed() < Duration::from_secs(2)) {
                return;
            }
            // a second fullscreen window at its own size does not hide that another one is being upscaled
            if matches!((last_now, &now), (Now::Active { .. }, Now::Native | Now::Colour))
                && at.elapsed() < Duration::from_secs(4)
            {
                return;
            }
        }
        if let Some(dir) = folder("XDG_STATE_HOME", ".local/state") {
            // through a temporary file: a reader never sees half of it
            let temporary = dir.join(".status.new");
            let _ = std::fs::create_dir_all(&dir)
                .and_then(|()| std::fs::write(&temporary, text(app, &now, source, target)))
                .and_then(|()| std::fs::rename(&temporary, dir.join("status")));
        }
        *last = Some(Last { at: Instant::now(), app: app.to_string(), now, source, target });
    }

    pub fn active(app: &str, stream: &Stream, source: (u32, u32)) {
        let (gpu_ms, memory_mib) = stream.numbers();
        set(app, Now::Active { gpu_ms, memory_mib }, source, stream.config.target);
    }

    /// The upscaler ended. What it last did stays told.
    pub fn idle() {
        let mut last = LAST.lock().unwrap();
        let ended = match last.take() {
            Some(Last { app, now: Now::Active { gpu_ms, memory_mib }, source, target, .. }) => {
                Some((app, Now::Idle { gpu_ms, memory_mib }, source, target))
            }
            other => {
                *last = other;
                None
            }
        };
        drop(last);
        if let Some((app, now, source, target)) = ended {
            set(&app, now, source, target);
        }
    }
}

/// Serial numbers of finished pictures, never the same twice.
fn next_serial() -> usize {
    static SERIAL: AtomicUsize = AtomicUsize::new(1);
    SERIAL.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(pairs: &[(&str, &str)]) -> Settings {
        let pairs: Vec<_> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Settings::parse(move |key| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
    }

    #[test]
    fn off_until_switched_on() {
        let s = settings(&[]);
        for app in ["mpv", "steam_app_1", "firefox", ""] {
            assert!(!s.wants(app, false, ContentType::None));
            assert!(!s.wants(app, false, ContentType::Game));
        }
        // nor by an application's own entry
        assert!(!settings(&[("apps", "{\"mpv\": true}")]).wants("mpv", false, ContentType::None));
    }

    #[test]
    fn games_and_media_have_a_switch_each() {
        let games = settings(&[("games", "true")]);
        let media = settings(&[("media", "true")]);
        for (app, content, game) in [
            ("steam_app_1245620", ContentType::None, true),
            ("some.unknown.game", ContentType::None, true),
            ("mpv", ContentType::None, false),
            ("org.videolan.VLC", ContentType::None, false),
            ("firefox", ContentType::None, false),
            ("firefox", ContentType::Game, true),
            ("some.unknown.player", ContentType::Video, false),
        ] {
            assert_eq!(games.wants(app, false, content), game, "{app}");
            assert_eq!(media.wants(app, false, content), !game, "{app}");
        }
    }

    #[test]
    fn an_application_can_be_left_out_or_put_in() {
        let s = settings(&[("games", "true"), ("apps", "{\"Steam_app_1\": false, \"mpv\": true}")]);
        assert!(!s.wants("steam_app_1", false, ContentType::Game));
        assert!(s.wants("mpv", false, ContentType::Video));
        assert!(!s.wants("vlc", false, ContentType::Video));
    }

    #[test]
    fn the_owners_own_unreal_work_is_left_alone() {
        for path in [
            "/home/a/UE_5.8/Engine/Binaries/Linux/UnrealEditor",
            "/opt/UnrealEngine/Engine/Binaries/Linux/UE4Editor",
            "/home/a/Unreal Projects/Mine/Binaries/Linux/Mine",
            "/mnt/x/Mars/Binaries/Linux/Mars-Linux-Shipping (deleted)",
        ] {
            assert!(is_own_unreal(path), "{path}");
        }
        for path in [
            "/home/a/.local/share/Steam/steamapps/common/Bought/Bought/Binaries/Linux/Bought-Linux-Shipping",
            "/mnt/x/SteamLibrary/steamapps/common/Bought/Engine/Binaries/Linux/Bought",
            "/home/a/Games/Heroic/Bought/Bought/Binaries/Linux/Bought",
            "/home/a/.local/share/Steam/compatibilitytools.d/GE/files/bin/wine64",
            "/usr/bin/mpv",
        ] {
            assert!(!is_own_unreal(path), "{path}");
        }
        let s = settings(&[("games", "true"), ("media", "true"), ("apps", "{\"mine\": true}")]);
        assert!(!s.wants("UnrealEditor", true, ContentType::None) && !s.wants("other", true, ContentType::Game));
        assert!(s.wants("Mine", true, ContentType::None), "chosen by the user");
    }

    #[test]
    fn nonsense_in_the_store_is_off() {
        let s = settings(&[("games", "yes"), ("sharpness", "NaN"), ("apps", "{{")]);
        assert_eq!(s, Settings::default());
        assert_eq!(settings(&[("sharpness", "900")]).sharpness, 1.0);
        assert_eq!(settings(&[("sharpness", "-4")]).sharpness, 0.0);
    }

    #[test]
    fn only_what_is_enlarged() {
        assert!(worth_it((1920, 1080), (3840, 2160)));
        assert!(worth_it((2560, 1440), (3840, 2160)));
        assert!(worth_it((1280, 800), (3840, 2160)));
        assert!(!worth_it((3840, 2160), (3840, 2160)), "native");
        assert!(!worth_it((3840, 2160), (1920, 1080)), "shown smaller");
        assert!(!worth_it((3600, 2025), (3840, 2160)), "hardly larger");
        assert!(!worth_it((640, 360), (3840, 2160)), "more than four times");
        assert!(!worth_it((640, 360), (960, 540)), "a small window");
        assert!(!worth_it((0, 0), (3840, 2160)));
    }

    #[test]
    fn colours_fsr_knows() {
        assert_eq!(encoding(None), Some(false));
        let with = |tf| Some(SurfaceDecode { tf, ..SurfaceDecode::SRGB });
        assert_eq!(encoding(with(TransferFunction::St2084Pq)), Some(true));
        assert_eq!(encoding(with(TransferFunction::Bt1886)), Some(false));
        assert_eq!(encoding(with(TransferFunction::Linear)), Some(true));
        assert_eq!(encoding(with(TransferFunction::Hlg)), None);
        // light becomes PQ with the same luminances; what is encoded already stays
        let light = with(TransferFunction::Linear).unwrap();
        let pq = as_pq(Some(light)).unwrap();
        assert_eq!((pq.tf, pq.primaries), (TransferFunction::St2084Pq, BT2020));
        assert_eq!((pq.ref_nits, pq.peak_nits, pq.black_nits), (light.ref_nits, light.peak_nits, light.black_nits));
        assert_eq!(as_pq(with(TransferFunction::St2084Pq)), None);
        assert_eq!(as_pq(None), None);
    }

    #[test]
    fn a_change_between_the_two_pictures_is_damage() {
        let surface = CommitCounter::from(100_000);
        let upscaled = CommitCounter::from(COMMITS + next_serial());
        assert_eq!(surface.distance(Some(upscaled)), None);
        assert!(upscaled.distance(Some(surface)).unwrap() > 1 << 30);
        assert_ne!(next_serial(), next_serial());
    }

    #[test]
    fn the_status_is_what_settings_reads() {
        let text = status::text("a \"game\"", &status::Now::Active { gpu_ms: 6.04, memory_mib: 301 }, (1920, 1080), (3840, 2160));
        assert_eq!(text, "(state:\"active\",detail:\"\",app:\"a \\\"game\\\"\",source:(1920,1080),target:(3840,2160),gpu_ms:6.0,memory_mib:301)");
    }
}
