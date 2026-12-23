//! Seeded paper relief tile for the wet brush. Voronoi floc cells modulate sparse Gabor noise;
//! fine stretched grain and curly fibre octaves add detail; hard clamps then bound particle size,
//! isolated valleys and the low tail, and the result is rank-mapped onto a target relief histogram.
//! Every layer is built in the Fourier domain on an n x n torus, so the tile repeats seamlessly.
//! Shared by ETC (document papers, seeded per file) and InkLab (tuning replays).
use std::f64::consts::PI;

// Owner clamps. Smallest video fleck: median FWHM 1.33 canvas px -> Gaussian sigma 0.57, rounded up.
pub const FLOOR_SIGMA_MIN: f64 = 0.6;
pub const GRAIN_SIGMA_MIN: f64 = 0.6;
pub const DMAX_MAX: f64 = 0.10;
pub const LOW_PCT_MIN: f64 = 1.0;
/// Low-pass scale (px) that separates floc-scale tone from grain when `floc_relief` < 1.
const FLOC_SIGMA: f64 = 8.0;

macro_rules! params {
    ($($name:ident = $v:expr),* $(,)?) => {
        /// Generator parameters. Defaults are the tuned Xuan match (grain search v7 incumbent).
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct PaperParams { $(pub $name: f64,)* }
        impl Default for PaperParams {
            fn default() -> Self { Self { $($name: $v,)* } }
        }
        impl PaperParams {
            /// Sets one parameter by name; false if the name is unknown.
            pub fn set(&mut self, key: &str, value: f64) -> bool {
                match key { $(stringify!($name) => self.$name = value,)* _ => return false }
                true
            }
            /// Every parameter with its name, in declaration order.
            pub fn entries(&self) -> Vec<(&'static str, f64)> {
                vec![$((stringify!($name), self.$name),)*]
            }
        }
    };
}
params! {
    n = 512., angle = 99.3995,
    g_density = 0.0491, g_len = 2.2525, g_wid = 0.9756, g_freq = 0.1498, size_var = 0.3453,
    floc_n = 28.7807, floc_stretch = 1.0, floc_contrast = 0.4442, floc_edge = 6.7649, floc_gap = 0.3472,
    cell_spread = 1.926, w_floc = 0.7336, floc_blur = 5.0887,
    w_rough = 0.3698, rough_size = 0.6, rough_stretch = 3.1107, rough_lac = 1.9631,
    w_fiber = 0.2328, fiber_size = 6.0331,
    contrast = 1.1461, lift = -0.003, floor_sigma = 0.6044, dmax = 0.0829, low_pct = 2.2694,
    floc_relief = 0.35,
}

impl PaperParams {
    /// Applies the owner clamps; they hold whatever the parameters say.
    pub fn clamped(mut self) -> Self {
        self.floor_sigma = self.floor_sigma.max(FLOOR_SIGMA_MIN);
        self.g_wid = self.g_wid.max(GRAIN_SIGMA_MIN);
        self.g_len = self.g_len.max(self.g_wid);
        self.rough_size = self.rough_size.max(GRAIN_SIGMA_MIN);
        self.dmax = self.dmax.min(DMAX_MAX);
        self.low_pct = self.low_pct.max(LOW_PCT_MIN);
        self.floc_relief = self.floc_relief.clamp(0., 1.);
        self
    }
}

/// A generated tile. `relief` is what the brush feels (floc tone damped by `floc_relief`);
/// `surface` is the full relief the eye sees (display grey and emboss light).
pub struct PaperTile {
    pub n: usize,
    pub relief: Vec<u8>,
    pub surface: Vec<u8>,
    /// Largest remaining drop below the 5x5 median of `relief` (limiter check).
    pub limiter_max: f64,
    /// Low-tail clip level of `relief`.
    pub floor: f64,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        let u = self.unit().max(1e-300);
        (-2. * u.ln()).sqrt() * (2. * PI * self.unit()).cos()
    }
    fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize % n
    }
    fn white(&mut self, len: usize) -> Vec<f64> {
        (0..len).map(|_| self.normal()).collect()
    }
}

