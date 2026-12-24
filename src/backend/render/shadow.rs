use std::{borrow::Borrow, cell::RefCell, collections::HashMap};

use glam::{Affine2, Mat3, Vec2};
use smithay::{
    backend::renderer::{
        element::Kind,
        gles::{
            GlesPixelProgram, GlesRenderer, Uniform, UniformValue, element::PixelShaderElement,
        },
    },
    utils::{Coordinate, IsAlive, Point, Rectangle, Size},
};

use crate::{
    backend::render::element::AsGlowRenderer,
    shell::element::CosmicMappedKey,
    utils::prelude::{Local, RectLocalExt},
};

pub static SHADOW_SHADER: &str = include_str!("./shaders/shadow.frag");
pub struct ShadowShader(pub GlesPixelProgram);

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct ShadowParameters {
    geo: Rectangle<i32, Local>,
    scale: f64,
    alpha: f32,
    radius: [u8; 4],
    dark_mode: bool,
    /// Mesmerize: the deeper shadow under a glass surface.
    glass: bool,
}
type ShadowCache = RefCell<HashMap<CosmicMappedKey, (ShadowParameters, PixelShaderElement)>>;

impl ShadowShader {
    pub fn get<R: AsGlowRenderer>(renderer: &R) -> GlesPixelProgram {
        Borrow::<GlesRenderer>::borrow(renderer.glow_renderer())
            .egl_context()
            .user_data()
            .get::<ShadowShader>()
            .expect("Custom Shaders not initialized")
            .0
            .clone()
    }

    pub fn element<R: AsGlowRenderer>(
        renderer: &R,
        key: CosmicMappedKey,
        geo: Rectangle<i32, Local>,
        radius: [u8; 4],
        alpha: f32,
        scale: f64,
        dark_mode: bool,
    ) -> PixelShaderElement {
        let params = ShadowParameters {
            geo,
            scale,
            alpha,
            radius,
            dark_mode,
            glass: false,
        };
        let user_data = Borrow::<GlesRenderer>::borrow(renderer.glow_renderer())
            .egl_context()
            .user_data();

        user_data.insert_if_missing(|| ShadowCache::new(HashMap::new()));
        let mut cache = user_data.get::<ShadowCache>().unwrap().borrow_mut();
        cache.retain(|k, _| k.alive());

        if cache
            .get(&key)
            .filter(|(old_params, _)| &params == old_params)
            .is_none()
        {
            let element = Self::build(renderer, &params);
            cache.insert(key.clone(), (params, element));
        }

        cache.get(&key).unwrap().1.clone()
    }

    /// Mesmerize: the shadow under a glass surface (panel, dock, popup, widget), kept with the surface.
    pub fn widget_element<R: AsGlowRenderer>(
        renderer: &R,
        states: &smithay::wayland::compositor::SurfaceData,
        geo: Rectangle<i32, Local>,
        radius: [u8; 4],
        alpha: f32,
        scale: f64,
        dark_mode: bool,
    ) -> PixelShaderElement {
        type Kept = RefCell<Option<(ShadowParameters, PixelShaderElement)>>;
        let params = ShadowParameters {
            geo,
            scale,
            alpha,
            radius,
            dark_mode,
            glass: true,
        };
        let kept = states.data_map.get_or_insert::<Kept, _>(|| RefCell::new(None));
        let mut kept = kept.borrow_mut();
        if kept.as_ref().is_none_or(|(old, _)| old != &params) {
            let element = Self::build(renderer, &params);
            *kept = Some((params, element));
        }
        kept.as_ref().unwrap().1.clone()
    }

