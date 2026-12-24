//! Auto HDR through the compositor's two shaders, as a picture: a test pattern is drawn with the surface
//! shader (`clipped_surface.frag`) into a half-float frame and that frame with the output shader
//! (`offscreen.frag`) as PQ in BT.2020, which is what the display is sent. The result is written out as
//! raw floats for `packaging/ci/auto-hdr-patterns.py`, which checks it and makes the pictures.
//!
//! `AUTO_HDR_PIPELINE_DIR` names a folder with `pattern.rgba` (8-bit RGBA, SDR), `hdr10.rgba16`
//! (16-bit little-endian RGBA, PQ code values in BT.2020: native HDR content), `size` ("W H") and
//! `cases` (lines of `name sdr peak ref target intensity wideness`). Without it the test does nothing.

mod common;

use common::{Gpu, Uniform, UniformName, UniformType, UniformValue};
use cosmic_comp_color::expand::{ExpandUniforms, Expansion};
use cosmic_comp_color::pipeline::SurfaceDecode;
use cosmic_comp_color::primaries::{BT709, BT2020, rgb_to_rgb};
use cosmic_comp_color::shader::DecodeUniforms;
use std::path::Path;

const SURFACE: &str = include_str!("../../src/backend/render/shaders/clipped_surface.frag");
const OUTPUT: &str = include_str!("../../src/backend/render/shaders/offscreen.frag");

fn mat(m: [f32; 9]) -> UniformValue {
    UniformValue::Matrix3x3 { matrices: vec![m], transpose: false }
}

fn lists(values: Vec<(&'static str, UniformValue)>) -> (Vec<UniformName<'static>>, Vec<Uniform<'static>>) {
    let names = values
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
    (names, values.into_iter().map(|(name, value)| Uniform::new(name, value)).collect())
}

fn surface(d: &DecodeUniforms, e: &ExpandUniforms, size: (i32, i32)) -> (Vec<UniformName<'static>>, Vec<Uniform<'static>>) {
    let [e0, e1, e2, e3] = e.expand;
    lists(vec![
        ("geo_size", UniformValue::_2f(size.0 as f32, size.1 as f32)),
        ("corner_radius", UniformValue::_4f(0.0, 0.0, 0.0, 0.0)),
        ("input_to_geo", mat([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 1.0])),
        ("noise", UniformValue::_1f(0.0)),
        ("color_tf", UniformValue::_1f(d.tf)),
        ("color_gamma", UniformValue::_1f(d.gamma)),
        ("color_scale", UniformValue::_1f(d.scale)),
        ("color_matrix", mat(d.matrix)),
        ("color_dst_sdr", UniformValue::_1f(d.dst_sdr)),
        ("color_src_peak", UniformValue::_1f(d.src_peak)),
        ("color_dst_peak", UniformValue::_1f(d.dst_peak)),
        ("color_black", UniformValue::_1f(d.black)),
        ("color_expand", UniformValue::_4f(e0, e1, e2, e3)),
        ("color_expand_ref", UniformValue::_1f(e.reference)),
    ])
}

fn output(sdr: f64, peak: f64, gamut: [f32; 9]) -> (Vec<UniformName<'static>>, Vec<Uniform<'static>>) {
    lists(vec![
        ("invert", UniformValue::_1f(0.0)),
        ("color_mode", UniformValue::_1f(0.0)),
        ("hdr_mode", UniformValue::_1f(1.0)),
        ("sdr_nits", UniformValue::_1f(sdr as f32)),
        ("peak_nits", UniformValue::_1f(peak as f32)),
        ("hlg_gamma", UniformValue::_1f(1.2)),
        ("gamut_matrix", mat(gamut)),
    ])
}

fn write(path: &Path, picture: &[[f32; 4]]) {
    let bytes: Vec<u8> = picture.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(path, bytes).expect("write result");
}

#[test]
#[ignore = "makes the pictures for packaging/ci/auto-hdr-patterns.py"]
fn pattern_through_the_pipeline() {
    let Ok(dir) = std::env::var("AUTO_HDR_PIPELINE_DIR") else {
        eprintln!("pattern_through_the_pipeline: AUTO_HDR_PIPELINE_DIR is not set, nothing to do");
        return;
    };
    let dir = Path::new(&dir);
    let _guard = common::lock();
    let mut gpu = Gpu::new();
    let size_text = std::fs::read_to_string(dir.join("size")).expect("size");
    let mut numbers = size_text.split_whitespace().map(|n| n.parse::<i32>().unwrap());
    let size = (numbers.next().unwrap(), numbers.next().unwrap());
    let sdr: Vec<[f32; 4]> = std::fs::read(dir.join("pattern.rgba"))
        .expect("pattern.rgba")
        .chunks_exact(4)
        .map(|p| [0, 1, 2, 3].map(|c| f32::from(p[c]) / 255.0))
        .collect();
    let hdr10: Vec<[f32; 4]> = std::fs::read(dir.join("hdr10.rgba16"))
        .expect("hdr10.rgba16")
        .chunks_exact(8)
        .map(|p| [0, 1, 2, 3].map(|c| f32::from(u16::from_le_bytes([p[2 * c], p[2 * c + 1]])) / 65535.0))
        .collect();
    assert_eq!(sdr.len(), (size.0 * size.1) as usize);
    assert_eq!(hdr10.len(), sdr.len());

    for line in std::fs::read_to_string(dir.join("cases")).expect("cases").lines() {
        let mut fields = line.split_whitespace();
        let Some(name) = fields.next().filter(|name| !name.starts_with('#')) else { continue };
        let v: Vec<f64> = fields.map(|f| f.parse().unwrap()).collect();
        let (sdr_nits, peak, ref_nits, target, intensity, wideness) = (v[0], v[1], v[2], v[3], v[4], v[5]);
        let primaries = BT709.interpolate(&BT2020, wideness / 100.0);
        let gamut = rgb_to_rgb(&primaries, &BT2020).to_cols_f32();
        let (out_names, out_values) = output(sdr_nits, peak, gamut);
        let mut draw = |label: &str, input: &[[f32; 4]], d: &DecodeUniforms, e: &ExpandUniforms| {
            let (names, values) = surface(d, e, size);
            let (frame, _, _) = gpu.draw_picture(SURFACE, &names, &values, input, size, 1).expect("surface shader");
            write(&dir.join(format!("{name}.{label}.frame.f32")), &frame);
            let (pq, _, _) = gpu.draw_picture(OUTPUT, &out_names, &out_values, &frame, size, 1).expect("output shader");
            write(&dir.join(format!("{name}.{label}.pq.f32")), &pq);
        };
        // SDR shown on the HDR output as it is without Auto HDR: no colour stage at all
        draw("plain", &sdr, &DecodeUniforms::OFF, &ExpandUniforms::OFF);
        // Auto HDR
        let expansion = Expansion { ref_nits, peak_nits: target, intensity }.on_output(peak).expect("room to expand");
        let srgb = DecodeUniforms::new(&SurfaceDecode::SRGB, sdr_nits, peak, &primaries);
        draw("auto", &sdr, &srgb, &ExpandUniforms::new(&expansion, sdr_nits));
        // native HDR10 content, which is never given the expansion
        let hdr = DecodeUniforms::new(&SurfaceDecode::HDR10, sdr_nits, peak, &primaries);
        draw("native", &hdr10, &hdr, &ExpandUniforms::OFF);
        eprintln!("{name}: SDR white {sdr_nits}, peak {peak}, reference {ref_nits}, target {target}, intensity {intensity}, wide gamut {wideness} %");
    }
}
