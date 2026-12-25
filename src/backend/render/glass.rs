// SPDX-License-Identifier: GPL-3.0-only
//! Mesmerize glass: the material and lens values the user sets in the Mesmer Glass applet, read from the
//! shared store `net.mesmerize.Glass` (cosmic-config layout, one file per key under
//! `$XDG_CONFIG_HOME/cosmic/net.mesmerize.Glass/v1/`), and the lens stage that the blur element puts on
//! every blurred ("glass") surface. The lens is the edge refraction of liquidGL (naughtyduk/liquidGL,
//! MIT) as ported in Mesmer Glass: the backdrop is sampled further out towards the rim of the surface.

use std::{
    cell::Cell,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use calloop::LoopHandle;

use super::materials::Material;
use crate::state::State;

/// As in Mesmer Glass (`src/glass.rs`).
const BEVEL_DEPTH: f32 = 0.03;
const BEVEL_WIDTH: f32 = 0.12;
/// The applet's default refraction, at which the materials bend the backdrop as they do in Mineral Glass.
const REFRACTION: f32 = 0.12;
/// The most refraction: above it the bend reaches past the rim and distorts titles and edges.
const MAX_REFRACTION: f32 = 0.2;
/// Colour fringe at the rim when the user has not set one (liquidGL's own 0.8 is far too wide here).
const ABERRATION: f32 = 0.2;
/// Corner radius of a widget's glass when the widget does not tell the compositor its own.
const WIDGET_RADIUS: u8 = 24;
/// Layer-shell namespaces that get glass without asking for it: eww (GTK's default namespace).
const WIDGETS: &[&str] = &["gtk-layer-shell", "eww", "mesmer-glass"];
/// The layer-shell namespaces of cosmic-panel, which are also the names of its settings.
const PANELS: [&str; 2] = ["Panel", "Dock"];
/// Labradorite's live sweep, as in Mineral Glass at speed 1: the angle the stone is seen from swings once
/// to both sides and back in this time, in steps of `SWEEP_STEP`.
const SWEEP_PERIOD: Duration = Duration::from_secs(9);
const SWEEP_STEP: Duration = Duration::from_millis(33);
/// The store is looked at again this long after the last look, at most.
const REFRESH: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    /// The LiquidGL lens: material "liquid".
    pub lens: bool,
    /// One of the still materials of Mineral Glass. Neither this nor `lens`: plain blur (animated ones).
    pub material: Option<Material>,
    /// Play labradorite's sweep (store key `sweep`, default on; a switch in the applet).
    pub sweep: bool,
    /// The desktop's theme is dark, so text on the glass is light.
    pub dark: bool,
    /// The same for the panel and the dock, where their own setting differs from the desktop's.
    pub panels_dark: [Option<bool>; 2],
    pub refraction: f32,
    pub magnify: f32,
    pub tilt_x: f32,
    pub tilt_y: f32,
    /// Colour fringe (chromatic aberration) at the rim, 0 to 1.
    pub aberration: f32,
    /// Opacity of the glass layer: 0 shows the backdrop untouched.
    pub reveal: f32,
    /// `false` (the default): the pointer is drawn into the frame. `true` (store key `cursor_plane`,
    /// a live switch): it goes on the display's cursor plane, which cut the pointer off at the bottom
    /// on the reference machine (RX 9070 XT, 4K HDR, 150 %; seen by the owner 2026-12-23).
    pub cursor_plane: bool,
    /// Glass body for the Mineral Kite pointer (store key `cursor_glass`, default on). Only that
    /// theme, and only while the pointer is drawn into the frame.
    pub cursor_glass: bool,
    /// Shadow under glass widgets, 0 (none) to 1 (store key `shadow`).
    pub shadow: f32,
    pub widget_radius: u8,
}

/// The cursor theme whose pointer is glass: the Mesmerize default.
pub const KITE_THEME: &str = "MineralKiteMesh";

/// What one glass element adds to the shared lens: a tint over the blurred backdrop (premultiplied,
/// in the frame's encoding) and the outline it is cut to.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Look {
    pub tint: [f32; 4],
    pub kite: bool,
}

