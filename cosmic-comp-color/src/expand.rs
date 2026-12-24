//! Auto HDR: SDR content expanded into the headroom of an HDR output.
//!
//! The highlight curve is the inverse of the tone mapping of Report ITU-R
//! BT.2446-1, Method A (the method Gamescope's `--hdr-itm-enabled` uses,
//! `src/shaders/colorimetry.h`, BSD-2-Clause, Valve Corporation; and
//! libplacebo's `bt2446a`, LGPL-2.1+). Nothing of either is copied: the steps
//! are the report's (section 4, tables 2 to 4), inverted analytically here and
//! checked against the forward direction in the tests.
//!
//! Method A alone maps all of SDR to all of HDR: with SDR white at 100 cd/m²
//! and a 1000 cd/m² target it shows middle grey four times as bright as an
//! SDR display does. A desktop already shows SDR at a white the user chose,
//! so here the curve is used for what it adds *above* the plain SDR picture:
//!
//! ```text
//! gain_a(v) = method_a(v) / (v * reference white)      what Method A multiplies v by
//! gain(v)   = gain_a(v) ^ (intensity * knee(v))        what Auto HDR multiplies v by
//! ```
//!
//! `knee` is 0 up to a signal level of [`KNEE`] (just above middle grey) and
//! rises to 1 at white, so black, shadows and middle grey are shown exactly as
//! without Auto HDR, skin tones move by a few percent, and white reaches the
//! target peak (with intensity 1). All three channels get the same gain, in
//! linear light: hue and chromaticity do not change, and nothing clips.

use crate::Rgb;

/// Exponent of the gamma domain the report works in.
const GAMMA: f64 = 2.4;

/// Signal level (gamma 2.4 domain, 1.0 = reference white) below which Auto
/// HDR changes nothing. Middle grey (18 %) is at 0.49.
pub const KNEE: f64 = 0.5;
/// How the expansion comes in above the knee: `t^KNEE_POWER`, t from 0 at the
/// knee to 1 at white. Above 1 the curve leaves the SDR line without a corner.
pub const KNEE_POWER: f64 = 1.5;
/// Share of the largest channel in the level the gain goes by; the rest is
/// luminance. Luminance alone leaves a saturated light (a red lamp, fire)
/// where it is while white beside it doubles; the largest channel alone
/// treats saturated blue like white.
pub const MAX_WEIGHT: f64 = 0.5;
/// Where the pieces of the report's step 2 meet, as values of Y'c: 1.0770 * 0.7399 and 0.5 * 0.9909 + 0.5.
pub const JOIN_LOW: f64 = 0.796_872_3;
pub const JOIN_HIGH: f64 = 0.995_45;
/// What the middle piece's inverse is off by at each of the two (see `itm`).
pub const FIT_LOW: f64 = 0.000_506_6;
pub const FIT_HIGH: f64 = -0.000_010_2;
/// BT.709 luminance of linear RGB.
pub const LUMA: Rgb = [0.2126, 0.7152, 0.0722];

/// The report's ρ for a peak luminance: `1 + 32 (L / 10000)^(1/2.4)`.
pub fn rho(nits: f64) -> f64 {
    1.0 + 32.0 * (nits / 10000.0).powf(1.0 / GAMMA)
}

/// BT.2446-1 Method A tone mapping of luminance, forward: linear HDR
/// luminance (1.0 = `hdr_nits`) -> SDR signal in the gamma 2.4 domain
/// (1.0 = `sdr_nits`). Steps 1 to 3 of the report's table 2.
pub fn bt2446a_tmo(y: f64, hdr_nits: f64, sdr_nits: f64) -> f64 {
    let (rho_hdr, rho_sdr) = (rho(hdr_nits), rho(sdr_nits));
    let y = y.clamp(0.0, 1.0).powf(1.0 / GAMMA);
    let yp = (1.0 + (rho_hdr - 1.0) * y).ln() / rho_hdr.ln();
    let yc = if yp <= 0.7399 {
        1.0770 * yp
    } else if yp < 0.9909 {
        (-1.1510 * yp + 2.7811) * yp - 0.6302
    } else {
        0.5 * yp + 0.5
    };
    (rho_sdr.powf(yc) - 1.0) / (rho_sdr - 1.0)
}

