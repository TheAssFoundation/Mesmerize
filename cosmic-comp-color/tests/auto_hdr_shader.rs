//! Auto HDR: the expansion stage of `clipped_surface.frag` against the reference
//! `cosmic_comp_color::pipeline::decode_surface_expanded`, what it must leave
//! alone, and what it costs on the GPU.
//!
//! These tests require EGL. Run with `--include-ignored` on a render node
//! or with `HDR_TESTS_SURFACELESS=1` for the software renderer.

mod common;

use common::{Gpu, Uniform, UniformName, UniformType, UniformValue};
use cosmic_comp_color::expand::{ExpandUniforms, Expansion};
use cosmic_comp_color::pipeline::{
    SurfaceDecode, decode_surface, decode_surface_expanded, encode_pq_output,
};
use cosmic_comp_color::primaries::{BT709, BT2020};
use cosmic_comp_color::shader::DecodeUniforms;
use cosmic_comp_color::tf::pq_eotf;
use half::f16;

const SHADER: &str = include_str!("../../src/backend/render/shaders/clipped_surface.frag");

/// (the output's SDR white, its peak, reference white of the content, target peak, intensity)
const CASES: [(f64, f64, f64, f64, f64); 7] = [
    // the reference machine: SDR white at 500, 1000 cd/m² panel
    (500.0, 1000.0, 500.0, 1000.0, 1.0),
    (500.0, 1000.0, 500.0, 1000.0, 0.75),
    // a game shown darker than the desktop, with four times the headroom
    (500.0, 1000.0, 250.0, 1000.0, 1.0),
    (200.0, 1000.0, 200.0, 1000.0, 0.75),
    // BT.2446's own case
    (100.0, 1000.0, 100.0, 1000.0, 1.0),
    (203.0, 400.0, 203.0, 400.0, 0.5),
    // a target below the panel's peak
    (200.0, 1500.0, 200.0, 800.0, 1.0),
];

fn q(x: f32) -> f32 {
    f16::from_f32(x).to_f32()
}

fn uniform_lists(
    d: &DecodeUniforms,
    e: &ExpandUniforms,
    size: (usize, usize),
) -> (Vec<UniformName<'static>>, Vec<Uniform<'static>>) {
    let mat = |m: [f32; 9]| UniformValue::Matrix3x3 { matrices: vec![m], transpose: false };
    // every texel lands on the centre of the geometry: nothing is clipped
    let unclipped = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 1.0];
    let [e0, e1, e2, e3] = e.expand;
    let values = vec![
        ("geo_size", UniformValue::_2f(size.0 as f32, size.1 as f32)),
        ("corner_radius", UniformValue::_4f(0.0, 0.0, 0.0, 0.0)),
        ("input_to_geo", mat(unclipped)),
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
    ];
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

fn expansion(case: (f64, f64, f64, f64, f64)) -> Expansion {
    let (_, peak, ref_nits, target, intensity) = case;
    Expansion { ref_nits, peak_nits: target, intensity }.on_output(peak).expect("room to expand")
}

fn run(gpu: &mut Gpu, case: (f64, f64, f64, f64, f64), content: &SurfaceDecode, input: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let d = DecodeUniforms::new(content, case.0, case.1, &BT709);
    let e = ExpandUniforms::new(&expansion(case), case.0);
    let (names, values) = uniform_lists(&d, &e, (input.len(), 1));
    gpu.run_texture_shader_with(SHADER, &names, &values, input)
}

/// SDR test colours: a cube of levels, a fine grey ramp, and the colours named in the brief
/// (skin tones, saturated primaries, near black, reference white).
fn colours() -> Vec<[f32; 3]> {
    let levels = [0.0, 0.02, 0.05, 0.1, 0.2, 0.35, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1.0];
    let mut v = Vec::new();
    for r in levels {
        for g in levels {
            for b in levels {
                v.push([r, g, b]);
            }
        }
    }
    v.extend((0..=1024).map(|i| [i as f32 / 1024.0; 3]));
    // light, medium and dark skin (sRGB), sky, foliage, fire
    v.extend([
        [0.94, 0.78, 0.67],
        [0.78, 0.57, 0.44],
        [0.45, 0.31, 0.24],
        [0.53, 0.72, 0.93],
        [0.25, 0.42, 0.16],
        [1.0, 0.63, 0.16],
    ]);
    v
}