impl Look {
    /// The tint of a COSMIC glass container: `rgba` not premultiplied, as the theme gives it.
    pub fn tinted(rgba: [f32; 4]) -> Self {
        let a = rgba[3].clamp(0.0, 1.0);
        Look { tint: [rgba[0] * a, rgba[1] * a, rgba[2] * a, a], kite: false }
    }

    pub const KITE: Look = Look { tint: [0.0; 4], kite: true };
}

/// How much of the pointer image's body stays when the body is clear glass.
const KITE_BODY: f32 = 0.34;
/// The same when the body is a stone, which has a colour of its own.
const KITE_BODY_STONE: f32 = 0.08;
/// A stone's grain is made for panels and wider than the pointer: there it is this much finer.
const KITE_GRAIN: f32 = 4.0;
/// Labradorite's plates are large and each flashes at its own angle: finer, so that one of them always does.
const KITE_GRAIN_LABRADORITE: f32 = 9.0;

/// Make the body of the kite pointer image see-through and keep its dark outline and its light
/// facet lines. `bgra`: premultiplied B, G, R, A bytes; `body`: how much of the body stays.
pub fn kite_image(bgra: &mut [u8], body: f32) {
    let ramp = |lo: f32, hi: f32, x: f32| ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    for pixel in bgra.chunks_exact_mut(4) {
        let a = f32::from(pixel[3]) / 255.0;
        if a <= 0.0 {
            continue;
        }
        let (b, g, r) = (f32::from(pixel[0]) / 255.0 / a, f32::from(pixel[1]) / 255.0 / a, f32::from(pixel[2]) / 255.0 / a);
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let line = ramp(0.55, 0.72, lum).max(1.0 - ramp(0.05, 0.14, lum));
        let keep = body + (1.0 - body) * line;
        for channel in pixel.iter_mut() {
            *channel = (f32::from(*channel) * keep).round() as u8;
        }
    }
}

impl Default for Glass {
    /// The defaults of the applet: LiquidGL.
    fn default() -> Self {
        Glass {
            lens: true,
            material: None,
            sweep: true,
            dark: true,
            panels_dark: [None; 2],
            refraction: REFRACTION,
            magnify: 1.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            aberration: ABERRATION,
            reveal: 1.0,
            cursor_plane: false,
            cursor_glass: true,
            shadow: 0.0,
            widget_radius: WIDGET_RADIUS,
        }
    }
}

impl Glass {
    /// The two uniforms of the lens stage. `margin` is how far (logical px) outside the surface the
    /// blurred copy reaches; no sample goes further. A margin of 0 switches the stage off.
    /// Blur strength for the blur element: COSMIC's own frost. The applet's Frost slider sets that
    /// same theme value, so there is one frost and nothing to keep in step.
    pub fn strength(&self, theme: usize) -> usize {
        theme
    }

    /// Whether a layer surface with this namespace gets glass behind it without asking.
    pub fn is_widget(&self, namespace: &str) -> bool {
        WIDGETS.contains(&namespace)
    }

    /// Strength of the shadows, 0 to 1: Reveal fades all of the glass, its shadow too.
    pub fn shadow_strength(&self) -> f32 {
        self.shadow * self.reveal
    }

    /// Whether this glass moves by itself.
    pub fn sweeping(&self) -> bool {
        self.sweep && self.material.is_some_and(|material| material.key() == "labradorite")
    }

    /// Third uniform: reveal, shape (0 rounded box, 1 the kite pointer), view angle of the stone, grain.
    pub fn uniforms3(&self, look: Look) -> [f32; 4] {
        let view = if self.sweeping() { view_angle(sweep_time()) } else { 0.0 };
        [self.reveal, if look.kite { 1.0 } else { 0.0 }, view, self.grain(look)]
    }

    /// Whether the pointer of cursor theme `theme` gets a glass body now, and how much of its image's body
    /// stays on it.
    pub fn kite(&self, theme: &str) -> Option<f32> {
        (self.cursor_glass && !self.cursor_plane && theme == KITE_THEME)
            .then_some(if self.material.is_some() { KITE_BODY_STONE } else { KITE_BODY })
    }

