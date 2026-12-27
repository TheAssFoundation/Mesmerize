// SPDX-License-Identifier: GPL-3.0-only

use smithay::{
    backend::renderer::utils::with_renderer_surface_state, desktop::layer_map_for_output,
    output::Output,
};

/// Layer surfaces that fill the output as a backdrop: the plain wallpaper (cosmic-bg) and the desktop icons
/// (cosmic-files-applet). They stay beneath everything else on their own layer, whoever was started last; otherwise the
/// wallpaper hides a video wallpaper, and the invisible icon surface takes the clicks meant for desktop widgets.
pub const BACKDROP_NAMESPACES: [&str; 2] = ["wallpaper", "cosmic-files-applet"];

/// How far down on its own layer a layer surface is, whoever was started last: the backdrops beneath the others, and
/// the clock, which is as good as painted on the wallpaper, beneath those.
pub fn backdrop_order(namespace: &str) -> u8 {
    if namespace == crate::backend::render::glass::CLOCK {
        2
    } else {
        u8::from(BACKDROP_NAMESPACES.contains(&namespace))
    }
}

/// Layer shell namespace used by `cosmic-workspaces`
// TODO: Avoid special case, or add protocol to expose required behavior
pub const WORKSPACE_OVERVIEW_NAMESPACE: &str = "cosmic-workspace-overview";

/// Check if a workspace overview shell surface is open on the output
pub fn workspace_overview_is_open(output: &Output) -> bool {
    layer_map_for_output(output)
        .layers()
        .filter(|s| s.namespace() == WORKSPACE_OVERVIEW_NAMESPACE)
        // Only consider the overview open once it has committed a buffer. The
        // surface is inserted into the layer map on its initial (bufferless)
        // commit, so checking for the namespace alone hides all toplevels for a
        // frame before the overview has anything to draw, briefly flashing the
        // bare wallpaper.
        .any(|s| {
            with_renderer_surface_state(s.wl_surface(), |state| state.buffer().is_some())
                .unwrap_or(false)
        })
}
