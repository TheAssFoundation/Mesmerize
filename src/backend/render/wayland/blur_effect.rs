use std::{
    borrow::{Borrow, BorrowMut},
    cell::RefCell,
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use glam::{Affine2, Mat3, Vec2};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, BlitFrame, Color32F, ContextId, Frame, FrameContext, ImportAll, ImportMem, Offscreen,
            Renderer, Texture, TextureFilter,
            element::{Element, Id, Kind, RenderElement},
            gles::{
                GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform,
                UniformName, UniformType, UniformValue, ffi,
            },
            sync::SyncPoint,
            utils::{CommitCounter, DamageSet, RendererSurfaceStateUserData, import_surface},
        },
    },
    utils::{
        Buffer, Logical, Physical, Point, Rectangle, Scale, Size, Transform, user_data::UserDataMap,
    },
    wayland::compositor::SurfaceData,
};
use cosmic_comp_color::primaries::{BT709, rgb_to_rgb};
use tracing::{info, trace, warn};

use crate::{
    backend::render::{
        pointer_glass,
        color, element::AsGlowRenderer, glass,
        materials::{self, Material, Pattern},
        wayland::clipped_surface::CLIPPING_SHADER,
    },
    wayland::handlers::background_effect::ComputedBlurRegionCachedState,
};

pub static BLUR_DOWNSAMPLE_SHADER: &str = include_str!("../shaders/blur_downsample.frag");
pub static BLUR_UPSAMPLE_SHADER: &str = include_str!("../shaders/blur_upsample.frag");

const NOISE: f32 = 0.03;
const MAX_STEPS: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq)]
struct BlurParameters {
    passes: usize,
    offset: f64,
    extended_radius: i32,
}

static BLUR_PARAMS: LazyLock<Vec<BlurParameters>> = LazyLock::new(|| {
    let mut params = Vec::new();

    let mut remaining_steps = MAX_STEPS as isize;
    let offsets = [
        // min offset, max offset, extended radius to avoid artifacts
        (1.0, 2.0, 10),
        (2.0, 3.0, 20),
        (2.0, 5.0, 50),
        (3.0, 8.0, 150),
    ];

    let sum = offsets.iter().map(|(min, max, _)| *max - *min).sum::<f64>();
    for (i, (min, max, extended_radius)) in offsets.into_iter().enumerate() {
        let mut iter_num = f64::ceil((max - min) / sum * (MAX_STEPS as f64)) as usize;
        remaining_steps -= iter_num as isize;

        if remaining_steps < 0 {
            iter_num = iter_num.saturating_add_signed(remaining_steps);
        }

        let diff = max - min;
        for j in 1..=iter_num {
            params.push(BlurParameters {
                passes: i + 1,
                offset: min + (diff / iter_num as f64) * j as f64,
                extended_radius,
            });
        }
    }

    trace!("Computed blur values: {:#?}", &params);
    params
});

#[derive(Debug, Clone)]
pub struct BlurShaders {
    down: GlesTexProgram,
    up: GlesTexProgram,
    /// The draw shader of the blurred copy: clipping, colour stage and the Mesmerize glass lens.
    lens: GlesTexProgram,
}

impl BlurShaders {
    pub fn compile(renderer: &mut GlesRenderer) -> Result<BlurShaders, GlesError> {
        let up = renderer.compile_custom_texture_shader(
            BLUR_UPSAMPLE_SHADER,
            &[
                UniformName::new("half_pixel", UniformType::_2f),
                UniformName::new("offset", UniformType::_1f),
            ],
        )?;
        let down = renderer.compile_custom_texture_shader(
            BLUR_DOWNSAMPLE_SHADER,
            &[
                UniformName::new("half_pixel", UniformType::_2f),
                UniformName::new("offset", UniformType::_1f),
            ],
        )?;

        let lens = renderer.compile_custom_texture_shader(
            materials::lens_shader(CLIPPING_SHADER, glass::LENS_UNIFORMS),
            &draw_uniform_names(),
        )?;

        Ok(BlurShaders { up, down, lens })
    }

    pub fn get<R: AsGlowRenderer>(renderer: &R) -> Self {
        Borrow::<GlesRenderer>::borrow(renderer.glow_renderer())
            .egl_context()
            .user_data()
            .get::<BlurShaders>()
            .expect("Custom Shaders not initialized")
            .clone()
    }
}

/// The uniforms of the draw shaders, the lens and the materials alike.
fn draw_uniform_names() -> Vec<UniformName<'static>> {
    [
        ("geo_size", UniformType::_2f),
        ("corner_radius", UniformType::_4f),
        ("input_to_geo", UniformType::Matrix3x3),
        ("noise", UniformType::_1f),
        ("lens", UniformType::_4f),
        ("lens2", UniformType::_4f),
        ("lens3", UniformType::_4f),
        ("lens4", UniformType::_4f),
        ("lens5", UniformType::_4f),
        ("mat", UniformType::_4f),
        ("mat_to_srgb", UniformType::Matrix3x3),
        ("mat_from_srgb", UniformType::Matrix3x3),
        ("mat_noise", UniformType::_1i),
        ("mat_bake0", UniformType::_1i),
        ("mat_bake1", UniformType::_1i),
        ("mat_bake2", UniformType::_1i),
        ("mat_bake_size", UniformType::_2f),
        ("mat_layer", UniformType::_1f),
        ("glass_mask", UniformType::_1i),
        ("glass_shadow", UniformType::_1f),
    ]
    .into_iter()
    .map(|(name, ty)| UniformName::new(name, ty))
    .chain(color::uniform_names())
    .collect()
}

