// SPDX-License-Identifier: GPL-3.0-only
//! The glass body of the pointer: the outline is read from the shape's own picture, so every shape, badge and
//! animation frame of the theme has one. (The facets of the arrow are in glass_uniforms.glsl.)
//!
//! Only `std` here: `cosmic-comp-color/tests/material_shaders.rs` draws these on the GPU.

/// What the shaders need to know of a shape's outline, one RGBA texel per pixel of its picture: red, the distance
/// inside the outline (1: half the short side); green and blue, the outward normal (0.5: none); alpha, how much of the
/// pixel the shape covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub rgba: Vec<u8>,
    /// The largest distance, as in red: how thick the shape is.
    pub thickness: f32,
}

/// Squared distance to the nearest zero of a row of squared distances (Felzenszwalb, Huttenlocher).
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

/// The outline of the picture `bgra` (premultiplied B, G, R, A bytes) of `width` pixels.
pub fn mask(bgra: &[u8], width: usize) -> Mask {
    let height = bgra.len() / 4 / width.max(1);
    // One empty pixel around the picture: what touches its border ends there.
    let (w, h) = (width + 2, height + 2);
    let alpha = |x: usize, y: usize| {
        if x == 0 || y == 0 || x > width || y > height { 0.0 } else { f32::from(bgra[((y - 1) * width + x - 1) * 4 + 3]) / 255.0 }
    };
    const FAR: f32 = 1.0e9;
    let mut d: Vec<f32> = (0..w * h).map(|i| if alpha(i % w, i / w) >= 0.5 { FAR } else { 0.0 }).collect();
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
    let d: Vec<f32> = d.into_iter().map(|v| (v.sqrt() - 0.5).max(0.0)).collect();
    // The steps of the pixel grid would show as creases in the bent backdrop.
    let at = |x: isize, y: isize| d[y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize];
    let soft: Vec<f32> = (0..(w * h) as isize)
        .map(|i| {
            let (x, y) = (i % w as isize, i / w as isize);
            let kernel = [(-1, 1.0), (0, 2.0), (1, 1.0)];
            kernel.iter().flat_map(|(i, a)| kernel.iter().map(move |(j, b)| (i, j, a * b))).map(|(i, j, k)| k * at(x + i, y + j)).sum::<f32>() / 16.0
        })
        .collect();
    let unit = 0.5 * width.min(height) as f32;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut thickness = 0f32;
    let mut rgba = Vec::with_capacity(bgra.len());
    for y in 1..=height {
        for x in 1..=width {
            let i = y * w + x;
            // shorter than 1 on the middle line of a stroke, where the two sides meet
            let (nx, ny) = (0.5 * (soft[i - 1] - soft[i + 1]), 0.5 * (soft[i - w] - soft[i + w]));
            let long = nx.hypot(ny).max(1.0);
            thickness = thickness.max(d[i] / unit);
            rgba.extend([byte(d[i] / unit), byte(0.5 + 0.5 * nx / long), byte(0.5 + 0.5 * ny / long), byte(alpha(x, y))]);
        }
    }
    Mask { rgba, thickness: thickness.min(1.0) }
}

/// Take the dark outline off a shape's picture: the shader draws it (`pointer_outline` in glass_uniforms.glsl), dark or
/// bright, as what is behind the pointer needs. To be done before `relief`; what is bright there stays.
pub fn without_outline(bgra: &mut [u8], mask: &Mask) {
    for (pixel, mask) in bgra.chunks_exact_mut(4).zip(mask.rgba.chunks_exact(4)) {
        let ramp = |lo: f32, hi: f32, x: f32| ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
        let rim = 1.0 - ramp(0.35, 0.90, 12.0 * f32::from(mask[0]) / 255.0);
        let a = f32::from(pixel[3]) / 255.0;
        if rim > 0.0 && a > 0.0 {
            let lum = (0.2126 * f32::from(pixel[2]) + 0.7152 * f32::from(pixel[1]) + 0.0722 * f32::from(pixel[0])) / 255.0 / a;
            let keep = 1.0 - rim * (1.0 - ramp(0.42, 0.55, lum));
            for channel in pixel.iter_mut() {
                *channel = (f32::from(*channel) * keep).round() as u8;
            }
        }
    }
}

