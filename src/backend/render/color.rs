// SPDX-License-Identifier: GPL-3.0-only

//! Per-surface colour conversion.
//!
//! Surfaces with an image description (`wp_color_management_v1`) are drawn with
//! the colour stage of the clipping shader, which brings them into the
//! compositor's space (the frame's primaries, gamma 2.2, 1.0 = SDR white) and
//! tone-maps them to what the frame being drawn can show.

use std::{cell::Cell, sync::Mutex};

use cosmic_comp_color::{
    expand::{ExpandUniforms, Expansion},
    pipeline::SurfaceDecode,
    primaries::{BT709, Chromaticities},
    shader::DecodeUniforms,
};
use smithay::{
    backend::renderer::{
        gles::{Uniform, UniformName, UniformType, UniformValue},
        utils::CommitCounter,
    },
    wayland::compositor::SurfaceData,
};

use super::auto_hdr;
use crate::wayland::protocols::color_management::surface_image_description;

/// Luminance range of the frame being drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetLuminance {
    /// cd/m² of the value 1.0 (SDR white).
    pub sdr_nits: f64,
    /// Brightest cd/m² the target shows.
    pub peak_nits: f64,
    /// Whether the frame is a half-float buffer, which holds values outside
    /// 0..=1 (brighter than SDR white, or outside the frame's primaries).
    pub extended: bool,
    /// Primaries of the frame's intermediate space.
    pub primaries: Chromaticities,
}

impl TargetLuminance {
    /// A target without headroom: everything that is not an HDR output
    /// (SDR outputs, the nested backends, screenshots and screencasts).
    /// The values are the luminances of the sRGB image description.
    pub const SDR: Self = TargetLuminance {
        sdr_nits: 80.0,
        peak_nits: 80.0,
        extended: false,
        primaries: BT709,
    };
}

thread_local! {
    static TARGET: Cell<TargetLuminance> = const { Cell::new(TargetLuminance::SDR) };
}

/// Sets the target of everything drawn on this thread until it is dropped.
///
/// A thread-local rather than a parameter, because the elements that need it
/// are built and drawn many layers below the code that knows the target.
#[must_use]
pub struct TargetGuard(TargetLuminance);

impl TargetGuard {
    pub fn set(target: TargetLuminance) -> Self {
        TargetGuard(TARGET.replace(target))
    }
}

impl Drop for TargetGuard {
    fn drop(&mut self) {
        TARGET.set(self.0);
    }
}

/// Target of the frame this thread is drawing.
pub fn target() -> TargetLuminance {
    TARGET.get()
}

thread_local! {
    static OUTPUT_HEADROOM: Cell<f64> = const { Cell::new(1.0) };
    static OUTPUT_NITS: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    static HEADROOM: Cell<f64> = const { Cell::new(1.0) };
}

/// Starts watching the surfaces this thread makes render elements for.
///
/// It is the elements that are watched and not what is drawn: a surface that
/// did not change is not drawn again, and is on screen all the same.
///
/// `output_nits`: SDR white and peak of the output in cd/m² when it is in HDR
/// mode. Auto HDR makes SDR surfaces brighter than SDR white there, which a
/// capture has to know as it does for HDR content.
pub fn watch_hdr_content(output_headroom: f64, output_nits: Option<(f64, f64)>) {
    OUTPUT_HEADROOM.set(output_headroom);
    OUTPUT_NITS.set(output_nits);
    HEADROOM.set(1.0);
}

/// The brightest content among them since [`watch_hdr_content`], as a
/// multiple of SDR white ([`SurfaceDecode::headroom`]). `None` if no surface
/// had content brighter than that.
pub fn brightest_hdr_content() -> Option<f64> {
    Some(HEADROOM.get()).filter(|headroom| *headroom > 1.0)
}

/// Declarations of the colour-stage uniforms of `clipped_surface.frag`.
pub fn uniform_names() -> impl Iterator<Item = UniformName<'static>> {
    DecodeUniforms::NAMES
        .into_iter()
        .chain(ExpandUniforms::NAMES)
        .map(|name| {
            let ty = match name {
                "color_matrix" => UniformType::Matrix3x3,
                "color_expand" => UniformType::_4f,
                _ => UniformType::_1f,
            };
            UniformName::new(name, ty)
        })
}

/// Auto HDR for a surface as it is asked for; what comes of it depends on the
/// frame it is drawn into ([`ExpandRequest::on_target`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpandRequest {
    pub intensity: f64,
    /// cd/m² the content's white is taken to be shown at. `None`: the output's SDR white.
    pub ref_nits: Option<f64>,
    /// cd/m² white may be expanded to. `None`: the output's peak.
    pub peak_nits: Option<f64>,
}

impl ExpandRequest {
    /// The expansion on an output with this SDR white and peak, `None` where
    /// there is no room for one.
    pub fn on_output(&self, sdr_nits: f64, peak_nits: f64) -> Option<Expansion> {
        Expansion {
            ref_nits: self.ref_nits.unwrap_or(sdr_nits),
            peak_nits: self.peak_nits.unwrap_or(peak_nits),
            intensity: self.intensity,
        }
        .on_output(peak_nits)
    }

