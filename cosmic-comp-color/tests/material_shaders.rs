//! The Mineral Glass materials of the compositor's glass, compiled and drawn on the GPU.
//!
//! Run with `--include-ignored` on a render node or with `HDR_TESTS_SURFACELESS=1` for the software renderer.
//! `MATERIAL_PICTURES=DIR` writes each picture as DIR/<material>-<dark|light>.ppm,
//! `MATERIAL_SOURCES=DIR` the shaders as they are compiled (for `glslangValidator`).

mod common;
#[path = "../../src/backend/render/materials.rs"]
mod materials;

use common::{Gpu, Uniform, UniformName, UniformType, UniformValue};
use cosmic_comp_color::primaries::{BT709, BT2020, Chromaticities, rgb_to_rgb};
use cosmic_comp_color::shader::DecodeUniforms;
use materials::{Material, Pattern};

const SHADER: &str = include_str!("../../src/backend/render/shaders/clipped_surface.frag");
const LENS: &str = include_str!("../../src/backend/render/shaders/glass_uniforms.glsl");

fn table() -> Option<(Vec<u8>, (i32, i32))> {
    Some((materials::noise_table(), materials::NOISE_SIZE))
}

struct Pane {
    size: (i32, i32),
    margin: i32,
    dark: bool,
    refraction: f32,
    /// The angle the stone is seen from, -1 to 1.
    view: f32,
    frame: &'static Chromaticities,
    material: Option<Material>,
    /// The stone's pattern from textures, where it has them, as the compositor draws it.
    baked: bool,
    /// The body of the glass pointer instead of a pane.
    pointer: bool,
}

fn matrix(m: [f32; 9]) -> UniformValue {
    UniformValue::Matrix3x3 { matrices: vec![m], transpose: false }
}

impl Pane {
    fn new(material: Option<Material>) -> Self {
        Pane { size: (640, 400), margin: 40, dark: true, refraction: 1.0, view: 0.0, frame: &BT709, material, baked: true, pointer: false }
    }

