// SPDX-License-Identifier: GPL-3.0-only
//! The clock's digits as the compositor's glass wants them: not a picture but a map of the shape. One pixel says how
//! deep it lies inside a stroke (red, 1 = `DEPTH` of the font size), which way the nearest edge is (green and blue,
//! the outward normal, 0.5 = none) and how much of it the digit covers (alpha). Outside the digits red is how far away
//! the nearest one is, for the shadow.
//! `glass::text` of Mesmerize's cosmic-comp bends and lights the picture behind the clock with it.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, VariableFont};

/// The depth that is full red, as a part of the font size. The compositor has the same number (`TEXT_DEPTH`).
pub const DEPTH: f32 = 0.125;

/// "7:05" or "19:05".
pub fn text(hour: i32, minute: i32, military: bool) -> String {
    let hour = if military { hour } else { (hour + 11) % 12 + 1 };
    if military { format!("{hour:02}:{minute:02}") } else { format!("{hour}:{minute:02}") }
}

pub struct Font2<'a>(FontRef<'a>);

impl<'a> Font2<'a> {
    pub fn new(data: &'a [u8], index: u32) -> Option<Self> {
        let mut font = FontRef::try_from_slice_and_index(data, index).ok()?;
        font.set_variation(b"wght", 700.0); // no effect on a font with one weight
        "0123456789".chars().all(|c| font.glyph_id(c).0 != 0).then_some(Font2(font))
    }
}

/// How much of every pixel `text` covers, `w` x `h`, centred. All digits are as wide as the widest, so nothing moves
/// when a digit changes; the colon is two round dots, as in the Mineral Glass clock.
fn coverage(font: &Font2, text: &str, size: f32, w: usize, h: usize) -> Vec<f32> {
    let f = font.0.as_scaled(PxScale::from(size));
    // the scale is ascent to descent; what counts as the font size is the em
    let em = font.0.units_per_em().map_or(1.0, |units| font.0.height_unscaled() / units);
    let f = font.0.as_scaled(PxScale::from(f.scale().y * em));
    let digit = ('0'..='9').map(|c| f.h_advance(font.0.glyph_id(c))).fold(0.0, f32::max);
    let (dot, gap) = (size * 0.12, size * 0.08);
    // digits and the colon take the same room whatever they are, so the time does not jump; letters take their own
    let wide = |c: char| if c == ':' { dot + 2.0 * gap } else if c.is_ascii_digit() { digit } else { f.h_advance(font.0.glyph_id(c)) };
    let total: f32 = text.chars().map(wide).sum();
    let bounds = |c: char| font.0.outline_glyph(font.0.glyph_id(c).with_scale(f.scale())).map(|o| o.px_bounds());
    let tall = bounds('0').map_or(size * 0.7, |b| b.height());
    // whole pixels: the strokes stay sharp and equal on every screen of the same scale
    let (mut x, base) = (((w as f32 - total) / 2.0).round(), ((h as f32 + tall) / 2.0).round());
    let mut out = vec![0.0f32; w * h];
    for c in text.chars() {
        if c == ':' {
            let (cx, r) = (x + gap + dot / 2.0, dot / 2.0);
            for cy in [base - tall * 0.5 - dot * 1.2, base - tall * 0.5 + dot * 1.2] {
                for py in (cy - r - 1.0).max(0.0) as usize..((cy + r + 2.0) as usize).min(h) {
                    for px in (cx - r - 1.0).max(0.0) as usize..((cx + r + 2.0) as usize).min(w) {
                        let away = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy);
                        out[py * w + px] = out[py * w + px].max((r - away + 0.5).clamp(0.0, 1.0));
                    }
                }
            }
        } else {
            let id = font.0.glyph_id(c);
            let left = if c.is_ascii_digit() { x + (digit - f.h_advance(id)) / 2.0 } else { x };
            let glyph = id.with_scale_and_position(f.scale(), ab_glyph::point(left, base));
            if let Some(outline) = font.0.outline_glyph(glyph) {
                let b = outline.px_bounds();
                outline.draw(|gx, gy, cover| {
                    let (px, py) = (gx as i64 + b.min.x as i64, gy as i64 + b.min.y as i64);
                    if (0..w as i64).contains(&px) && (0..h as i64).contains(&py) {
                        let at = &mut out[py as usize * w + px as usize];
                        *at = at.max(cover.min(1.0));
                    }
                });
            }
        }
        x += wide(c);
    }
    out
}