/// What the materials keep on the GPU, made when it is first needed.
#[derive(Default)]
pub struct MaterialShaders(RefCell<MaterialCache>);

#[derive(Default)]
struct MaterialCache {
    /// `None`: it does not compile here.
    programs: HashMap<(Material, Pattern), Option<GlesTexProgram>>,
    /// The noise table that all stones read (noise.glsl).
    noise: Option<GlesTexture>,
    /// The patterns drawn into textures (bake.glsl), one entry per output scale.
    baked: Vec<Baked>,
    last_bake: Option<Instant>,
}

/// The pattern of one stone at one output scale. Texel n is pixel n of every surface it is on, so one entry
/// serves them all, and it is as large as the largest of them.
#[derive(Debug, Clone)]
struct Baked {
    material: Material,
    scale: f64,
    size: Size<i32, Buffer>,
    layers: Vec<GlesTexture>,
    used: Instant,
}

/// Patterns grow in steps of this many pixels, so that a window being resized rarely needs a new one.
const BAKE_STEP: i32 = 1024;
/// Larger surfaces have their pattern worked out per pixel.
const BAKE_MAX: i32 = 8192;
/// Between two of these the pattern is worked out per pixel, which looks the same: a scale or a size that
/// changes with every frame must not draw a new texture for every frame.
const BAKE_PAUSE: Duration = Duration::from_millis(250);
/// Patterns nothing has asked for in this time are dropped when another is made.
const BAKE_KEEP: Duration = Duration::from_secs(20);

/// What a stone is drawn with: the program and the textures for the units from 1.
struct Stone {
    program: GlesTexProgram,
    textures: Vec<GlesTexture>,
    /// Logical pixels that the pattern textures cover.
    covers: (f32, f32),
}

impl MaterialShaders {
    /// How to draw `material` on a surface of `size` pixels, or `None` if this driver refuses it (the lens
    /// is drawn instead). `bake`: its pattern may come from a texture.
    fn get<R: AsGlowRenderer>(
        renderer: &mut R,
        material: Material,
        size: Size<i32, Buffer>,
        scale: f64,
        bake: bool,
    ) -> Option<Stone> {
        let gles = BorrowMut::<GlesRenderer>::borrow_mut(renderer.glow_renderer_mut());
        // taken out while the renderer is busy with it
        let mut cache = gles.egl_context().user_data().get::<MaterialShaders>()?.0.take();
        let stone = cache.stone(gles, material, size, scale, bake);
        if let Some(shaders) = gles.egl_context().user_data().get::<MaterialShaders>() {
            shaders.0.replace(cache);
        }
        stone
    }
}

impl MaterialCache {
    fn stone(
        &mut self,
        gles: &mut GlesRenderer,
        material: Material,
        size: Size<i32, Buffer>,
        scale: f64,
        bake: bool,
    ) -> Option<Stone> {
        if self.noise.is_none() {
            self.noise = noise_texture(gles)
                .inspect_err(|err| warn!("No noise table for the glass materials: {err}"))
                .ok();
        }
        let noise = self.noise.clone()?;
        if bake
            && material.layers() > 0
            && let Some(program) = self.program(gles, material, Pattern::Baked)
            && let Some(baked) = self.baked(gles, material, size, scale)
        {
            let covers = (baked.size.w as f32 / scale as f32, baked.size.h as f32 / scale as f32);
            let textures = std::iter::once(noise).chain(baked.layers).collect();
            return Some(Stone { program, textures, covers });
        }
        let program = self.program(gles, material, Pattern::Direct)?;
        Some(Stone { program, textures: vec![noise], covers: (1.0, 1.0) })
    }

    fn program(
        &mut self,
        gles: &mut GlesRenderer,
        material: Material,
        pattern: Pattern,
    ) -> Option<GlesTexProgram> {
        self.programs
            .entry((material, pattern))
            .or_insert_with(|| {
                let started = Instant::now();
                let source = material.shader(CLIPPING_SHADER, glass::LENS_UNIFORMS, pattern);
                gles.compile_custom_texture_shader(source, &draw_uniform_names())
                    .inspect(|_| {
                        info!("Glass material {} ({pattern:?}) compiled in {:?}", material.key(), started.elapsed())
                    })
                    .inspect_err(|err| {
                        warn!("Glass material {} ({pattern:?}) does not compile: {err}", material.key())
                    })
                    .ok()
            })
            .clone()
    }

    /// The textures of `material` for a surface of `size` pixels, drawn now if there are none that fit.
    fn baked(
        &mut self,
        gles: &mut GlesRenderer,
        material: Material,
        size: Size<i32, Buffer>,
        scale: f64,
    ) -> Option<Baked> {
        let now = Instant::now();
        let known = self.baked.iter().position(|b| b.material == material && b.scale == scale);
        let old = known.map_or(Size::default(), |n| self.baked[n].size);
        if let Some(n) = known
            && size.w <= old.w
            && size.h <= old.h
        {
            self.baked[n].used = now;
            return Some(self.baked[n].clone());
        }
        let step = |new: i32, old: i32| ((new + BAKE_STEP - 1) / BAKE_STEP * BAKE_STEP).max(old);
        let size = Size::<i32, Buffer>::from((step(size.w, old.w), step(size.h, old.h)));
        if size.w > BAKE_MAX
            || size.h > BAKE_MAX
            || self.last_bake.is_some_and(|at| now - at < BAKE_PAUSE)
        {
            return None;
        }
        self.last_bake = Some(now);
        let program = self.program(gles, material, Pattern::Bake)?;
        let layers = bake(gles, &program, self.noise.as_ref()?, material, size, scale)
            .inspect_err(|err| warn!("Glass material {} is not kept in textures: {err}", material.key()))
            .ok()?;
        info!(
            "Glass material {} at {scale}: {} textures of {}x{} in {:?}",
            material.key(),
            layers.len(),
            size.w,
            size.h,
            now.elapsed()
        );
        let baked = Baked { material, scale, size, layers, used: now };
        self.baked.retain(|b| {
            b.material == material && b.scale != scale && now - b.used < BAKE_KEEP
        });
        self.baked.push(baked.clone());
        Some(baked)
    }

