//! The Brush's built-in images for ink (`super`): the bristle tip a dab can take its shape from
//! and the paper grain its coverage can be multiplied by. Both are made once, procedurally and
//! always the same, and shared by every stroke.

use std::f64::consts::TAU;
use std::sync::OnceLock;

/// The bristle tip's size, pixels a side.
pub const TIP_SIZE: usize = 96;

/// The paper grain's size, pixels a side; it tiles.
pub const GRAIN_SIZE: usize = 256;

/// A small seeded generator, so the images come out the same every time.
struct Rng(u64);

impl Rng {
    /// The next number, 0..1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The bristle tip: how much ink each pixel of a round tip lays, 0..1, [`TIP_SIZE`] a side, rows
/// top to bottom. A body with a ragged edge, and bristle clusters that print stronger.
pub fn bristle_tip() -> &'static [f32] {
    static TIP: OnceLock<Vec<f32>> = OnceLock::new();
    TIP.get_or_init(|| {
        let n = TIP_SIZE;
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        // Bristle clusters: a place in the tip, a reach and how strongly it prints.
        let clusters: Vec<(f64, f64, f64, f64)> = (0..70)
            .map(|_| {
                let (a, d) = (rng.next() * TAU, rng.next().sqrt() * 0.88);
                (d * a.cos(), d * a.sin(), 0.08 + 0.1 * rng.next(), 0.85 + 0.15 * rng.next())
            })
            .collect();
        let mut tip = vec![0f32; n * n];
        for y in 0..n {
            for x in 0..n {
                let (ux, uy) = ((x as f64 + 0.5) / n as f64 * 2.0 - 1.0, (y as f64 + 0.5) / n as f64 * 2.0 - 1.0);
                let d = ux.hypot(uy);
                if d >= 1.0 {
                    continue;
                }
                // The body, its edge ragged.
                let edge = 0.8 + 0.09 * ((ux * 9.0).sin() * (uy * 7.0).cos()) + 0.05 * ((ux * 23.0 + uy * 17.0).sin());
                let mut v = ((edge - d) / 0.08).clamp(0.0, 1.0) * 0.93;
                for (bx, by, reach, strength) in &clusters {
                    let dd = (ux - bx).hypot(uy - by);
                    if dd < *reach {
                        v = v.max(strength * (1.0 - dd / reach).sqrt());
                    }
                }
                tip[y * n + x] = v.clamp(0.0, 1.0) as f32;
            }
        }
        tip
    })
}

/// The paper grain: how much ink each pixel of the paper takes, 0..1 (1: all of it), [`GRAIN_SIZE`]
/// a side, tiling. Fractal noise for the paper's tooth, with darker fibre flecks.
pub fn paper_grain() -> &'static [f32] {
    static GRAIN: OnceLock<Vec<f32>> = OnceLock::new();
    GRAIN.get_or_init(|| {
        let n = GRAIN_SIZE;
        let mut rng = Rng(0xD1B5_4A32_D192_ED03);
        // Lattices of random values, coarse to fine, that wrap so the grain tiles.
        let octaves: Vec<(usize, f64, Vec<f64>)> = [(16usize, 0.15), (32, 0.25), (64, 0.35), (128, 0.25)]
            .iter()
            .map(|&(cells, weight)| (cells, weight, (0..cells * cells).map(|_| rng.next()).collect()))
            .collect();
        let mut grain = vec![0f32; n * n];
        for y in 0..n {
            for x in 0..n {
                let mut v = 0.0;
                for (cells, weight, lattice) in &octaves {
                    let (fx, fy) = (x as f64 / n as f64 * *cells as f64, y as f64 / n as f64 * *cells as f64);
                    let (ix, iy) = (fx.floor() as usize, fy.floor() as usize);
                    let (tx, ty) = (smooth(fx.fract()), smooth(fy.fract()));
                    let at = |i: usize, j: usize| lattice[(j % cells) * cells + (i % cells)];
                    let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * tx;
                    let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * tx;
                    v += weight * (top + (bottom - top) * ty);
                }
                grain[y * n + x] = v as f32;
            }
        }
        // Spread over 0..1, then mostly taking ink with the low spots taking less.
        let (lo, hi) = grain.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        for g in grain.iter_mut() {
            let t = f64::from((*g - lo) / (hi - lo).max(1e-6));
            *g = (0.15 + 1.7 * t).clamp(0.0, 1.0) as f32;
        }
        // Fibres: short strokes that take less ink.
        for _ in 0..90 {
            let (mut x, mut y) = (rng.next() * n as f64, rng.next() * n as f64);
            let a = rng.next() * TAU;
            let len = 4.0 + rng.next() * 14.0;
            let depth = 0.25 + 0.35 * rng.next();
            let mut t = 0.0;
            while t < len {
                let i = (y.rem_euclid(n as f64) as usize) * n + x.rem_euclid(n as f64) as usize;
                grain[i] = (f64::from(grain[i]) * (1.0 - depth)) as f32;
                x += a.cos();
                y += a.sin();
                t += 1.0;
            }
        }
        grain
    })
}

