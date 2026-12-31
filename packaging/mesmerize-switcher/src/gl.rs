//! The drawing: one shader for the cards (perspective, round corners, shadow, dimming) and for icons and titles.

use std::ffi::c_void;

use glow::HasContext;
use khronos_egl as egl;
use resvg::tiny_skia::Pixmap;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Proxy};
use wayland_egl::WlEglSurface;

use crate::buffers::{Dmabuf, DRM_FORMAT_MOD_INVALID};
use crate::carousel::Card;

type Res<T> = Result<T, Box<dyn std::error::Error>>;
type Egl = egl::Instance<egl::Static>;

const VERTEX: &str = "#version 300 es
in vec4 pos; in vec2 at; out vec2 l;
void main() { gl_Position = pos; l = at; }";

// l is the place on the card, from its middle, in pixels of the unscaled card.
const FRAGMENT: &str = "#version 300 es
precision highp float;
in vec2 l; out vec4 o;
uniform sampler2D tex; uniform vec2 half_size; uniform float radius, spread, light, alpha, rim; uniform int mode;
float box(vec2 p, vec2 b, float r) { vec2 q = abs(p) - b + r; return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r; }
void main() {
  vec2 uv = l / (2.0 * half_size) + 0.5;
  if (mode == 0) { o = texture(tex, uv) * alpha; o.rgb *= light; return; }
  // the window is shown at half its size or less: four samples per pixel keep text calm while it moves
  vec2 dx = dFdx(uv) * 0.25, dy = dFdy(uv) * 0.25;
  float d = box(l, half_size, radius), px = max(fwidth(d), 1e-4);
  vec4 c = vec4(0.0);
  if (mode == 1) c = 0.25 * (texture(tex, uv + dx + 0.5 * dy) + texture(tex, uv - 0.5 * dx + dy)
                           + texture(tex, uv - dx - 0.5 * dy) + texture(tex, uv + 0.5 * dx - dy));
  c += vec4(0.055, 0.06, 0.065, 0.80) * (1.0 - c.a);
  c.rgb *= light;
  float line = rim * clamp(1.0 - abs(d / px + 1.0), 0.0, 1.0);
  c = c * (1.0 - line) + vec4(line);
  float s = clamp(1.0 - box(l - vec2(0.0, spread * 0.25), half_size, radius) / spread, 0.0, 1.0);
  vec4 shadow = vec4(0.0, 0.0, 0.0, 0.62 * s * s * s);
  o = mix(shadow, c, clamp(0.5 - d / px, 0.0, 1.0)) * alpha;
}";

pub struct Gl {
    egl: Egl,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
    pub gl: glow::Context,
    image_target: extern "system" fn(u32, *const c_void),
    program: glow::Program,
    vertices: glow::Buffer,
}

/// The switcher's surface while it is open.
pub struct Window {
    native: WlEglSurface,
    surface: egl::Surface,
}

/// A picture on the graphics card. The EGL image, when there is one, belongs to a window's copy.
pub struct Texture {
    tex: glow::Texture,
    image: Option<egl::Image>,
}