    /// The pointer has the material of all glass; where that is plain blur it is the lens.
    pub fn for_look(self, look: Look) -> Self {
        if look.kite && self.material.is_none() { Glass { lens: true, ..self } } else { self }
    }

    /// How much finer than on a panel the grain of the stone is.
    fn grain(&self, look: Look) -> f32 {
        match self.material {
            _ if !look.kite => 1.0,
            Some(material) if material.key() == "labradorite" => KITE_GRAIN_LABRADORITE,
            _ => KITE_GRAIN,
        }
    }

    /// Whether the text on the surface being drawn is light.
    fn dark_here(&self) -> bool {
        ON_PANEL.get().and_then(|panel| self.panels_dark[panel]).unwrap_or(self.dark)
    }

    /// The materials' own uniform `mat` (see host.glsl). `scale` is the output's.
    pub fn material_uniform(&self, look: Look, scale: f64) -> [f32; 4] {
        [
            self.refraction / REFRACTION,
            self.aberration / ABERRATION,
            if self.dark_here() { 1.0 } else { 0.0 },
            self.grain(look) / scale.max(0.01) as f32,
        ]
    }

    pub fn uniforms(&self, margin: f32) -> ([f32; 4], [f32; 4]) {
        let neutral = self.refraction == 0.0 && self.magnify == 1.0 && self.tilt_x == 0.0 && self.tilt_y == 0.0;
        let margin = if self.material.is_some() || (self.lens && !neutral) { margin.max(0.0) } else { 0.0 };
        (
            [self.refraction, BEVEL_DEPTH, BEVEL_WIDTH, self.aberration],
            [self.magnify, self.tilt_x, self.tilt_y, margin],
        )
    }
}

/// One value of the store, as cosmic-config writes it (RON): a number, or a quoted string.
fn parse_number(text: &str, lo: f32, hi: f32) -> Option<f32> {
    text.trim().parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(lo, hi))
}

fn parse(read: impl Fn(&str) -> Option<String>) -> Glass {
    let d = Glass::default();
    let number = |key: &str, lo: f32, hi: f32, default: f32| {
        read(key).and_then(|text| parse_number(&text, lo, hi)).unwrap_or(default)
    };
    let material = read("material").map(|text| text.trim().trim_matches('"').to_string());
    let panel_dark = |name: &str| {
        let background = read(&format!("../../com.system76.CosmicPanel.{name}/v1/background"))?;
        match background.trim() {
            "Dark" => Some(true),
            "Light" => Some(false),
            _ => None,
        }
    };
    Glass {
        lens: material.as_deref().is_none_or(|name| name == "liquid"),
        material: material.as_deref().and_then(Material::from_key),
        sweep: read("sweep").is_none_or(|text| text.trim() != "false"),
        dark: read("../../com.system76.CosmicTheme.Mode/v1/is_dark").is_none_or(|text| text.trim() != "false"),
        panels_dark: PANELS.map(panel_dark),
        refraction: number("refraction", 0.0, MAX_REFRACTION, d.refraction),
        magnify: number("magnify", 0.5, 2.0, d.magnify),
        tilt_x: number("tilt_x", -45.0, 45.0, d.tilt_x),
        tilt_y: number("tilt_y", -45.0, 45.0, d.tilt_y),
        aberration: number("aberration", 0.0, 1.0, d.aberration),
        reveal: number("reveal", 0.0, 1.0, d.reveal),
        cursor_plane: read("cursor_plane").is_some_and(|text| text.trim() == "true"),
        cursor_glass: read("cursor_glass").is_none_or(|text| text.trim() != "false"),
        shadow: number("shadow", 0.0, 1.0, d.shadow),
        widget_radius: number("widget_radius", 0.0, 255.0, d.widget_radius as f32) as u8,
    }
}

fn store() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config.join("cosmic/net.mesmerize.Glass/v1"))
}

static CACHE: Mutex<Option<(Instant, Glass)>> = Mutex::new(None);

