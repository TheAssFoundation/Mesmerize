//! The Mineral Glass materials of the compositor's glass, compiled and drawn on the GPU.
//!
//! Run with `--include-ignored` on a render node or with `HDR_TESTS_SURFACELESS=1` for the software renderer.
//! `MATERIAL_PICTURES=DIR` writes each picture as DIR/<material>-<dark|light>.ppm,
//! `MATERIAL_SOURCES=DIR` the shaders as they are compiled (for `glslangValidator`).

mod common;
#[path = "../../src/backend/render/materials.rs"]
mod materials;
#[path = "../../src/backend/render/pointer_glass.rs"]
mod pointer_glass;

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
    /// The pointer is not the arrow: the thickness of the shape in `Gpu::mask`.
    shape: Option<f32>,
    /// Digits: how many px deep `Gpu::mask` is.
    text: Option<f32>,
    /// Clear glass (LiquidGL) instead of a material, with this refraction and no colour fringe.
    clear: Option<f32>,
    /// How much of the backdrop above the pane is on the display, in px.
    above: f32,
    magnify: f32,
}

fn matrix(m: [f32; 9]) -> UniformValue {
    UniformValue::Matrix3x3 { matrices: vec![m], transpose: false }
}

impl Pane {
    fn new(material: Option<Material>) -> Self {
        Pane { size: (640, 400), margin: 40, dark: true, refraction: 1.0, view: 0.0, frame: &BT709, material, baked: true, pointer: false, shape: None, text: None, clear: None, above: 1.0e4, magnify: 2.0 }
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
            _ if self.text.is_some() => 1.5,
            _ if !self.pointer => 1.0,
            "labradorite" => 9.0,
            _ => 4.0,
        };
        let radius = if self.pointer || self.text.is_some() { 0.0 } else { 24.0 };
        let values = vec![
            ("geo_size", UniformValue::_2f(geo.0, geo.1)),
            ("corner_radius", UniformValue::_4f(radius, radius, radius, radius)),
            ("input_to_geo", matrix(to_geo)),
            ("noise", UniformValue::_1f(0.0)),
            ("lens", UniformValue::_4f(self.clear.unwrap_or(0.12 * self.refraction), 0.03, 0.12, if self.clear.is_some() { 0.0 } else { 0.2 })),
            ("lens2", UniformValue::_4f(self.magnify, 0.0, 0.0, m)),
            ("lens3", UniformValue::_4f(1.0, if let Some(d) = self.text { 10.0 + d } else if let Some(t) = self.shape { 2.0 + t } else if self.pointer { 1.0 } else { 0.0 }, self.view, grain)),
            ("lens4", if self.text.is_some() { UniformValue::_4f(0.18, 0.18, 0.18, 0.18) } else { UniformValue::_4f(0.0, 0.0, 0.0, 0.0) }),
            ("glass_shadow", UniformValue::_1f(0.55)),
            ("lens5", UniformValue::_4f(-1.0e5, -0.5 * geo.1 - self.above, 1.0e5, 1.0e5)),
            ("mat", UniformValue::_4f(self.refraction, 1.0, if self.dark { 1.0 } else { 0.0 }, grain)),
            ("mat_noise", UniformValue::_1i(1)),
            ("mat_bake0", UniformValue::_1i(2)),
            ("mat_bake1", UniformValue::_1i(3)),
            ("mat_bake2", UniformValue::_1i(4)),
            ("mat_bake_size", UniformValue::_2f(geo.0, geo.1)),
            ("mat_layer", UniformValue::_1f(0.0)),
            ("glass_mask", UniformValue::_1i(5)),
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
        let source = match self.material {
            Some(material) => material.shader(SHADER, LENS, pattern),
            None if self.clear.is_some() => materials::lens_shader(SHADER, LENS),
            None => SHADER.to_string(),
        };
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

/// Clear glass enlarges what is behind it inside the pane's own outline, not inside a circle, and never looks past
/// the copy. The backdrop holds its own position, so a picture tells where each pixel looks.
#[test]
#[ignore = "requires EGL"]
fn clear_glass_follows_the_outline_of_the_pane() {
    let _guard = common::lock();
    let count = Gpu::on_every_node(|node, gpu| {
        for size in [(1200, 300), (640, 400), (300, 900), (500, 500), (2400, 56)] {
            let (w, h, m) = (size.0 + 80, size.1 + 80, 40);
            let place: Vec<[f32; 4]> = (0..h)
                .flat_map(|y| (0..w).map(move |x| [(x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32, 0.0, 1.0]))
                .collect();
            // how far from the pane's centre the pixel at (x, y), counted from there too, looks
            let look = |picture: &[[f32; 4]], x: i32, y: i32| {
                let c = picture[((y + h / 2) * w + x + w / 2) as usize];
                assert!((c[3] - 1.0).abs() < 0.001, "{size:?}: a hole at {x}, {y}");
                (c[0] * w as f32 - w as f32 / 2.0, c[1] * h as f32 - h as f32 / 2.0)
            };
            let pane = Pane { size, clear: Some(0.0), ..Pane::new(None) };
            let picture = pane.draw(gpu, &place, 1).0;
            let short = size.0.min(size.1);
            // enlarged twice in the middle; the shift levels off along a long side
            let near = |v: i32| v as f32 - 0.5 * v as f32 / (1.0 + (v as f32 / short as f32).powi(2)).sqrt();
            let off = 1.0 + w.max(h) as f32 / 255.0;
            for (x, y) in [(5, 5), (size.0 / 2 - short * 3 / 10, 0), (0, size.1 / 2 - short * 3 / 10)] {
                let (sx, sy) = look(&picture, x, y);
                assert!((sx - near(x)).abs() < off && (sy - near(y)).abs() < off, "{size:?}: {x}, {y} looks at {sx}, {sy}");
            }
            // the same depth below any edge moves the same share of the way
            for depth in [short / 50, short / 10, short / 6].into_iter().filter(|_| short > 100) {
                let share = |x: i32, y: i32| {
                    let (sx, sy) = look(&picture, x, y);
                    let (fx, fy) = (2.0 * (x as f32 - near(x)), 2.0 * (y as f32 - near(y)));
                    ((x as f32 - sx) * fx + (y as f32 - sy) * fy) / (fx * fx + fy * fy)
                };
                let at = [
                    share(size.0 / 2 - depth, 0),
                    share(-size.0 / 2 + depth, size.1 / 8),
                    share(0, size.1 / 2 - depth),
                    share(size.0 / 8, -size.1 / 2 + depth),
                ];
                println!("{node} {size:?} {depth} px deep: {at:.3?}");
                assert!(at.iter().all(|share| (share - at[0]).abs() < 0.03), "{size:?} at {depth}: {at:?}");
            }
            // nothing is squeezed into the rim: a step of one pixel never looks further than four
            for y in [0, short / 16, -short / 16] {
                let row: Vec<f32> = (0..size.0 / 2 - 2).map(|x| look(&picture, x, y).0).collect();
                let most = row.windows(9).map(|p| (p[8] - p[0]).abs() / 8.0).fold(0.0, f32::max);
                println!("{node} {size:?} row {y}: at most {most:.1} px per px");
                assert!(most < 4.0, "{size:?}, row {y}: {most}");
            }
            // the strongest refraction: outward at the rim, still inside the copy, and no smear: a pixel further in
            // looks further in (the picture's 8 bits tell places apart by 1 to 5 px)
            let picture = Pane { size, clear: Some(0.3), ..Pane::new(None) }.draw(gpu, &place, 1).0;
            let rim: Vec<f32> = (1..7).map(|d| look(&picture, 0, size.1 / 2 - d).1 - (size.1 / 2 - d) as f32).collect();
            println!("{node} {size:?} at the rim, px outward: {rim:.1?}");
            assert!(rim[0] > 5.0 && rim[0] < m as f32 && rim[5] - rim[0] < 2.5, "{size:?}: {rim:?}");
        }
        // no crease where the outline turns the corner: walking across the diagonal, the place looked at moves evenly
        let (w, h, m) = (720, 480, 40);
        let place: Vec<[f32; 4]> =
            (0..h).flat_map(|y| (0..w).map(move |x| [x as f32 / w as f32, y as f32 / h as f32, 0.0, 1.0])).collect();
        let picture = Pane { clear: Some(0.3), ..Pane::new(None) }.draw(gpu, &place, 1).0;
        for depth in [30, 45] {
            let walk: Vec<f32> = (-12..=12)
                .map(|i| picture[((m + depth + i) * w + m + depth - i) as usize])
                .map(|c| c[0] * w as f32 - c[1] * h as f32)
                .collect();
            let steps: Vec<f32> = walk.windows(5).map(|p| (p[4] - p[0]) / 4.0).collect();
            println!("{node} {depth} px from the corner: {steps:.1?}");
            let usual = steps[4..17].iter().sum::<f32>().abs() / 13.0;
            assert!(steps[7..14].iter().all(|step| step.abs() > 0.5 * usual), "{depth} px from the corner: {steps:.1?}");
        }
        // beyond the edge of the display there is nothing, or only its last row again (green here): none of it shows
        for above in [0, 16] {
            let pane = Pane { clear: Some(0.3), above: above as f32, ..Pane::new(None) };
            let (w, h) = (pane.size.0 + 2 * pane.margin, pane.size.1 + 2 * pane.margin);
            let cut: Vec<[f32; 4]> = (0..h)
                .flat_map(|y| (0..w).map(move |_| if y < 40 - above { [0.0, 1.0, 0.0, 1.0] } else { [0.6, 0.0, 0.6, 1.0] }))
                .collect();
            let picture = pane.draw(gpu, &cut, 1).0;
            for (y, x) in (41..100).flat_map(|y| [(y, 60), (y, w / 2), (y, w - 60)]) {
                let c = picture[(y * w + x) as usize];
                // the corners are cut round
                assert!(c[1] < 0.02 && (c[3] < 0.999 || (c[0] - 0.6).abs() < 0.02), "{above} px, {x}, {y}: {c:?}");
            }
        }
    });
    assert!(count > 0);
}

/// The outline of the arrow, as from its picture.
fn arrow() -> pointer_glass::Mask {
    let corners = [(0.02, 0.03), (0.76, 0.37), (0.81, 0.60), (0.66, 0.96), (0.30, 0.97), (0.09, 0.84)].map(|(x, y)| (48.0 * x, 48.0 * y));
    let inside = |x: f32, y: f32| (0..6).all(|i| {
        let ((ax, ay), (bx, by)) = (corners[i], corners[(i + 1) % 6]);
        (bx - ax) * (y - ay) - (by - ay) * (x - ax) >= 0.0
    });
    let picture: Vec<u8> = (0..48 * 48)
        .flat_map(|i| if inside((i % 48) as f32 + 0.5, (i / 48) as f32 + 0.5) { [255; 4] } else { [0; 4] })
        .collect();
    pointer_glass::mask(&picture, 48)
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
            gpu.mask = Some((arrow().rgba, (48, 48)));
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

/// The clock's digits are the chosen glass, stand out from what is behind them and have a shadow only close by.
/// `CLOCK_MAP=FILE` takes them from the clock (`CLOCK_MAP` in mesmer-login's tests), otherwise two bars and a ring stand
/// in. `CLOCK_PICTURES=DIR` writes them.
#[test]
#[ignore = "requires EGL"]
fn the_clock_is_made_of_every_material() {
    let _guard = common::lock();
    let (w, h, deep, mask) = match std::env::var("CLOCK_MAP") {
        Ok(file) => {
            let data = std::fs::read(file).unwrap();
            let size = [0, 4].map(|at| u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as i32);
            let rgba = data[8..].chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            (size[0], size[1], size[1] as f32 * 0.125 * 0.20 / 0.19, rgba)
        }
        Err(_) => {
            let (w, h, deep) = (600, 200, 26.0f32);
            let ring = |x: f32, y: f32| ((x - 300.0).hypot(y - 100.0) - 60.0).abs() - 18.0;
            let far = |x: f32, y: f32| ((x - 100.0).abs() - 18.0).min((x - 480.0).abs() - 18.0).max((y - 100.0).abs() - 70.0).min(ring(x, y));
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let rgba: Vec<u8> = (0..w * h)
                .map(|i| ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5))
                .flat_map(|(x, y)| {
                    let n = [far(x + 0.5, y) - far(x - 0.5, y), far(x, y + 0.5) - far(x, y - 0.5)].map(|v| byte(0.5 + 0.5 * v));
                    [byte(far(x, y).abs() / deep), n[0], n[1], byte(0.5 - far(x, y))]
                })
                .collect();
            (w, h, deep, rgba)
        }
    };
    let count = Gpu::on_every_node(|_, gpu| {
        for key in std::iter::once(None).chain(Material::all().map(|m| Some(m.key()))) {
            for flat in [None, Some(0.03), Some(0.97)] {
                gpu.table = table();
                gpu.mask = Some((mask.clone(), (w, h)));
                let pane = Pane {
                    size: (w, h),
                    margin: 50,
                    text: Some(deep),
                    baked: false,
                    magnify: 1.33,
                    clear: key.is_none().then_some(0.0),
                    ..Pane::new(key.and_then(Material::from_key))
                };
                let behind = flat.map_or_else(|| pane.wallpaper(), |g: f32| vec![[g, g, g, 1.0]; ((w + 100) * (h + 100)) as usize]);
                let picture = pane.draw(gpu, &behind, 1).0;
                let (mut stands, mut body) = (0, 0);
                for (i, (p, b)) in picture.iter().zip(&behind).enumerate() {
                    assert!(p.iter().all(|c| c.is_finite()), "{key:?}");
                    let (x, y) = (i as i32 % (w + 100) - 50, i as i32 / (w + 100) - 50);
                    let inside = (0..w).contains(&x) && (0..h).contains(&y);
                    let m = if inside { &mask[((y * w + x) * 4) as usize..][..4] } else { &[255, 128, 128, 0] };
                    if m[3] == 255 {
                        assert!(p[3] > 0.99, "{key:?}: a hole at {x}, {y}: {}", p[3]);
                        let apart = luminance([0, 1, 2, 3].map(|i| p[i])).powf(1.0 / 2.2) - luminance(*b).powf(1.0 / 2.2);
                        (body, stands) = (body + 1, stands + usize::from(apart.abs() > 0.12));
                    } else if !inside {
                        assert_eq!(*p, [0.0; 4], "{key:?} at {x}, {y}");
                    } else if m[3] == 0 {
                        assert!(p[..3].iter().all(|c| *c < 0.004) && p[3] < 0.56, "{key:?}: not a shadow at {x}, {y}: {p:?}");
                    }
                }
                let part = stands as f32 / body as f32;
                if let Some(flat) = flat {
                    println!("{key:?} on {flat}: {:.0} % of the digits stand out", 100.0 * part);
                    assert!(part > 0.10, "{key:?} on {flat}: {part}");
                }
                if let Ok(dir) = std::env::var("CLOCK_PICTURES") {
                    let mut out = format!("P6\n{} {}\n255\n", w + 100, h + 100).into_bytes();
                    for (p, b) in picture.iter().zip(&behind) {
                        out.extend((0..3).map(|i| ((p[i] + b[i] * (1.0 - p[3])).clamp(0.0, 1.0) * 255.0).round() as u8));
                    }
                    let on = flat.map_or("wallpaper", |g| if g > 0.5 { "bright" } else { "dark" });
                    std::fs::write(format!("{dir}/{}-{on}.ppm", key.unwrap_or("liquid")), out).unwrap();
                }
            }
        }
    });
    assert!(count > 0);
}

/// The pictures of the X cursor file `data` whose nominal size is `size`: width, hot spot and B, G, R, A bytes.
fn cursor_pictures(data: &[u8], size: u32) -> Vec<(usize, Vec<u8>)> {
    let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    (0..word(12) as usize)
        .map(|n| 16 + 12 * n)
        .filter(|at| word(*at) == 0xfffd_0002 && word(at + 4) == size)
        .map(|at| word(at + 8) as usize)
        .map(|at| (word(at + 16) as usize, data[at + 36..][..4 * (word(at + 16) * word(at + 20)) as usize].to_vec()))
        .collect()
}

/// Every pointer shape has a body of the chosen glass inside its outline, nothing of it outside, and none of the
/// theme's own colour. `CURSOR_THEME=DIR` takes the shapes from the files in DIR (a theme's `cursors` folder),
/// otherwise a ring and a thin bar stand in. `SHAPE_PICTURES=DIR` writes one sheet per material.
#[test]
#[ignore = "requires EGL"]
fn every_pointer_shape_is_glass() {
    let _guard = common::lock();
    let size = 48;
    let mut shapes = Vec::new();
    if let Ok(dir) = std::env::var("CURSOR_THEME") {
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.file_type().unwrap().is_file()).collect();
        files.sort_by_key(|file| file.file_name());
        for file in files {
            let pictures = cursor_pictures(&std::fs::read(file.path()).unwrap(), size as u32);
            shapes.extend(pictures.into_iter().step_by(24).map(|(_, p)| (file.file_name().into_string().unwrap(), p)));
        }
    } else {
        let draw = |inside: &dyn Fn(f32, f32) -> bool| -> Vec<u8> {
            let at = |i: usize| ((i % 48) as f32 - 23.5, (i / 48) as f32 - 23.5);
            (0..48 * 48).flat_map(|i| if inside(at(i).0, at(i).1) { [90, 110, 190, 255] } else { [0; 4] }).collect()
        };
        shapes.push(("ring".to_string(), draw(&|x, y| (10.0..20.0).contains(&x.hypot(y)))));
        shapes.push(("bar".to_string(), draw(&|x, y| x.abs() < 3.0 && y.abs() < 20.0)));
    }
    let columns = 12;
    let count = Gpu::on_every_node(|_, gpu| {
        let mut gone = 0;
        let glasses = [None, Some("moldavite"), Some("labradorite"), Some("jade"), Some("obsidian"), Some("ruby"), Some("patina"), Some("milky-opal")];
        for key in glasses {
            gpu.table = table();
            let mut sheets: [Vec<Vec<[f32; 3]>>; 3] = Default::default();
            let mut least = [1f32; 2];
            for (name, picture) in &shapes {
                let mask = pointer_glass::mask(picture, size);
                let pane = Pane {
                    size: (size as i32, size as i32),
                    margin: 20,
                    pointer: true,
                    shape: Some(mask.thickness),
                    baked: false,
                    clear: key.is_none().then_some(0.12),
                    ..Pane::new(key.and_then(Material::from_key))
                };
                let mut relief = picture.clone();
                pointer_glass::without_outline(&mut relief, &mask);
                pointer_glass::relief(&mut relief, if key.is_some() { 0.08 } else { 0.34 });
                for flat in [None, Some(0.2), Some(0.95)] {
                gpu.mask = Some((mask.rgba.clone(), (size as i32, size as i32)));
                let wallpaper = flat.map_or_else(|| pane.wallpaper(), |g: f32| vec![[g, g, g, 1.0]; 88 * 88]);
                let body = pane.draw(gpu, &wallpaper, 1).0;
                let (mut changed, mut clear_of) = ((0, 0), (0, 0));
                let mut tile = Vec::new();
                for (i, (glass, behind)) in body.iter().zip(&wallpaper).enumerate() {
                    let (x, y) = ((i % 88) as i32 - 20, (i / 88) as i32 - 20);
                    let inside = (0..48).contains(&x) && (0..48).contains(&y);
                    let at = if inside { (y * 48 + x) as usize * 4 } else { 0 };
                    let alpha = if inside { picture[at + 3] } else { 0 };
                    assert!(glass.iter().all(|c| c.is_finite()), "{name}");
                    assert!(glass[3] <= f32::from(alpha) / 255.0 + 0.01, "{name}, {key:?}: glass outside the shape at {x}, {y}");
                    if alpha == 255 {
                        assert!(glass[3] > 0.99, "{name}, {key:?}: a hole at {x}, {y}: {}", glass[3]);
                        let far = (0..3).map(|i| (glass[i] - behind[i]).abs()).fold(0.0, f32::max);
                        changed = (changed.0 + 1, changed.1 + usize::from(far > 0.02));
                    }
                    let top = if inside { [2, 1, 0, 3].map(|c| f32::from(relief[at + c]) / 255.0) } else { [0.0; 4] };
                    let seen = [0, 1, 2].map(|i| {
                        let under = glass[i] + behind[i] * (1.0 - glass[3]);
                        top[i] + under * (1.0 - top[3])
                    });
                    if alpha > 100 {
                        let lum = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                        let apart = (lum(seen) - lum([behind[0], behind[1], behind[2]])).abs();
                        clear_of = (clear_of.0 + 1, clear_of.1 + usize::from(apart > 0.3));
                    }
                    tile.push(seen);
                }
                if let Some(flat) = flat {
                    // the outline alone makes the shape readable, whatever the stone
                    let part = clear_of.1 as f32 / clear_of.0 as f32;
                    least[usize::from(flat > 0.5)] = least[usize::from(flat > 0.5)].min(part);
                    assert!(part > 0.12, "{name}, {key:?}: lost on {flat}, {part:.2} of it stands out");
                }
                if key.is_some() && flat.is_none() {
                    assert!(changed.1 * 2 > changed.0, "{name}, {key:?}: looks like the wallpaper, {changed:?}");
                }
                gone += 1;
                sheets[flat.map_or(0, |g| 1 + usize::from(g > 0.5))].push(tile);
                }
            }
            println!("{key:?}: at least {:.0} % of a shape stands out on dark, {:.0} % on light", 100.0 * least[0], 100.0 * least[1]);
            if let Ok(dir) = std::env::var("SHAPE_PICTURES") {
                for (sheet, on) in sheets.iter().zip(["wallpaper", "dark", "light"]) {
                let rows = sheet.len().div_ceil(columns);
                let mut out = format!("P6\n{} {}\n255\n", 88 * columns, 88 * rows).into_bytes();
                for (y, x) in (0..88 * rows).flat_map(|y| (0..88 * columns).map(move |x| (y, x))) {
                    let pixel = sheet.get(y / 88 * columns + x / 88).map_or([0.0; 3], |tile| tile[y % 88 * 88 + x % 88]);
                    out.extend(pixel.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
                }
                std::fs::write(format!("{dir}/{}-{on}.ppm", key.unwrap_or("clear")), out).unwrap();
                }
            }
        }
        assert_eq!(gone, 3 * glasses.len() * shapes.len());
    });
    assert!(count > 0);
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
            gpu.mask = Some((arrow().rgba, (48, 48)));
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

/// A blurred grid of 40 px: shows every bend.
fn grid(w: i32, h: i32) -> Vec<[f32; 4]> {
    let line = |v: i32| (1.0 - (((v % 40) as f32 - 20.0).abs() - 2.0).max(0.0) / 5.0).max(0.0);
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y, line(x).max(line(y)))))
        .map(|(x, _, l)| [0.10 + 0.25 * x as f32 / w as f32 + 0.7 * l, 0.22 + 0.65 * l, 0.45 + 0.3 * l, 1.0])
        .collect()
}

/// The Refraction and Magnify settings show on a window and on a panel, each at any value of the other. The two pull
/// opposite ways: with magnify at 2, refraction could once be turned all the way without a visible change at the rim.
/// `REFRACTION_PICTURES=DIR` writes the panes.
#[test]
#[ignore = "requires EGL"]
fn refraction_and_magnify_each_show() {
    let _guard = common::lock();
    Gpu::on_every_node(|_, gpu| {
        for (key, size) in [None, Some("alexandrite"), Some("moldavite")].into_iter().flat_map(|key| [(key, (900, 600)), (key, (900, 48))]) {
            let backdrop = grid(size.0 + 100, size.1 + 100);
            let mut at = |refraction: f32, magnify: f32| {
                gpu.table = table();
                let material = key.and_then(Material::from_key);
                let clear = key.is_none().then_some(refraction);
                let pane = Pane { size, margin: 50, refraction: refraction / 0.12, clear, magnify, ..Pane::new(material) };
                let picture = pane.draw(gpu, &backdrop, 1).0;
                if let Ok(dir) = std::env::var("REFRACTION_PICTURES") {
                    let mut out = format!("P6\n{} {}\n255\n", size.0 + 100, size.1 + 100).into_bytes();
                    let seen = picture.iter().zip(&backdrop).flat_map(|(p, b)| [0, 1, 2].map(|i| p[i] + b[i] * (1.0 - p[3])));
                    out.extend(seen.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
                    std::fs::write(format!("{dir}/{}-{}-{refraction}-{magnify}.ppm", key.unwrap_or("clear"), size.1), out).unwrap();
                }
                picture
            };
            let mut rim_change = |a: (f32, f32), b: (f32, f32)| {
                let (a, b) = (at(a.0, a.1), at(b.0, b.1));
                let band = (0.12 * size.1 as f32) as i32;
                let (mut n, mut changed) = (0, 0);
                for (i, (a, b)) in a.iter().zip(&b).enumerate() {
                    let (x, y) = (i as i32 % (size.0 + 100) - 50, i as i32 / (size.0 + 100) - 50);
                    let depth = x.min(y).min(size.0 - 1 - x).min(size.1 - 1 - y);
                    if (0..=band).contains(&depth) {
                        n += 1;
                        changed += i32::from((0..3).any(|i| (a[i] - b[i]).abs() > 0.05));
                    }
                }
                changed as f32 / n as f32
            };
            for magnify in [1.0, 1.5, 2.0] {
                let part = rim_change((0.0, magnify), (0.3, magnify));
                println!("{key:?} {size:?} magnify {magnify}: refraction 0 to 0.3 changes {:.0} % of the rim", 100.0 * part);
                assert!(part > if magnify > 1.2 { 0.5 } else { 0.35 }, "{key:?} {size:?}, magnify {magnify}: refraction does nothing, {part}");
            }
            let pane = |a: Vec<[f32; 4]>, b: Vec<[f32; 4]>| a.iter().zip(&b).filter(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > 0.05)).count();
            let part = pane(at(0.12, 1.0), at(0.12, 2.0)) as f32 / (size.0 * size.1) as f32;
            println!("{key:?} {size:?}: magnify 1 to 2 changes {:.0} % of the pane", 100.0 * part);
            assert!(part > 0.15, "{key:?} {size:?}: magnify does nothing, {part}");
        }
    });
}