/// Squared distance to the nearest zero of a row of squared distances (Felzenszwalb, Huttenlocher), as in the
/// compositor's pointer_glass.rs.
fn distances(f: &[f32]) -> Vec<f32> {
    let n = f.len();
    let (mut v, mut z, mut k) = (vec![0usize; n], vec![0f32; n + 1], 0usize);
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        let cross = |p: usize| ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
        let mut s = cross(v[k]);
        while s <= z[k] {
            k -= 1;
            s = cross(v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }
    k = 0;
    (0..n)
        .map(|q| {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            (q as f32 - v[k] as f32).powi(2) + f[v[k]]
        })
        .collect()
}

/// Three box blurs, close to a Gaussian of `radius` pixels.
fn smooth(d: &mut Vec<f32>, w: usize, h: usize, radius: usize) {
    if radius == 0 {
        return;
    }
    for _ in 0..3 {
        for vertical in [false, true] {
            let (lines, len, step, next) = if vertical { (w, h, w, 1) } else { (h, w, 1, w) };
            let mut out = vec![0.0; w * h];
            for line in 0..lines {
                let at = |i: i64| d[line * next + i.clamp(0, len as i64 - 1) as usize * step];
                let r = radius as i64;
                let mut sum: f32 = (-r..=r).map(at).sum();
                for i in 0..len as i64 {
                    out[line * next + i as usize * step] = sum / (2 * r + 1) as f32;
                    sum += at(i + r + 1) - at(i - r);
                }
            }
            *d = out;
        }
    }
}

/// The distance to the edge of every pixel that `d` has as far, 0 for the others.
fn to_edge(mut d: Vec<f32>, w: usize, h: usize) -> Vec<f32> {
    for row in d.chunks_exact_mut(w) {
        let done = distances(row);
        row.copy_from_slice(&done);
    }
    for x in 0..w {
        let column: Vec<f32> = (0..h).map(|y| d[y * w + x]).collect();
        for (y, value) in distances(&column).into_iter().enumerate() {
            d[y * w + x] = value;
        }
    }
    d.into_iter().map(|v| (v.sqrt() - 0.5).max(0.0)).collect()
}

/// The map of `text`, B, G, R, A bytes (`wl_shm` argb8888).
pub fn map(font: &Font2, text: &str, size: f32, w: usize, h: usize) -> Vec<u8> {
    let cover = coverage(font, text, size, w, h);
    const FAR: f32 = 1.0e9;
    let inside = to_edge(cover.iter().map(|c| if *c >= 0.5 { FAR } else { 0.0 }).collect(), w, h);
    let outside = to_edge(cover.iter().map(|c| if *c >= 0.5 { 0.0 } else { FAR }).collect(), w, h);
    let depth: Vec<f32> = inside.iter().zip(&outside).map(|(i, o)| i - o).collect();
    // The middle line of a stroke and the pixel grid would show as creases in the bent picture.
    let mut d = depth.clone();
    smooth(&mut d, w, h, (size * 0.010).round() as usize);
    let at = |x: usize, y: usize| d[y.min(h - 1) * w + x.min(w - 1)];
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let c = cover[y * w + x];
            let (nx, ny) = (
                0.5 * (at(x.saturating_sub(1), y) - at(x + 1, y)),
                0.5 * (at(x, y.saturating_sub(1)) - at(x, y + 1)),
            );
            let long = nx.hypot(ny).max(1.0);
            let soft = 0.5 * (depth[y * w + x] + at(x, y));
            let red = if c > 0.5 { soft.max(0.0) } else { (-soft).max(0.0) } / (DEPTH * size);
            out.extend([byte(0.5 + 0.5 * ny / long), byte(0.5 + 0.5 * nx / long), byte(red), byte(c)]);
        }
    }
    out
}

/// Share of the box the digits take when a line (a date, a city) is shown under them.
pub const LINE_SHARE: f32 = 0.70;
/// Size of that line as a part of the digits' size.
pub const LINE_SIZE: f32 = 0.30;

/// How wide `text` is at `size`, laid out as `coverage` does.
pub fn width(font: &Font2, text: &str, size: f32) -> f32 {
    let f = font.0.as_scaled(PxScale::from(size));
    let em = font.0.units_per_em().map_or(1.0, |units| font.0.height_unscaled() / units);
    let f = font.0.as_scaled(PxScale::from(f.scale().y * em));
    let digit = ('0'..='9').map(|c| f.h_advance(font.0.glyph_id(c))).fold(0.0, f32::max);
    let (dot, gap) = (size * 0.12, size * 0.08);
    text.chars()
        .map(|c| if c == ':' { dot + 2.0 * gap } else if c.is_ascii_digit() { digit } else { f.h_advance(font.0.glyph_id(c)) })
        .sum()
}

/// `size`, or smaller when `text` would not fit in `w` px with a margin.
pub fn fit(font: &Font2, text: &str, size: f32, w: usize) -> f32 {
    let wide = width(font, text, size);
    let room = w as f32 * 0.88;
    if wide <= room || wide <= 0.0 { size } else { size * room / wide }
}

