use std::{borrow::Borrow, cell::RefCell, collections::HashMap};

use glam::{Affine2, Mat3, Vec2};
use smithay::{
    backend::renderer::{
        element::{Element as _, Kind},
        gles::{
            GlesPixelProgram, GlesRenderer, Uniform, UniformValue, element::PixelShaderElement,
        },
    },
    utils::{Buffer, Coordinate as _, IsAlive, Logical, Physical, Point, Rectangle, Size},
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
    look: ShadowLook,
}

/// How a shadow is drawn. COSMIC has one look for windows, Mesmerize adds the deeper one of glass.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct ShadowLook {
    softness: f64,
    offset_y: f64,
    opacity: f32,
}

impl ShadowLook {
    /// Under a glass surface (panel, dock, popup, widget); its strength is the element's alpha.
    pub const GLASS: Self = ShadowLook {
        softness: 36.,
        offset_y: 12.,
        opacity: 0.75,
    };

    /// COSMIC's own window shadow.
    fn cosmic(dark_mode: bool) -> Self {
        ShadowLook {
            softness: 25.,
            offset_y: 5.,
            opacity: if dark_mode { 0.45 } else { 0.35 },
        }
    }

    /// Under a window. `cosmic`: COSMIC itself draws a shadow here (it leaves tiled windows without).
    /// `strength` (0 to 1) is the glass shadow setting: it moves that shadow towards the glass one, so
    /// the setting reaches every window and 0 is exactly what COSMIC does. `None`: no shadow.
    pub fn window(dark_mode: bool, cosmic: bool, strength: f32) -> Option<Self> {
        let strength = strength.clamp(0., 1.);
        let from = if cosmic {
            Self::cosmic(dark_mode)
        } else if strength > 0. {
            ShadowLook {
                opacity: 0.,
                ..Self::GLASS
            }
        } else {
            return None;
        };
        let t = strength as f64;
        Some(ShadowLook {
            softness: from.softness + (Self::GLASS.softness - from.softness) * t,
            offset_y: from.offset_y + (Self::GLASS.offset_y - from.offset_y) * t,
            opacity: from.opacity + (Self::GLASS.opacity - from.opacity) * strength,
        })
    }
}