    /// Whatever is kept for stones other than `material` is no longer needed.
    fn forget_others(&mut self, material: Option<Material>) {
        self.baked.retain(|b| Some(b.material) == material);
    }
}

impl MaterialShaders {
    /// Free the patterns of the stones that are no longer chosen.
    fn keep_only<R: AsGlowRenderer>(renderer: &R, material: Option<Material>) {
        let gles = Borrow::<GlesRenderer>::borrow(renderer.glow_renderer());
        if let Some(shaders) = gles.egl_context().user_data().get::<MaterialShaders>()
            && let Ok(mut cache) = shaders.0.try_borrow_mut()
        {
            cache.forget_others(material);
        }
    }
}

fn noise_texture(gles: &mut GlesRenderer) -> Result<GlesTexture, GlesError> {
    let size = Size::<i32, Buffer>::from(materials::NOISE_SIZE);
    let texture = gles.import_memory(&materials::noise_table(), Fourcc::Abgr8888, size, false)?;
    gles.with_context(|gl| unsafe {
        gl.BindTexture(ffi::TEXTURE_2D, texture.tex_id());
        texture_parameters(gl, ffi::NEAREST, ffi::REPEAT);
        gl.BindTexture(ffi::TEXTURE_2D, 0);
    })?;
    Ok(texture)
}

/// The outline of a pointer shape as a texture.
pub fn mask_texture<R: AsGlowRenderer>(
    renderer: &mut R,
    mask: &pointer_glass::Mask,
    size: Size<i32, Buffer>,
) -> Result<GlesTexture, GlesError> {
    let gles = BorrowMut::<GlesRenderer>::borrow_mut(renderer.glow_renderer_mut());
    let texture = gles.import_memory(&mask.rgba, Fourcc::Abgr8888, size, false)?;
    gles.with_context(|gl| unsafe {
        gl.BindTexture(ffi::TEXTURE_2D, texture.tex_id());
        texture_parameters(gl, ffi::LINEAR, ffi::CLAMP_TO_EDGE);
        gl.BindTexture(ffi::TEXTURE_2D, 0);
    })?;
    Ok(texture)
}

unsafe fn texture_parameters(gl: &ffi::Gles2, filter: u32, wrap: u32) {
    unsafe {
        gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_MIN_FILTER, filter as i32);
        gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_MAG_FILTER, filter as i32);
        gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_WRAP_S, wrap as i32);
        gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_WRAP_T, wrap as i32);
    }
}

/// Bind the textures of a stone to the units from 1; unit 0 stays the current one.
fn bind_textures(gl: &ffi::Gles2, textures: &[GlesTexture]) {
    unsafe {
        for (unit, texture) in (ffi::TEXTURE1..).zip(textures) {
            gl.ActiveTexture(unit);
            gl.BindTexture(ffi::TEXTURE_2D, texture.tex_id());
        }
        gl.ActiveTexture(ffi::TEXTURE0);
    }
}

/// Draw the pattern of `material` into its textures: pixel n of a surface at output `scale` is texel n.
fn bake(
    gles: &mut GlesRenderer,
    program: &GlesTexProgram,
    noise: &GlesTexture,
    material: Material,
    size: Size<i32, Buffer>,
    scale: f64,
) -> Result<Vec<GlesTexture>, GlesError> {
    let area = Rectangle::from_size(size.to_logical(1, Transform::Normal).to_physical(1));
    (0..material.layers())
        .map(|layer| {
            let mut texture: GlesTexture = gles.create_buffer(Fourcc::Abgr8888, size)?;
            let mut target = gles.bind(&mut texture)?;
            let mut frame = gles.render(&mut target, area.size, Transform::Normal)?;
            frame.with_context(|gl| bind_textures(gl, std::slice::from_ref(noise)))?;
            // The input is not looked at. All of the target is opaque: what is in the alpha is not coverage.
            frame.render_texture_from_to(
                noise,
                Rectangle::from_size(noise.size().to_f64()),
                area,
                &[area],
                &[area],
                Transform::Normal,
                1.0,
                Some(program),
                &[
                    Uniform::new("mat", [1.0, 1.0, 1.0, (1.0 / scale) as f32]),
                    Uniform::new("mat_noise", UniformValue::_1i(1)),
                    Uniform::new("mat_layer", layer as f32),
                    Uniform::new("geo_size", ((size.w as f64 / scale) as f32, (size.h as f64 / scale) as f32)),
                ],
            )?;
            let sync = frame.finish()?;
            drop(target);
            gles.wait(&sync)?;
            gles.with_context(|gl| unsafe {
                gl.BindTexture(ffi::TEXTURE_2D, texture.tex_id());
                texture_parameters(gl, ffi::LINEAR, ffi::CLAMP_TO_EDGE);
                gl.BindTexture(ffi::TEXTURE_2D, 0);
            })?;
            Ok(texture)
        })
        .collect()
}