/// In-place radix-2 FFT of one line. `inverse` flips the twiddle sign; scaling is left to the caller.
fn fft1(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1. } else { -1. };
    let mut len = 2;
    while len <= n {
        let ang = sign * 2. * PI / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1., 0.);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
        }
        len <<= 1;
    }
}

pub(crate) fn fft2(re: &mut [f64], im: &mut [f64], n: usize, inverse: bool) {
    for y in 0..n {
        fft1(&mut re[y * n..(y + 1) * n], &mut im[y * n..(y + 1) * n], inverse);
    }
    let (mut cr, mut ci) = (vec![0.; 16 * n], vec![0.; 16 * n]);
    // Columns in batches, so each row's cache line is read once.
    const BATCH: usize = 16;
    for x0 in (0..n).step_by(BATCH) {
        let batch = BATCH.min(n - x0);
        for y in 0..n {
            for b in 0..batch {
                cr[b * n + y] = re[y * n + x0 + b];
                ci[b * n + y] = im[y * n + x0 + b];
            }
        }
        for b in 0..batch {
            fft1(&mut cr[b * n..(b + 1) * n], &mut ci[b * n..(b + 1) * n], inverse);
        }
        for y in 0..n {
            for b in 0..batch {
                re[y * n + x0 + b] = cr[b * n + y];
                im[y * n + x0 + b] = ci[b * n + y];
            }
        }
    }
}

/// Circular convolution of a real field with a real, symmetric transfer function.
fn filter(field: &[f64], hat: &[f64], n: usize) -> Vec<f64> {
    let mut re = field.to_vec();
    let mut im = vec![0.; n * n];
    fft2(&mut re, &mut im, n, false);
    for i in 0..n * n {
        re[i] *= hat[i];
        im[i] *= hat[i];
    }
    fft2(&mut re, &mut im, n, true);
    let s = (n * n) as f64;
    re.iter().map(|v| v / s).collect()
}

fn freq(k: usize, n: usize) -> f64 {
    if k < n.div_ceil(2) { k as f64 / n as f64 } else { (k as f64 - n as f64) / n as f64 }
}

/// Transfer function from frequency components along (u) and across (v) the direction theta
/// (degrees, image coordinates, 90 = vertical).
fn hat(n: usize, theta: f64, f: impl Fn(f64, f64) -> f64) -> Vec<f64> {
    let (c, s) = (theta.to_radians().cos(), theta.to_radians().sin());
    let mut out = vec![0.; n * n];
    for y in 0..n {
        let fy = freq(y, n);
        for x in 0..n {
            let fx = freq(x, n);
            out[y * n + x] = f(fx * c + fy * s, -fx * s + fy * c);
        }
    }
    out
}

fn gauss(u: f64, v: f64, along: f64, across: f64) -> f64 {
    (-2. * PI * PI * (along * along * u * u + across * across * v * v)).exp()
}

/// Real Gabor kernel spectrum: envelope sigma `len` along, `wid` across, cosine ripple f0 across.
fn gabor_hat(n: usize, theta: f64, len: f64, wid: f64, f0: f64) -> Vec<f64> {
    hat(n, theta, |u, v| 0.5 * (gauss(u, v - f0, len, wid) + gauss(u, v + f0, len, wid)))
}

/// One octave band (difference of two stretched Gaussians, the second twice as large).
pub(crate) fn band_hat(n: usize, theta: f64, s: f64, stretch: f64) -> Vec<f64> {
    hat(n, theta, |u, v| gauss(u, v, stretch * s, s) - gauss(u, v, 2. * stretch * s, 2. * s))
}

fn blur(field: &[f64], n: usize, sigma: f64) -> Vec<f64> {
    filter(field, &hat(n, 0., |u, v| gauss(u, v, sigma, sigma)), n)
}

fn normalize(a: &mut [f64]) {
    let m = a.iter().sum::<f64>() / a.len() as f64;
    let s = (a.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / a.len() as f64).sqrt();
    for v in a.iter_mut() {
        *v = if s > 1e-12 { (*v - m) / s } else { 0. };
    }
}

