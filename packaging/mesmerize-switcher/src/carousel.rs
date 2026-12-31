//! Where every card is: a row that turns in depth, the chosen card in the middle and in front.
//! Only arithmetic, so that it can be tested without a screen. Sizes are pixels, y down.

/// From this many windows on the row is a ring: after the last comes the first.
const RING: usize = 6;

/// A card's place for its distance from the middle, 0 = chosen, 1 = its neighbour ... (halves are on the way).
struct Stop {
    /// Distance from the middle of the screen, in units.
    x: f32,
    scale: f32,
    turn: f32,
    light: f32,
    alpha: f32,
}
const STOPS: [Stop; 4] = [
    Stop { x: 0.0, scale: 1.0, turn: 0.0, light: 1.0, alpha: 1.0 },
    Stop { x: 0.335, scale: 0.70, turn: 0.72, light: 0.66, alpha: 1.0 },
    Stop { x: 0.462, scale: 0.55, turn: 0.86, light: 0.44, alpha: 1.0 },
    Stop { x: 0.545, scale: 0.44, turn: 0.95, light: 0.30, alpha: 0.0 },
];

/// Smooth through the stops, also in speed (a card must not jerk as it passes one).
fn through(a: f32, get: impl Fn(&Stop) -> f32, slope0: f32) -> f32 {
    let last = STOPS.len() - 1;
    if a >= last as f32 {
        return get(&STOPS[last]);
    }
    let i = a as usize;
    let t = a - i as f32;
    let v = |i: usize| get(&STOPS[i]);
    let slope = |i: usize| match i {
        0 => slope0,
        i if i == last => 0.0,
        i => {
            // harmonic mean: no overshoot
            let (l, r) = (v(i) - v(i - 1), v(i + 1) - v(i));
            if l * r <= 0.0 { 0.0 } else { 2.0 * l * r / (l + r) }
        }
    };
    let (t2, t3) = (t * t, t * t * t);
    v(i) * (2.0 * t3 - 3.0 * t2 + 1.0)
        + slope(i) * (t3 - 2.0 * t2 + t)
        + v(i + 1) * (3.0 * t2 - 2.0 * t3)
        + slope(i + 1) * (t3 - t2)
}

#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub index: usize,
    /// Signed distance from the middle, in cards.
    pub off: f32,
    pub half_w: f32,
    pub half_h: f32,
    pub light: f32,
    pub alpha: f32,
    pub scale: f32,
    cx: f32,
    cy: f32,
    sin: f32,
    cos: f32,
    eye: f32,
}

impl Card {
    /// A point of the card's own plane (from its middle, unscaled pixels) on the screen: x, y and the perspective divisor.
    pub fn project(&self, lx: f32, ly: f32) -> (f32, f32, f32) {
        let w = 1.0 / self.scale + lx * self.sin / self.eye;
        (self.cx + lx * self.cos / w, self.cy + ly / w, w)
    }

    /// Whether a point of the screen lies on the card.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| {
            let p = self.project(a * self.half_w, b * self.half_h);
            (p.0, p.1)
        });
        (0..4).all(|i| {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0) >= 0.0
        })
    }
}

/// The row's position to move to so that `index` is in the middle: in a ring the short way round.
pub fn target(from: f32, index: usize, n: usize) -> f32 {
    if n < RING {
        return index as f32;
    }
    let n = n as f32;
    index as f32 + ((from - index as f32) / n).round() * n
}

/// The cards to draw, those behind first. `aspects` are the windows' width / height, `pos` the row's position,
/// `open` 0..1 while the row appears.
pub fn cards(w: f32, h: f32, aspects: &[f32], pos: f32, open: f32) -> Vec<Card> {
    // a very wide screen does not pull the row apart, an upright one still holds it
    let unit = w.min(h * 1.9);
    let (box_w, box_h) = (unit * 0.50, (h * 0.52).min(unit * 0.50));
    let n = aspects.len();
    let mut out: Vec<Card> = aspects
        .iter()
        .enumerate()
        .filter_map(|(index, &aspect)| {
            let mut off = index as f32 - pos;
            if n >= RING {
                off -= (off / n as f32).round() * n as f32;
            }
            let a = off.abs();
            if a >= STOPS.len() as f32 - 1.0 {
                return None;
            }
            let aspect = aspect.clamp(0.2, 5.0);
            let cw = box_w.min(box_h * aspect);
            let turn = -off.signum() * through(a, |s| s.turn, STOPS[1].turn);
            Some(Card {
                index,
                off,
                half_w: cw / 2.0,
                half_h: cw / aspect / 2.0,
                light: through(a, |s| s.light, 0.0),
                alpha: through(a, |s| s.alpha, 0.0) * open,
                scale: through(a, |s| s.scale, 0.0) * (0.92 + 0.08 * open),
                cx: w / 2.0 + off.signum() * unit * through(a, |s| s.x, STOPS[1].x),
                cy: h * 0.47,
                sin: turn.sin(),
                cos: turn.cos(),
                eye: unit * 1.1,
            })
        })
        .collect();
    out.sort_by(|a, b| b.off.abs().total_cmp(&a.off.abs()));
    out
}