type BlurTexture<T> = Mutex<Option<T>>;

#[derive(Debug)]
pub struct BlurState {
    pub id: Id,
    pub renderer_id: Option<ContextId<GlesTexture>>,
    pub src: Size<f64, Buffer>,
    pub offset: f64,
    pub passes: usize,
    pub region: Vec<Rectangle<i32, Logical>>,
    /// The lens uniforms last drawn with: a change is damage.
    pub lens: [[f32; 4]; 5],
    pub material: Option<Material>,
    /// The mask of the pointer shape last drawn.
    pub mask: Option<u32>,
    /// The commit of the clock's surface last drawn.
    pub digits: Option<CommitCounter>,
    pub commit: CommitCounter,
}

unsafe impl Send for BlurState {}
unsafe impl Sync for BlurState {}

impl Default for BlurState {
    fn default() -> Self {
        BlurState {
            id: Id::new(),
            renderer_id: None,
            src: Size::new(0., 0.),
            offset: 0.,
            passes: 0,
            region: Vec::new(),
            lens: [[0.; 4]; 5],
            material: None,
            mask: None,
            digits: None,
            commit: CommitCounter::default(),
        }
    }
}

pub struct BlurElement {
    id: Id,
    commit: CommitCounter,
    src: Size<f64, Buffer>,
    extended_offset: Point<f64, Logical>,
    geometry: Rectangle<f64, Logical>,
    scaling_shaders: BlurShaders,
    render_shader: GlesTexProgram,
    /// The stone's textures, for the units from 1.
    textures: Vec<GlesTexture>,
    region: Vec<Rectangle<i32, Logical>>,
    offset: f64,
    passes: usize,
    uniforms: Vec<Uniform<'static>>,
}

impl BlurElement {
    pub fn from_state<R: ImportAll + AsGlowRenderer>(
        renderer: &mut R,
        state: &mut BlurState,
        geometry: Rectangle<f64, Logical>,
        output_scale: f64,
        radii: [u8; 4],
        strength: usize,
    ) -> Result<Option<Self>, R::Error> {
        let region = vec![Rectangle::from_size(geometry.size.to_i32_round())];

        Self::internal(
            renderer,
            state,
            geometry,
            &region,
            output_scale,
            radii,
            strength,
        )
    }

    pub fn from_surface<R: ImportAll + AsGlowRenderer>(
        renderer: &mut R,
        states: &SurfaceData,
        geometry: Rectangle<f64, Logical>,
        output_scale: f64,
        radii: [u8; 4],
        strength: usize,
    ) -> Result<Option<Self>, R::Error> {
        let mut blur_region_state = states.cached_state.get::<ComputedBlurRegionCachedState>();
        let Some(region) = blur_region_state.current().blur_region.as_ref() else {
            return Ok(None);
        };

        let state = states
            .data_map
            .get_or_insert_threadsafe::<Mutex<BlurState>, _>(Default::default);

        Self::internal(
            renderer,
            &mut state.lock().unwrap(),
            geometry,
            region,
            output_scale,
            radii,
            strength,
        )
    }

    /// Glass behind a surface that did not ask for it (a desktop widget): the whole `geometry`.
    /// `None` when the surface has its own blur region, which `from_surface` handles.
    pub fn forced<R: ImportAll + AsGlowRenderer>(
        renderer: &mut R,
        states: &SurfaceData,
        geometry: Rectangle<f64, Logical>,
        output_scale: f64,
        radii: [u8; 4],
        strength: usize,
        look: glass::Look,
    ) -> Result<Option<Self>, R::Error> {
        if states
            .cached_state
            .get::<ComputedBlurRegionCachedState>()
            .current()
            .blur_region
            .is_some()
        {
            return Ok(None);
        }
        let state = states
            .data_map
            .get_or_insert_threadsafe::<Mutex<BlurState>, _>(Default::default);
        let region = vec![Rectangle::from_size(geometry.size.to_i32_round())];
        Self::internal_look(
            renderer,
            &mut state.lock().unwrap(),
            geometry,
            &region,
            output_scale,
            radii,
            strength,
            look,
        )
    }

    /// The glass body of the kite pointer: `geometry` is the pointer image's rectangle, `mask` its outline and
    /// the thickness of a shape that is not the arrow.
    pub fn kite<R: ImportAll + AsGlowRenderer>(
        renderer: &mut R,
        state: &mut BlurState,
        geometry: Rectangle<f64, Logical>,
        output_scale: f64,
        strength: usize,
        (mask, thickness): (GlesTexture, Option<f32>),
    ) -> Result<Option<Self>, R::Error> {
        let region = vec![Rectangle::from_size(geometry.size.to_i32_ceil())];
        let look = glass::Look { mask: thickness, ..glass::Look::KITE };
        // another shape or frame may have the same uniforms
        let id = Some(mask.tex_id());
        if state.mask != id {
            state.mask = id;
            state.commit.increment();
        }
        let mut element =
            Self::internal_look(renderer, state, geometry, &region, output_scale, [0; 4], strength, look)?;
        if let Some(element) = element.as_mut() {
            element.textures.push(mask);
            element.uniforms.push(Uniform::new("glass_mask", UniformValue::_1i(element.textures.len() as i32)));
        }
        Ok(element)
    }