struct Flocs {
    rate: Vec<f64>,
    dang: Vec<f64>,
    dsize: Vec<f64>,
}

/// Voronoi floc cells on the torus, elongated vertically by compressing y before the distance test.
/// Each cell carries an impulse density, an angle offset and a size factor. Density thins toward
/// cell boundaries (F2 - F1 below floc_edge), leaving gaps between flocs.
fn flocs(p: &PaperParams, n: usize, rng: &mut Rng) -> Flocs {
    let k = p.floc_n.round().max(1.) as usize;
    let st = p.floc_stretch;
    let (w, h) = (n as f64, n as f64 / st);
    let sites: Vec<(f64, f64)> = (0..k).map(|_| (rng.unit() * w, rng.unit() * h)).collect();
    let dens: Vec<f64> = (0..k).map(|_| (p.floc_contrast * rng.normal()).exp()).collect();
    let ang: Vec<f64> = (0..k).map(|_| p.cell_spread * rng.normal()).collect();
    let size: Vec<f64> = (0..k).map(|_| (p.size_var * rng.normal()).exp()).collect();
    let wrap = |d: f64, period: f64| {
        let d = d.abs() % period;
        d.min(period - d)
    };
    let mut out = Flocs { rate: vec![0.; n * n], dang: vec![0.; n * n], dsize: vec![0.; n * n] };
    for y in 0..n {
        let py = (y as f64 + 0.5) / st;
        for x in 0..n {
            let px = x as f64 + 0.5;
            let (mut d1, mut d2, mut i1) = (f64::MAX, f64::MAX, 0);
            for (i, &(sx, sy)) in sites.iter().enumerate() {
                let (dx, dy) = (wrap(px - sx, w), wrap(py - sy, h));
                let d = dx * dx + dy * dy;
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    i1 = i;
                } else if d < d2 {
                    d2 = d;
                }
            }
            let edge = ((d2.sqrt() - d1.sqrt()) / p.floc_edge.max(1e-3)).clamp(0., 1.);
            let e = edge * edge * (3. - 2. * edge);
            let j = y * n + x;
            out.rate[j] = dens[i1] * (1. - p.floc_gap * (1. - e));
            out.dang[j] = ang[i1];
            out.dsize[j] = size[i1];
        }
    }
    out
}

/// Sparse Gabor convolution noise. Poisson impulses with +-1 weights are thinned by the floc rate,
/// take angle and size from their cell, and are binned into angle x size banks; each bank is one
/// FFT convolution with its Gabor kernel.
fn gabor(p: &PaperParams, n: usize, rng: &mut Rng, f: &Flocs) -> Vec<f64> {
    let mean = p.g_density * (n * n) as f64;
    let count = (mean + mean.sqrt() * rng.normal()).round().max(0.) as usize;
    let top = f.rate.iter().cloned().fold(1e-12, f64::max);
    let spread = p.cell_spread;
    let var = p.size_var;
    let angles: Vec<f64> = if spread > 0.5 { (0..5).map(|i| (i as f64 - 2.) * spread).collect() } else { vec![0.] };
    let sizes: Vec<f64> = if var > 0.02 { (0..3).map(|i| (i as f64 - 1.) * 1.5 * var).collect() } else { vec![0.] };
    let nearest = |v: f64, bins: &[f64]| {
        (0..bins.len()).min_by(|&a, &b| (v - bins[a]).abs().total_cmp(&(v - bins[b]).abs())).unwrap()
    };
    let mut banks = vec![vec![0.; n * n]; angles.len() * sizes.len()];
    let (mut kept, mut tries) = (0, 0);
    while kept < count && tries < 3 * count {
        tries += 1;
        let j = rng.below(n * n);
        if rng.unit() * top >= f.rate[j] {
            continue;
        }
        let b = nearest(f.dang[j], &angles) * sizes.len() + nearest(f.dsize[j].ln(), &sizes);
        banks[b][j] += if rng.unit() < 0.5 { -1. } else { 1. };
        kept += 1;
    }
    let mut out = vec![0.; n * n];
    for (ia, &da) in angles.iter().enumerate() {
        for (is, &ds) in sizes.iter().enumerate() {
            let imp = &banks[ia * sizes.len() + is];
            if imp.iter().all(|v| *v == 0.) {
                continue;
            }
            let s = ds.exp();
            let k = gabor_hat(n, p.angle + da, s * p.g_len, (s * p.g_wid).max(GRAIN_SIGMA_MIN), p.g_freq / s);
            for (o, v) in out.iter_mut().zip(filter(imp, &k, n)) {
                *o += v;
            }
        }
    }
    out
}

