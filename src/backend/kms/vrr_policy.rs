// SPDX-License-Identifier: GPL-3.0-only

//! Which adaptive sync modes an output accepts, kept apart from presentation
//! scheduling (`surface::timings`).
//!
//! `VrrSupport` comes from the kernel: Smithay test-commits a `VRR_ENABLED`
//! toggle without a modeset. Some displays blank on such a toggle even though
//! the kernel accepts it, which software can not see; the owner marks those
//! with `MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET` (connector or model names,
//! comma separated), and they are then treated as needing a modeset.
//!
//! Automatic (`AdaptiveSync::Enabled`) toggles VRR whenever a fullscreen
//! window comes or goes, never with a modeset, so it needs `Supported`. It is
//! never turned into On or Off behind the caller's back: a request that can
//! not be met is refused with its reason.

use cosmic_comp_config::output::comp::AdaptiveSync;
use smithay::{backend::drm::VrrSupport, output::Output};

pub const OVERRIDE_ENV: &str = "MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET";

/// Support after the owner's override for this output.
pub fn effective_support(
    kernel: Option<VrrSupport>,
    connector: &str,
    model: &str,
    marked: Option<&str>,
) -> Option<VrrSupport> {
    let is_marked = marked.is_some_and(|list| {
        list.split(',')
            .map(str::trim)
            .any(|name| !name.is_empty() && (name == connector || name == model))
    });
    match kernel {
        Some(VrrSupport::Supported) if is_marked => Some(VrrSupport::RequiresModeset),
        other => other,
    }
}

/// [`effective_support`] for `output`, with the override from the environment.
pub fn effective_for(output: &Output, kernel: Option<VrrSupport>) -> Option<VrrSupport> {
    effective_support(
        kernel,
        &output.name(),
        &output.physical_properties().model,
        std::env::var(OVERRIDE_ENV).ok().as_deref(),
    )
}

/// Whether `requested` can be used on an output with `support`. `Err` carries
/// the reason, for the log and for the client that asked.
pub fn vrr_request(
    support: Option<VrrSupport>,
    requested: AdaptiveSync,
) -> Result<(), &'static str> {
    match (support, requested) {
        (_, AdaptiveSync::Disabled) => Ok(()),
        (Some(VrrSupport::NotSupported), _) => Err("the display does not support variable refresh"),
        (Some(VrrSupport::RequiresModeset), AdaptiveSync::Enabled) => Err(
            "Automatic toggles VRR on every fullscreen change, and this display \
             needs a modeset to toggle it",
        ),
        // Unknown support keeps upstream's behaviour: try it.
        _ => Ok(()),
    }
}

/// Short name of a mode for logs and errors, as cosmic-randr spells it.
pub fn mode_name(mode: AdaptiveSync) -> &'static str {
    match mode {
        AdaptiveSync::Force => "true",
        AdaptiveSync::Enabled => "automatic",
        AdaptiveSync::Disabled => "false",
    }
}

/// Why the support is what it is, for the log.
pub fn support_reason(kernel: Option<VrrSupport>, effective: Option<VrrSupport>) -> &'static str {
    match (kernel, effective) {
        (Some(VrrSupport::Supported), Some(VrrSupport::RequiresModeset)) => {
            "marked by MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET"
        }
        (_, Some(VrrSupport::Supported)) => "kernel accepts toggling VRR without a modeset",
        (_, Some(VrrSupport::RequiresModeset)) => {
            "kernel refused a VRR toggle without a modeset, or it could not be tested"
        }
        (_, Some(VrrSupport::NotSupported)) => "connector is not vrr_capable",
        (_, None) => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AdaptiveSync::*;
    use VrrSupport::*;

    #[test]
    fn every_mode_against_every_support() {
        // (support, Disabled, Enabled = Automatic, Force = On)
        let table = [
            (None, true, true, true),
            (Some(NotSupported), true, false, false),
            (Some(RequiresModeset), true, false, true),
            (Some(Supported), true, true, true),
        ];
        for (support, off, auto, on) in table {
            assert_eq!(
                vrr_request(support, Disabled).is_ok(),
                off,
                "{support:?} off"
            );
            assert_eq!(
                vrr_request(support, Enabled).is_ok(),
                auto,
                "{support:?} automatic"
            );
            assert_eq!(vrr_request(support, Force).is_ok(), on, "{support:?} on");
        }
    }

    #[test]
    fn automatic_is_refused_with_a_reason_not_aliased() {
        let err = vrr_request(Some(RequiresModeset), Enabled).unwrap_err();
        assert!(err.contains("Automatic") && err.contains("modeset"));
    }

    #[test]
    fn owner_override_marks_only_listed_displays() {
        let list = Some(" Beyond TV , DP-2");
        assert_eq!(
            effective_support(Some(Supported), "HDMI-A-1", "Beyond TV", list),
            Some(RequiresModeset)
        );
        assert_eq!(
            effective_support(Some(Supported), "DP-2", "Monitor", list),
            Some(RequiresModeset)
        );
        assert_eq!(
            effective_support(Some(Supported), "HDMI-A-1", "Beyond TVX", list),
            Some(Supported)
        );
        assert_eq!(
            effective_support(Some(Supported), "HDMI-A-1", "Beyond TV", None),
            Some(Supported)
        );
        assert_eq!(
            effective_support(Some(Supported), "", "", Some(",,")),
            Some(Supported)
        );
        // never upgrades
        assert_eq!(
            effective_support(Some(NotSupported), "HDMI-A-1", "Beyond TV", list),
            Some(NotSupported)
        );
        assert_eq!(
            support_reason(Some(Supported), Some(RequiresModeset)),
            "marked by MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET"
        );
    }

    #[test]
    fn names_match_cosmic_randr() {
        assert_eq!(mode_name(Force), "true");
        assert_eq!(mode_name(Enabled), "automatic");
        assert_eq!(mode_name(Disabled), "false");
    }
}