    /// The clock: `geometry` is that of its surface, whose buffer is the shape of the digits, not a picture (see
    /// `glass::CLOCK`).
    pub fn clock<R: ImportAll + AsGlowRenderer>(
        renderer: &mut R,
        states: &SurfaceData,
        geometry: Rectangle<f64, Logical>,
        output_scale: f64,
        strength: usize,
    ) -> Result<Option<Self>, R::Error>
    where
        R::TextureId: Clone + 'static,
    {
        import_surface(renderer, states)?;
        let context = renderer.context_id();
        let Some((mask, commit)) = states.data_map.get::<RendererSurfaceStateUserData>().and_then(|data| {
            let data = data.lock().unwrap();
            Some((data.texture(context)?.clone(), data.current_commit()))
        }) else {
            return Ok(None);
        };
        let gl_context = renderer.glow_renderer().context_id();
        let Some(mask) = R::tex_to_gl(&gl_context, &mask) else { return Ok(None) };
        BorrowMut::<GlesRenderer>::borrow_mut(renderer.glow_renderer_mut())
            .with_context(|gl| unsafe {
                gl.BindTexture(ffi::TEXTURE_2D, mask.tex_id());
                texture_parameters(gl, ffi::LINEAR, ffi::CLAMP_TO_EDGE);
                gl.BindTexture(ffi::TEXTURE_2D, 0);
            })
            .map_err(R::from_gles_error)?;
        let state = states.data_map.get_or_insert_threadsafe::<Mutex<BlurState>, _>(Default::default);
        let mut state = state.lock().unwrap();
        if state.digits != Some(commit) {
            state.digits = Some(commit);
            state.commit.increment();
        }
        let region = vec![Rectangle::from_size(geometry.size.to_i32_ceil())];
        let look = glass::Look::clock(geometry.size.h);
        let mut element =
            Self::internal_look(renderer, &mut state, geometry, &region, output_scale, [0; 4], strength, look)?;
        if let Some(element) = element.as_mut() {
            element.textures.push(mask);
            element.uniforms.push(Uniform::new("glass_mask", UniformValue::_1i(element.textures.len() as i32)));
        }
        Ok(element)
    }

    pub fn internal<R: ImportAll + AsGlowRenderer>(
        renderer: &mut R,
        state: &mut BlurState,
        geometry: Rectangle<f64, Logical>,
        region: &Vec<Rectangle<i32, Logical>>,
        output_scale: f64,
        radii: [u8; 4],
        strength: usize,
    ) -> Result<Option<Self>, R::Error> {
        Self::internal_look(
            renderer,
            state,
            geometry,
            region,
            output_scale,
            radii,
            strength,
            glass::Look::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn internal_look<R: ImportAll + AsGlowRenderer>(
        renderer: &mut R,
        state: &mut BlurState,
        geometry: Rectangle<f64, Logical>,
        region: &Vec<Rectangle<i32, Logical>>,
        output_scale: f64,
        radii: [u8; 4],
        strength: usize,
        look: glass::Look,
    ) -> Result<Option<Self>, R::Error> {
        if strength == 0 || geometry.size.w == 0. || geometry.size.h == 0. {
            return Ok(None);
        }

        let geo = geometry.to_physical_precise_round(output_scale);
        let mut extended_geo = geo;
        let radius = BLUR_PARAMS[(strength + 2).min(MAX_STEPS - 1)].extended_radius as f64;
        extended_geo.loc -= Point::<f64, Physical>::new(radius, radius);
        extended_geo.size += Size::<f64, Physical>::new(radius, radius).upscale(2.);

        // compute input_to_geo so that it crops the extended capture radius
        let geo_scale = {
            let Scale { x, y } = geo.size / extended_geo.size;
            Affine2::from_scale(Vec2::new(x as f32, y as f32)).inverse()
        };
        let geo_translation = {
            let offset = geo.loc - extended_geo.loc;
            Affine2::from_translation(-Vec2::new(
                (offset.x / extended_geo.size.w) as f32,
                (offset.y / extended_geo.size.h) as f32,
            ))
        };
        let input_to_geo = Mat3::from(geo_scale * geo_translation);

        let mut glass = glass::current().for_look(look);
        let mut render_shader = BlurShaders::get(renderer).lens;
        let mut textures = Vec::new();
        let mut covers = (1.0, 1.0);
        MaterialShaders::keep_only(renderer, glass.material);
        if let Some(material) = glass.material {
            let pixels = Size::from((geo.size.w.ceil() as i32, geo.size.h.ceil() as i32));
            match MaterialShaders::get(renderer, material, pixels, output_scale, !look.kite && look.text.is_none()) {
                Some(stone) => {
                    render_shader = stone.program;
                    textures = stone.textures;
                    covers = stone.covers;
                }
                None => {
                    glass.lens = true;
                    glass.material = None;
                }
            }
        }
        if glass.sweeping() {
            glass::note_sweep();
        }
        let (lens1, lens2) = glass.uniforms((radius / output_scale) as f32);
        let lens = [lens1, lens2, glass.uniforms3(look), look.tint, glass.material_uniform(look, output_scale)];
        let uniforms = vec![
            Uniform::new("lens", lens[0]),
            Uniform::new("lens2", lens[1]),
            Uniform::new("lens3", lens[2]),
            Uniform::new("lens4", lens[3]),
            Uniform::new("mat", lens[4]),
            Uniform::new("geo_size", (geometry.size.w as f32, geometry.size.h as f32)),
            Uniform::new(
                "corner_radius",
                [
                    radii[0] as f32,
                    radii[1] as f32,
                    radii[2] as f32,
                    radii[3] as f32,
                ],
            ),
            Uniform::new(
                "input_to_geo",
                UniformValue::Matrix3x3 {
                    matrices: vec![*AsRef::<[f32; 9]>::as_ref(&input_to_geo)],
                    transpose: false,
                },
            ),
            Uniform::new("noise", UniformValue::_1f(NOISE)),
            Uniform::new("glass_shadow", glass.text_shadow()),
            Uniform::new("mat_noise", UniformValue::_1i(1)),
            Uniform::new("mat_bake0", UniformValue::_1i(2)),
            Uniform::new("mat_bake1", UniformValue::_1i(3)),
            Uniform::new("mat_bake2", UniformValue::_1i(4)),
            Uniform::new("mat_bake_size", covers),
        ]
        .into_iter()
        // blurred content is already in the compositor's colour space
        .chain(color::uniforms(None))
        .collect::<Vec<_>>();

        let geometry = extended_geo.to_logical(output_scale);
        let extended_offset = Point::<f64, Physical>::new(radius, radius).to_logical(output_scale);

        let renderer_id = renderer.glow_renderer().context_id();
        let src = geometry.size.to_buffer(output_scale, Transform::Normal);
        let params = &BLUR_PARAMS[strength.min(MAX_STEPS - 1)];

        let dirty = !(state
            .renderer_id
            .as_ref()
            .is_some_and(|id| id == &renderer_id)
            && state.offset == params.offset
            && state.passes == params.passes
            && &state.region == region
            && state.lens == lens
            && state.material == glass.material
            && state.src == src);

        state.renderer_id = Some(renderer_id);
        state.offset = params.offset;
        state.passes = params.passes;
        state.region = region.clone();
        state.lens = lens;
        state.material = glass.material;
        state.src = src;
        if dirty {
            state.commit.increment();
        }

        Ok(Some(BlurElement {
            id: state.id.clone(),
            commit: state.commit,
            src,
            geometry,
            extended_offset,
            scaling_shaders: BlurShaders::get(renderer),
            render_shader,
            textures,
            offset: state.offset,
            passes: state.passes,
            region: region
                .iter()
                .cloned()
                .map(|mut rect| {
                    rect.loc += extended_offset.to_i32_round();
                    rect
                })
                .collect(),
            uniforms,
        }))
    }
}

impl Element for BlurElement {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        self.commit
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size(self.src)
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geometry.to_physical_precise_round(scale)
    }

    fn transform(&self) -> Transform {
        Transform::Normal
    }

    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        if self.commit.distance(commit).is_none_or(|d| d > 0) {
            DamageSet::from_slice(&[Rectangle::new(
                self.extended_offset.to_physical_precise_round(scale),
                self.geometry.size.to_physical_precise_round(scale)
                    - self
                        .extended_offset
                        .to_size()
                        .upscale(2.)
                        .to_physical_precise_round(scale),
            )])
        } else {
            DamageSet::default()
        }
    }

