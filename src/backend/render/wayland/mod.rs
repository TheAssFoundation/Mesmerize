use smithay::{
    backend::renderer::{
        ImportAll, Renderer,
        element::{
            Element,
            surface::{KindEvaluation, WaylandSurfaceRenderElement},
        },
        utils::{RendererSurfaceStateUserData, surface_yuv_hints},
    },
    reexports::wayland_server::protocol::wl_surface,
    render_elements,
    utils::{Logical, Physical, Point, Rectangle, Scale},
    wayland::compositor::{self, TraversalAction},
};
use tracing::warn;

use crate::backend::render::{
    color,
    element::AsGlowRenderer,
    wayland::{blur_effect::BlurElement, clipped_surface::ClippedSurfaceRenderElement},
};

pub mod blur_effect;
pub mod clipped_surface;

render_elements! {
    pub SurfaceRenderElement<R> where R: AsGlowRenderer + ImportAll, R::TextureId: Send;
    Blur=BlurElement,
    Shadow=crate::backend::render::shadow::GlassShadow,
    Clipped=ClippedSurfaceRenderElement<R>,
    Wayland=WaylandSurfaceRenderElement<R>,
}

pub fn push_render_elements_from_surface_tree<R>(
    renderer: &mut R,
    main_surface: &wl_surface::WlSurface,
    location: impl Into<Point<i32, Physical>>,
    geometry: impl Into<Rectangle<f64, Logical>>,
    scale: impl Into<Scale<f64>>,
    alpha: f32,
    should_clip: bool,
    radii: [u8; 4],
    blur_geometry: impl Into<Option<Rectangle<f64, Logical>>>,
    blur_strength: usize,
    kind: impl Into<KindEvaluation>,
    push_above: &mut dyn FnMut(SurfaceRenderElement<R>),
    mut push_below: Option<&mut dyn FnMut(SurfaceRenderElement<R>)>,
) where
    R: Renderer + ImportAll + AsGlowRenderer,
    R::TextureId: Clone + 'static,
{
    let location = location.into().to_f64();
    let geometry = geometry.into();
    let blur_geometry = blur_geometry.into();
    let scale = scale.into();
    let kind = kind.into();
    let mut passed_main = false;
    // Mesmerize: asked here, the role cannot be read while the surface's state is held below
    let casts_shadow = matches!(
        compositor::get_role(main_surface),
        Some("zwlr_layer_surface_v1") | Some("xdg_popup")
    );

    compositor::with_surface_tree_downward(
        main_surface,
        location,
        |_, states, location| {
            let mut location = *location;
            let data = states.data_map.get::<RendererSurfaceStateUserData>();

            if let Some(data) = data {
                if let Some(view) = data.lock().unwrap().view() {
                    location += view.offset.to_f64().to_physical(scale);
                    TraversalAction::DoChildren(location)
                } else {
                    TraversalAction::SkipChildren
                }
            } else {
                TraversalAction::SkipChildren
            }
        },
        |surface, states, location| {
            let mut location = *location;
            let kind = kind.eval(states);
            let data = states.data_map.get::<RendererSurfaceStateUserData>();
            let mut blur = Ok(None);
            let mut shadow = None;
            let surface_is_main = surface == main_surface;

            if let Some(data) = data {
                let has_view = if let Some(view) = data.lock().unwrap().view() {
                    location += view.offset.to_f64().to_physical(scale);

                    true
                } else {
                    false
                };
                // A YCbCr buffer whose matrix and range the client named is
                // converted by the EGL import. On a plane the driver's default
                // conversion would apply (nothing sets COLOR_ENCODING and
                // COLOR_RANGE), so such a buffer is never scanned out.
                let converted = surface_yuv_hints(states).is_some_and(|hints| !hints.is_empty());

                if has_view {
                    match WaylandSurfaceRenderElement::from_surface(
                        renderer, surface, states, location, alpha, kind,
                    ) {
                        Ok(Some(surface)) => {
                            let blur_geo = blur_geometry.unwrap_or(geometry);
                            blur = BlurElement::from_surface(
                                renderer,
                                states,
                                blur_geo,
                                scale.x,
                                radii,
                                blur_strength,
                            );
                            // Mesmerize: glass panels, docks and popups cast a shadow (windows have their own)
                            let shadow_strength = {
                                let glass = crate::backend::render::glass::current();
                                // Reveal fades all of the glass, its shadow too
                                glass.shadow * glass.reveal
                            };
                            if surface_is_main
                                && shadow_strength > 0.0
                                && matches!(blur, Ok(Some(_)))
                                && casts_shadow
                            {
                                shadow = Some(
                                    crate::backend::render::shadow::ShadowShader::widget_element(
                                        renderer,
                                        states,
                                        {
                                            let g = blur_geo.to_i32_round::<i32>();
                                            Rectangle::<i32, crate::utils::prelude::Local>::new(
                                                (g.loc.x, g.loc.y).into(),
                                                (g.size.w, g.size.h).into(),
                                            )
                                        },
                                        radii,
                                        shadow_strength,
                                        scale.x,
                                        true,
                                    ),
                                );
                            }
                            let clip = radii.iter().any(|r| *r != 0)
                                && should_clip
                                && ClippedSurfaceRenderElement::will_clip(
                                    &surface, scale, geometry, radii,
                                );
                            // surfaces with an image description need the colour
                            // stage of the clipping shader, on every kind of output
                            let color = color::surface_color(states, surface.current_commit());
                            let elem: SurfaceRenderElement<R> =
                                if clip || color.is_some() || converted {
                                    ClippedSurfaceRenderElement::new(
                                        renderer, surface, scale, geometry, radii, clip, color,
                                    )
                                    .into()
                                } else {
                                    surface.into()
                                };
                            if let Some(push_below) = push_below.as_mut()
                                && passed_main
                            {
                                push_below(elem);
                            } else {
                                push_above(elem);
                            }
                        }
                        Ok(None) => {} // surface is not mapped
                        Err(err) => {
                            warn!("Failed to import surface: {}", err);
                        }
                    };
                }
            }

            if surface == main_surface {
                passed_main = true;
            }

            if let Ok(Some(elem)) = blur {
                if let Some(push_below) = push_below.as_mut()
                    && passed_main
                {
                    push_below(elem.into());
                } else {
                    push_above(elem.into());
                }
            }
            if let Some(shadow) = shadow {
                let elem = crate::backend::render::shadow::GlassShadow(shadow);
                if let Some(push_below) = push_below.as_mut()
                    && passed_main
                {
                    push_below(elem.into());
                } else {
                    push_above(elem.into());
                }
            }
        },
        |_, _, _| true,
    );
}