/// The same backwards: SDR signal in the gamma 2.4 domain -> linear HDR
/// luminance (1.0 = `hdr_nits`).
pub fn bt2446a_itm(signal: f64, sdr_nits: f64, hdr_nits: f64) -> f64 {
    itm(signal, rho(sdr_nits), rho(hdr_nits))
}

fn itm(signal: f64, rho_sdr: f64, rho_hdr: f64) -> f64 {
    let s = signal.clamp(0.0, 1.0);
    let yc = (s * (rho_sdr - 1.0) + 1.0).ln() / rho_sdr.ln();
    let yp = if yc <= JOIN_LOW {
        yc / 1.0770
    } else if yc < JOIN_HIGH {
        // The root of -1.1510 yp² + 2.7811 yp - 0.6302 = yc that lies in the piece. The report rounds
        // its numbers to four places, which leaves the pieces 0.0005 apart where they meet: a step of
        // 0.3 % in luminance. The difference is spread over the piece so that there is none.
        let root = (2.7811 - (2.7811f64 * 2.7811 - 4.0 * 1.1510 * (0.6302 + yc)).max(0.0).sqrt()) / (2.0 * 1.1510);
        let t = (yc - JOIN_LOW) / (JOIN_HIGH - JOIN_LOW);
        root + FIT_LOW * (1.0 - t) + FIT_HIGH * t
    } else {
        (yc - 0.5) / 0.5
    };
    ((rho_hdr.powf(yp) - 1.0) / (rho_hdr - 1.0)).powf(GAMMA)
}

/// Auto HDR for one surface on one output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Expansion {
    /// Luminance the content's white is shown at before expansion: the
    /// output's SDR white, or the user's own value.
    pub ref_nits: f64,
    /// Luminance white is expanded to with intensity 1.
    pub peak_nits: f64,
    /// 0 (no expansion) to 1.
    pub intensity: f64,
}

impl Expansion {
    /// The expansion as it can be shown on an output with this peak, `None`
    /// when nothing would change.
    pub fn on_output(self, output_peak_nits: f64) -> Option<Expansion> {
        let peak_nits = self.peak_nits.min(output_peak_nits);
        let ref_nits = self.ref_nits.min(peak_nits);
        (self.intensity > 0.0 && ref_nits > 0.0 && peak_nits > ref_nits * 1.001).then_some(Expansion {
            ref_nits,
            peak_nits,
            intensity: self.intensity.min(1.0),
        })
    }

    /// The level of a linear colour (1.0 = reference white) the gain goes by.
    pub fn level(rel: Rgb) -> f64 {
        let luma = LUMA[0] * rel[0] + LUMA[1] * rel[1] + LUMA[2] * rel[2];
        let max = rel[0].max(rel[1]).max(rel[2]);
        (luma + (max - luma) * MAX_WEIGHT).clamp(0.0, 1.0)
    }

    /// What a linear level (1.0 = reference white) is multiplied by.
    pub fn gain(&self, level: f64) -> f64 {
        let v = level.clamp(0.0, 1.0);
        let signal = v.powf(1.0 / GAMMA);
        let t = ((signal - KNEE) / (1.0 - KNEE)).clamp(0.0, 1.0);
        if t <= 0.0 {
            return 1.0;
        }
        let gain_a =
            itm(signal, rho(self.ref_nits), rho(self.peak_nits)) * self.peak_nits / (v * self.ref_nits);
        gain_a.max(1.0).powf(self.intensity * t.powf(KNEE_POWER))
    }

    /// Linear colour, 1.0 = the content's reference white -> cd/m².
    pub fn apply(&self, rel: Rgb) -> Rgb {
        let gain = self.gain(Self::level(rel));
        rel.map(|c| c * self.ref_nits * gain)
    }