    fn alpha(&self) -> f32 {
        1.0
    }

    fn kind(&self) -> Kind {
        Kind::default()
    }

    fn is_framebuffer_effect(&self) -> bool {
        true
    }
}

impl<R: Renderer + AsGlowRenderer> RenderElement<R> for BlurElement
where
    R::TextureId: Send + 'static,
{
    fn capture_framebuffer(
        &self,
        frame: &mut <R>::Frame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), <R>::Error> {
        let transform = frame.transformation();
        let tex_size = self.src.to_i32_round();
        let glow_frame = <R as AsGlowRenderer>::glow_frame_mut(frame);
        let gles_frame = BorrowMut::<GlesFrame<'_, '_>>::borrow_mut(glow_frame);
        let mut renderer = gles_frame.renderer();

        let format = capture_format();
        let texture_ref = cache.get_or_insert_threadsafe(BlurTexture::<R::TextureId>::default);
        let mut texture_entry = texture_ref.lock().unwrap();
        if texture_entry.as_ref().is_some_and(|tex| {
            tex.size() != tex_size
                // also a texture of the other format: HDR was switched on or off
                || !R::tex_to_gl(&renderer.as_ref().context_id(), tex)
                    .is_some_and(|tex| tex.format() == Some(format))
        }) {
            texture_entry.take();
        }
        if texture_entry.is_none() {
            let gl_texture = renderer
                .as_mut()
                .create_buffer(format, tex_size)
                .map_err(R::from_gles_error)?;
            *texture_entry = Some(R::tex_from_gl(&renderer.as_ref().context_id(), gl_texture));
        }

        let mut texture = R::tex_to_gl(
            &renderer.as_ref().context_id(),
            texture_entry.as_ref().unwrap(),
        )
        .unwrap();
        let mut off_texture = renderer
            .as_mut()
            .create_buffer(format, tex_size)
            .map_err(R::from_gles_error)?;
        std::mem::drop(renderer);

        let sync = blit_from_active_fb(gles_frame, src, dst, transform, &mut texture)
            .map_err(R::from_gles_error)?;
        gles_frame.wait(&sync).map_err(R::from_gles_error)?;

        let mut textures = [&mut texture, &mut off_texture];
        render_blur(
            gles_frame.renderer().as_mut(),
            &self.scaling_shaders,
            &mut textures,
            self.offset,
            self.passes,
        )
        .map_err(R::from_gles_error)?;

        Ok(())
    }

    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), R::Error> {
        let src_to_geo = self.geometry.size / self.src;
        let src_log = src
            .upscale(src_to_geo)
            .to_logical(1., Transform::Normal, &Size::default());
        let scale = dst.size.to_f64() / src_log.size;

        let damage = self
            .region
            .iter()
            .flat_map(|rect| {
                let mut rect = rect.to_f64().intersection(src_log)?;
                rect.loc -= src_log.loc;
                Some(rect.to_physical_precise_round(scale))
            })
            .flat_map(|rect| damage.iter().flat_map(move |r| r.intersection(rect)))
            .collect::<Vec<_>>();
        let cache = cache.expect("Framebuffer element without cache?");
        let Some(texture) = cache.get::<BlurTexture<R::TextureId>>() else {
            return Err(R::from_gles_error(GlesError::BlitError));
        };
        let texture_ref = texture.lock().unwrap();

        if let Some(tex) = texture_ref.as_ref() {
            // the primaries belong to the target of the frame, which is only certain while drawing
            let primaries = color::target().primaries;
            let matrix = |name, from, to| {
                let value = UniformValue::Matrix3x3 {
                    matrices: vec![rgb_to_rgb(from, to).to_cols_f32()],
                    transpose: false,
                };
                Uniform::new(name, value)
            };
            let mut uniforms = self.uniforms.clone();
            uniforms.push(matrix("mat_to_srgb", &primaries, &BT709));
            uniforms.push(matrix("mat_from_srgb", &BT709, &primaries));
            let gles_frame = BorrowMut::<GlesFrame>::borrow_mut(<R as AsGlowRenderer>::glow_frame_mut(frame));
            // where the display ends, seen from the centre of the surface
            let display = gles_frame.output_size().to_f64();
            let centre = self.geometry.size.to_point().downscale(2.0);
            let left = src_log.loc.x - dst.loc.x as f64 / scale.x - centre.x;
            let top = src_log.loc.y - dst.loc.y as f64 / scale.y - centre.y;
            uniforms.push(Uniform::new(
                "lens5",
                [
                    left as f32,
                    top as f32,
                    (left + display.w / scale.x) as f32,
                    (top + display.h / scale.y) as f32,
                ],
            ));
            if !self.textures.is_empty() {
                gles_frame
                    .with_context(|gl| bind_textures(gl, &self.textures))
                    .map_err(R::from_gles_error)?;
            }
            gles_frame.override_default_tex_program(self.render_shader.clone(), uniforms);
            frame.render_texture_from_to(
                tex,
                src,
                dst,
                &damage,
                opaque_regions,
                Transform::Normal,
                1.0,
            )?;
            BorrowMut::<GlesFrame>::borrow_mut(<R as AsGlowRenderer>::glow_frame_mut(frame))
                .clear_tex_program_override();
        }
        Ok(())
    }
}