#[test]
#[ignore = "requires EGL, see docs/DEVELOPMENT.md"]
fn expansion_matches_the_reference() {
    let _guard = common::lock();
    let tested = Gpu::on_every_node(|node, gpu| {
        let input: Vec<[f32; 4]> = colours().iter().map(|c| [c[0], c[1], c[2], 1.0]).collect();
        let mut worst = (0.0f64, String::new());
        let mut failures = Vec::new();
        for case in CASES {
            let out = run(gpu, case, &SurfaceDecode::SRGB, &input);
            let e = expansion(case);
            for (t, o) in input.iter().zip(&out) {
                let eq = [q(t[0]) as f64, q(t[1]) as f64, q(t[2]) as f64];
                let want = decode_surface_expanded(eq, &SurfaceDecode::SRGB, Some(&e), case.0, case.1, &BT709);
                for c in 0..3 {
                    let diff = (o[c] as f64 - want[c]).abs();
                    if diff > worst.0 {
                        worst = (diff, format!("{case:?} input {t:?} channel {c}: shader {} reference {}", o[c], want[c]));
                    }
                    // the frame is half float: 0.002 of SDR white, and 0.2 % above it
                    if !(diff <= 0.002 + 0.002 * want[c].abs()) {
                        failures.push(format!("{case:?} {t:?}[{c}]: shader {} reference {}", o[c], want[c]));
                    }
                }
                assert_eq!(o[3], 1.0, "alpha changed");
            }
        }
        eprintln!("{node}: expansion, {} texels x {} cases, worst abs diff {:e} ({})", input.len(), CASES.len(), worst.0, worst.1);
        assert!(failures.is_empty(), "{node}: {} out of tolerance, first:\n{}", failures.len(), failures[..failures.len().min(10)].join("\n"));
    });
    assert!(tested > 0);
}

/// Black, shadows and everything up to a signal level of one half (middle grey included) come out as
/// without Auto HDR: the same numbers the plain SDR path gives.
#[test]
#[ignore = "requires EGL, see docs/DEVELOPMENT.md"]
fn black_shadows_and_midtones_are_the_sdr_picture() {
    let _guard = common::lock();
    Gpu::on_every_node(|node, gpu| {
        // gamma 2.2 code values whose level (in the 2.4 domain) is at most one half: up to 0.469
        let input: Vec<[f32; 4]> = (0..=240).map(|i| { let v = i as f32 / 512.0; [v, v * 0.8, v * 0.6, 1.0] }).collect();
        for case in CASES {
            let out = run(gpu, case, &SurfaceDecode::SRGB, &input);
            let scale = (case.2 / case.0).powf(1.0 / 2.2);
            for (t, o) in input.iter().zip(&out) {
                for c in 0..3 {
                    let plain = q(t[c]) as f64 * scale;
                    assert!((o[c] as f64 - plain).abs() <= 1.5e-3, "{node} {case:?}: {t:?}[{c}] -> {}, SDR picture {plain}", o[c]);
                }
            }
        }
    });
}

/// White comes out at the target (scaled by intensity), and no channel of any colour above it: nothing
/// for the output shader to clip.
#[test]
#[ignore = "requires EGL, see docs/DEVELOPMENT.md"]
fn white_reaches_the_target_and_nothing_exceeds_it() {
    let _guard = common::lock();
    Gpu::on_every_node(|node, gpu| {
        let input: Vec<[f32; 4]> = colours().iter().map(|c| [c[0], c[1], c[2], 1.0]).collect();
        for case in CASES {
            let e = expansion(case);
            let white_nits = e.apply([1.0; 3])[0];
            let out = run(gpu, case, &SurfaceDecode::SRGB, &input);
            let nits = |o: &[f32; 4]| {
                // what the PQ output shader sends for it, read as light
                encode_pq_output([o[0] as f64, o[1] as f64, o[2] as f64], case.0, case.1, &BT709).map(|c| pq_eotf(c))
            };
            let white = nits(&run(gpu, case, &SurfaceDecode::SRGB, &[[1.0, 1.0, 1.0, 1.0]])[0]);
            // BT.709 white in BT.2020 is still (1, 1, 1)
            for c in white {
                assert!((c - white_nits).abs() <= 0.006 * white_nits, "{node} {case:?}: white {c} cd/m², wanted {white_nits}");
            }
            for (t, o) in input.iter().zip(&out) {
                let lin: Vec<f64> = o[..3].iter().map(|v| (*v as f64).abs().powf(2.2) * case.0).collect();
                assert!(lin.iter().all(|c| *c <= white_nits * 1.006), "{node} {case:?}: {t:?} -> {lin:?} cd/m² above {white_nits}");
            }
            eprintln!("{node} {case:?}: white at {:.1} cd/m² (wanted {white_nits:.1})", white[0]);
        }
    });
}

