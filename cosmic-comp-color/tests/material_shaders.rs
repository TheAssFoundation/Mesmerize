//! The Mineral Glass materials of the compositor's glass, compiled and drawn on the GPU.
//!
//! Run with `--include-ignored` on a render node or with `HDR_TESTS_SURFACELESS=1` for the software renderer.
//! `MATERIAL_PICTURES=DIR` writes each picture as DIR/<material>-<dark|light>.ppm.

mod common;
#[path = "../../src/backend/render/materials.rs"]
mod materials;

use common::{Gpu, Uniform, UniformName, UniformType, UniformValue};
use cosmic_comp_color::primaries::{BT709, BT2020, Chromaticities, rgb_to_rgb};
use cosmic_comp_color::shader::DecodeUniforms;
use materials::Material;

const SHADER: &str = include_str!("../../src/backend/render/shaders/clipped_surface.frag");
const LENS: &str = "uniform vec4 lens;\nuniform vec4 lens2;\nuniform vec4 lens3;\nuniform vec4 lens4;\n";

struct Pane {
    size: (i32, i32),
    margin: i32,
    dark: bool,
    refraction: f32,
    /// The angle the stone is seen from, -1 to 1.
    view: f32,
    frame: &'static Chromaticities,
    material: Option<Material>,
}

fn matrix(m: [f32; 9]) -> UniformValue {
    UniformValue::Matrix3x3 { matrices: vec![m], transpose: false }
}

impl Pane {
    fn new(material: Option<Material>) -> Self {
        Pane { size: (640, 400), margin: 40, dark: true, refraction: 1.0, view: 0.0, frame: &BT709, material }
    }

    /// The pane over `backdrop`, which reaches `margin` px further on every side.
    fn draw(&self, gpu: &mut Gpu, backdrop: &[[f32; 4]], draws: u32) -> (Vec<[f32; 4]>, f64, f64) {
        let full = ((self.size.0 + 2 * self.margin) as f32, (self.size.1 + 2 * self.margin) as f32);
        let geo = (self.size.0 as f32, self.size.1 as f32);
        let (sx, sy) = (full.0 / geo.0, full.1 / geo.1);
        let m = self.margin as f32;
        let to_geo = [sx, 0.0, 0.0, 0.0, sy, 0.0, -m / geo.0, -m / geo.1, 1.0];
        let off = DecodeUniforms::OFF;
        let values = vec![
            ("geo_size", UniformValue::_2f(geo.0, geo.1)),
            ("corner_radius", UniformValue::_4f(24.0, 24.0, 24.0, 24.0)),
            ("input_to_geo", matrix(to_geo)),
            ("noise", UniformValue::_1f(0.0)),
            ("lens", UniformValue::_4f(0.12, 0.03, 0.12, 0.2)),
            ("lens2", UniformValue::_4f(1.0, 0.0, 0.0, m)),
            ("lens3", UniformValue::_4f(1.0, 0.0, self.view, 0.0)),
            ("lens4", UniformValue::_4f(0.0, 0.0, 0.0, 0.0)),
            ("mat", UniformValue::_4f(self.refraction, 1.0, if self.dark { 1.0 } else { 0.0 }, 1.0)),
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
                    UniformValue::_2f(..) => UniformType::_2f,
                    UniformValue::_4f(..) => UniformType::_4f,
                    _ => UniformType::Matrix3x3,
                };
                UniformName::new(*name, ty)
            })
            .collect();
        let uniforms: Vec<_> = values.into_iter().map(|(name, value)| Uniform::new(name, value)).collect();
        let source = self.material.map_or(SHADER.to_string(), |m| m.shader(SHADER, LENS));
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
        let theme = if self.dark { "dark" } else { "light" };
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

/// The sweep: labradorite's flash travels with the view angle, a little at each step, and its stone stays put.
/// `SWEEP_PICTURES=DIR` writes one whole sweep, 270 pictures, as DIR/NNN.ppm.
#[test]
#[ignore = "requires EGL"]
fn labradorite_flashes_with_the_view_angle() {
    let _guard = common::lock();
    Gpu::on_every_node(|node, gpu| {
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

/// `MATERIAL_TIMES=1`: the GPU time of a whole 4K screen of each material (the worst case there is).
#[test]
#[ignore = "requires EGL"]
fn times_at_4k() {
    if std::env::var("MATERIAL_TIMES").is_err() {
        return;
    }
    let _guard = common::lock();
    let mut gpu = Gpu::new();
    let whole = |material| Pane { size: (3840, 2160), margin: 0, ..Pane::new(material) };
    let wallpaper = whole(None).wallpaper();
    for material in std::iter::once(None).chain(Material::all().map(Some)) {
        let pane = whole(material);
        let (_, _, per_draw) = pane.draw(&mut gpu, &wallpaper, 40);
        println!("4K {:<20} {per_draw:.3} ms", pane.name());
    }
}