/// Draw every output again when the store changes, so that a setting shows at once on a desktop where
/// nothing else moves.
pub fn watch(handle: LoopHandle<'_, State>) -> anyhow::Result<()> {
    let config = cosmic_config::Config::new("net.mesmerize.Glass", 1)?;
    let source = cosmic_config::calloop::ConfigWatchSource::new(&config)?;
    handle
        .insert_source(source, |_, (), state| {
            *CACHE.lock().unwrap() = None;
            let outputs: Vec<_> = state.common.shell.read().outputs().cloned().collect();
            for output in outputs {
                state.backend.schedule_render(&output);
            }
        })
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    Ok(())
}

/// The values as they are now. Cheap: the files are read at most every `REFRESH`.
pub fn current() -> Glass {
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, glass)) = *cache
        && at.elapsed() < REFRESH
    {
        return glass;
    }
    let glass = match store() {
        Some(dir) => parse(|key| std::fs::read_to_string(dir.join(key)).ok()),
        None => Glass::default(),
    };
    *cache = Some((Instant::now(), glass));
    glass
}

/// Time on the sweep's clock. One clock for all glass, so every surface shows the same angle.
fn sweep_time() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

/// The angle (-1 to 1) at `time`, which stays the same within a step: only a new step is damage.
fn view_angle(time: Duration) -> f32 {
    let steps = time.as_nanos() / SWEEP_STEP.as_nanos();
    let turns = steps as f64 * SWEEP_STEP.as_secs_f64() / SWEEP_PERIOD.as_secs_f64();
    (turns.fract() * std::f64::consts::TAU).sin() as f32
}

fn until_next_step(time: Duration) -> Duration {
    let step = SWEEP_STEP.as_nanos() as u64;
    Duration::from_nanos(step - (time.as_nanos() % u128::from(step)) as u64)
}

thread_local! {
    static SWEPT: Cell<bool> = const { Cell::new(false) };
}

/// Sweeping glass is part of the frame that this thread is putting together.
pub fn note_sweep() {
    SWEPT.set(true);
}

/// When that frame has to be drawn again for the sweep: `None` without sweeping glass in it. So nothing
/// is scheduled once the glass is hidden, another material is chosen or the display is off.
pub fn take_sweep() -> Option<Duration> {
    SWEPT.replace(false).then(|| until_next_step(sweep_time()))
}

thread_local! {
    static ON_PANEL: Cell<Option<usize>> = const { Cell::new(None) };
}

/// While this lives, the glass made on this thread belongs to the layer surface with this namespace or to
/// one of its popups: a panel can be set dark on a light desktop, and its text is then light.
#[must_use]
pub struct PanelGuard(Option<usize>);

impl PanelGuard {
    pub fn set(namespace: &str) -> Self {
        PanelGuard(ON_PANEL.replace(PANELS.iter().position(|name| *name == namespace)))
    }
}

impl Drop for PanelGuard {
    fn drop(&mut self) {
        ON_PANEL.set(self.0);
    }
}

/// Blur strength with the user's Frost slider applied (`theme` is what the COSMIC theme asks for).
pub fn strength(theme: usize) -> usize {
    current().strength(theme)
}

/// The blur element's draw shader with the lens stage put in: `source` is clipped_surface.frag.
pub fn lens_shader(source: &str) -> String {
    const SAMPLE: &str = "    vec4 color = texture2D(tex, v_coords);\n";
    const MAIN: &str = "void main() {\n";
    assert!(source.contains(SAMPLE) && source.contains(MAIN), "clipped_surface.frag changed: adapt the lens stage");
    source.replacen(MAIN, &format!("{LENS_UNIFORMS}{LENS_FUNCTIONS}{MAIN}"), 1).replacen(SAMPLE, LENS_SAMPLE, 1)
}

pub const LENS_UNIFORMS: &str = include_str!("shaders/glass_uniforms.glsl");

const LENS_FUNCTIONS: &str = r"
float lens_box(vec2 p, vec2 b, float r) {
    return length(max(abs(p) - b + vec2(r), vec2(0.0))) - r;
}