impl Gl {
    pub fn new(conn: &Connection) -> Res<Self> {
        let egl = egl::Instance::new(egl::Static);
        let wl = conn.backend().display_ptr() as *mut c_void;
        const PLATFORM_WAYLAND: egl::Enum = 0x31D8;
        let display = unsafe { egl.get_platform_display(PLATFORM_WAYLAND, wl, &[egl::ATTRIB_NONE])? };
        egl.initialize(display)?;
        egl.bind_api(egl::OPENGL_ES_API)?;
        let config = egl
            .choose_first_config(
                display,
                &[
                    egl::SURFACE_TYPE, egl::WINDOW_BIT, egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT,
                    egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, 8, egl::NONE,
                ],
            )?
            .ok_or("no EGL configuration with 8 bits and transparency")?;
        let context = egl.create_context(display, config, None, &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE])?;
        egl.make_current(display, None, None, Some(context))?;
        let image_target = egl.get_proc_address("glEGLImageTargetTexture2DOES").ok_or("no glEGLImageTargetTexture2DOES")?;
        // SAFETY: the extension's documented signature
        let image_target = unsafe { std::mem::transmute::<extern "system" fn(), extern "system" fn(u32, *const c_void)>(image_target) };
        let gl = unsafe {
            glow::Context::from_loader_function(|s| egl.get_proc_address(s).map_or(std::ptr::null(), |p| p as *const c_void))
        };
        let (program, vertices) = unsafe {
            let program = gl.create_program()?;
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, source);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(gl.get_shader_info_log(s).into());
                }
                gl.attach_shader(program, s);
                gl.delete_shader(s);
            }
            gl.bind_attrib_location(program, 0, "pos");
            gl.bind_attrib_location(program, 1, "at");
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program).into());
            }
            let vertices = gl.create_buffer()?;
            gl.use_program(Some(program));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, 24, 0);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 24, 16);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.disable(glow::DITHER);
            (program, vertices)
        };
        Ok(Self { egl, display, config, context, gl, image_target, program, vertices })
    }

    pub fn window(&self, surface: &WlSurface, w: i32, h: i32) -> Res<Window> {
        let native = WlEglSurface::new(surface.id(), w, h)?;
        let surface = unsafe {
            self.egl.create_platform_window_surface(self.display, self.config, native.ptr() as *mut c_void, &[egl::ATTRIB_NONE])?
        };
        self.egl.make_current(self.display, Some(surface), Some(surface), Some(self.context))?;
        // the pace comes from the compositor's frame callbacks, not from waiting in swap
        self.egl.swap_interval(self.display, 0)?;
        Ok(Window { native, surface })
    }

    pub fn resize(&self, win: &Window, w: i32, h: i32) {
        win.native.resize(w, h, 0, 0);
    }

    pub fn close(&self, win: Window) {
        let _ = self.egl.make_current(self.display, None, None, Some(self.context));
        let _ = self.egl.destroy_surface(self.display, win.surface);
    }

    pub fn begin(&self, w: i32, h: i32, dim: f32) {
        unsafe {
            self.gl.viewport(0, 0, w, h);
            self.gl.clear_color(0.0, 0.0, 0.0, dim);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    /// Fails when the graphics card was reset: the program then ends and is started again.
    pub fn swap(&self, win: &Window) -> Res<()> {
        Ok(self.egl.swap_buffers(self.display, win.surface)?)
    }

    fn uniform(&self, name: &str) -> Option<glow::UniformLocation> {
        unsafe { self.gl.get_uniform_location(self.program, name) }
    }

    fn quad(&self, v: &[f32; 24]) {
        unsafe {
            let bytes = std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), 96);
            self.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            self.gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    pub fn card(&self, screen: (f32, f32), c: &Card, tex: Option<&Texture>, scale: f32) {
        let spread = 46.0 * scale;
        let grow = spread * 1.3;
        let mut v = [0.0; 24];
        for (i, (sx, sy)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
            let (lx, ly) = (sx * (c.half_w + grow), sy * (c.half_h + grow));
            let (x, y, w) = c.project(lx, ly);
            let clip = [(x / screen.0 * 2.0 - 1.0) * w, (1.0 - y / screen.1 * 2.0) * w, 0.0, w, lx, ly];
            v[i * 6..i * 6 + 6].copy_from_slice(&clip);
        }
        let u = |n| self.uniform(n);
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, tex.map(|t| t.tex));
            self.gl.uniform_1_i32(u("mode").as_ref(), if tex.is_some() { 1 } else { 2 });
            self.gl.uniform_2_f32(u("half_size").as_ref(), c.half_w, c.half_h);
            self.gl.uniform_1_f32(u("radius").as_ref(), 14.0 * scale);
            self.gl.uniform_1_f32(u("spread").as_ref(), spread);
            self.gl.uniform_1_f32(u("light").as_ref(), c.light);
            self.gl.uniform_1_f32(u("alpha").as_ref(), c.alpha);
            self.gl.uniform_1_f32(u("rim").as_ref(), 0.10 + 0.32 * (1.0 - c.off.abs()).max(0.0));
        }
        self.quad(&v);
    }

    /// A flat picture with its middle at x, y.
    #[allow(clippy::too_many_arguments)]
    pub fn picture(&self, screen: (f32, f32), tex: &Texture, x: f32, y: f32, w: f32, h: f32, light: f32, alpha: f32) {
        let mut v = [0.0; 24];
        for (i, (sx, sy)) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].into_iter().enumerate() {
            let (px, py) = (x + sx * w, y + sy * h);
            let at = [px / screen.0 * 2.0 - 1.0, 1.0 - py / screen.1 * 2.0, 0.0, 1.0, sx * w, sy * h];
            v[i * 6..i * 6 + 6].copy_from_slice(&at);
        }
        let u = |n| self.uniform(n);
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(tex.tex));
            self.gl.uniform_1_i32(u("mode").as_ref(), 0);
            self.gl.uniform_2_f32(u("half_size").as_ref(), w / 2.0, h / 2.0);
            self.gl.uniform_1_f32(u("light").as_ref(), light);
            self.gl.uniform_1_f32(u("alpha").as_ref(), alpha);
        }
        self.quad(&v);
    }

    fn texture(&self) -> Res<glow::Texture> {
        unsafe {
            let t = self.gl.create_texture()?;
            self.gl.bind_texture(glow::TEXTURE_2D, Some(t));
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                self.gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            Ok(t)
        }
    }

    fn upload(&self, w: u32, h: u32, data: &[u8]) {
        let data = glow::PixelUnpackData::Slice(Some(data));
        unsafe {
            self.gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w as i32, h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, data)
        }
    }

    pub fn pixmap(&self, pm: &Pixmap) -> Res<Texture> {
        let tex = self.texture()?;
        self.upload(pm.width(), pm.height(), pm.data());
        Ok(Texture { tex, image: None })
    }

    /// For a window's copy in shared memory; `bgr`: red and blue change places, `opaque`: the fourth byte means nothing.
    pub fn shared(&self, bgr: bool, opaque: bool) -> Res<Texture> {
        let tex = self.texture()?;
        unsafe {
            if bgr {
                self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_SWIZZLE_R, glow::BLUE as i32);
                self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_SWIZZLE_B, glow::RED as i32);
            }
            if opaque {
                self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_SWIZZLE_A, glow::ONE as i32);
            }
        }
        Ok(Texture { tex, image: None })
    }

    pub fn fill_shared(&self, t: &Texture, w: u32, h: u32, data: &[u8]) {
        unsafe { self.gl.bind_texture(glow::TEXTURE_2D, Some(t.tex)) };
        self.upload(w, h, data);
    }

    /// A window's copy in video memory, read where it lies.
    pub fn dmabuf(&self, d: &Dmabuf, w: u32, h: u32, format: u32) -> Res<Texture> {
        use std::os::fd::AsRawFd;
        const TARGET: egl::Enum = 0x3270;
        // fd, offset, pitch, modifier low, modifier high of each plane (EGL_EXT_image_dma_buf_import and _modifiers)
        const PLANES: [[egl::Attrib; 5]; 4] = [
            [0x3272, 0x3273, 0x3274, 0x3443, 0x3444],
            [0x3275, 0x3276, 0x3277, 0x3445, 0x3446],
            [0x3278, 0x3279, 0x327A, 0x3447, 0x3448],
            [0x3440, 0x3441, 0x3442, 0x3449, 0x344A],
        ];
        let mut a: Vec<egl::Attrib> = vec![0x3057, w as _, 0x3056, h as _, 0x3271, format as _];
        for (p, k) in d.planes.iter().zip(PLANES) {
            a.extend([k[0], p.fd.as_raw_fd() as _, k[1], p.offset as _, k[2], p.stride as _]);
            if d.modifier != DRM_FORMAT_MOD_INVALID {
                a.extend([k[3], (d.modifier & 0xffff_ffff) as _, k[4], (d.modifier >> 32) as _]);
            }
        }
        a.push(egl::ATTRIB_NONE);
        // SAFETY: EGL_NO_CONTEXT and a null client buffer are what the extension asks for
        let image = unsafe {
            self.egl.create_image(self.display, egl::Context::from_ptr(egl::NO_CONTEXT), TARGET, egl::ClientBuffer::from_ptr(std::ptr::null_mut()), &a)?
        };
        let tex = self.texture()?;
        (self.image_target)(glow::TEXTURE_2D, image.as_ptr());
        let t = Texture { tex, image: Some(image) };
        if unsafe { self.gl.get_error() } != glow::NO_ERROR {
            self.free(t);
            return Err("the copy cannot be read as a texture".into());
        }
        Ok(t)
    }

    pub fn free(&self, t: Texture) {
        unsafe { self.gl.delete_texture(t.tex) };
        if let Some(i) = t.image {
            let _ = self.egl.destroy_image(self.display, i);
        }
    }
}

impl Drop for Gl {
    fn drop(&mut self) {
        unsafe { self.gl.delete_buffer(self.vertices) };
        let _ = self.egl.make_current(self.display, None, None, None);
        let _ = self.egl.destroy_context(self.display, self.context);
        let _ = self.egl.terminate(self.display);
    }
}