/// Smoothstep of `t` in 0..1.
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// The bristle tip at (`u`, `v`), each −1..1 across the tip (0 outside it), bilinear.
pub fn sample_tip(tip: &[f32], u: f64, v: f64) -> f64 {
    if u.hypot(v) >= 1.0 {
        return 0.0;
    }
    let n = TIP_SIZE as f64;
    bilinear(tip, TIP_SIZE, (u + 1.0) / 2.0 * n - 0.5, (v + 1.0) / 2.0 * n - 0.5, false)
}

/// The paper grain at (`x`, `y`) in grain pixels, tiling, bilinear.
pub fn sample_grain(grain: &[f32], x: f64, y: f64) -> f64 {
    bilinear(grain, GRAIN_SIZE, x - 0.5, y - 0.5, true)
}

/// `map` (`n` a side) at pixel position (`x`, `y`), bilinear; past its edges it wraps when `wrap`,
/// else it is the edge's value.
fn bilinear(map: &[f32], n: usize, x: f64, y: f64, wrap: bool) -> f64 {
    let at = |i: i64, j: i64| -> f64 {
        let (i, j) = if wrap { (i.rem_euclid(n as i64), j.rem_euclid(n as i64)) } else { (i.clamp(0, n as i64 - 1), j.clamp(0, n as i64 - 1)) };
        f64::from(map[j as usize * n + i as usize])
    };
    let (ix, iy) = (x.floor() as i64, y.floor() as i64);
    let (tx, ty) = (x - x.floor(), y - y.floor());
    let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * tx;
    let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * tx;
    top + (bottom - top) * ty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_is_round_and_ragged_and_the_grain_varies() {
        let tip = bristle_tip();
        assert!(sample_tip(tip, 0.0, 0.0) > 0.5, "ink in the middle");
        assert_eq!(sample_tip(tip, 0.99, 0.2), 0.0, "none outside the tip");
        let ring: Vec<f64> = (0..36)
            .map(|k| {
                let a = f64::from(k * 10).to_radians();
                sample_tip(tip, 0.8 * a.cos(), 0.8 * a.sin())
            })
            .collect();
        assert!(ring.iter().any(|v| *v < 0.3) && ring.iter().any(|v| *v > 0.5), "a ragged edge: {ring:?}");
        let grain = paper_grain();
        let (lo, hi) = grain.iter().fold((1f32, 0f32), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(lo < 0.4 && hi > 0.9, "the grain varies: {lo} .. {hi}");
        assert!((sample_grain(grain, 3.5, 7.5) - sample_grain(grain, 3.5 + GRAIN_SIZE as f64, 7.5)).abs() < 1e-9, "it tiles");
    }
}

// GLOSSARY
// - `TIP_SIZE`, `GRAIN_SIZE`: the bristle tip's and the paper grain's sizes, 96 and 256 px a side.
// - `Rng`: a small seeded generator (xorshift), so the images are always the same.
// - `bristle_tip`: the bristle tip, ink per pixel, a ragged body with bristle clusters.
// - `paper_grain`: the paper grain, ink taken per pixel, tiling fractal noise with fibre flecks.
// - `smooth`: smoothstep.
// - `sample_tip`: the tip at a point across it, bilinear, 0 outside.
// - `sample_grain`: the grain at a point in grain pixels, tiling, bilinear.
// - `bilinear`: a map sampled bilinearly, wrapped or clamped at its edges.
