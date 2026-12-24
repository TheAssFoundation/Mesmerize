// SPDX-License-Identifier: GPL-3.0-only
//! Mesmerize glass: the material and lens values the user sets in the Mesmer Glass applet, read from the
//! shared store `net.mesmerize.Glass` (cosmic-config layout, one file per key under
//! `$XDG_CONFIG_HOME/cosmic/net.mesmerize.Glass/v1/`), and the lens stage that the blur element puts on
//! every blurred ("glass") surface. The lens is the edge refraction of liquidGL (naughtyduk/liquidGL,
//! MIT) as ported in Mesmer Glass: the backdrop is sampled further out towards the rim of the surface.

use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

/// As in Mesmer Glass (`src/glass.rs`).
const BEVEL_DEPTH: f32 = 0.03;
const BEVEL_WIDTH: f32 = 0.12;
/// Colour fringe at the rim when the user has not set one (liquidGL's own 0.8 is far too wide here).
const ABERRATION: f32 = 0.2;
/// Corner radius of a widget's glass when the widget does not tell the compositor its own.
const WIDGET_RADIUS: u8 = 24;
/// Layer-shell namespaces that get glass without asking for it: eww (GTK's default namespace).
const WIDGETS: &[&str] = &["gtk-layer-shell", "eww", "mesmer-glass"];
/// The store is looked at again this long after the last look, at most.
const REFRESH: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    /// The material has a lens here. Only "liquid" so far; any other name draws plain blur.
    pub lens: bool,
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

/// How much of the pointer image's body stays when the body is glass.
const KITE_BODY: f32 = 0.34;