    /// The pane over `backdrop`, which reaches `margin` px further on every side.
    fn draw(&self, gpu: &mut Gpu, backdrop: &[[f32; 4]], draws: u32) -> (Vec<[f32; 4]>, f64, f64) {
        let full = ((self.size.0 + 2 * self.margin) as f32, (self.size.1 + 2 * self.margin) as f32);
        let geo = (self.size.0 as f32, self.size.1 as f32);
        let (sx, sy) = (full.0 / geo.0, full.1 / geo.1);
        let m = self.margin as f32;
        let to_geo = [sx, 0.0, 0.0, 0.0, sy, 0.0, -m / geo.0, -m / geo.1, 1.0];
        let off = DecodeUniforms::OFF;
        // as KITE_GRAIN and KITE_GRAIN_LABRADORITE in glass.rs
        let grain = match self.name() {
            _ if !self.pointer => 1.0,
            "labradorite" => 9.0,
            _ => 4.0,
        };
        let values = vec![
            ("geo_size", UniformValue::_2f(geo.0, geo.1)),
            ("corner_radius", UniformValue::_4f(24.0, 24.0, 24.0, 24.0)),
            ("input_to_geo", matrix(to_geo)),
            ("noise", UniformValue::_1f(0.0)),
            ("lens", UniformValue::_4f(0.12, 0.03, 0.12, 0.2)),
            ("lens2", UniformValue::_4f(1.0, 0.0, 0.0, m)),
            ("lens3", UniformValue::_4f(1.0, if self.pointer { 1.0 } else { 0.0 }, self.view, grain)),
            ("lens4", UniformValue::_4f(0.0, 0.0, 0.0, 0.0)),
            ("mat", UniformValue::_4f(self.refraction, 1.0, if self.dark { 1.0 } else { 0.0 }, grain)),
            ("mat_noise", UniformValue::_1i(1)),
            ("mat_bake0", UniformValue::_1i(2)),
            ("mat_bake1", UniformValue::_1i(3)),
            ("mat_bake2", UniformValue::_1i(4)),
            ("mat_bake_size", UniformValue::_2f(geo.0, geo.1)),
            ("mat_layer", UniformValue::_1f(0.0)),
            ("mat_to_srgb", matrix(rgb_to_rgb(self.frame, &BT709).to_cols_f32())),
            ("mat_from_srgb", matrix(rgb_to_rgb(&BT709, self.frame).to_cols_f32())),
            ("color_tf", UniformValue::_1f(off.tf)),
            ("color_gamma", UniformValue::_1f(off.gamma)),
            ("color_scale", UniformValue::_1f(off.scale)),
            ("color_matrix", matrix(off.matrix)),
            ("color_dst_sdr", UniformValue::_1f(off.dst_sdr)),
            ("color_src_peak", UniformValue::_1f(off.src_peak)),
            ("color_dst_peak", UniformValue::_1f(off.dst_peak)),
            ("color_black", UniformValue::_1f(off.black)),
        ];
        let names: Vec<_> = values
            .iter()
            .map(|(name, value)| {
                let ty = match value {
                    UniformValue::_1f(_) => UniformType::_1f,
                    UniformValue::_1i(_) => UniformType::_1i,
                    UniformValue::_2f(..) => UniformType::_2f,
                    UniformValue::_4f(..) => UniformType::_4f,
                    _ => UniformType::Matrix3x3,
                };
                UniformName::new(*name, ty)
            })
            .collect();
        let uniforms: Vec<_> = values.into_iter().map(|(name, value)| Uniform::new(name, value)).collect();
        let layers = if self.baked { self.material.map_or(0, |m| m.layers()) } else { 0 };
        if layers > 0 {
            let uniforms: Vec<Vec<Uniform<'static>>> = (0..layers)
                .map(|layer| {
                    let mut layer_uniforms = uniforms.clone();
                    layer_uniforms.push(Uniform::new("mat_layer", layer as f32));
                    layer_uniforms
                })
                .collect();
            let source = self.material.unwrap().shader(SHADER, LENS, Pattern::Bake);
            if let Ok(dir) = std::env::var("MATERIAL_SOURCES") {
                std::fs::write(format!("{dir}/{}-bake.frag", self.name()), &source).unwrap();
            }
            let took = gpu
                .bake(&source, &names, &uniforms, self.size)
                .unwrap_or_else(|e| panic!("{} into textures: {e}", self.name()));
            if draws > 1 {
                println!("{} once into {layers} textures: {:.2} ms", self.name(), took.as_secs_f64() * 1e3);
            }
        }
        let pattern = if layers > 0 { Pattern::Baked } else { Pattern::Direct };
        let source = self.material.map_or(SHADER.to_string(), |m| m.shader(SHADER, LENS, pattern));
        if let Ok(dir) = std::env::var("MATERIAL_SOURCES") {
            std::fs::write(format!("{dir}/{}-{pattern:?}.frag", self.name()), &source).unwrap();
        }
        let (picture, compiled, per_draw) = gpu
            .draw_picture(&source, &names, &uniforms, backdrop, (full.0 as i32, full.1 as i32), draws)
            .unwrap_or_else(|e| panic!("{}: {e}", self.name()));
        (picture, compiled.as_secs_f64() * 1e3, per_draw.as_secs_f64() * 1e3)
    }

    fn name(&self) -> &'static str {
        self.material.map_or("plain", |m| m.key())
    }

    /// The pixels well inside the pane.
    fn inside<'a>(&'a self, picture: &'a [[f32; 4]]) -> impl Iterator<Item = [f32; 4]> + 'a {
        let (w, h, m) = (self.size.0 + 2 * self.margin, self.size.1 + 2 * self.margin, self.margin);
        let edge = m + self.size.1 / 8;
        (edge..h - edge).flat_map(move |y| (edge..w - edge).map(move |x| picture[(y * w + x) as usize]))
    }

    /// A soft, colourful wallpaper: a sky, a sun and dark hills, as the blur leaves it.
    fn wallpaper(&self) -> Vec<[f32; 4]> {
        let (w, h) = (self.size.0 + 2 * self.margin, self.size.1 + 2 * self.margin);
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0));
        (0..h)
            .flat_map(|y| (0..w).map(move |x| (x as f32 / w as f32, y as f32 / h as f32)))
            .map(|(u, v)| {
                let mut c = mix([0.16, 0.36, 0.78], [0.98, 0.72, 0.50], v * 1.3);
                let sun = ((u - 0.72).powi(2) * 2.6 + (v - 0.34).powi(2)).sqrt();
                c = mix([1.0, 0.97, 0.86], c, (sun - 0.05) * 7.0);
                let hill = 0.68 + 0.11 * (u * 9.0).sin() + 0.05 * (u * 23.0).cos();
                c = mix(c, [0.07, 0.22, 0.17], (v - hill) * 18.0);
                [c[0], c[1], c[2], 1.0]
            })
            .collect()
    }

    fn save(&self, picture: &[[f32; 4]]) {
        let Ok(dir) = std::env::var("MATERIAL_PICTURES") else { return };
        let (w, h) = (self.size.0 + 2 * self.margin, self.size.1 + 2 * self.margin);
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        let backdrop = self.wallpaper();
        for (p, b) in picture.iter().zip(backdrop) {
            out.extend((0..3).map(|i| ((p[i] + b[i] * (1.0 - p[3])).clamp(0.0, 1.0) * 255.0).round() as u8));
        }
        let theme = if self.pointer { "pointer" } else if self.dark { "dark" } else { "light" };
        std::fs::write(format!("{dir}/{}-{theme}.ppm", self.name()), out).unwrap();
    }
}