    /// The expansion in the frame being drawn: none in anything that is not
    /// the frame of an HDR output (SDR outputs, captures, nested backends).
    fn on_target(&self, target: &TargetLuminance) -> Option<Expansion> {
        if !target.extended {
            return None;
        }
        self.on_output(target.sdr_nits, target.peak_nits)
    }
}

/// Values of the colour-stage uniforms for content `decode` on the current
/// target, or for the stage switched off.
///
/// Every draw with the clipping shader has to set them: uniforms belong to
/// the program and keep the value of the previous draw.
pub fn uniforms(color: Option<&SurfaceColor>) -> [Uniform<'static>; 10] {
    let target = test_target(target());
    let expansion = color
        .and_then(|color| color.expand)
        .and_then(|request| request.on_target(&target));
    // An SDR surface that is expanded is decoded as what it is taken for
    // without a description.
    let decode = color
        .and_then(|color| color.decode)
        .or(expansion.map(|_| SurfaceDecode::SRGB));
    let values = match decode {
        Some(decode) => {
            DecodeUniforms::new(&decode, target.sdr_nits, target.peak_nits, &target.primaries)
        }
        None => DecodeUniforms::OFF,
    };
    let expand = expansion.map_or(ExpandUniforms::OFF, |expansion| {
        ExpandUniforms::new(&expansion, target.sdr_nits)
    });
    let [e0, e1, e2, e3] = expand.expand;
    [
        Uniform::new("color_expand", UniformValue::_4f(e0, e1, e2, e3)),
        Uniform::new("color_expand_ref", UniformValue::_1f(expand.reference)),
        Uniform::new("color_tf", UniformValue::_1f(values.tf)),
        Uniform::new("color_gamma", UniformValue::_1f(values.gamma)),
        Uniform::new("color_scale", UniformValue::_1f(values.scale)),
        Uniform::new(
            "color_matrix",
            UniformValue::Matrix3x3 {
                matrices: vec![values.matrix],
                transpose: false,
            },
        ),
        Uniform::new("color_dst_sdr", UniformValue::_1f(values.dst_sdr)),
        Uniform::new("color_src_peak", UniformValue::_1f(values.src_peak)),
        Uniform::new("color_dst_peak", UniformValue::_1f(values.dst_peak)),
        Uniform::new("color_black", UniformValue::_1f(values.black)),
    ]
}

/// For tests of Auto HDR without an HDR display: `MESMERIZE_AUTO_HDR_TEST_TARGET=SDR:PEAK` (cd/m²) in
/// the compositor's environment makes every frame that is not an HDR output's count as one with these
/// luminances. A nested compositor's frame ends at SDR white, so a test sets the reference white of
/// the Auto HDR settings below SDR and the peak to SDR: expanded surfaces are then shown darker, with
/// their highlights rising to white, and a capture can be compared with the reference to the code.
fn test_target(target: TargetLuminance) -> TargetLuminance {
    static TEST: std::sync::LazyLock<Option<(f64, f64)>> = std::sync::LazyLock::new(|| {
        let value = std::env::var("MESMERIZE_AUTO_HDR_TEST_TARGET").ok()?;
        let (sdr, peak) = value.split_once(':')?;
        let (sdr, peak) = (sdr.trim().parse::<f64>().ok()?, peak.trim().parse::<f64>().ok()?);
        (sdr > 0.0 && peak >= sdr).then_some((sdr, peak))
    });
    match *TEST {
        Some((sdr_nits, peak_nits)) if !target.extended => {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                tracing::warn!(
                    target: "cosmic_comp::hdr",
                    sdr_nits,
                    peak_nits,
                    "MESMERIZE_AUTO_HDR_TEST_TARGET: every frame is drawn as for an HDR output"
                )
            });
            TargetLuminance { sdr_nits, peak_nits, extended: true, ..target }
        }
        _ => target,
    }
}

/// Value of a commit counter.
fn counter_value(counter: CommitCounter) -> usize {
    counter
        .distance(Some(CommitCounter::default()))
        .unwrap_or_default()
}

/// Colour state of a surface that has, or once had, an image description.
///
/// A commit can change the description without attaching a buffer, which the
/// commit counter of the surface does not see. Elements of such surfaces
/// therefore report a counter that is `generation` ahead of the surface's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceColor {
    /// How to decode the surface. `None` when it is back to the default.
    pub decode: Option<SurfaceDecode>,
    /// Auto HDR for the surface. Never set for HDR content.
    pub expand: Option<ExpandRequest>,
    /// Number of description changes so far.
    generation: usize,
    /// Reported counter at the last description change.
    changed_at: usize,
}

impl SurfaceColor {
    /// The counter the element reports for the surface counter `inner`.
    pub fn commit(&self, inner: CommitCounter) -> CommitCounter {
        CommitCounter::from(counter_value(inner).wrapping_add(self.generation))
    }