/// Make the body of the kite pointer image see-through and keep its dark outline and its light
/// facet lines. `bgra`: premultiplied B, G, R, A bytes.
pub fn kite_image(bgra: &mut [u8]) {
    let ramp = |lo: f32, hi: f32, x: f32| ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    for pixel in bgra.chunks_exact_mut(4) {
        let a = f32::from(pixel[3]) / 255.0;
        if a <= 0.0 {
            continue;
        }
        let (b, g, r) = (f32::from(pixel[0]) / 255.0 / a, f32::from(pixel[1]) / 255.0 / a, f32::from(pixel[2]) / 255.0 / a);
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let line = ramp(0.55, 0.72, lum).max(1.0 - ramp(0.05, 0.14, lum));
        let keep = KITE_BODY + (1.0 - KITE_BODY) * line;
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
            refraction: 0.12,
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

    /// Third uniform: reveal, shape (0 rounded box, 1 the kite pointer), two unused.
    pub fn uniforms3(&self, look: Look) -> [f32; 4] {
        [self.reveal, if look.kite { 1.0 } else { 0.0 }, 0.0, 0.0]
    }

    /// Whether the pointer of cursor theme `theme` gets a glass body now.
    pub fn kite(&self, theme: &str) -> bool {
        self.cursor_glass && !self.cursor_plane && theme == KITE_THEME
    }

    pub fn uniforms(&self, margin: f32) -> ([f32; 4], [f32; 4]) {
        let neutral = self.refraction == 0.0 && self.magnify == 1.0 && self.tilt_x == 0.0 && self.tilt_y == 0.0;
        let margin = if self.lens && !neutral { margin.max(0.0) } else { 0.0 };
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
    Glass {
        lens: material.as_deref().is_none_or(|name| name == "liquid"),
        refraction: number("refraction", 0.0, 0.3, d.refraction),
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

/// The values as they are now. Cheap: the files are read at most every `REFRESH`.
pub fn current() -> Glass {
    static CACHE: Mutex<Option<(Instant, Glass)>> = Mutex::new(None);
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

/// Blur strength with the user's Frost slider applied (`theme` is what the COSMIC theme asks for).
pub fn strength(theme: usize) -> usize {
    current().strength(theme)
}

/// The blur element's draw shader with the lens stage put in: `source` is clipped_surface.frag.
pub fn lens_shader(source: &str) -> String {
    const SAMPLE: &str = "    vec4 color = texture2D(tex, v_coords);\n";
    const MAIN: &str = "void main() {\n";
    assert!(source.contains(SAMPLE) && source.contains(MAIN), "clipped_surface.frag changed: adapt the lens stage");
    source.replacen(MAIN, &format!("{LENS_FUNCTIONS}{MAIN}"), 1).replacen(SAMPLE, LENS_SAMPLE, 1)
}

const LENS_FUNCTIONS: &str = r"
// Mesmerize glass lens (edge refraction of liquidGL, MIT). lens: refraction, bevel depth, bevel width,
// aberration. lens2: magnify, tilt x (degrees), tilt y, margin in px (0: no lens).
uniform vec4 lens;
uniform vec4 lens2;
// lens3: reveal (opacity of the glass layer), shape (1: the kite pointer), two unused.
uniform vec4 lens3;
// lens4: tint over the blurred backdrop, premultiplied.
uniform vec4 lens4;

// One edge of the kite pointer's outline (convex, clockwise on screen). d: distance inside, n: outward normal.
void kite_edge(vec2 p, vec2 a, vec2 b, inout float d, inout vec2 n) {
    vec2 e = normalize(b - a);
    vec2 inward = vec2(-e.y, e.x);
    float dist = dot(p - a, inward);
    if (dist < d) {
        d = dist;
        n = -inward;
    }
}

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
        kite_edge(q, vec2(0.02, 0.03) * geo_size, vec2(0.76, 0.37) * geo_size, kite_d, kite_n);
        kite_edge(q, vec2(0.76, 0.37) * geo_size, vec2(0.81, 0.60) * geo_size, kite_d, kite_n);
        kite_edge(q, vec2(0.81, 0.60) * geo_size, vec2(0.66, 0.96) * geo_size, kite_d, kite_n);
        kite_edge(q, vec2(0.66, 0.96) * geo_size, vec2(0.30, 0.97) * geo_size, kite_d, kite_n);
        kite_edge(q, vec2(0.30, 0.97) * geo_size, vec2(0.09, 0.84) * geo_size, kite_d, kite_n);
        kite_edge(q, vec2(0.09, 0.84) * geo_size, vec2(0.02, 0.03) * geo_size, kite_d, kite_n);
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
        let glass = from(&[("material", "\"liquid\"\n"), ("refraction", "0.25"), ("magnify", "9"), ("tilt_x", "-3.5")]);
        assert_eq!((glass.lens, glass.refraction, glass.magnify, glass.tilt_x), (true, 0.25, 2.0, -3.5));
    }

    #[test]
    fn rubbish_falls_back_to_the_default() {
        let glass = from(&[("refraction", "NaN"), ("magnify", "wide"), ("tilt_y", "")]);
        assert_eq!(glass, Glass::default());
    }

    #[test]
    fn another_material_has_no_lens_yet() {
        let glass = from(&[("material", "\"pumice\"")]);
        assert_eq!(glass.uniforms(50.0).1[3], 0.0);
    }

    #[test]
    fn a_neutral_lens_is_switched_off_and_a_set_one_keeps_the_margin() {
        let neutral = Glass { refraction: 0.0, ..Glass::default() };
        assert_eq!(neutral.uniforms(50.0).1[3], 0.0);
        assert_eq!(Glass::default().uniforms(50.0).1[3], 50.0);
        assert_eq!(Glass::default().uniforms(50.0).0, [0.12, 0.03, 0.12, 0.2]);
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
        assert_eq!(from(&[]).uniforms3(Look::default()), [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(from(&[]).uniforms3(Look::KITE)[1], 1.0);
    }

    #[test]
    fn only_the_kite_pointer_in_the_frame_is_glass() {
        assert!(from(&[]).kite("MineralKiteMesh"));
        assert!(!from(&[]).kite("Adwaita"));
        assert!(!from(&[("cursor_glass", "false")]).kite("MineralKiteMesh"));
        assert!(!from(&[("cursor_plane", "true")]).kite("MineralKiteMesh"));
    }

    #[test]
    fn the_kite_image_keeps_outline_and_lines_and_thins_the_body() {
        // B, G, R, A premultiplied: outline (black), facet line (near white), body (mid brown), half-covered body, empty
        let mut px = [0, 0, 0, 255, 240, 240, 230, 255, 70, 80, 120, 255, 35, 40, 60, 128, 0, 0, 0, 0];
        kite_image(&mut px);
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
}