/// Format of the copies of the frame that get blurred: half float where the
/// frame is, so that what is brighter than SDR white stays so behind the blur.
pub fn capture_format() -> Fourcc {
    if color::target().extended {
        Fourcc::Abgr16161616f
    } else {
        Fourcc::Abgr8888
    }
}

pub fn blit_from_active_fb(
    frame: &mut GlesFrame<'_, '_>,
    src: Rectangle<f64, Buffer>,
    dst: Rectangle<i32, Physical>,
    transform: Transform,
    to_texture: &mut GlesTexture,
) -> Result<SyncPoint, GlesError> {
    let tex_size = to_texture.size();
    let tex_size_phys = tex_size.to_logical(1, Transform::Normal).to_physical(1);
    let fb_size = frame.output_size();

    let mut renderer = frame.renderer();
    let mut fb = renderer.as_mut().bind(to_texture)?;
    let sync = {
        let mut subframe = renderer
            .as_mut()
            .render(&mut fb, tex_size_phys, Transform::Normal)?;
        subframe.clear(
            Color32F::TRANSPARENT,
            &[Rectangle::from_size(tex_size_phys)],
        )?;
        subframe.finish()?
    };

    if transform != Transform::Normal {
        // We need to copy to a temporary texture to do an actual
        // render pass with `render_texture_from_to` to do the rotation.
        // dst is in screen space, but we just want to do a 1:1 copy in
        // buffer space from dst of the current fb, so we need to undo any
        // transforms for the blit.
        let dst_phys = transform.transform_rect_in(dst, &fb_size);
        let dst_buffer = dst_phys
            .to_logical(1)
            .to_buffer(1, Transform::Normal, &Size::default());
        let mut tmp_texture = renderer
            .as_mut()
            .create_buffer(capture_format(), dst_buffer.size)?;
        let mut fb_tmp = renderer.as_mut().bind(&mut tmp_texture)?;
        std::mem::drop(renderer);
        frame.wait(&sync)?;

        let sync = frame.blit_to(
            &mut fb_tmp,
            dst_phys,
            Rectangle::from_size(dst_phys.size),
            TextureFilter::Linear,
        )?;
        frame.wait(&sync)?;
        std::mem::drop(fb_tmp);

        // now we bind the target texture with `Transform::Normal`
        // and render the temporary texture with inverse transform
        // into src.
        let mut renderer = frame.renderer();
        let mut frame = renderer
            .as_mut()
            .render(&mut fb, tex_size_phys, Transform::Normal)?;
        frame.wait(&sync)?;
        Frame::render_texture_from_to(
            &mut frame,
            &tmp_texture,
            Rectangle::from_size(dst_buffer.size.to_f64()),
            src.to_logical(1., Transform::Normal, &Size::default())
                .to_physical(1.)
                .to_i32_round(),
            &[Rectangle::from_size(dst.size)],
            &[Rectangle::from_size(dst.size)],
            transform.invert(),
            1.0,
        )?;
        std::mem::drop(tmp_texture);
        frame.finish()
    } else {
        std::mem::drop(renderer);
        frame.wait(&sync)?;
        frame.blit_to(
            &mut fb,
            dst,
            src.to_logical(1., Transform::Normal, &Size::default())
                .to_physical(1.)
                .to_i32_round(),
            TextureFilter::Linear,
        )
    }
}