fn luminance(c: [f32; 4]) -> f32 {
    0.2126 * c[0].powf(2.2) + 0.7152 * c[1].powf(2.2) + 0.0722 * c[2].powf(2.2)
}

fn mean_difference(a: &[[f32; 4]], b: &[[f32; 4]]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f32>() / 3.0).sum::<f32>() / a.len() as f32
}

#[test]
#[ignore = "requires EGL"]
fn every_material_draws_is_itself_and_keeps_text_readable() {
    let _guard = common::lock();
    let count = Gpu::on_every_node(|node, gpu| {
        gpu.table = table();
        let plain = Pane::new(None);
        let wallpaper = plain.wallpaper();
        let mut seen = vec![("plain", plain.draw(gpu, &wallpaper, 1).0)];
        for material in Material::all() {
            for dark in [true, false] {
                let pane = Pane { dark, ..Pane::new(Some(material)) };
                let (picture, compiled, _) = pane.draw(gpu, &wallpaper, 1);
                pane.save(&picture);
                assert!(picture.iter().flatten().all(|c| c.is_finite() && (-0.001..=1.6).contains(c)), "{}", pane.name());
                // outside the pane nothing is drawn
                assert_eq!(picture[0], [0.0; 4], "{}", pane.name());
                for pixel in pane.inside(&picture) {
                    let lum = luminance(pixel);
                    assert!((pixel[3] - 1.0).abs() < 0.001);
                    if dark {
                        assert!(lum < 0.185, "{}: too bright for light text: {lum}", pane.name());
                    } else {
                        assert!(lum > 0.215, "{}: too dark for dark text: {lum}", pane.name());
                    }
                }
                // grain, veins or the backdrop still show: the guard did not flatten the pane
                let lums: Vec<f32> = pane.inside(&picture).map(|p| luminance(p).powf(1.0 / 2.2)).collect();
                let mean = lums.iter().sum::<f32>() / lums.len() as f32;
                let spread = (lums.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / lums.len() as f32).sqrt();
                assert!(spread > 0.004, "{} is one flat colour: {spread}", pane.name());
                println!("{:<20} dark {dark:<5} spread {spread:.4}", pane.name());
                if dark {
                    println!("{node} {:<20} compiled in {compiled:.0} ms", pane.name());
                    for (name, other) in &seen {
                        let d = mean_difference(&picture, other);
                        assert!(d > 0.004, "{} looks like {name}: {d}", pane.name());
                    }
                    seen.push((pane.name(), picture));
                }
            }
        }
    });
    assert!(count > 0);
}

#[test]
#[ignore = "requires EGL"]
fn a_wide_gamut_frame_shows_the_same_colours() {
    let _guard = common::lock();
    Gpu::on_every_node(|_, gpu| {
        gpu.table = table();
        let to = |m: cosmic_comp_color::matrix::Mat3, c: [f32; 4]| {
            let v = m.mul_vec([0, 1, 2].map(|i| (c[i] as f64).max(0.0).powf(2.2)));
            [v[0], v[1], v[2]].map(|x| x.max(0.0).powf(1.0 / 2.2) as f32)
        };
        for key in ["jade", "black-opal", "granite", "acrylic"] {
            let pane = Pane::new(Material::from_key(key));
            let wallpaper = pane.wallpaper();
            let srgb = pane.draw(gpu, &wallpaper, 1).0;
            let wide_wallpaper: Vec<_> = wallpaper
                .iter()
                .map(|c| to(rgb_to_rgb(&BT709, &BT2020), *c))
                .map(|c| [c[0], c[1], c[2], 1.0])
                .collect();
            let wide = Pane { frame: &BT2020, ..pane };
            let picture = wide.draw(gpu, &wide_wallpaper, 1).0;
            let back: Vec<_> = picture
                .iter()
                .map(|c| to(rgb_to_rgb(&BT2020, &BT709), *c))
                .map(|c| [c[0], c[1], c[2], 1.0])
                .collect();
            let d = wide.inside(&srgb).zip(wide.inside(&back)).map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max));
            let d: Vec<f32> = d.collect();
            let mean = d.iter().sum::<f32>() / d.len() as f32;
            assert!(mean < 0.02, "{key}: BT.2020 differs from sRGB by {mean}");
        }
    });
}