/// Where the glass of a surface is and how much of its shadow to draw (0 to 1).
///
/// `area` is the part of the surface that can be glass and `region` its blur region, relative to it. The
/// shadow belongs to the region, not to the surface: a panel that hides itself keeps its surface where it
/// was and slides the region out of it, so a shadow under the surface would stay behind on the screen.
/// Fully visible glass has its whole shadow, glass that is (nearly) gone has none.
pub fn under_glass(
    area: Rectangle<i32, Logical>,
    region: &[Rectangle<i32, Logical>],
    output: Option<Size<i32, Logical>>,
) -> Option<(Rectangle<i32, Logical>, f32)> {
    /// Hidden panels leave a handle of a few pixels: up to this share visible counts as hidden.
    const HIDDEN: f32 = 0.25;
    // A panel that starts can ask for more padding than it is wide: nothing is left of its area then.
    if area.size.w <= 0 || area.size.h <= 0 {
        return None;
    }

    // one side of the region's bounds: slid parts are kept, a region larger than the area is cut to it
    let side = |start: &dyn Fn(&Rectangle<i32, Logical>) -> (i32, i32), whole: i32| {
        let whole = whole as i64;
        let from = region.iter().map(|r| start(r).0 as i64).min()?;
        let to = region
            .iter()
            .map(|r| start(r).0 as i64 + start(r).1 as i64)
            .max()?;
        let (from, to) = if to - from > whole {
            (from.clamp(0, whole), to.clamp(0, whole))
        } else {
            (from.clamp(-whole, whole), to.clamp(-whole, whole * 2))
        };
        (to > from).then_some((from as i32, (to - from) as i32))
    };
    let (x, w) = side(&|r| (r.loc.x, r.size.w), area.size.w)?;
    let (y, h) = side(&|r| (r.loc.y, r.size.h), area.size.h)?;
    let glass = Rectangle::new(area.loc + Point::from((x, y)), Size::from((w, h)));

    let mut visible = glass.intersection(area)?;
    if let Some(output) = output {
        visible = visible.intersection(Rectangle::from_size(output))?;
    }
    let share = (visible.size.w as f32 / w as f32).min(visible.size.h as f32 / h as f32);
    let strength = ((share - HIDDEN) / (1. - HIDDEN)).clamp(0., 1.);
    (strength > 0.).then_some((glass, strength))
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
        look: ShadowLook,
    ) -> PixelShaderElement {
        let params = ShadowParameters {
            geo,
            scale,
            alpha,
            radius,
            look,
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
    ) -> PixelShaderElement {
        type Kept = RefCell<Option<(ShadowParameters, PixelShaderElement)>>;
        let params = ShadowParameters {
            geo,
            scale,
            alpha,
            radius,
            look: ShadowLook::GLASS,
        };
        let kept = states
            .data_map
            .get_or_insert::<Kept, _>(|| RefCell::new(None));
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
            look,
        } = *params;
        let ceil = |logical: f64| (logical * scale).ceil() / scale;

        let mut geo = geo.to_f64();
        let fractional_pixel = scale.ceil() / scale;
        geo.loc.x += fractional_pixel;
        geo.loc.y += fractional_pixel;
        geo.size.w -= fractional_pixel * 2.;
        geo.size.h -= fractional_pixel * 2.;

        let shader = Self::get(renderer);

        let softness = look.softness;
        let spread = 5.;
        let offset = [0., look.offset_y];
        let color = [0., 0., 0., look.opacity];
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

/// Mesmerize: a shadow that can be kept out of some places, so it does not fall on them.
#[derive(Debug, Clone)]
pub struct ShadowElement {
    element: PixelShaderElement,
    /// In the coordinates the element was made with. Tiled windows lie side by side: the shadow of one
    /// belongs in the gaps, not on (or in the glass of) its neighbours.
    keep_out: Vec<Rectangle<i32, Logical>>,
}

impl From<PixelShaderElement> for ShadowElement {
    fn from(element: PixelShaderElement) -> Self {
        ShadowElement {
            element,
            keep_out: Vec::new(),
        }
    }
}

impl ShadowElement {
    pub fn keep_out_of(&mut self, places: Vec<Rectangle<i32, Logical>>) {
        self.keep_out = places;
    }
}

/// A window's place with its rounded corners (top left, top right, bottom right, bottom left), as rectangles:
/// one for the body and one per line of the corners.
pub fn rounded_place(
    place: Rectangle<i32, Logical>,
    radii: [u8; 4],
) -> Vec<Rectangle<i32, Logical>> {
    let most = std::cmp::min(place.size.w, place.size.h) / 2;
    let [top_left, top_right, bottom_right, bottom_left] =
        radii.map(|r| std::cmp::min(i32::from(r), most));
    // how far a corner of radius `r` pulls line `line` (counted from the edge) in
    let inset = |r: i32, line: i32| {
        if line >= r {
            return 0;
        }
        let (r, up) = (r as f64, (r - line) as f64 - 0.5);
        (r - (r * r - up * up).sqrt()).round() as i32
    };
    let (top, bottom) = (
        std::cmp::max(top_left, top_right),
        std::cmp::max(bottom_right, bottom_left),
    );
    let line = |y: i32, left: i32, right: i32| {
        Rectangle::new(
            place.loc + Point::from((left, y)),
            Size::from((place.size.w - left - right, 1)),
        )
    };
    let mut parts = vec![Rectangle::new(
        place.loc + Point::from((0, top)),
        Size::from((place.size.w, place.size.h - top - bottom)),
    )];
    parts.extend((0..top).map(|i| line(i, inset(top_left, i), inset(top_right, i))));
    parts.extend((0..bottom).map(|i| {
        let (left, right) = (inset(bottom_left, i), inset(bottom_right, i));
        line(place.size.h - 1 - i, left, right)
    }));
    parts
}

/// The parts of `damage` (relative to `dst`) outside `keep_out`. `area` is the whole element, `src` the
/// part of it that is drawn at `dst`.
fn outside(
    damage: &[Rectangle<i32, Physical>],
    keep_out: &[Rectangle<i32, Logical>],
    area: Rectangle<i32, Logical>,
    src: Rectangle<f64, Buffer>,
    dst: Rectangle<i32, Physical>,
) -> Vec<Rectangle<i32, Physical>> {
    let scale_x = dst.size.w as f64 / src.size.w;
    let scale_y = dst.size.h as f64 / src.size.h;
    let x = |x: i32| (((x - area.loc.x) as f64 - src.loc.x) * scale_x).round() as i32;
    let y = |y: i32| (((y - area.loc.y) as f64 - src.loc.y) * scale_y).round() as i32;
    let places = keep_out.iter().map(|place| {
        let (left, top) = (x(place.loc.x), y(place.loc.y));
        let (right, bottom) = (x(place.loc.x + place.size.w), y(place.loc.y + place.size.h));
        Rectangle::new((left, top).into(), (right - left, bottom - top).into())
    });
    // most places are far from this shadow
    let near = places.filter(|place| damage.iter().any(|d| d.overlaps(*place)));
    Rectangle::subtract_rects_many_in_place(damage.to_vec(), near)
}

impl smithay::backend::renderer::element::Element for ShadowElement {
    fn id(&self) -> &smithay::backend::renderer::element::Id {
        self.element.id()
    }
    fn current_commit(&self) -> smithay::backend::renderer::utils::CommitCounter {
        self.element.current_commit()
    }
    fn src(&self) -> Rectangle<f64, smithay::utils::Buffer> {
        self.element.src()
    }
    fn geometry(
        &self,
        scale: smithay::utils::Scale<f64>,
    ) -> Rectangle<i32, smithay::utils::Physical> {
        self.element.geometry(scale)
    }
    fn alpha(&self) -> f32 {
        self.element.alpha()
    }
    fn kind(&self) -> Kind {
        self.element.kind()
    }
    fn damage_since(
        &self,
        scale: smithay::utils::Scale<f64>,
        commit: Option<smithay::backend::renderer::utils::CommitCounter>,
    ) -> smithay::backend::renderer::utils::DamageSet<i32, smithay::utils::Physical> {
        self.element.damage_since(scale, commit)
    }
    fn opaque_regions(
        &self,
        scale: smithay::utils::Scale<f64>,
    ) -> smithay::backend::renderer::utils::OpaqueRegions<i32, smithay::utils::Physical> {
        self.element.opaque_regions(scale)
    }
}

impl<R> smithay::backend::renderer::element::RenderElement<R> for ShadowElement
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
        let area = self.element.geometry(1.0.into()).to_logical(1);
        let damage = outside(damage, &self.keep_out, area, src, dst);
        if damage.is_empty() {
            return Ok(());
        }
        smithay::backend::renderer::element::RenderElement::<
            smithay::backend::renderer::glow::GlowRenderer,
        >::draw(
            &self.element,
            R::glow_frame_mut(frame),
            src,
            dst,
            &damage,
            opaque_regions,
            cache,
        )
        .map_err(R::from_gles_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_shadow_follows_the_setting() {
        // 0: exactly COSMIC, with and without its own shadow
        assert_eq!(
            ShadowLook::window(true, true, 0.),
            Some(ShadowLook::cosmic(true))
        );
        assert_eq!(ShadowLook::window(true, false, 0.), None);
        // 1: the glass shadow, for every window
        assert_eq!(ShadowLook::window(true, true, 1.), Some(ShadowLook::GLASS));
        assert_eq!(
            ShadowLook::window(false, false, 1.),
            Some(ShadowLook::GLASS)
        );
        // in between: tiled windows start from nothing, nothing jumps
        let faint = ShadowLook::window(true, false, 0.01).unwrap();
        assert!(faint.opacity > 0. && faint.opacity < 0.01);
        let mut last = 0.;
        for step in 1..=100 {
            let opacity = ShadowLook::window(true, true, step as f32 / 100.)
                .unwrap()
                .opacity;
            assert!(opacity > last);
            last = opacity;
        }
    }

    #[test]
    fn hidden_panel_has_no_shadow() {
        let output = Some(Size::from((2560, 1440)));
        // the panel's surface does not move, its blur region slides out of it
        let area = Rectangle::new((0, 1396).into(), (2560, 40).into());
        let at = |x, y| {
            under_glass(
                area,
                &[Rectangle::new((x, y).into(), (2560, 40).into())],
                output,
            )
        };
        assert_eq!(at(0, 0), Some((area, 1.)));
        assert_eq!(at(0, 36), None); // the 4 px handle
        assert_eq!(at(0, 40), None);
        assert_eq!(at(0, -36), None); // a panel at the top
        // on the way out the shadow goes with the glass and only gets weaker
        let mut last = 1.;
        for y in 0..=40 {
            if let Some((glass, strength)) = at(0, y) {
                assert_eq!(glass.loc.y, 1396 + y);
                assert!(strength <= last);
                last = strength;
            }
        }
        assert!(last < 0.1);
    }

    #[test]
    fn glass_moved_off_the_output_has_no_shadow() {
        let area = Rectangle::new((0, 1436).into(), (2560, 40).into());
        let whole = [Rectangle::from_size(area.size)];
        assert_eq!(under_glass(area, &whole, Some((2560, 1440).into())), None);
        assert_eq!(under_glass(area, &whole, None), Some((area, 1.)));
    }

    #[test]
    fn odd_regions() {
        let area = Rectangle::new((10, 20).into(), (300, 200).into());
        assert_eq!(under_glass(area, &[], None), None);
        // No area, no shadow. In a release build padding can even make the size negative, which ended the session once;
        // a debug build refuses to make such a size, so the test uses an empty one.
        let gone = Rectangle::new((622, 0).into(), Size::from((0, 40)));
        assert_eq!(under_glass(gone, &[Rectangle::from_size(gone.size)], None), None);
        assert_eq!(under_glass(gone, &[Rectangle::from_size(area.size)], None), None);
        // "everything", as clients say it
        let all = [Rectangle::new((0, 0).into(), (i32::MAX, i32::MAX).into())];
        assert_eq!(under_glass(area, &all, None), Some((area, 1.)));
        // glass inside a transparent margin, given in two pieces
        let inner = [
            Rectangle::new((50, 40).into(), (200, 60).into()),
            Rectangle::new((50, 100).into(), (200, 60).into()),
        ];
        let glass = Rectangle::new((60, 60).into(), (200, 120).into());
        assert_eq!(under_glass(area, &inner, None), Some((glass, 1.)));
    }

    #[test]
    fn a_shadow_stays_out_of_the_neighbours() {
        // element at 100,100, 200x100, drawn at 150 %; the neighbour covers its right half
        let area = Rectangle::new((100, 100).into(), (200, 100).into());
        let whole = Rectangle::from_size((200., 100.).into());
        let dst = Rectangle::new((150, 150).into(), (300, 150).into());
        let damage = [Rectangle::from_size(dst.size)];
        let neighbour = [Rectangle::new((200, 0).into(), (500, 500).into())];
        let left = Rectangle::from_size((150, 150).into());
        assert_eq!(outside(&damage, &neighbour, area, whole, dst), vec![left]);
        assert_eq!(outside(&damage, &[], area, whole, dst), damage.to_vec());
        // only the right half is drawn: nothing is left
        let half = Rectangle::new((100., 0.).into(), (100., 100.).into());
        let dst = Rectangle::new((300, 150).into(), (150, 150).into());
        let damage = [Rectangle::from_size(dst.size)];
        assert!(outside(&damage, &neighbour, area, half, dst).is_empty());
    }

    #[test]
    fn a_rounded_place_leaves_its_corners_free() {
        let place = Rectangle::new((10, 20).into(), (100, 80).into());
        let square = rounded_place(place, [0; 4]);
        assert_eq!(square, vec![place]);
        let round = rounded_place(place, [12, 12, 0, 12]);
        let covered = |x: i32, y: i32| round.iter().any(|r| r.contains((x, y)));
        assert!(!covered(10, 20) && !covered(109, 20) && !covered(10, 99)); // rounded corners
        assert!(covered(109, 99)); // the square one
        assert!(covered(60, 20) && covered(10, 60) && covered(60, 99) && covered(14, 24));
        // more radius than there is window
        let small = Rectangle::new((0, 0).into(), (10, 10).into());
        assert!(
            rounded_place(small, [200; 4])
                .iter()
                .all(|r| small.contains_rect(*r))
        );
    }
}