fn render_blur(
    renderer: &mut GlesRenderer,
    shaders: &BlurShaders,
    textures: &mut [&mut GlesTexture; 2],
    offset: f64,
    passes: usize,
) -> Result<(), GlesError> {
    for i in 0..passes {
        let tex_size = textures[0].size();
        let [src_tex, target_tex] = textures;
        let mut fb = renderer.bind(*target_tex)?;

        let adjusted_tex_size = tex_size.downscale(1 << i);
        let target_tex_size = tex_size
            .downscale(1 << (i + 1))
            .to_logical(1, Transform::Normal)
            .to_physical(1);
        let half_pixel = [
            0.5 / (adjusted_tex_size.w as f32),
            0.5 / (adjusted_tex_size.h as f32),
        ];

        let mut frame = renderer.render(
            &mut fb,
            tex_size.to_logical(1, Transform::Normal).to_physical(1),
            Transform::Normal,
        )?;
        frame.clear(
            Color32F::new(0., 0., 0., 0.),
            &[Rectangle::from_size(
                tex_size.to_logical(1, Transform::Normal).to_physical(1),
            )],
        )?;
        frame.with_context(|gl| unsafe {
            gl.TexParameteri(
                ffi::TEXTURE_2D,
                ffi::TEXTURE_WRAP_S,
                ffi::CLAMP_TO_EDGE as i32,
            );
            gl.TexParameteri(
                ffi::TEXTURE_2D,
                ffi::TEXTURE_WRAP_T,
                ffi::CLAMP_TO_EDGE as i32,
            );
        })?;
        frame.render_texture_from_to(
            src_tex,
            Rectangle::from_size(adjusted_tex_size.to_f64()),
            Rectangle::from_size(target_tex_size),
            &[Rectangle::from_size(target_tex_size)],
            &[Rectangle::from_size(target_tex_size)],
            Transform::Normal,
            1.0,
            Some(&shaders.down),
            &[
                Uniform::new("half_pixel", half_pixel),
                Uniform::new("offset", (offset / (1 << i) as f64) as f32),
            ],
        )?;
        frame.with_context(|gl| unsafe {
            gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_WRAP_S, ffi::REPEAT as i32);
            gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_WRAP_T, ffi::REPEAT as i32);
        })?;
        let sync = frame.finish()?;
        std::mem::drop(fb);
        renderer.wait(&sync)?;

        textures.swap(0, 1);
    }

    for i in 0..passes {
        let tex_size = textures[0].size();
        let [src_tex, target_tex] = textures;
        let mut fb = renderer.bind(*target_tex)?;

        let adjusted_tex_size = tex_size.downscale(1 << (passes - i));
        let target_tex_size = tex_size
            .downscale(1 << (passes - i - 1))
            .to_logical(1, Transform::Normal)
            .to_physical(1);
        let half_pixel = [
            0.5 / (adjusted_tex_size.w as f32),
            0.5 / (adjusted_tex_size.h as f32),
        ];

        let mut frame = renderer.render(
            &mut fb,
            tex_size.to_logical(1, Transform::Normal).to_physical(1),
            Transform::Normal,
        )?;
        frame.clear(
            Color32F::new(0., 0., 0., 0.),
            &[Rectangle::from_size(
                tex_size.to_logical(1, Transform::Normal).to_physical(1),
            )],
        )?;
        frame.with_context(|gl| unsafe {
            gl.TexParameteri(
                ffi::TEXTURE_2D,
                ffi::TEXTURE_WRAP_S,
                ffi::CLAMP_TO_EDGE as i32,
            );
            gl.TexParameteri(
                ffi::TEXTURE_2D,
                ffi::TEXTURE_WRAP_T,
                ffi::CLAMP_TO_EDGE as i32,
            );
        })?;
        frame.render_texture_from_to(
            src_tex,
            Rectangle::from_size(adjusted_tex_size.to_f64()),
            Rectangle::from_size(target_tex_size),
            &[Rectangle::from_size(target_tex_size)],
            &[Rectangle::from_size(target_tex_size)],
            Transform::Normal,
            1.0,
            Some(&shaders.up),
            &[
                Uniform::new("half_pixel", half_pixel),
                Uniform::new("offset", (offset / (1 << (passes - i)) as f64) as f32),
            ],
        )?;
        frame.with_context(|gl| unsafe {
            gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_WRAP_S, ffi::REPEAT as i32);
            gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_WRAP_T, ffi::REPEAT as i32);
        })?;
        let sync = frame.finish()?;
        std::mem::drop(fb);
        renderer.wait(&sync)?;

        textures.swap(0, 1);
    }

    // textures always end up the right way around with `self.texture` containing our final render,
    // since we render PASSES * 2 (downscale and upscale), so the number of swaps is always even.
    Ok(())
}