/// Take the painted colour out of a shape's picture and keep its relief: dark outlines and badges, bright edges and
/// facet lines, a little shade. `bgra`: premultiplied B, G, R, A bytes; `body`: how much of the light and shade stays.
pub fn relief(bgra: &mut [u8], body: f32) {
    let ramp = |lo: f32, hi: f32, x: f32| ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    for pixel in bgra.chunks_exact_mut(4) {
        let a = f32::from(pixel[3]) / 255.0;
        if a <= 0.0 {
            continue;
        }
        let [b, g, r] = [0, 1, 2].map(|i| (f32::from(pixel[i]) / 255.0 / a).min(1.0));
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let light = (0.30 + body) * ramp(0.50, 0.90, lum);
        let shade = (1.0 - ramp(0.05, 0.14, lum)).max((0.22 + body) * (1.0 - ramp(0.10, 0.42, lum)));
        let white = (255.0 * a * light).round() as u8;
        *pixel.first_chunk_mut().unwrap() = [white, white, white, (255.0 * a * (light + shade * (1.0 - light))).round() as u8];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: usize, h: usize, inside: impl Fn(usize, usize) -> bool) -> Vec<u8> {
        (0..w * h).flat_map(|i| if inside(i % w, i / w) { [255; 4] } else { [0; 4] }).collect()
    }

    #[test]
    fn a_bar_is_deepest_along_its_middle_and_its_normals_point_out() {
        let mask = mask(&picture(48, 48, |x, _| (20..29).contains(&x)), 48);
        let at = |x: usize, y: usize| &mask.rgba[(y * 48 + x) * 4..][..4];
        assert_eq!(at(10, 24), [0, 128, 128, 0]);
        assert!(at(24, 24)[0] > at(21, 24)[0] && at(21, 24)[0] > 0);
        assert!(at(21, 24)[1] < 40 && at(27, 24)[1] > 215, "{:?} {:?}", at(21, 24), at(27, 24));
        assert_eq!(at(24, 24)[1..], [128, 128, 255]);
        assert!((mask.thickness - 4.5 / 24.0).abs() < 0.01, "{}", mask.thickness);
    }

    #[test]
    fn a_shape_that_fills_its_picture_ends_at_the_border() {
        let mask = mask(&picture(16, 8, |_, _| true), 16);
        assert!(mask.rgba[0] < 40 && mask.rgba[(4 * 16 + 8) * 4] > 200);
        assert!(super::mask(&[], 0).rgba.is_empty());
    }

    #[test]
    fn the_outline_goes_and_a_badge_and_bright_edges_stay() {
        // a black disc with one bright pixel on its rim
        let mut px = picture(48, 48, |x, y| (x as f32 - 23.5).hypot(y as f32 - 23.5) < 16.0);
        px.chunks_exact_mut(4).for_each(|p| p[..3].fill(0));
        let rim = (24 * 48 + 8) * 4;
        px[rim..rim + 4].fill(255);
        let mask = mask(&px, 48);
        without_outline(&mut px, &mask);
        assert_eq!(px[rim..rim + 4], [255; 4]);
        assert_eq!(px[(24 * 48 + 39) * 4 + 3], 0);
        assert_eq!(px[(24 * 48 + 24) * 4..][..4], [0, 0, 0, 255]);
    }

    #[test]
    fn the_relief_has_no_colour_and_keeps_outline_and_badge() {
        // coral body, dark outline, bright edge, nothing; premultiplied B, G, R, A
        let mut px = [90, 110, 190, 255, 5, 5, 5, 255, 235, 250, 235, 255, 0, 0, 0, 0];
        relief(&mut px, 0.08);
        let (body, outline, edge) = (&px[0..4], &px[4..8], &px[8..12]);
        assert!(px.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2] && p[2] <= p[3]));
        assert!(body[3] < 60, "{body:?}");
        assert_eq!(outline, [0, 0, 0, 255]);
        assert!(edge[0] > 80 && edge[3] < 130, "{edge:?}");
        assert_eq!(px[12..], [0; 4]);
    }
}