/// The pointer's body is the chosen stone, cut to the arrow's outline.
#[test]
#[ignore = "requires EGL"]
fn the_pointer_is_made_of_every_material() {
    let _guard = common::lock();
    Gpu::on_every_node(|_, gpu| {
        gpu.table = table();
        for material in Material::all() {
            let pane = Pane { size: (48, 48), margin: 20, pointer: true, baked: false, ..Pane::new(Some(material)) };
            let wallpaper = pane.wallpaper();
            let picture = pane.draw(gpu, &wallpaper, 1).0;
            pane.save(&picture);
            let at = |x: i32, y: i32| picture[((y + 20) * 88 + x + 20) as usize];
            assert!(picture.iter().flatten().all(|c| c.is_finite() && (-0.001..=1.6).contains(c)), "{}", pane.name());
            assert!((at(24, 28)[3] - 1.0).abs() < 0.001, "{}: no body", pane.name());
            for (x, y) in [(46, 2), (2, 46), (46, 46), (-5, 10)] {
                assert_eq!(at(x, y), [0.0; 4], "{}: outside the arrow at {x}, {y}", pane.name());
            }
            let body = picture.iter().zip(&wallpaper).filter(|(p, _)| p[3] > 0.99);
            let d: Vec<f32> = body.map(|(p, w)| (0..3).map(|i| (p[i] - w[i]).abs()).fold(0.0, f32::max)).collect();
            let mean = d.iter().sum::<f32>() / d.len() as f32;
            println!("{:<20} pointer: {} px, {mean:.3} from the wallpaper", pane.name(), d.len());
            assert!(d.len() > 700 && mean > 0.01, "{}: {} px, {mean}", pane.name(), d.len());
        }
    });
}

/// Labradorite's pointer is never a dark blot: some plate on it flashes at every angle of the sweep.
/// `POINTER_PICTURES=DIR` writes one sweep, 270 pictures, as DIR/NNN.ppm.
#[test]
#[ignore = "requires EGL"]
fn the_labradorite_pointer_always_flashes() {
    let _guard = common::lock();
    Gpu::on_every_node(|_, gpu| {
        gpu.table = table();
        let at = |view: f32| Pane {
            size: (24, 24),
            margin: 20,
            pointer: true,
            baked: false,
            view,
            ..Pane::new(Material::from_key("labradorite"))
        };
        let wallpaper = at(0.0).wallpaper();
        let mut least = f32::MAX;
        for step in 0..=20 {
            let picture = at(step as f32 / 10.0 - 1.0).draw(gpu, &wallpaper, 1).0;
            let body: Vec<_> = picture.iter().filter(|p| p[3] > 0.99).collect();
            let blue = body.iter().filter(|p| p[2] > 0.45 && p[2] > p[0] + 0.15).count();
            let part = blue as f32 / body.len() as f32;
            println!("view {:>4.1}: {:.0} % of the body flashes", step as f32 / 10.0 - 1.0, 100.0 * part);
            least = least.min(part);
        }
        assert!(least > 0.10, "dark at some angle: {least}");
        if let Ok(dir) = std::env::var("POINTER_PICTURES") {
            for n in 0..270 {
                let pane = at((n as f32 / 270.0 * std::f32::consts::TAU).sin());
                let picture = pane.draw(gpu, &wallpaper, 1).0;
                let mut out = b"P6\n64 64\n255\n".to_vec();
                for (p, b) in picture.iter().zip(&wallpaper) {
                    out.extend((0..3).map(|i| ((p[i] + b[i] * (1.0 - p[3])).clamp(0.0, 1.0) * 255.0).round() as u8));
                }
                std::fs::write(format!("{dir}/{n:03}.ppm"), out).unwrap();
            }
        }
    });
}