    /// The brightest this shows, as a multiple of `sdr_nits`.
    pub fn headroom(&self, sdr_nits: f64) -> f64 {
        self.ref_nits * self.gain(1.0) / sdr_nits
    }
}

/// Values of the Auto HDR uniforms of `clipped_surface.frag`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpandUniforms {
    /// `color_expand`: intensity (0 switches the stage off), ρ of the
    /// reference white, ρ of the peak, peak / reference white.
    pub expand: [f32; 4],
    /// `color_expand_ref`: reference white / the output's SDR white.
    pub reference: f32,
}

impl ExpandUniforms {
    pub const NAMES: [&'static str; 2] = ["color_expand", "color_expand_ref"];

    pub const OFF: ExpandUniforms = ExpandUniforms { expand: [0.0, 2.0, 2.0, 1.0], reference: 1.0 };

    /// `dst_sdr_nits`: what the output shows SDR white at.
    pub fn new(expansion: &Expansion, dst_sdr_nits: f64) -> Self {
        ExpandUniforms {
            expand: [
                expansion.intensity as f32,
                rho(expansion.ref_nits) as f32,
                rho(expansion.peak_nits) as f32,
                (expansion.peak_nits / expansion.ref_nits) as f32,
            ],
            reference: (expansion.ref_nits / dst_sdr_nits) as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CASES: [(f64, f64); 5] = [(100.0, 1000.0), (200.0, 1000.0), (500.0, 1000.0), (203.0, 400.0), (80.0, 4000.0)];

    fn grey(e: &Expansion, signal: f64) -> f64 {
        e.apply([signal.powf(GAMMA); 3])[0]
    }

    #[test]
    fn inverse_undoes_the_reports_tone_mapping() {
        for (sdr, hdr) in CASES {
            for i in 0..=1000 {
                let signal = i as f64 / 1000.0;
                let back = bt2446a_tmo(bt2446a_itm(signal, sdr, hdr), hdr, sdr);
                // the report rounds the pieces of step 2 to four places: they meet within 1e-3
                assert!((back - signal).abs() < 1.5e-3, "{sdr}->{hdr} at {signal}: {back}");
            }
        }
    }

    /// Table 4 of the report: the closed form for 100 -> 1000 cd/m² (Y'' = 255 Y', exponent a Y''² + b Y'' + c,
    /// result in the gamma domain of a 1000 cd/m² display). With c2 = 1.2528 the two halves meet at Y'' = 70.
    #[test]
    fn agrees_with_the_reports_closed_form_for_100_to_1000() {
        for i in 1..=255 {
            let y = i as f64;
            let e = if y <= 70.0 {
                (1.8712e-5 * y - 2.7334e-3) * y + 1.3141
            } else {
                (2.8305e-6 * y - 7.4622e-4) * y + 1.2528
            };
            let table = (y.powf(e) / 1000.0).powf(GAMMA) * 1000.0;
            let exact = bt2446a_itm(y / 255.0, 100.0, 1000.0) * 1000.0;
            assert!((table - exact).abs() <= 0.07 * exact + 0.05, "Y''={y}: table {table}, exact {exact}");
        }
    }

    #[test]
    fn the_pieces_of_step_2_meet() {
        let root = |yc: f64| (2.7811 - (2.7811f64 * 2.7811 - 4.0 * 1.1510 * (0.6302 + yc)).sqrt()) / (2.0 * 1.1510);
        assert!((JOIN_LOW - 1.0770 * 0.7399).abs() < 1e-7 && (JOIN_HIGH - (0.5 * 0.9909 + 0.5)).abs() < 1e-7);
        assert!((root(JOIN_LOW) + FIT_LOW - 0.7399).abs() < 2e-6, "{}", 0.7399 - root(JOIN_LOW));
        assert!((root(JOIN_HIGH) + FIT_HIGH - 0.9909).abs() < 2e-6, "{}", 0.9909 - root(JOIN_HIGH));
    }

    #[test]
    fn black_shadows_and_middle_grey_are_untouched() {
        for (r, p) in CASES {
            let e = Expansion { ref_nits: r, peak_nits: p, intensity: 1.0 };
            assert_eq!(e.apply([0.0; 3]), [0.0; 3]);
            for i in 0..=50 {
                let signal = i as f64 / 100.0;
                let plain = signal.powf(GAMMA) * r;
                assert!((grey(&e, signal) - plain).abs() <= 1e-12 * r, "{r}->{p} at {signal}");
            }
            // 18 % grey exactly, whatever the headroom
            assert_eq!(e.gain(0.18), 1.0, "{r}->{p}");
        }
    }

    #[test]
    fn white_reaches_the_peak_and_nothing_goes_above() {
        for (r, p) in CASES {
            let e = Expansion { ref_nits: r, peak_nits: p, intensity: 1.0 };
            assert!((grey(&e, 1.0) - p).abs() < 1e-6 * p);
            for rgb in [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0, 0.0], [1.0, 0.5, 0.2], [0.3, 1.0, 0.9]] {
                let out = e.apply(rgb);
                assert!(out.iter().all(|c| *c <= p * (1.0 + 1e-9)), "{rgb:?} -> {out:?}");
            }
        }
    }

    #[test]
    fn monotonic_and_smooth() {
        for (r, p) in CASES {
            for intensity in [0.25, 0.75, 1.0] {
                let e = Expansion { ref_nits: r, peak_nits: p, intensity };
                let mut last = -1.0;
                let mut last_slope: Option<f64> = None;
                for i in 1..=4000 {
                    let signal = i as f64 / 4000.0;
                    let out = grey(&e, signal);
                    assert!(out > last, "{r}->{p} x{intensity}: not increasing at {signal}");
                    if last > 0.0 {
                        // slope in log-log: local contrast. No step in it anywhere (a step is a visible band edge)
                        let slope = (out.ln() - last.ln()) / (signal.ln() - (signal - 1.0 / 4000.0).ln());
                        if let Some(before) = last_slope {
                            assert!((slope - before).abs() < 0.05 * before.max(1.0), "{r}->{p}: kink at {signal}: {before} -> {slope}");
                        }
                        last_slope = Some(slope);
                    }
                    last = out;
                }
            }
        }
    }

    #[test]
    fn chromaticity_is_kept() {
        let e = Expansion { ref_nits: 200.0, peak_nits: 1000.0, intensity: 1.0 };
        for rgb in [[0.9, 0.6, 0.5], [0.2, 0.7, 0.95], [1.0, 0.85, 0.1], [0.75, 0.55, 0.45]] {
            let out = e.apply(rgb);
            for c in 1..3 {
                assert!((out[c] / out[0] - rgb[c] / rgb[0]).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn intensity_scales_between_sdr_and_the_peak() {
        let at = |intensity| grey(&Expansion { ref_nits: 200.0, peak_nits: 1000.0, intensity }, 1.0);
        assert!((at(0.0) - 200.0).abs() < 1e-9);
        assert!((at(0.5) - (200.0f64 * 1000.0).sqrt()).abs() < 1e-6);
        assert!(at(0.25) < at(0.5) && at(0.5) < at(0.75) && at(0.75) < at(1.0));
    }

    #[test]
    fn nothing_to_do_without_headroom() {
        let e = Expansion { ref_nits: 200.0, peak_nits: 1000.0, intensity: 0.75 };
        assert_eq!(e.on_output(200.0), None);
        assert_eq!(e.on_output(80.0), None);
        assert_eq!(Expansion { intensity: 0.0, ..e }.on_output(1000.0), None);
        assert_eq!(e.on_output(600.0), Some(Expansion { peak_nits: 600.0, ..e }));
        // a reference white above the output's peak is the peak: no expansion
        assert_eq!(Expansion { ref_nits: 900.0, ..e }.on_output(600.0), None);
    }

    #[test]
    fn headroom_is_what_white_gets() {
        let e = Expansion { ref_nits: 250.0, peak_nits: 1000.0, intensity: 1.0 };
        assert!((e.headroom(500.0) - 2.0).abs() < 1e-9);
    }
}