vec2 lens_normal(vec2 p, vec2 b, float r, vec2 fb) {
    vec2 q = abs(p) - b + vec2(r);
    vec2 m = max(q, vec2(0.0));
    float l = length(m);
    if (l <= 0.0) {
        return fb;
    }
    float w = smoothstep(0.0, max(r * 0.5, 1.0), min(m.x, m.y));
    if (w <= 0.0) {
        return fb;
    }
    vec2 s = vec2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0);
    return normalize(mix(fb, s * (m / l), w));
}

// No sample leaves the blurred copy.
vec2 lens_limit(vec2 px) {
    float len = length(px);
    if (len > lens2.w) {
        return px * (lens2.w / len);
    }
    return px;
}

";

const LENS_SAMPLE: &str = r"    vec4 color;
    float lens_clip = 1.0;
    float kite_d = 1.0e6;
    vec2 kite_n = vec2(0.0, 1.0);
    if (lens3.y > 0.5) {
        vec2 q = (input_to_geo * vec3(v_coords, 1.0)).xy * geo_size;
        vec3 kite = kite_shape(q, geo_size);
        kite_d = kite.x;
        kite_n = kite.yz;
        lens_clip = smoothstep(-0.5, 0.5, kite_d);
    }
    if (lens2.w > 0.0) {
        vec2 g0 = (input_to_geo * vec3(0.0, 0.0, 1.0)).xy;
        vec2 g1 = (input_to_geo * vec3(1.0, 1.0, 1.0)).xy;
        vec2 tex_per_px = 1.0 / ((g1 - g0) * geo_size);
        vec2 geo = (input_to_geo * vec3(v_coords, 1.0)).xy;
        vec2 p_px = (geo - vec2(0.5)) * geo_size;
        vec2 b_px = 0.5 * geo_size;
        float short_side = min(geo_size.x, geo_size.y);
        float r = max(max(corner_radius.x, corner_radius.y), max(corner_radius.z, corner_radius.w));
        r = min(r, 0.5 * short_side);
        float d = -lens_box(p_px, b_px, r);
        float edge = 1.0 - smoothstep(0.0, max(lens.z * short_side, 1.0), d);
        float amount = edge * lens.x + pow(edge, 10.0) * lens.y;
        vec2 dir = lens_normal(p_px, b_px, r, normalize(p_px + vec2(0.000001)));
        float centre = smoothstep(0.15, 0.45, length(p_px / short_side));
        if (lens3.y > 0.5) {
            // the pointer is small: the whole body bends, strongest at the rim
            edge = 1.0 - smoothstep(0.0, 0.42 * short_side, kite_d);
            amount = edge * max(lens.x, 0.12) * 2.2;
            dir = kite_n;
            centre = 1.0;
        }
        vec2 bend = dir * amount * centre * short_side;
        vec2 tilt = vec2(tan(radians(lens2.y)), tan(radians(lens2.z))) * 0.05 * short_side;
        vec2 base = p_px / lens2.x - p_px - tilt;
        color = texture2D(tex, v_coords + lens_limit(base + bend) * tex_per_px);
        if (lens.w > 0.0) {
            vec2 chroma = bend * lens.w;
            color.r = texture2D(tex, v_coords + lens_limit(base + bend - chroma) * tex_per_px).r;
            color.b = texture2D(tex, v_coords + lens_limit(base + bend + chroma) * tex_per_px).b;
        }
    } else {
        color = texture2D(tex, v_coords);
    }
    color.rgb = color.rgb * (1.0 - lens4.a) + lens4.rgb * color.a;
    color *= lens3.x * lens_clip;
";

#[cfg(test)]
mod tests {
    use super::*;