/// Fine grain: four octaves from rough_size upward, each rough_lac times larger and 0.8 times the
/// weight, all stretched rough_stretch times along the streak axis.
fn rough(p: &PaperParams, n: usize, rng: &mut Rng) -> Vec<f64> {
    let mut out = vec![0.; n * n];
    let mut amp = 1.;
    for i in 0..4 {
        let s = p.rough_size * p.rough_lac.powi(i);
        let mut b = filter(&rng.white(n * n), &band_hat(n, p.angle, s, p.rough_stretch), n);
        normalize(&mut b);
        for (o, v) in out.iter_mut().zip(b) {
            *o += amp * v;
        }
        amp *= 0.8;
    }
    out
}

/// Curly threads: gradient magnitude of five octaves that shrink 1.7 times and halve in weight while
/// their orientation turns 46 degrees per octave. Ridges of the gradient form thin wandering lines.
fn fiber(p: &PaperParams, n: usize, rng: &mut Rng) -> Vec<f64> {
    let mut h = vec![0.; n * n];
    let mut amp = 1.;
    for i in 0..5 {
        let s = (p.fiber_size / 1.7f64.powi(i)).max(GRAIN_SIGMA_MIN);
        let mut b = filter(&rng.white(n * n), &band_hat(n, p.angle + 46. * i as f64, s, 1.5), n);
        normalize(&mut b);
        for (o, v) in h.iter_mut().zip(b) {
            *o += amp * v;
        }
        amp *= 0.5;
    }
    let at = |x: usize, y: usize| h[(y % n) * n + x % n];
    let mut out = vec![0.; n * n];
    for y in 0..n {
        for x in 0..n {
            let gx = (at(x + 1, y) - at(x + n - 1, y)) / 2.;
            let gy = (at(x, y + 1) - at(x, y + n - 1)) / 2.;
            out[y * n + x] = gx.hypot(gy);
        }
    }
    out
}

fn percentile(sorted: &[f64], q: f64) -> f64 {
    let pos = q / 100. * (sorted.len() - 1) as f64;
    let (i, t) = (pos.floor() as usize, pos.fract());
    sorted[i] + t * (sorted[(i + 1).min(sorted.len() - 1)] - sorted[i])
}

fn median_at(r: &[f64], n: usize, x: usize, y: usize) -> f64 {
    let mut win = [0.; 25];
    for (k, v) in win.iter_mut().enumerate() {
        *v = r[(y + n + k / 5 - 2) % n * n + (x + n + k % 5 - 2) % n];
    }
    *win.select_nth_unstable_by(12, f64::total_cmp).1
}

fn median5(r: &[f64], n: usize) -> Vec<f64> {
    (0..n * n).map(|i| median_at(r, n, i % n, i / n)).collect()
}

struct Finished {
    relief: Vec<u8>,
    floor: f64,
    limiter_max: f64,
}