/// A spring without overshoot: `pos` goes to `goal`, whatever the time between two pictures.
pub fn spring(pos: &mut f32, speed: &mut f32, goal: f32, dt: f32) -> bool {
    const W: f32 = 17.0;
    let x = *pos - goal;
    let k = *speed + W * x;
    let e = (-W * dt).exp();
    *pos = goal + (x + k * dt) * e;
    *speed = (*speed - k * W * dt) * e;
    if (*pos - goal).abs() < 0.0008 && speed.abs() < 0.01 {
        (*pos, *speed) = (goal, 0.0);
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [(f32, f32); 6] =
        [(1920., 1080.), (3840., 2160.), (3840., 1600.), (5120., 1440.), (1280., 800.), (1080., 1920.)];

    #[test]
    fn chosen_card_is_centred_largest_and_last() {
        for (w, h) in SCREENS {
            for n in 1..12 {
                for i in 0..n {
                    let c = cards(w, h, &vec![16.0 / 9.0; n], i as f32, 1.0);
                    let top = c.last().unwrap();
                    assert_eq!(top.index, i);
                    let (l, r) = (top.project(-top.half_w, 0.0).0, top.project(top.half_w, 0.0).0);
                    assert!((l + r - w).abs() < 0.1, "{w}x{h}: {l} {r}");
                    assert!(l > 0.0 && top.project(0.0, top.half_h).1 < h * 0.80);
                    assert!(c.iter().all(|x| x.scale <= top.scale));
                }
            }
        }
    }

    #[test]
    fn mirrored_and_never_behind_the_eye() {
        for (w, h) in SCREENS {
            let mut p = 0.0;
            while p < 9.0 {
                for c in cards(w, h, &[0.3, 4.0, 1.7, 1.0, 1.7, 0.6, 2.4, 1.7, 1.3, 1.0], p, 1.0) {
                    for lx in [-c.half_w * 1.4, c.half_w * 1.4] {
                        assert!(c.project(lx, 0.0).2 > 0.3);
                    }
                }
                p += 0.07;
            }
            let c = cards(w, h, &[1.6; 3], 1.0, 1.0);
            let (a, b) = (c[0].project(c[0].half_w, 0.0).0, c[1].project(-c[1].half_w, 0.0).0);
            assert!((a + b - w).abs() < 0.1);
        }
    }

    #[test]
    fn movement_has_no_jumps() {
        // every card a small step on for a small step of the row, also over the seam of the ring
        for n in [2usize, 5, 6, 7, 12] {
            let mut before: Vec<Option<(f32, f32)>> = vec![None; n];
            let end = if n < RING { (n - 1) as f32 } else { n as f32 * 1.5 };
            let mut p = 0.0;
            while p <= end {
                let mut now = vec![None; n];
                for c in cards(1920., 1080., &vec![1.6; n], p, 1.0) {
                    now[c.index] = Some((c.project(0.0, 0.0).0, c.alpha));
                }
                for (a, b) in before.iter().zip(&now) {
                    match (a, b) {
                        (Some(a), Some(b)) => assert!((a.0 - b.0).abs() < 12.0 || a.1.max(b.1) < 0.05, "{n} at {p}: {a:?} {b:?}"),
                        (Some(x), None) | (None, Some(x)) if p > 0.0 => assert!(x.1 < 0.05, "{n} at {p}: {x:?}"),
                        _ => {}
                    }
                }
                before = now;
                p += 0.01;
            }
        }
    }

    #[test]
    fn short_way_round() {
        assert_eq!(target(0.0, 7, 8), -1.0);
        assert_eq!(target(7.0, 0, 8), 8.0);
        assert_eq!(target(-1.0, 0, 8), 0.0);
        assert_eq!(target(0.0, 3, 4), 3.0);
    }

    #[test]
    fn spring_arrives_at_any_frame_rate() {
        for fps in [30.0, 60.0, 144.0, 240.0] {
            let (mut p, mut v, mut t) = (0.0, 0.0, 0.0);
            while spring(&mut p, &mut v, 1.0, 1.0 / fps) {
                assert!(p <= 1.0001);
                t += 1.0 / fps;
                assert!(t < 1.0);
            }
            assert_eq!(p, 1.0);
        }
    }

    #[test]
    fn pointing() {
        let c = cards(1920., 1080., &[1.6; 3], 1.0, 1.0);
        let hit = |x, y| c.iter().rev().find(|c| c.contains(x, y)).map(|c| c.index);
        assert_eq!(hit(960., 507.), Some(1));
        assert_eq!(hit(330., 507.), Some(0));
        assert_eq!(hit(1590., 507.), Some(2));
        assert_eq!(hit(960., 30.), None);
    }
}