    fn from(pairs: &[(&str, &str)]) -> Glass {
        parse(|key| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string()))
    }

    #[test]
    fn no_store_is_liquid_with_the_applet_defaults() {
        assert_eq!(from(&[]), Glass::default());
        assert!(Glass::default().lens);
    }

    #[test]
    fn values_are_read_and_clamped() {
        let glass = from(&[("material", "\"liquid\"\n"), ("refraction", "0.201"), ("magnify", "9"), ("tilt_x", "-3.5")]);
        assert_eq!((glass.lens, glass.refraction, glass.magnify, glass.tilt_x), (true, 0.2, 2.0, -3.5));
    }

    #[test]
    fn rubbish_falls_back_to_the_default() {
        let glass = from(&[("refraction", "NaN"), ("magnify", "wide"), ("tilt_y", "")]);
        assert_eq!(glass, Glass::default());
    }

    #[test]
    fn a_stone_has_its_own_shader_and_an_animated_one_is_plain_blur() {
        let pumice = from(&[("material", "\"pumice\"")]);
        assert_eq!((pumice.lens, pumice.material), (false, Material::from_key("pumice")));
        assert_eq!(pumice.uniforms(50.0).1[3], 50.0);
        let slime = from(&[("material", "\"slime\"")]);
        assert_eq!((slime.lens, slime.material, slime.uniforms(50.0).1[3]), (false, None, 0.0));
    }

    #[test]
    fn the_pointer_has_the_chosen_material() {
        let pumice = from(&[("material", "\"pumice\"")]);
        assert_eq!(pumice.for_look(Look::KITE), pumice);
        assert_eq!(pumice.kite(KITE_THEME), Some(KITE_BODY_STONE));
        // plain blur has no edge of its own: the pointer is the lens
        let slime = from(&[("material", "\"slime\"")]);
        assert!(slime.for_look(Look::KITE).lens && !slime.for_look(Look::default()).lens);
        assert_eq!(slime.kite(KITE_THEME), Some(KITE_BODY));
    }

    #[test]
    fn materials_are_calibrated_at_the_defaults_and_know_the_theme() {
        assert_eq!(from(&[]).material_uniform(Look::default(), 2.0), [1.0, 1.0, 1.0, 0.5]);
        assert_eq!(from(&[]).material_uniform(Look::KITE, 2.0)[3], 0.5 * KITE_GRAIN);
        let light = from(&[("../../com.system76.CosmicTheme.Mode/v1/is_dark", "false\n"), ("refraction", "0")]);
        assert_eq!(light.material_uniform(Look::default(), 1.0), [0.0, 1.0, 0.0, 1.0]);
    }

    #[test]
    fn a_neutral_lens_is_switched_off_and_a_set_one_keeps_the_margin() {
        let neutral = Glass { refraction: 0.0, ..Glass::default() };
        assert_eq!(neutral.uniforms(50.0).1[3], 0.0);
        assert_eq!(Glass::default().uniforms(50.0).1[3], 50.0);
        assert_eq!(Glass::default().uniforms(50.0).0, [0.12, 0.03, 0.12, 0.2]);
    }

    #[test]
    fn only_labradorite_sweeps_and_only_when_switched_on() {
        assert!(from(&[("material", "\"labradorite\"")]).sweeping());
        assert!(!from(&[("material", "\"labradorite\""), ("sweep", "false\n")]).sweeping());
        assert!(!from(&[("material", "\"alexandrite\"")]).sweeping());
        assert!(!from(&[]).sweeping());
        assert!(from(&[("material", "\"labradorite\"")]).for_look(Look::KITE).sweeping());
        let still = from(&[("material", "\"labradorite\""), ("sweep", "false")]);
        assert_eq!(still.uniforms3(Look::default())[2], 0.0);
    }

    #[test]
    fn the_sweep_swings_to_both_sides_in_nine_seconds() {
        let at = |s: f64| view_angle(Duration::from_secs_f64(s));
        assert_eq!(at(0.0), 0.0);
        assert!(at(2.25) > 0.999 && at(6.75) < -0.999);
        assert!(at(4.5).abs() < 0.03 && at(9.0).abs() < 0.03 && at(900.0).abs() < 0.03);
        // the same within a step, and no visible jump from one to the next, also over the end of the period
        assert_eq!(at(1.0), at(1.0 + 0.005));
        for i in 0..600 {
            assert!((at(i as f64 * 0.033) - at((i + 1) as f64 * 0.033)).abs() < 0.05);
        }
    }

    #[test]
    fn a_frame_is_asked_for_only_after_sweeping_glass() {
        assert_eq!(take_sweep(), None);
        note_sweep();
        assert!(take_sweep().is_some_and(|wait| !wait.is_zero() && wait <= SWEEP_STEP));
        assert_eq!(take_sweep(), None);
    }

    #[test]
    fn frost_is_always_the_themes() {
        assert_eq!(from(&[]).strength(2), 2);
        // a value left behind by the applet of 23 Dec is ignored
        assert_eq!(from(&[("frost", "1")]).strength(2), 2);
    }

    #[test]
    fn the_cursor_plane_is_used_only_when_switched_on() {
        assert!(!from(&[]).cursor_plane);
        assert!(from(&[("cursor_plane", "true\n")]).cursor_plane);
        assert!(!from(&[("cursor_plane", "false\n")]).cursor_plane);
    }

    #[test]
    fn fringe_and_reveal_are_read() {
        let glass = from(&[("aberration", "0.05"), ("reveal", "0.5")]);
        assert_eq!(glass.uniforms(10.0).0[3], 0.05);
        assert_eq!(glass.uniforms3(Look::default())[0], 0.5);
        assert_eq!(from(&[]).uniforms3(Look::default()), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(from(&[]).uniforms3(Look::KITE)[1], 1.0);
    }

    #[test]
    fn only_the_kite_pointer_in_the_frame_is_glass() {
        assert!(from(&[]).kite("MineralKiteMesh").is_some());
        assert!(from(&[]).kite("Adwaita").is_none());
        assert!(from(&[("cursor_glass", "false")]).kite("MineralKiteMesh").is_none());
        assert!(from(&[("cursor_plane", "true")]).kite("MineralKiteMesh").is_none());
    }

    #[test]
    fn the_kite_image_keeps_outline_and_lines_and_thins_the_body() {
        // B, G, R, A premultiplied: outline (black), facet line (near white), body (mid brown), half-covered body, empty
        let mut px = [0, 0, 0, 255, 240, 240, 230, 255, 70, 80, 120, 255, 35, 40, 60, 128, 0, 0, 0, 0];
        kite_image(&mut px, KITE_BODY);
        assert_eq!(&px[0..4], &[0, 0, 0, 255]);
        assert_eq!(&px[4..8], &[240, 240, 230, 255]);
        assert_eq!(px[11], (255.0 * KITE_BODY).round() as u8);
        assert_eq!(px[15], (128.0 * KITE_BODY).round() as u8);
        assert_eq!(&px[16..20], &[0, 0, 0, 0]);
    }

    #[test]
    fn a_tint_is_premultiplied() {
        assert_eq!(Look::tinted([0.2, 0.4, 0.6, 0.5]).tint, [0.1, 0.2, 0.3, 0.5]);
        assert_eq!(Look::default().tint, [0.0; 4]);
    }

    #[test]
    fn eww_is_a_widget_and_the_panel_is_not() {
        assert!(Glass::default().is_widget("gtk-layer-shell"));
        assert!(!Glass::default().is_widget("panel"));
    }

    #[test]
    fn the_lens_stage_fits_the_draw_shader() {
        let shader = lens_shader(include_str!("shaders/clipped_surface.frag"));
        assert!(shader.contains("uniform vec4 lens2;"));
        assert!(shader.contains("lens_limit(base + bend)"));
        assert!(!shader.contains("    vec4 color = texture2D(tex, v_coords);\n"));
    }

    #[test]
    fn a_dark_panel_on_a_light_desktop_has_light_text() {
        let glass = from(&[
            ("../../com.system76.CosmicTheme.Mode/v1/is_dark", "false"),
            ("../../com.system76.CosmicPanel.Panel/v1/background", "Dark"),
            ("../../com.system76.CosmicPanel.Dock/v1/background", "ThemeDefault"),
        ]);
        let light_text = || glass.material_uniform(Look::default(), 1.0)[2];
        assert_eq!(light_text(), 0.0);
        {
            let _panel = PanelGuard::set("Panel");
            assert_eq!(light_text(), 1.0);
            let _widget = PanelGuard::set("eww");
            assert_eq!(light_text(), 0.0);
        }
        let _dock = PanelGuard::set("Dock");
        assert_eq!(light_text(), 0.0);
    }
}
