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
const ABERRATION: f32 = 0.8;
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
}

impl Default for Glass {
    /// The defaults of the applet: LiquidGL.
    fn default() -> Self {
        Glass { lens: true, refraction: 0.12, magnify: 1.0, tilt_x: 0.0, tilt_y: 0.0 }
    }
}

impl Glass {
    /// The two uniforms of the lens stage. `margin` is how far (logical px) outside the surface the
    /// blurred copy reaches; no sample goes further. A margin of 0 switches the stage off.
    pub fn uniforms(&self, margin: f32) -> ([f32; 4], [f32; 4]) {
        let neutral = self.refraction == 0.0 && self.magnify == 1.0 && self.tilt_x == 0.0 && self.tilt_y == 0.0;
        let margin = if self.lens && !neutral { margin.max(0.0) } else { 0.0 };
        (
            [self.refraction, BEVEL_DEPTH, BEVEL_WIDTH, ABERRATION],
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
        assert_eq!(Glass::default().uniforms(50.0).0, [0.12, 0.03, 0.12, 0.8]);
    }

    #[test]
    fn the_lens_stage_fits_the_draw_shader() {
        let shader = lens_shader(include_str!("shaders/clipped_surface.frag"));
        assert!(shader.contains("uniform vec4 lens2;"));
        assert!(shader.contains("lens_limit(base + bend)"));
        assert!(!shader.contains("    vec4 color = texture2D(tex, v_coords);\n"));
    }
}