    /// Translates a counter reported earlier back to a counter of the
    /// surface. `None` means everything has to be redrawn.
    pub fn inner_commit(&self, reported: Option<CommitCounter>) -> Option<CommitCounter> {
        let reported = counter_value(reported?);
        if reported < self.changed_at {
            // the description changed since
            return None;
        }
        Some(CommitCounter::from(reported - self.generation))
    }
}

#[derive(Debug, Default)]
struct Tracker {
    last: (Option<SurfaceDecode>, Option<ExpandRequest>),
    generation: usize,
    changed_at: usize,
}

/// Colour state of a surface, `None` if it never had an image description that
/// differs from the default. `commit` is the current commit counter of the
/// surface's render element.
pub fn surface_color(states: &SurfaceData, commit: CommitCounter) -> Option<SurfaceColor> {
    let decode = surface_image_description(states)
        .filter(|description| !description.is_default())
        .map(|description| description.decode());

    if let Some(decode) = decode {
        let headroom = decode.capture_headroom(OUTPUT_HEADROOM.get());
        // a description with reference white at its black has none to speak of
        if headroom.is_finite() && headroom > HEADROOM.get() {
            HEADROOM.set(headroom);
        }
    }

    // Auto HDR: SDR surfaces only. What says it is HDR is shown as it says.
    let expand = auto_hdr::request(states).filter(|_| !decode.is_some_and(|decode| decode.is_hdr()));
    if let Some(expansion) = expand
        .zip(OUTPUT_NITS.get())
        .and_then(|(request, (sdr, peak))| Some((request.on_output(sdr, peak)?, sdr)))
        .map(|(expansion, sdr)| expansion.headroom(sdr))
        && expansion > HEADROOM.get()
    {
        HEADROOM.set(expansion);
    }

    if decode.is_none() && expand.is_none() && states.data_map.get::<Mutex<Tracker>>().is_none() {
        return None;
    }

    let mut tracker = states
        .data_map
        .get_or_insert_threadsafe(|| Mutex::new(Tracker::default()))
        .lock()
        .unwrap();
    if tracker.last != (decode, expand) {
        tracker.last = (decode, expand);
        tracker.generation += 1;
        tracker.changed_at = counter_value(commit).wrapping_add(tracker.generation);
    }

    Some(SurfaceColor {
        decode,
        expand,
        generation: tracker.generation,
        changed_at: tracker.changed_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand_of(uniforms: &[Uniform<'static>]) -> (f32, f32) {
        let value = |name: &str| uniforms.iter().find(|u| u.name == name).unwrap().value.clone();
        let intensity = match value("color_expand") {
            UniformValue::_4f(intensity, ..) => intensity,
            other => panic!("color_expand is {other:?}"),
        };
        let reference = match value("color_expand_ref") {
            UniformValue::_1f(reference) => reference,
            other => panic!("color_expand_ref is {other:?}"),
        };
        (intensity, reference)
    }

    fn surface(expand: Option<ExpandRequest>) -> SurfaceColor {
        SurfaceColor { decode: None, expand, generation: 0, changed_at: 0 }
    }

    const HDR: TargetLuminance =
        TargetLuminance { sdr_nits: 500.0, peak_nits: 1000.0, extended: true, primaries: BT709 };
    const REQUEST: ExpandRequest = ExpandRequest { intensity: 0.75, ref_nits: None, peak_nits: None };

    /// Auto HDR is applied once, where the surface's own pixels are drawn. Everything that draws
    /// pixels already in the frame (blur and glass, which pass no surface colour) gets the stage
    /// switched off, so what shows through glass is expanded exactly once.
    #[test]
    fn what_is_drawn_from_the_frame_is_never_expanded() {
        let _target = TargetGuard::set(HDR);
        assert_eq!(expand_of(&uniforms(None)).0, 0.0);
        assert_eq!(expand_of(&uniforms(Some(&surface(None)))).0, 0.0);
        let (intensity, reference) = expand_of(&uniforms(Some(&surface(Some(REQUEST)))));
        assert_eq!(intensity, 0.75);
        assert_eq!(reference, 1.0, "white of the content at the output's SDR white");
    }

    /// SDR outputs, screenshots, screencasts and nested backends show the SDR picture.
    #[test]
    fn nothing_is_expanded_outside_an_hdr_frame() {
        let _target = TargetGuard::set(TargetLuminance::SDR);
        assert_eq!(expand_of(&uniforms(Some(&surface(Some(REQUEST))))).0, 0.0);
        assert!(REQUEST.on_target(&TargetLuminance::SDR).is_none());
    }

    /// An HDR output without room above SDR white, or the intensity at nothing: no expansion.
    #[test]
    fn no_room_no_expansion() {
        assert!(REQUEST.on_output(500.0, 500.0).is_none());
        let none = ExpandRequest { intensity: 0.0, ..REQUEST };
        assert!(none.on_output(500.0, 1000.0).is_none());
        let manual = ExpandRequest { ref_nits: Some(250.0), peak_nits: Some(4000.0), ..REQUEST };
        let expansion = manual.on_output(500.0, 1000.0).unwrap();
        assert_eq!(expansion.ref_nits, 250.0);
        assert!(expansion.peak_nits <= 1000.0, "the output's peak bounds a manual target");
    }
}