    fn build<R: AsGlowRenderer>(renderer: &R, params: &ShadowParameters) -> PixelShaderElement {
        let ShadowParameters {
            geo,
            scale,
            alpha,
            radius,
            dark_mode,
            glass,
        } = *params;
        let ceil = |logical: f64| (logical * scale).ceil() / scale;

        let mut geo = geo.to_f64();
        let fractional_pixel = scale.ceil() / scale;
        geo.loc.x += fractional_pixel;
        geo.loc.y += fractional_pixel;
        geo.size.w -= fractional_pixel * 2.;
        geo.size.h -= fractional_pixel * 2.;

        let shader = Self::get(renderer);

        let softness = if glass { 36. } else { 25. };
        let spread = 5.;
        let offset = [0., if glass { 12. } else { 5. }];
        let color = [
            0.,
            0.,
            0.,
            match (glass, dark_mode) {
                (true, _) => 0.75,
                (false, true) => 0.45,
                (false, false) => 0.35,
            },
        ];
        let radius = radius.map(|r| ceil(r as f64));

        let width = softness;
        let sigma = width / 2.;
        let width = ceil(sigma * 3.);

        let offset = Point::new(ceil(offset[0]), ceil(offset[1]));
        let spread = ceil(spread.abs()).copysign(spread);
        let offset = offset - Point::new(spread, spread);

        let box_size = if spread >= 0. {
            geo.size + Size::new(spread, spread).upscale(2.)
        } else {
            geo.size - Size::new(-spread, -spread).upscale(2.)
        };

        let win_radius = radius;
        let radius = radius.map(|r| if r > 0. { r.saturating_add(spread) } else { 0. });
        let shader_size = box_size + Size::from((width, width)).upscale(2.);
        let mut shader_geo = Rectangle::new(Point::from((-width, -width)), shader_size);

        let window_geo = Rectangle::new(Point::new(0., 0.) - offset - shader_geo.loc, geo.size);
        let area_size = Vec2::new(shader_geo.size.w as f32, shader_geo.size.h as f32);
        let geo_loc = Vec2::new(-shader_geo.loc.x as f32, -shader_geo.loc.y as f32);
        shader_geo.loc += offset + geo.loc;

        let input_to_geo = Mat3::from(
            Affine2::from_scale(area_size)
                * Affine2::from_translation(Vec2::new(
                    -geo_loc.x / area_size.x,
                    -geo_loc.y / area_size.y,
                )),
        );

        let window_geo_loc = Vec2::new(window_geo.loc.x as f32, window_geo.loc.y as f32);
        let window_input_to_geo = Mat3::from(
            Affine2::from_scale(area_size)
                * Affine2::from_translation(Vec2::new(
                    -window_geo_loc.x / area_size.x,
                    -window_geo_loc.y / area_size.y,
                )),
        );

        let element = PixelShaderElement::new(
            shader,
            shader_geo.to_i32_up().as_logical(),
            None,
            alpha,
            vec![
                Uniform::new("shadow_color", color),
                Uniform::new("sigma", sigma as f32),
                Uniform::new(
                    "input_to_geo",
                    UniformValue::Matrix3x3 {
                        matrices: vec![*AsRef::<[f32; 9]>::as_ref(&input_to_geo)],
                        transpose: false,
                    },
                ),
                Uniform::new("geo_size", [box_size.w as f32, box_size.h as f32]),
                Uniform::new(
                    "corner_radius",
                    [
                        radius[0] as f32,
                        radius[1] as f32,
                        radius[2] as f32,
                        radius[3] as f32,
                    ],
                ),
                Uniform::new(
                    "window_input_to_geo",
                    UniformValue::Matrix3x3 {
                        matrices: vec![*AsRef::<[f32; 9]>::as_ref(&window_input_to_geo)],
                        transpose: false,
                    },
                ),
                Uniform::new(
                    "window_geo_size",
                    [window_geo.size.w as f32, window_geo.size.h as f32],
                ),
                Uniform::new(
                    "window_corner_radius",
                    [
                        win_radius[0] as f32,
                        win_radius[1] as f32,
                        win_radius[2] as f32,
                        win_radius[3] as f32,
                    ],
                ),
            ],
            Kind::Unspecified,
        );

        element
    }
}

/// Mesmerize: the shadow of a glass surface as one of a surface's own render elements.
#[derive(Debug, Clone)]
pub struct GlassShadow(pub PixelShaderElement);

impl smithay::backend::renderer::element::Element for GlassShadow {
    fn id(&self) -> &smithay::backend::renderer::element::Id {
        self.0.id()
    }
    fn current_commit(&self) -> smithay::backend::renderer::utils::CommitCounter {
        self.0.current_commit()
    }
    fn src(&self) -> Rectangle<f64, smithay::utils::Buffer> {
        self.0.src()
    }
    fn geometry(&self, scale: smithay::utils::Scale<f64>) -> Rectangle<i32, smithay::utils::Physical> {
        self.0.geometry(scale)
    }
    fn alpha(&self) -> f32 {
        self.0.alpha()
    }
    fn kind(&self) -> Kind {
        self.0.kind()
    }
    fn damage_since(
        &self,
        scale: smithay::utils::Scale<f64>,
        commit: Option<smithay::backend::renderer::utils::CommitCounter>,
    ) -> smithay::backend::renderer::utils::DamageSet<i32, smithay::utils::Physical> {
        self.0.damage_since(scale, commit)
    }
    fn opaque_regions(
        &self,
        scale: smithay::utils::Scale<f64>,
    ) -> smithay::backend::renderer::utils::OpaqueRegions<i32, smithay::utils::Physical> {
        self.0.opaque_regions(scale)
    }
}

impl<R> smithay::backend::renderer::element::RenderElement<R> for GlassShadow
where
    R: smithay::backend::renderer::Renderer + AsGlowRenderer,
    R::TextureId: Send + 'static,
{
    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, smithay::utils::Buffer>,
        dst: Rectangle<i32, smithay::utils::Physical>,
        damage: &[Rectangle<i32, smithay::utils::Physical>],
        opaque_regions: &[Rectangle<i32, smithay::utils::Physical>],
        cache: Option<&smithay::utils::user_data::UserDataMap>,
    ) -> Result<(), R::Error> {
        smithay::backend::renderer::element::RenderElement::<smithay::backend::renderer::glow::GlowRenderer>::draw(
            &self.0,
            R::glow_frame_mut(frame),
            src,
            dst,
            damage,
            opaque_regions,
            cache,
        )
        .map_err(R::from_gles_error)
    }
}