/// The whole map of the clock, `w` x `h` px: `time` in digits of `size` (the font size) and, when `line` is not empty,
/// that line under them in a smaller size. Empty `time` (a widget that is not shown) gives a clear map.
pub fn layout(font: &Font2, time: &str, line: &str, size: f32, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    if time.is_empty() || w == 0 || h == 0 {
        return out;
    }
    let top = if line.is_empty() { h } else { (h as f32 * LINE_SHARE).round() as usize };
    let size = if line.is_empty() { size } else { size * LINE_SHARE };
    let block = map(font, time, fit(font, time, size, w), w, top.max(1));
    out[..block.len()].copy_from_slice(&block);
    if !line.is_empty() && top < h {
        let rows = h - top;
        let part = map(font, line, fit(font, line, size * LINE_SIZE / LINE_SHARE, w), w, rows);
        out[top * w * 4..].copy_from_slice(&part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_as_the_panel_shows_them() {
        assert_eq!(text(0, 5, false), "12:05");
        assert_eq!(text(13, 0, false), "1:00");
        assert_eq!(text(12, 59, false), "12:59");
        assert_eq!(text(0, 5, true), "00:05");
    }

    fn font() -> Option<Vec<u8>> {
        std::fs::read("/usr/share/fonts/noto/NotoSans-Bold.ttf").ok()
    }

    /// The maps of a few boxes as files (u32 width, u32 height, then the map), for a look at them:
    /// `CLOCK_SHOTS=DIR cargo test -- --ignored shots`.
    #[test]
    #[ignore = "writes pictures of the clock's maps: CLOCK_SHOTS=DIR"]
    fn shots() {
        let Ok(dir) = std::env::var("CLOCK_SHOTS") else { return };
        let Some(data) = font() else { return };
        let font = Font2::new(&data, 0).unwrap();
        let cases = [
            ("12:34:56 PM", "Thursday, December 31 · Tokyo", 150usize, 440usize),
            ("12:34", "", 150, 440),
            ("23:59:59", "Thursday, December 31", 100, 260),
            ("7:05 PM", "Thursday, December 31", 150, 240),
        ];
        for (n, (time, line, h, w)) in cases.into_iter().enumerate() {
            let size = h as f32 * 0.20 / 0.19;
            let map = layout(&font, time, line, size, w, h);
            let mut out = (w as u32).to_le_bytes().to_vec();
            out.extend((h as u32).to_le_bytes());
            out.extend(map);
            std::fs::write(format!("{dir}/shot-{n}.raw"), out).unwrap();
        }
    }

    #[test]
    fn a_new_minute_moves_no_other_digit() {
        let Some(data) = font() else { return };
        let font = Font2::new(&data, 0).unwrap();
        let (w, h) = (900, 300);
        let (a, b) = (coverage(&font, "12:31", 240.0, w, h), coverage(&font, "12:38", 240.0, w, h));
        let last = (0..w * h).filter(|i| a[*i] != b[*i]).map(|i| i % w).min().unwrap();
        assert!(last > w * 2 / 3, "column {last}");
        // in the middle of the picture, top to bottom
        let rows: Vec<usize> = (0..h).filter(|y| a[y * w..][..w].iter().any(|c| *c > 0.5)).collect();
        assert!((rows[0] as i64 - (h - 1 - rows[rows.len() - 1]) as i64).abs() <= 6, "{} {}", rows[0], rows[rows.len() - 1]);
    }

    #[test]
    fn a_stroke_is_deepest_in_its_middle_and_its_normals_point_out() {
        let Some(data) = font() else { return };
        let font = Font2::new(&data, 0).unwrap();
        let (w, h) = (900, 300);
        let map = map(&font, "11:11", 240.0, w, h);
        let row = &map[h / 2 * w * 4..][..w * 4];
        let inside: Vec<usize> = (0..w).filter(|x| row[x * 4 + 3] > 200).collect();
        let first = inside[0];
        let end = (first..).find(|x| row[x * 4 + 3] <= 200).unwrap();
        let middle = (first + end) / 2;
        assert!(row[middle * 4 + 2] > row[first * 4 + 2] + 60, "depth");
        assert!(row[(first + 2) * 4 + 1] < 60 && row[(end - 3) * 4 + 1] > 195, "normals");
        assert_eq!((map[2], map[3]), (255, 0), "far away");
        assert!(row[(first - 3) * 4 + 2] < 60 && row[(first - 3) * 4 + 3] == 0, "close by");
        if let Ok(file) = std::env::var("CLOCK_MAP") {
            let (w, h) = (1296, 410);
            let mut out = [w as u32, h as u32].map(u32::to_le_bytes).concat();
            out.extend(super::map(&font, "12:47", 432.0, w, h));
            std::fs::write(file, out).unwrap();
        }
    }
}
