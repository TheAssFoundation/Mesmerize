//! One line of white text with a soft dark edge, as a picture (it has to be readable on any wallpaper).
//! From Pivot, Copyright (c) 2026 Sigma Studios, MIT (LICENSE.pivot).

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap};
use resvg::tiny_skia::{Pixmap, PixmapPaint, Transform};

pub struct Text {
    fonts: FontSystem,
    swash: SwashCache,
}

impl Text {
    pub fn new() -> Self {
        let mut fonts = FontSystem::new();
        if fonts.db().is_empty() {
            // no font settings on this system: the fonts themselves are enough
            fonts.db_mut().load_fonts_dir("/usr/share/fonts");
        }
        Self { fonts, swash: SwashCache::new() }
    }

    /// Glyph pictures are kept only while the switcher is open.
    pub fn trim(&mut self) {
        self.swash = SwashCache::new();
    }

    pub fn draw(&mut self, text: &str, size_px: f32, max_w: f32) -> Option<Pixmap> {
        let line = self.line(text, size_px, max_w)?;
        let r = (size_px * 0.22).ceil() as u32;
        let mut out = halo(&line, r, 0.75)?;
        out.draw_pixmap(r as i32, r as i32, line.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        Some(out)
    }

    /// Shaped, shortened with an ellipsis where needed, drawn.
    fn line(&mut self, text: &str, size_px: f32, max_w: f32) -> Option<Pixmap> {
        if text.trim().is_empty() || max_w < 4.0 || self.fonts.db().is_empty() {
            return None;
        }
        let line_h = (size_px * 1.3).ceil();
        let fs = &mut self.fonts;
        let mut buf = Buffer::new(fs, Metrics::new(size_px, line_h));
        buf.set_wrap(fs, Wrap::None);
        buf.set_size(fs, None, None);
        let attrs = Attrs::new().family(Family::SansSerif);
        let single_line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        buf.set_text(fs, &single_line, &attrs, Shaping::Advanced);
        buf.shape_until_scroll(fs, false);

        let width = |b: &Buffer| b.layout_runs().map(|r| r.line_w).fold(0.0f32, f32::max);
        let mut w = width(&buf);
        if w > max_w {
            let ell_w = size_px * 0.9;
            let cut = buf
                .layout_runs()
                .next()
                .and_then(|run| run.glyphs.iter().filter(|g| g.x + g.w <= max_w - ell_w).map(|g| g.end).max())
                .unwrap_or(0);
            let truncated = format!("{}…", single_line[..cut].trim_end());
            buf.set_text(fs, &truncated, &attrs, Shaping::Advanced);
            buf.shape_until_scroll(fs, false);
            w = width(&buf).min(max_w);
        }
        let pw = w.ceil().max(1.0) as u32;
        let ph = line_h as u32;
        let mut pm = Pixmap::new(pw, ph)?;
        let (stride, height) = (pw as i32, ph as i32);
        let data = pm.data_mut();
        let c = Color::rgb(255, 255, 255);
        buf.draw(fs, &mut self.swash, c, |x, y, w, h, col| {
            let a = col.a() as u32;
            if a == 0 {
                return;
            }
            let (sr, sg, sb) = (col.r() as u32 * a / 255, col.g() as u32 * a / 255, col.b() as u32 * a / 255);
            let inv = 255 - a;
            for yy in y.max(0)..(y + h as i32).min(height) {
                for xx in x.max(0)..(x + w as i32).min(stride) {
                    let i = ((yy * stride + xx) * 4) as usize;
                    data[i] = (sr + data[i] as u32 * inv / 255) as u8;
                    data[i + 1] = (sg + data[i + 1] as u32 * inv / 255) as u8;
                    data[i + 2] = (sb + data[i + 2] as u32 * inv / 255) as u8;
                    data[i + 3] = (a + data[i + 3] as u32 * inv / 255) as u8;
                }
            }
        });
        Some(pm)
    }
}

/// Blurred black copy of a text raster's alpha, padded by `r` px on each side.
fn halo(text: &Pixmap, r: u32, opacity: f32) -> Option<Pixmap> {
    let (w, h) = (text.width() + 2 * r, text.height() + 2 * r);
    let mut a = vec![0f32; (w * h) as usize];
    for y in 0..text.height() {
        for x in 0..text.width() {
            a[((y + r) * w + x + r) as usize] = text.data()[((y * text.width() + x) * 4 + 3) as usize] as f32;
        }
    }
    // Two box-blur passes per axis ≈ gaussian.
    let mut tmp = vec![0f32; a.len()];
    for _ in 0..2 {
        box_blur(&a, &mut tmp, w as usize, h as usize, r as usize, true);
        box_blur(&tmp, &mut a, w as usize, h as usize, r as usize, false);
    }
    let mut pm = Pixmap::new(w, h)?;
    for (px, v) in pm.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&a) {
        // Boost so the halo reads as a solid edge rather than a faint smudge.
        px[3] = (v * 1.8 * opacity).min(255.0) as u8;
    }
    Some(pm)
}

fn box_blur(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, horizontal: bool) {
    let (n, m) = if horizontal { (h, w) } else { (w, h) };
    let idx = |line: usize, k: usize| if horizontal { line * w + k } else { k * w + line };
    let norm = 1.0 / (2 * r + 1) as f32;
    for line in 0..n {
        let mut acc = 0.0;
        for k in 0..=r.min(m - 1) {
            acc += src[idx(line, k)];
        }
        for k in 0..m {
            dst[idx(line, k)] = acc * norm;
            if k + r + 1 < m {
                acc += src[idx(line, k + r + 1)];
            }
            if k >= r {
                acc -= src[idx(line, k - r)];
            }
        }
    }
}