/// Clamp stage: particle-size floor blur, rank map onto the target histogram, contrast and lift,
/// low-tail clip, then the local-min limiter (iterated until no pixel sits more than dmax below
/// its 5x5 median), repeated on the 8-bit values.
fn finish(h: &[f64], p: &PaperParams, n: usize, target: &[f64]) -> Finished {
    let h = blur(h, n, p.floor_sigma);
    let mut order: Vec<usize> = (0..n * n).collect();
    order.sort_by(|&a, &b| h[a].total_cmp(&h[b]));
    let mut r = vec![0.; n * n];
    for (rank, &i) in order.iter().enumerate() {
        let v = target[rank * target.len() / (n * n)];
        r[i] = 0.5 + p.lift + p.contrast * (v - 0.5);
    }
    let mut sorted = r.clone();
    sorted.sort_by(f64::total_cmp);
    let floor = percentile(&sorted, p.low_pct);
    for v in r.iter_mut() {
        *v = v.max(floor);
    }
    let dmax = p.dmax;
    limit(&mut r, n, dmax, |m| m - dmax);
    for v in r.iter_mut() {
        *v = (v.clamp(0., 1.) * 255.).round() / 255.;
    }
    limit(&mut r, n, dmax, |m| ((m - dmax) * 255.).ceil() / 255.);
    let relief: Vec<u8> = r.iter().map(|v| (v.clamp(0., 1.) * 255.).round() as u8).collect();
    let rf: Vec<f64> = relief.iter().map(|&v| v as f64 / 255.).collect();
    let limiter_max = median5(&rf, n).iter().zip(&rf).map(|(m, v)| m - v).fold(f64::MIN, f64::max);
    Finished { relief, floor, limiter_max }
}

/// Raises every pixel more than dmax below its 5x5 median to `to(median)`, until none remain.
pub(crate) fn limit(r: &mut [f64], n: usize, dmax: f64, to: impl Fn(f64) -> f64) {
    let mut check: Vec<u32> = (0..(n * n) as u32).collect();
    let mut queued = vec![false; n * n];
    for _ in 0..200 {
        let mut raised: Vec<(u32, f64)> = Vec::new();
        for &i in &check {
            let (x, y) = (i as usize % n, i as usize / n);
            // The median stands dmax above only where 13 of the 25 do.
            let bar = r[i as usize] + dmax + 1e-9;
            let mut above = 0;
            for dy in 0..5 {
                let row = (y + n + dy - 2) % n * n;
                if (2..n - 2).contains(&x) {
                    above += r[row + x - 2..row + x + 3].iter().map(|v| u32::from(*v > bar)).sum::<u32>();
                } else {
                    above += (0..5).map(|dx| u32::from(r[row + (x + n + dx - 2) % n] > bar)).sum::<u32>();
                }
                if above + 5 * (4 - dy as u32) < 13 {
                    break;
                }
            }
            if above >= 13 {
                raised.push((i, median_at(r, n, x, y)));
            }
        }
        if raised.is_empty() {
            break;
        }
        // Only what sees a raised pixel can change next.
        check.clear();
        for &(i, m) in &raised {
            r[i as usize] = to(m);
            let (x, y) = (i as usize % n, i as usize / n);
            for dy in 0..5 {
                for dx in 0..5 {
                    let j = (y + n + dy - 2) % n * n + (x + n + dx - 2) % n;
                    if !std::mem::replace(&mut queued[j], true) {
                        check.push(j as u32);
                    }
                }
            }
        }
        check.iter().for_each(|&j| queued[j as usize] = false);
    }
}