/// Read from the textures a stone looks as if it was worked out in place, also in the light theme and mid-sweep.
#[test]
#[ignore = "requires EGL"]
fn a_baked_pattern_is_the_pattern() {
    let _guard = common::lock();
    Gpu::on_every_node(|_, gpu| {
        gpu.table = table();
        for material in Material::all().filter(|m| m.layers() > 0) {
            for (dark, view) in [(true, 0.0), (false, 0.0), (true, 0.8)] {
                // only labradorite is ever seen at an angle
                if view != 0.0 && material.key() != "labradorite" {
                    continue;
                }
                let baked = Pane { dark, view, ..Pane::new(Some(material)) };
                let wallpaper = baked.wallpaper();
                let a = baked.draw(gpu, &wallpaper, 1).0;
                let b = Pane { baked: false, ..baked }.draw(gpu, &wallpaper, 1).0;
                let mean = mean_difference(&a, &b);
                // the shift with the view angle at the rim is left out (bake.glsl): count the pane inside it
                let mut each: Vec<f32> =
                    baked.inside(&a).zip(baked.inside(&b)).map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max)).collect();
                each.sort_by(f32::total_cmp);
                let p99 = each[each.len() * 99 / 100];
                println!("{:<12} dark {dark} view {view}: mean {mean:.5}, 99 % within {p99:.4}", baked.name());
                assert!(mean < 0.004 && p99 < 0.03, "{} differs: mean {mean}, p99 {p99}", baked.name());
            }
        }
    });
}

/// The sweep: labradorite's flash travels with the view angle, a little at each step, and its stone stays put.
/// `SWEEP_PICTURES=DIR` writes one whole sweep, 270 pictures, as DIR/NNN.ppm.
#[test]
#[ignore = "requires EGL"]
fn labradorite_flashes_with_the_view_angle() {
    let _guard = common::lock();
    Gpu::on_every_node(|node, gpu| {
        gpu.table = table();
        let draw = |gpu: &mut Gpu, key: &str, view: f32| {
            let pane = Pane { view, ..Pane::new(Material::from_key(key)) };
            let wallpaper = pane.wallpaper();
            let picture = pane.draw(gpu, &wallpaper, 1).0;
            pane.inside(&picture).collect::<Vec<_>>()
        };
        let [left, middle, next, right] = [-1.0, 0.0, 0.023, 1.0].map(|view| draw(gpu, "labradorite", view));
        let (far, step) = (mean_difference(&left, &right), mean_difference(&middle, &next));
        println!("{node} labradorite: end to end {far:.4}, one step {step:.5}");
        assert!(far > 0.02 && mean_difference(&left, &middle) > 0.01 && mean_difference(&middle, &right) > 0.01);
        assert!(step > 0.0 && step < far / 10.0, "one step is a jump: {step}");
        // most of the stone does not flash at all, so it must not move
        let still = left.iter().zip(&right).filter(|(a, b)| (0..3).all(|i| (a[i] - b[i]).abs() < 0.01)).count();
        assert!(still > left.len() / 10, "the whole stone moves: {still} of {}", left.len());
    });
    let Ok(dir) = std::env::var("SWEEP_PICTURES") else { return };
    let mut gpu = Gpu::new();
    gpu.table = table();
    for i in 0..270 {
        let view = (i as f32 / 270.0 * std::f32::consts::TAU).sin();
        let pane = Pane { view, ..Pane::new(Material::from_key("labradorite")) };
        let (picture, ..) = pane.draw(&mut gpu, &pane.wallpaper(), 1);
        let (w, h) = (pane.size.0 + 2 * pane.margin, pane.size.1 + 2 * pane.margin);
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for (p, b) in picture.iter().zip(pane.wallpaper()) {
            out.extend((0..3).map(|i| ((p[i] + b[i] * (1.0 - p[3])).clamp(0.0, 1.0) * 255.0).round() as u8));
        }
        std::fs::write(format!("{dir}/{i:03}.ppm"), out).unwrap();
    }
}

/// `MATERIAL_TIMES=all` or `MATERIAL_TIMES=jade,marble`: the GPU time of a whole 4K screen of each (the worst case there is).
#[test]
#[ignore = "requires EGL"]
fn times_at_4k() {
    let Ok(wanted) = std::env::var("MATERIAL_TIMES") else { return };
    let _guard = common::lock();
    let mut gpu = Gpu::new();
    gpu.table = table();
    let whole = |material| Pane { size: (3840, 2160), margin: 0, ..Pane::new(material) };
    let wallpaper = whole(None).wallpaper();
    for material in std::iter::once(None).chain(Material::all().map(Some)) {
        let pane = whole(material);
        if wanted != "all" && !wanted.split(',').any(|name| name == pane.name()) {
            continue;
        }
        // the best of a few: the GPU's clock wanders
        let mut best = |pane: &Pane| (0..4).map(|_| pane.draw(&mut gpu, &wallpaper, 60).2).fold(f64::MAX, f64::min);
        let kept = best(&pane);
        let direct = best(&Pane { baked: false, ..whole(material) });
        let layers = material.map_or(0, |m| m.layers());
        println!("4K {:<20} {kept:.3} ms, worked out in place {direct:.3} ms, {layers} textures", pane.name());
    }
}
