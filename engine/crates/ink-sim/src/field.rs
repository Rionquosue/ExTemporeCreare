//! The seeded paper as one endless sheet. Every random draw is hashed from the seed and the page
//! coordinate it belongs to, so the sheet never repeats and any part of it can be made alone.
//! A block is made inside a window wider than the reach of every filter, then cropped: neighbouring
//! blocks agree at their edges. Statistics the tile generator took from its own pixels (means,
//! deviations, the rank map) come from one fixed calibration, the same for every block and seed.
use crate::paper::{PaperParams, band_hat, fft2, limit};
use std::f64::consts::PI;

/// Side of a block in page points.
pub const BLOCK: usize = 768;
const WINDOW: usize = 1024;
const MARGIN: usize = (WINDOW - BLOCK) / 2;
/// Side of a far block in its own pixels.
pub const FAR: usize = 256;
/// Side of the hash cells that floc sites are drawn in, in points.
const SITE_CELL: f64 = 64.;
/// The share of the tile parameters' `floc_n` per point: they were tuned on a 512 square.
const TUNED: f64 = 512. * 512.;
const LEVELS: usize = 4096;
const FLOC_SIGMA: f64 = 8.;

/// One block: display grey, brush relief, and the emboss slope in 1/32 RMS.
pub struct Block {
    pub display: Vec<u8>,
    pub relief: Vec<u8>,
    pub slope: Vec<i8>,
}
impl Block {
    pub fn slope(&self, i: usize) -> f32 {
        f32::from(self.slope[i]) / 32.
    }
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
/// Random bits belonging to (x, y) in layer `layer`.
fn hash(seed: u64, layer: u64, x: i64, y: i64) -> u64 {
    let k = mix(seed ^ layer.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    mix(mix(k ^ (x as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)) ^ (y as u64).wrapping_mul(0xA076_1D64_78BD_642F))
}
fn unit(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}
/// Two independent normals from one hash.
fn normals(h: u64) -> (f64, f64) {
    let r = (-2. * unit(h).max(1e-300).ln()).sqrt();
    let (s, c) = (2. * PI * unit(mix(h ^ 0x5EED))).sin_cos();
    (r * c, r * s)
}

#[derive(Clone, Copy)]
struct Site {
    x: f64,
    y: f64,
    rate: f64,
    angle: f64,
    size: f64,
}

/// Floc sites within the page rectangle, a Poisson draw per hash cell.
fn sites(p: &PaperParams, seed: u64, x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Site> {
    let mean = p.floc_n / TUNED * SITE_CELL * SITE_CELL;
    let cell = |v: f64| (v / SITE_CELL).floor() as i64;
    let mut out = Vec::new();
    for cy in cell(y0)..=cell(y1) {
        for cx in cell(x0)..=cell(x1) {
            let mut h = hash(seed, 1, cx, cy);
            let mut draw = || {
                h = mix(h.wrapping_add(0x9E37_79B9_7F4A_7C15));
                h
            };
            let (stop, mut left) = ((-mean).exp(), unit(draw()));
            while left > stop {
                let (a, b) = normals(draw());
                let (c, _) = normals(draw());
                out.push(Site {
                    x: (cx as f64 + unit(draw())) * SITE_CELL,
                    y: (cy as f64 + unit(draw())) * SITE_CELL,
                    rate: (p.floc_contrast * a).exp(),
                    angle: p.cell_spread * b,
                    size: (p.size_var * c).exp(),
                });
                left *= unit(draw());
            }
        }
    }
    out
}

/// The floc cell at each of `n` x `n` samples `step` points apart from (x0, y0): the density, thinned
/// toward the cell's boundary, and the index of its site.
fn flocs(p: &PaperParams, seed: u64, x0: f64, y0: f64, n: usize, step: f64) -> (Vec<f64>, Vec<u32>, Vec<Site>) {
    const TILE: usize = 16;
    let (span, reach) = (n as f64 * step, 480.);
    let st = p.floc_stretch;
    let all = sites(p, seed, x0 - reach, y0 - reach, x0 + span + reach, y0 + span + reach);
    // Bucket the sites so a far block, which spans thousands, looks only at its neighbourhood.
    let cells = ((span + 2. * reach) / 160.).ceil() as usize + 1;
    let bucket = |v: f64, o: f64| (((v - o + reach) / 160.).max(0.) as usize).min(cells - 1);
    let mut buckets = vec![Vec::new(); cells * cells];
    for (i, s) in all.iter().enumerate() {
        buckets[bucket(s.y, y0) * cells + bucket(s.x, x0)].push(i as u32);
    }
    let (mut rate, mut index) = (vec![0.; n * n], vec![0; n * n]);
    let half = 0.5 * TILE as f64 * step;
    let radius = half * 2f64.sqrt() * st.max(1. / st);
    let mut near: Vec<(f64, u32)> = Vec::new();
    for ty in (0..n).step_by(TILE) {
        for tx in (0..n).step_by(TILE) {
            let (cx, cy) = (x0 + tx as f64 * step + half, y0 + ty as f64 * step + half);
            let grow = half + 440.;
            near.clear();
            for by in bucket(cy - grow, y0)..=bucket(cy + grow, y0) {
                for bx in bucket(cx - grow, x0)..=bucket(cx + grow, x0) {
                    near.extend(buckets[by * cells + bx].iter().map(|&i| {
                        let s = all[i as usize];
                        ((s.x - cx).hypot((s.y - cy) / st), i)
                    }));
                }
            }
            near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            // No site past the second nearest plus the tile's width can be first or second in it.
            let limit = near.get(1).map_or(f64::MAX, |s| s.0) + 2. * radius;
            let near = &near[..near.partition_point(|s| s.0 <= limit)];
            for y in ty..(ty + TILE).min(n) {
                for x in tx..(tx + TILE).min(n) {
                    let (px, py) = (x0 + (x as f64 + 0.5) * step, y0 + (y as f64 + 0.5) * step);
                    let (mut d1, mut d2, mut first) = (f64::MAX, f64::MAX, 0);
                    for &(_, i) in near {
                        let s = all[i as usize];
                        let (dx, dy) = (s.x - px, (s.y - py) / st);
                        let d = dx * dx + dy * dy;
                        if d < d1 {
                            (d2, d1, first) = (d1, d, i);
                        } else if d < d2 {
                            d2 = d;
                        }
                    }
                    let edge = ((d2.sqrt() - d1.sqrt()) / p.floc_edge.max(1e-3)).clamp(0., 1.);
                    let e = edge * edge * (3. - 2. * edge);
                    rate[y * n + x] = all[first as usize].rate * (1. - p.floc_gap * (1. - e));
                    index[y * n + x] = first;
                }
            }
        }
    }
    (rate, index, all)
}

/// Gaussian blur of an n x n field, edges held.
fn blur(a: &[f64], n: usize, sigma: f64) -> Vec<f64> {
    let reach = (4. * sigma).ceil() as usize;
    let mut k: Vec<f64> = (0..=reach).map(|i| (-0.5 * (i as f64 / sigma).powi(2)).exp()).collect();
    let sum = k[0] + 2. * k[1..].iter().sum::<f64>();
    k.iter_mut().for_each(|v| *v /= sum);
    // Whole rows at a time, so both passes run along memory.
    let mut rows = vec![0.; n * n];
    for y in 0..n {
        let out = &mut rows[y * n..(y + 1) * n];
        for (i, w) in k.iter().enumerate() {
            let (up, down) = (y.saturating_sub(i) * n, (y + i).min(n - 1) * n);
            let w = if i == 0 { 0.5 * w } else { *w };
            for ((o, a), b) in out.iter_mut().zip(&a[up..up + n]).zip(&a[down..down + n]) {
                *o += w * (a + b);
            }
        }
    }
    let mut out = vec![0.; n * n];
    let mut line = vec![0.; n + 2 * reach];
    for y in 0..n {
        let row = &rows[y * n..(y + 1) * n];
        line[..reach].fill(row[0]);
        line[reach..reach + n].copy_from_slice(row);
        line[reach + n..].fill(row[n - 1]);
        for (i, w) in k.iter().enumerate() {
            let w = if i == 0 { 0.5 * w } else { *w };
            for ((o, a), b) in out[y * n..(y + 1) * n].iter_mut().zip(&line[reach - i..]).zip(&line[reach + i..]) {
                *o += w * (a + b);
            }
        }
    }
    out
}

/// Sparse Gabor noise: signed impulses thinned by the floc density, each stamped with the kernel of
/// its cell's angle and size.
fn gabor(p: &PaperParams, seed: u64, x0: i64, y0: i64, rate: &[f64], index: &[u32], sites: &[Site], mean_rate: f64) -> Vec<f64> {
    let n = WINDOW;
    let (spread, var) = (p.cell_spread, p.size_var);
    let angles: Vec<f64> = if spread > 0.5 { (0..5).map(|i| (f64::from(i) - 2.) * spread).collect() } else { vec![0.] };
    let sizes: Vec<f64> = if var > 0.02 { (0..3).map(|i| (f64::from(i) - 1.) * 1.5 * var).collect() } else { vec![0.] };
    let nearest = |v: f64, bins: &[f64]| (0..bins.len()).min_by(|&a, &b| (v - bins[a]).abs().total_cmp(&(v - bins[b]).abs())).unwrap_or(0);
    let kernels: Vec<(usize, Vec<f64>)> = angles
        .iter()
        .flat_map(|&da| sizes.iter().map(move |&ds| (da, ds.exp())))
        .map(|(da, s)| {
            let (len, wid, f0) = (s * p.g_len, (s * p.g_wid).max(crate::paper::GRAIN_SIGMA_MIN), p.g_freq / s);
            let r = (4. * len.max(wid)).ceil() as usize;
            let (sn, cs) = (p.angle + da).to_radians().sin_cos();
            let side = 2 * r + 1;
            let k = (0..side * side)
                .map(|i| {
                    let (x, y) = ((i % side) as f64 - r as f64, (i / side) as f64 - r as f64);
                    let (a, b) = (x * cs + y * sn, y * cs - x * sn);
                    (-0.5 * ((a / len).powi(2) + (b / wid).powi(2))).exp() * (2. * PI * f0 * b).cos() / (2. * PI * len * wid)
                })
                .collect();
            (r, k)
        })
        .collect();
    let bank: Vec<usize> = sites.iter().map(|s| nearest(s.angle, &angles) * sizes.len() + nearest(s.size.ln(), &sizes)).collect();
    let mut out = vec![0.; n * n];
    for y in 0..n {
        for x in 0..n {
            let h = hash(seed, 2, x0 + x as i64, y0 + y as i64);
            let i = y * n + x;
            if unit(h) >= p.g_density * rate[i] / mean_rate {
                continue;
            }
            let sign = if h & 1 == 0 { 1. } else { -1. };
            let (r, k) = &kernels[bank[index[i] as usize]];
            let side = 2 * r + 1;
            let (left, right) = (x.saturating_sub(*r), (x + r + 1).min(n));
            for yy in y.saturating_sub(*r)..(y + r + 1).min(n) {
                let row = &k[(yy + r - y) * side + left + r - x..];
                for (o, v) in out[yy * n + left..yy * n + right].iter_mut().zip(row) {
                    *o += sign * v;
                }
            }
        }
    }
    out
}

/// Spectrum of a sum of independent noise octaves `(size, angle, weight)`, unit variance in all.
fn octaves(bands: &[(f64, f64, f64)], stretch: f64) -> Vec<f64> {
    let mut sum = vec![0.; WINDOW * WINDOW];
    let total: f64 = bands.iter().map(|b| b.2 * b.2).sum();
    for &(size, angle, weight) in bands {
        let hat = band_hat(WINDOW, angle, size, stretch);
        let power = hat.iter().map(|v| v * v).sum::<f64>() / hat.len() as f64;
        for (s, v) in sum.iter_mut().zip(hat) {
            *s += weight * weight * v * v / power / total;
        }
    }
    // Fade the kernel out before the margin, so no window feels noise its neighbour cannot see.
    let (mut re, mut im): (Vec<f64>, Vec<f64>) = sum.iter().map(|v| (v.sqrt(), 0.)).unzip();
    fft2(&mut re, &mut im, WINDOW, true);
    let near = |i: usize| i.min(WINDOW - i) as f64;
    for (i, v) in re.iter_mut().enumerate() {
        let d = near(i % WINDOW).hypot(near(i / WINDOW)) / (MARGIN - 8) as f64;
        *v *= if d < 1. { (0.5 * PI * d).cos().powi(2) } else { 0. } / (WINDOW * WINDOW) as f64;
    }
    im.fill(0.);
    fft2(&mut re, &mut im, WINDOW, false);
    let power = re.iter().map(|v| v * v).sum::<f64>() / re.len() as f64;
    re.iter_mut().for_each(|v| *v /= power.sqrt());
    re
}

/// Mean and deviation.
#[derive(Clone, Copy, Default)]
struct Norm(f64, f64);
impl Norm {
    fn of<'a>(v: impl Iterator<Item = &'a f64>) -> Self {
        let (mut n, mut a, mut b) = (0., 0., 0.);
        for x in v {
            (n, a, b) = (n + 1., a + x, b + x * x);
        }
        let mean = a / n;
        Self(mean, (b / n - mean * mean).max(1e-24).sqrt())
    }
    fn apply(self, v: f64) -> f64 {
        (v - self.0) / self.1
    }
}

/// A window's layers before they are weighed together.
struct Layers {
    gabor: Vec<f64>,
    form: Vec<f64>,
    rough: Vec<f64>,
    fiber: Vec<f64>,
}

/// The endless sheet's maker: parameters, filters and the fixed calibration.
pub struct Field {
    p: PaperParams,
    rough: Vec<f64>,
    curl: Vec<f64>,
    mean_rate: f64,
    norms: [Norm; 3],
    /// Height range and the relief at `LEVELS` even steps across it.
    range: (f64, f64),
    map: Vec<f64>,
    floor: f64,
    tone: f64,
    light: Norm,
    slope: f64,
    /// Display grey per unit of floc tone, for far blocks.
    far: f64,
}

fn interior<T: Copy>(a: &[T]) -> impl Iterator<Item = &T> {
    (MARGIN..MARGIN + BLOCK).flat_map(move |y| &a[y * WINDOW + MARGIN..y * WINDOW + MARGIN + BLOCK])
}

impl Field {
    fn blank(p: PaperParams) -> Self {
        let rough: Vec<_> = (0..4).map(|i| (p.rough_size * p.rough_lac.powi(i), p.angle, 0.8f64.powi(i))).collect();
        let curl: Vec<_> = (0..5)
            .map(|i| ((p.fiber_size / 1.7f64.powi(i)).max(crate::paper::GRAIN_SIGMA_MIN), p.angle + 46. * f64::from(i), 0.5f64.powi(i)))
            .collect();
        Self {
            rough: octaves(&rough, p.rough_stretch),
            curl: octaves(&curl, 1.5),
            p,
            mean_rate: 1.,
            norms: [Norm(0., 1.); 3],
            range: (0., 1.),
            map: vec![],
            floor: 0.,
            tone: 0.,
            light: Norm(0., 1.),
            slope: 1.,
            far: 0.,
        }
    }

    /// The calibration as numbers, for [`Field::saved`].
    pub fn calibration(&self) -> Vec<f64> {
        let [a, b, c] = self.norms;
        let mut out = vec![self.mean_rate, a.0, a.1, b.0, b.1, c.0, c.1, self.range.0, self.range.1, self.floor, self.tone, self.light.0, self.light.1, self.slope, self.far];
        out.extend(&self.map);
        out
    }

    /// The field with a calibration made earlier from the same parameters.
    pub fn saved(params: &PaperParams, calibration: &[f64]) -> Self {
        let mut f = Self::blank(params.clamped());
        let c = calibration;
        f.mean_rate = c[0];
        f.norms = [Norm(c[1], c[2]), Norm(c[3], c[4]), Norm(c[5], c[6])];
        f.range = (c[7], c[8]);
        (f.floor, f.tone, f.light, f.slope, f.far) = (c[9], c[10], Norm(c[11], c[12]), c[13], c[14]);
        f.map = c[15..].to_vec();
        f
    }

    /// `target` is the sorted relief histogram (0..1) the sheet keeps to.
    pub fn new(params: &PaperParams, target: &[f64]) -> Self {
        let mut f = Self::blank(params.clamped());
        // Four windows of fixed sheets stand for every sheet.
        const SAMPLES: std::ops::Range<u64> = 0..4;
        let rates: Vec<f64> = SAMPLES.map(|s| flocs(&f.p, s, 0., 0., WINDOW, 4.).0.iter().sum::<f64>() / (WINDOW * WINDOW) as f64).collect();
        f.mean_rate = rates.iter().sum::<f64>() / rates.len() as f64;
        let layers = threads(SAMPLES, |s| f.layers(s, 0, 0));
        let all = |pick: fn(&Layers) -> &Vec<f64>| Norm::of(layers.iter().flat_map(|l| interior(pick(l))));
        f.norms = [all(|l| &l.gabor), all(|l| &l.form), all(|l| &l.fiber)];
        let heights: Vec<Vec<f64>> = layers.iter().map(|l| f.height(l)).collect();
        let mut sorted: Vec<f64> = heights.iter().flat_map(|h| interior(h).copied()).collect();
        sorted.sort_unstable_by(f64::total_cmp);
        f.range = (sorted[0], sorted[sorted.len() - 1]);
        f.map = (0..LEVELS)
            .map(|i| {
                let v = f.range.0 + (f.range.1 - f.range.0) * i as f64 / (LEVELS - 1) as f64;
                let q = sorted.partition_point(|s| *s < v) as f64 / sorted.len() as f64;
                0.5 + f.p.lift + f.p.contrast * (target[((q * target.len() as f64) as usize).min(target.len() - 1)] - 0.5)
            })
            .collect();
        f.floor = 0.5 + f.p.lift + f.p.contrast * (target[(f.p.low_pct / 100. * (target.len() - 1) as f64) as usize] - 0.5);
        let surfaces: Vec<Vec<f64>> = heights.iter().map(|h| f.surface(h)).collect();
        f.tone = Norm::of(surfaces.iter().flat_map(|s| interior(s))).0;
        let seen: Vec<Vec<f64>> = surfaces.iter().map(|s| blur(s, WINDOW, 1.)).collect();
        f.light = Norm::of(seen.iter().flat_map(|s| interior(s)));
        let slopes: Vec<Vec<f64>> = surfaces.iter().map(|s| slopes(s)).collect();
        f.slope = Norm::of(slopes.iter().flat_map(|s| interior(s))).1;
        // Regression of the seen grey on the floc tone.
        let (mut sum, mut count) = (0., 0.);
        for (l, s) in layers.iter().zip(&seen) {
            for (a, b) in interior(&l.form).zip(interior(s)) {
                sum += f.norms[1].apply(*a) * f.light.apply(*b);
                count += 1.;
            }
        }
        f.far = sum / count;
        f
    }

    fn layers(&self, seed: u64, x0: i64, y0: i64) -> Layers {
        let (p, n) = (&self.p, WINDOW);
        let (rate, index, sites) = flocs(p, seed, x0 as f64, y0 as f64, n, 1.);
        let gabor = gabor(p, seed, x0, y0, &rate, &index, &sites, self.mean_rate);
        let form = blur(&rate.iter().map(|r| (r + 1e-3).ln()).collect::<Vec<_>>(), n, p.floc_blur);
        // Two real white noises share one transform: with even filters A and B,
        // out = A·W1 + i·B·W2 comes from Z = W1 + i·W2 and its mirror.
        let (mut re, mut im): (Vec<f64>, Vec<f64>) = (0..n * n)
            .map(|i| normals(hash(seed, 3, x0 + (i % n) as i64, y0 + (i / n) as i64)))
            .unzip();
        fft2(&mut re, &mut im, n, false);
        let (zr, zi) = (re.clone(), im.clone());
        for y in 0..n {
            for x in 0..n {
                let (i, j) = (y * n + x, (n - y) % n * n + (n - x) % n);
                let (a, b) = (0.5 * (self.rough[i] + self.curl[i]), 0.5 * (self.rough[i] - self.curl[i]));
                re[i] = a * zr[i] + b * zr[j];
                im[i] = a * zi[i] - b * zi[j];
            }
        }
        fft2(&mut re, &mut im, n, true);
        let scale = 1. / (n * n) as f64;
        re.iter_mut().for_each(|v| *v *= scale);
        let at = |x: usize, y: usize| im[(y % n) * n + x % n] * scale;
        let fiber = (0..n * n)
            .map(|i| {
                let (x, y) = (i % n, i / n);
                (0.5 * (at(x + 1, y) - at(x + n - 1, y))).hypot(0.5 * (at(x, y + 1) - at(x, y + n - 1)))
            })
            .collect();
        Layers { gabor, form, rough: re, fiber }
    }

    fn height(&self, l: &Layers) -> Vec<f64> {
        let (p, [g, form, fiber]) = (&self.p, self.norms);
        let h: Vec<f64> = (0..WINDOW * WINDOW)
            .map(|i| g.apply(l.gabor[i]) + p.w_floc * form.apply(l.form[i]) + p.w_rough * l.rough[i] + p.w_fiber * fiber.apply(l.fiber[i]))
            .collect();
        blur(&h, WINDOW, p.floor_sigma)
    }

    /// Heights mapped onto the target histogram, valleys clamped, in 8-bit steps.
    fn surface(&self, h: &[f64]) -> Vec<f64> {
        let step = (LEVELS - 1) as f64 / (self.range.1 - self.range.0);
        let r = h
            .iter()
            .map(|v| {
                let at = ((v - self.range.0) * step).clamp(0., (LEVELS - 1) as f64);
                let i = (at as usize).min(LEVELS - 2);
                (self.map[i] + (at - i as f64) * (self.map[i + 1] - self.map[i])).max(self.floor)
            })
            .collect();
        self.settle(r)
    }

    fn settle(&self, mut r: Vec<f64>) -> Vec<f64> {
        r.iter_mut().for_each(|v| *v = (v.clamp(0., 1.) * 255.).round() / 255.);
        let dmax = self.p.dmax;
        limit(&mut r, WINDOW, dmax, |m| ((m - dmax) * 255.).ceil() / 255.);
        r
    }

    /// Block (bx, by) of the sheet for `seed`: page points from (bx, by) x [`BLOCK`].
    pub fn block(&self, seed: u64, bx: i64, by: i64) -> Block {
        let origin = |b: i64| b * BLOCK as i64 - MARGIN as i64;
        let surface = self.surface(&self.height(&self.layers(seed, origin(bx), origin(by))));
        let low = blur(&surface, WINDOW, FLOC_SIGMA);
        let damp = 1. - self.p.floc_relief;
        let relief = self.settle(surface.iter().zip(&low).map(|(v, l)| v - damp * (l - self.tone)).collect());
        let byte = |v: f64| (v.clamp(0., 1.) * 255.).round() as u8;
        Block {
            display: interior(&blur(&surface, WINDOW, 1.)).map(|v| self.grey(self.light.apply(*v))).collect(),
            relief: interior(&relief).map(|v| byte(*v)).collect(),
            slope: interior(&slopes(&surface)).map(|v| (v / self.slope * 32.).round().clamp(-127., 127.) as i8).collect(),
        }
    }

    /// Display grey of a [`FAR`] square block of the sheet seen from afar, `step` points a pixel:
    /// the floc tone alone, the grain averaged away.
    pub fn far(&self, seed: u64, bx: i64, by: i64, step: f64) -> Vec<u8> {
        let pad = 16;
        let n = FAR + 2 * pad;
        let origin = |b: i64| ((b * FAR as i64) as f64 - pad as f64) * step;
        let rate = flocs(&self.p, seed, origin(bx), origin(by), n, step).0;
        let form = blur(&rate.iter().map(|r| (r + 1e-3).ln()).collect::<Vec<_>>(), n, (self.p.floc_blur / step).max(0.5));
        (0..FAR * FAR)
            .map(|i| self.grey(self.far * self.norms[1].apply(form[(i / FAR + pad) * n + i % FAR + pad])))
            .collect()
    }

    fn grey(&self, v: f64) -> u8 {
        (228. + 5.21 * v).round().clamp(0., 255.) as u8
    }
}

/// Lambert slope with the light at the upper left.
fn slopes(s: &[f64]) -> Vec<f64> {
    let n = WINDOW;
    let at = |x: usize, y: usize| s[(y % n) * n + x % n];
    (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            (at(x + 1, y) - at(x + n - 1, y) + at(x, y + 1) - at(x, y + n - 1)) * std::f64::consts::FRAC_1_SQRT_2
        })
        .collect()
}

/// `make` over `items` on as many threads as help, in order.
pub fn threads<I: Send, T: Send + Sync>(items: impl IntoIterator<Item = I>, make: impl Fn(I) -> T + Sync) -> Vec<T> {
    let items: Vec<std::sync::Mutex<Option<I>>> = items.into_iter().map(|i| std::sync::Mutex::new(Some(i))).collect();
    let out: Vec<std::sync::OnceLock<T>> = items.iter().map(|_| std::sync::OnceLock::new()).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)).min(items.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(item) = items.get(i) else { break };
                if let Some(v) = item.lock().ok().and_then(|mut v| v.take()) {
                    let _ = out[i].set(make(v));
                }
            });
        }
    });
    out.into_iter().filter_map(std::sync::OnceLock::into_inner).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A page point has the same height whichever window it is made in, so blocks meet unseen.
    #[test]
    fn windows_agree_where_they_overlap() {
        let target: Vec<f64> = (0..256).map(|i| f64::from(i) / 255.).collect();
        let f = Field::new(&PaperParams::default(), &target);
        let (a, b) = (f.layers(9, 0, 0), f.layers(9, BLOCK as i64, 0));
        let (ha, hb) = (f.surface(&f.height(&a)), f.surface(&f.height(&b)));
        // Points MARGIN - 1 to MARGIN + 1 inside the second window lie near the end of the first.
        let mut all = 0f64;
        for (name, p, q) in [("gabor", &a.gabor, &b.gabor), ("form", &a.form, &b.form), ("rough", &a.rough, &b.rough), ("fiber", &a.fiber, &b.fiber), ("surface", &ha, &hb)] {
            let worst = (MARGIN..WINDOW - MARGIN)
                .flat_map(|y| [MARGIN - 2, MARGIN, MARGIN + 2].map(|x| (p[y * WINDOW + BLOCK + x] - q[y * WINDOW + x]).abs()))
                .fold(0., f64::max);
            println!("{name}: {worst:.2e}");
            all = all.max(worst);
        }
        assert!(all < 1e-6, "windows differ by {all}");
    }
}

// GLOSSARY
// BLOCK / WINDOW / MARGIN: a block's side, the window it is made in, the border cropped off. FAR: a far block's side.
// SITE_CELL / TUNED: hash cell of the floc draw; the area floc_n counts for. LEVELS: steps of the rank map. FLOC_SIGMA: low-pass separating floc tone from grain.
// Block: display grey, brush relief, emboss slope of one block.
// mix / hash / unit / normals: random values belonging to a page coordinate.
// Site / sites / flocs: Voronoi floc cells drawn over the whole page; density and nearest site per sample.
// blur / slopes: Gaussian blur; emboss light term.
// gabor: sparse Gabor noise stamped impulse by impulse. octaves: one spectrum for a sum of noise octaves.
// Norm / Layers: mean and deviation; a window's gabor, floc, rough and fibre layers.
// Field: new (calibrates on fixed windows), calibration / saved (keep and reuse it), blank, layers, height, surface, settle (8-bit steps, valley limiter), block, far, grey.
// interior: a window without its margin. threads: parallel map in order.
// tests: neighbouring windows agree where they overlap.