/// Premultiplied alpha: the colour under the coverage is expanded, the coverage is not.
#[test]
#[ignore = "requires EGL, see docs/DEVELOPMENT.md"]
fn alpha_is_kept() {
    let _guard = common::lock();
    Gpu::on_every_node(|node, gpu| {
        let case = CASES[0];
        let opaque = run(gpu, case, &SurfaceDecode::SRGB, &[[0.9, 0.8, 0.95, 1.0]])[0];
        for alpha in [0.75f32, 0.5, 0.25, 0.05] {
            let out = run(gpu, case, &SurfaceDecode::SRGB, &[[0.9 * alpha, 0.8 * alpha, 0.95 * alpha, alpha]])[0];
            assert!((out[3] - q(alpha)).abs() < 1e-3, "{node}: alpha {alpha} -> {}", out[3]);
            for c in 0..3 {
                assert!((out[c] - opaque[c] * alpha).abs() < 0.004 * opaque[c], "{node}: alpha {alpha} channel {c}: {} != {}", out[c], opaque[c] * alpha);
            }
        }
        assert_eq!(run(gpu, case, &SurfaceDecode::SRGB, &[[0.0, 0.0, 0.0, 0.0]])[0], [0.0; 4]);
    });
}

/// SDR content that names its colour space (BT.1886 video from a player) is expanded like untagged
/// content. HDR content is never given the stage: `SurfaceDecode::is_hdr` is what the compositor asks.
#[test]
fn only_sdr_content_is_expanded() {
    use cosmic_comp_color::tf::TransferFunction;
    assert!(!SurfaceDecode::SRGB.is_hdr());
    let video = SurfaceDecode { tf: TransferFunction::Bt1886, max_nits: 100.0, ref_nits: 100.0, peak_nits: 100.0, ..SurfaceDecode::SRGB };
    assert!(!video.is_hdr());
    assert!(SurfaceDecode::HDR10.is_hdr());
    let hlg = SurfaceDecode { tf: TransferFunction::Hlg, ..SurfaceDecode::HDR10 };
    assert!(hlg.is_hdr());
    // scRGB from a game: linear, BT.709, 1.0 = 80 cd/m², no ceiling
    let scrgb = SurfaceDecode { tf: TransferFunction::Linear, primaries: BT709, max_nits: 80.0, ref_nits: 203.0, peak_nits: 80.0, black_nits: 0.0 };
    assert!(scrgb.is_hdr());
    // a PQ signal is HDR whatever it says its peak is (mpv sends SDR video as PQ with a 203 cd/m² peak)
    assert!(SurfaceDecode { peak_nits: 203.0, ..SurfaceDecode::HDR10 }.is_hdr());
    // gamma content that declares headroom (an "extended sRGB" surface)
    assert!(SurfaceDecode { peak_nits: 400.0, ..SurfaceDecode::SRGB }.is_hdr());
    let _ = BT2020;
}