/// Generates the tile for `seed`. `target` is the sorted relief histogram to rank-map onto
/// (values 0..1, e.g. the Xuan stock's relief channel).
pub fn generate(params: &PaperParams, seed: u64, target: &[f64]) -> PaperTile {
    let p = params.clamped();
    let n = p.n as usize;
    assert!(n.is_power_of_two(), "n must be a power of two");
    let mut rng = Rng(seed ^ 0x5EED_0F_F1B3E);
    let f = flocs(&p, n, &mut rng);
    let mut g = gabor(&p, n, &mut rng, &f);
    normalize(&mut g);
    let mut form = blur(&f.rate.iter().map(|r| (r + 1e-3).ln()).collect::<Vec<_>>(), n, p.floc_blur);
    normalize(&mut form);
    let mut ro = rough(&p, n, &mut rng);
    normalize(&mut ro);
    let mut fi = fiber(&p, n, &mut rng);
    normalize(&mut fi);
    let h: Vec<f64> = (0..n * n).map(|i| g[i] + p.w_floc * form[i] + p.w_rough * ro[i] + p.w_fiber * fi[i]).collect();
    let surface = finish(&h, &p, n, target);
    // The brush feels the floc-scale tone at floc_relief strength: the finished surface minus part of
    // its low-pass, without re-mapping (which would raise fine contrast).
    let relief = if p.floc_relief < 1. {
        let sf: Vec<f64> = surface.relief.iter().map(|&v| v as f64 / 255.).collect();
        let lo = blur(&sf, n, FLOC_SIGMA);
        let mean = lo.iter().sum::<f64>() / lo.len() as f64;
        let mut r: Vec<f64> = sf
            .iter()
            .zip(&lo)
            .map(|(v, l)| ((v - (1. - p.floc_relief) * (l - mean)).clamp(0., 1.) * 255.).round() / 255.)
            .collect();
        let dmax = p.dmax;
        limit(&mut r, n, dmax, |m| ((m - dmax) * 255.).ceil() / 255.);
        let r: Vec<u8> = r.iter().map(|v| (v.clamp(0., 1.) * 255.).round() as u8).collect();
        let rf: Vec<f64> = r.iter().map(|&v| v as f64 / 255.).collect();
        let limiter_max = median5(&rf, n).iter().zip(&rf).map(|(m, v)| m - v).fold(f64::MIN, f64::max);
        Finished { relief: r, floor: surface.floor, limiter_max }
    } else {
        Finished { relief: surface.relief.clone(), floor: surface.floor, limiter_max: surface.limiter_max }
    };
    PaperTile { n, relief: relief.relief, surface: surface.relief, limiter_max: relief.limiter_max, floor: relief.floor }
}

/// Display grey of a surface: 228 + 5.21 x the standardised relief seen through a 1 px blur.
pub fn display(surface: &[u8], n: usize) -> Vec<u8> {
    let mut d = blur(&surface.iter().map(|&v| v as f64).collect::<Vec<_>>(), n, 1.);
    normalize(&mut d);
    d.iter().map(|v| (228. + 5.21 * v).round().clamp(0., 255.) as u8).collect()
}

/// Emboss light of a surface on the torus: Lambert slope term with the light at the upper left,
/// divided by its RMS, so a strength is the brightness change at one RMS slope.
pub fn slope(surface: &[u8], n: usize) -> Vec<f32> {
    let at = |x: usize, y: usize| surface[(y % n) * n + x % n] as f32 / 255.;
    let mut s: Vec<f32> = (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            let dx = at(x + 1, y) - at(x + n - 1, y);
            let dy = at(x, y + 1) - at(x, y + n - 1);
            (dx + dy) * std::f32::consts::FRAC_1_SQRT_2
        })
        .collect();
    let rms = (s.iter().map(|v| f64::from(v * v)).sum::<f64>() / s.len() as f64).sqrt() as f32;
    s.iter_mut().for_each(|v| *v /= rms.max(1e-12));
    s
}

// GLOSSARY
// FLOOR_SIGMA_MIN / GRAIN_SIGMA_MIN: smallest particle size the tile may contain (Gaussian sigma, px).
// DMAX_MAX / LOW_PCT_MIN: limits on isolated valleys and the low relief tail.
// FLOC_SIGMA: low-pass scale separating floc tone from grain for floc_relief.
// PaperParams: generator parameters (defaults = tuned Xuan match); set / entries / clamped.
// PaperTile: generated relief (brush), surface (eye), limiter and floor checks.
// Rng: SplitMix64 generator with uniform, normal and index draws.
// fft1 / fft2 / filter: radix-2 FFT and circular convolution with a real transfer function.
// hat / gauss / gabor_hat / band_hat: transfer functions on axes along and across a direction.
// Flocs / flocs: Voronoi floc cells with per-cell impulse rate, angle offset and size factor.
// gabor: sparse Gabor convolution noise thinned by floc rate and banked by angle and size.
// rough / fiber: stretched fine-grain octaves and curly gradient-magnitude threads.
// median_at / median5: 5x5 median of one pixel, of all.
// finish / limit: clamp stage (floor blur, rank map, contrast, low clip, local-min limiter).
// generate: seeded tile; display: display grey; slope: emboss light term.