/// An HDR10 surface drawn while the Auto HDR uniforms are off comes out exactly as before the stage
/// existed; and the reference without an expansion is the old reference.
#[test]
#[ignore = "requires EGL, see docs/DEVELOPMENT.md"]
fn hdr_content_passes_the_stage_untouched() {
    let _guard = common::lock();
    Gpu::on_every_node(|node, gpu| {
        let input: Vec<[f32; 4]> = (0..=64).map(|i| { let v = i as f32 / 64.0; [v, v * 0.9, v * 0.7, 1.0] }).collect();
        let d = DecodeUniforms::new(&SurfaceDecode::HDR10, 500.0, 1000.0, &BT709);
        let (names, values) = uniform_lists(&d, &ExpandUniforms::OFF, (input.len(), 1));
        let out = gpu.run_texture_shader_with(SHADER, &names, &values, &input);
        for (t, o) in input.iter().zip(&out) {
            let eq = [q(t[0]) as f64, q(t[1]) as f64, q(t[2]) as f64];
            let want = decode_surface(eq, &SurfaceDecode::HDR10, 500.0, 1000.0, &BT709);
            assert_eq!(want, decode_surface_expanded(eq, &SurfaceDecode::HDR10, None, 500.0, 1000.0, &BT709));
            for c in 0..3 {
                assert!((o[c] as f64 - want[c]).abs() <= 0.002 + 0.002 * want[c].abs(), "{node}: {t:?}[{c}]: {} != {}", o[c], want[c]);
            }
        }
    });
}

/// What the stage costs: one 3840 x 2160 surface drawn into a half-float frame, plain copy against the
/// surface shader with the colour stage off, with SDR decode alone, and with Auto HDR. Prints the
/// numbers; `AUTO_HDR_BENCH_OUT` names a file to append them to.
#[test]
#[ignore = "a measurement on real hardware: HDR_TESTS_REQUIRE_GPU=1"]
fn cost_at_4k() {
    if std::env::var("HDR_TESTS_SURFACELESS").is_ok_and(|v| v == "1") {
        eprintln!("cost_at_4k: skipped on the software renderer");
        return;
    }
    let _guard = common::lock();
    const COPY: &str = "#version 100\n//_DEFINES_\nprecision highp float;\nuniform sampler2D tex;\nuniform float alpha;\nvarying vec2 v_coords;\nvoid main() { gl_FragColor = texture2D(tex, v_coords) * alpha; }\n";
    let size = (3840usize, 2160usize);
    // a picture with every level in it, so that every branch of the stage is taken
    let input: Vec<[f32; 4]> = (0..size.0 * size.1)
        .map(|i| {
            let (x, y) = (i % size.0, i / size.0);
            [x as f32 / 3839.0, y as f32 / 2159.0, ((x + y) % 256) as f32 / 255.0, 1.0]
        })
        .collect();
    let case = CASES[1];
    let srgb = DecodeUniforms::new(&SurfaceDecode::SRGB, case.0, case.1, &BT709);
    let on = ExpandUniforms::new(&expansion(case), case.0);
    let mut lines = Vec::new();
    Gpu::on_every_node(|node, gpu| {
        let mut measure = |name: &str, shader: &str, d: Option<(&DecodeUniforms, &ExpandUniforms)>| {
            let (names, values) = match d {
                Some((d, e)) => uniform_lists(d, e, size),
                None => (Vec::new(), Vec::new()),
            };
            let mut samples: Vec<f64> = (0..7)
                .map(|_| {
                    let (_, _, per_draw) = gpu
                        .draw_picture(shader, &names, &values, &input, (size.0 as i32, size.1 as i32), 200)
                        .expect("draw");
                    per_draw.as_secs_f64() * 1e3
                })
                .collect();
            samples.sort_by(f64::total_cmp);
            let line = format!("{node}\t{name}\tmedian_ms={:.4}\tmin_ms={:.4}\tmax_ms={:.4}", samples[3], samples[0], samples[6]);
            eprintln!("{line}");
            lines.push(line);
            samples[3]
        };
        let copy = measure("plain copy", COPY, None);
        let off = measure("surface shader, colour stage off", SHADER, Some((&DecodeUniforms::OFF, &ExpandUniforms::OFF)));
        let decode = measure("surface shader, SDR decode", SHADER, Some((&srgb, &ExpandUniforms::OFF)));
        let auto = measure("surface shader, Auto HDR", SHADER, Some((&srgb, &on)));
        let line = format!("{node}\tAuto HDR over plain copy\tadded_ms={:.4}\tover_stage_off_ms={:.4}\tover_decode_ms={:.4}", auto - copy, auto - off, auto - decode);
        eprintln!("{line}");
        lines.push(line);
    });
    if let Ok(path) = std::env::var("AUTO_HDR_BENCH_OUT") {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("bench output");
        for line in lines {
            writeln!(file, "{line}").unwrap();
        }
    }
}
