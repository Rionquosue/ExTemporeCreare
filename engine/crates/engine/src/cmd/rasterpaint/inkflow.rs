//! Wet ink on absorbent paper (`docs/inkmodel.md`): the Brush's dabs lay water and pigment on a
//! grid of paper cells; the paper absorbs the water, which spreads along its fibres (Darcy flow
//! on a capillary network, a dry cell taking water only once its wet neighbour is full enough),
//! carries the pigment with it, leaves it on the fibres as it goes, and evaporates fastest at the
//! edge of the wet area, which draws pigment there. What is left fixes where it is once dry. The
//! colour is the pigment's transmittance over the paper (Kubelka–Munk for a transparent ink).
//!
//! The grid covers a region of the stroke's splotch, grown as the stroke reaches further, in cells
//! of `b` × `b` splotch pixels. The paper (capacity, fibre density and direction, tooth) is fixed
//! to the document, so it is the same in every splotch and at every zoom.

use vectorcraft_geom::{Affine, Point};

use super::inkmaps;

/// The ink's settings, each 0..1 unless noted (`docs/inkmodel.md` §10).
#[derive(Clone, Debug)]
pub struct InkParams {
    /// Water a fully covered pixel gets, and the pigment in it.
    pub load: f64,
    pub density: f64,
    /// How fast the paper drinks the water, how far it runs in the paper, how much the edge
    /// follows the fibres, how fast the fibres take the pigment, how much pigment settles in the
    /// paper's tooth, how soon the ink dries, and how strongly the edge draws pigment out.
    pub absorbency: f64,
    pub spread: f64,
    pub feathering: f64,
    pub fixing: f64,
    pub granulation: f64,
    pub drying: f64,
    pub dark_edge: f64,
    /// The ink's colour at full density (sRGB 0..1).
    pub color: [f64; 3],
}

/// Simulation steps a millisecond of wall time.
pub const STEPS_PER_MS: f64 = 0.12;

/// The paper's fibre length scale in document points: cells are no larger.
const FIBRE_POINTS: f64 = 1.0;

/// The most cells the grid may hold.
const MAX_CELLS: usize = 2_500_000;

/// How far past the ink the grid reaches, in cells, so the ink can spread into it.
const MARGIN: i64 = 48;

/// Below this much water a cell is dry.
const DRY: f32 = 1e-4;

/// How many steps between updates of the blurred wet area (the edge's distance).
const BLUR_EVERY: u32 = 4;

/// The pigment thickness at which the ink shows its full colour.
const FULL: f64 = 1.0;

/// The 4 forward neighbours (the other 4 are their reverse): east, south-east, south, south-west,
/// with their direction (radians) and length.
const FORWARD: [(i64, i64, f64, f64); 4] = [
    (1, 0, 0.0, 1.0),
    (1, 1, std::f64::consts::FRAC_PI_4, std::f64::consts::SQRT_2),
    (0, 1, std::f64::consts::FRAC_PI_2, 1.0),
    (-1, 1, 3.0 * std::f64::consts::FRAC_PI_4, std::f64::consts::SQRT_2),
];

/// The paper at one cell: capacity, fibre density, fibre direction (radians) and tooth height.
#[derive(Clone, Copy, Default)]
struct Paper {
    c: f32,
    rho: f32,
    theta: f32,
    h: f32,
}

/// A stroke's wet ink.
pub struct InkSim {
    p: InkParams,
    /// Splotch pixels a cell, the splotch's size in cells, and its pixels → document map.
    b: u32,
    gw: i64,
    gh: i64,
    xf: Affine,
    /// The region held, in cells: origin and size.
    x0: i64,
    y0: i64,
    w: i64,
    h: i64,
    /// Surface water, pore water, suspended pigment, pigment moving in the pores, fixed pigment.
    water: Vec<f32>,
    sat: Vec<f32>,
    sus: Vec<f32>,
    flow: Vec<f32>,
    dep: Vec<f32>,
    /// Whether water has reached the cell, the blurred wet area, and the paper.
    wet: Vec<u8>,
    near: Vec<f32>,
    paper: Vec<Paper>,
    /// The cells that may still hold water (x0, y0, x1, y1), or none when all is dry.
    active: Option<[i64; 4]>,
    /// Steps owed (a fraction carried over), steps since the blur, and the cells changed since
    /// the canvas last asked (x0, y0, x1, y1).
    owed: f64,
    since_blur: u32,
    changed: Option<[i64; 4]>,
    /// The model's constants from the settings.
    k: Constants,
}

/// The model's constants (`docs/inkmodel.md`), from [`InkParams`].
#[derive(Clone, Copy)]
struct Constants {
    alpha: f32,
    kd: f32,
    aniso: f32,
    pin: f32,
    give: f32,
    beta: f32,
    beta_s: f32,
    gamma: f32,
    eps: f32,
    eta: f32,
    /// Surface water's flow over the paper, and how strongly the paper's tooth steers it.
    surface: f32,
    tooth: f32,
    blur: i64,
    absorb_k: [f32; 3],
}

impl Constants {
    fn of(p: &InkParams) -> Constants {
        let f = |v: f64| v.clamp(0.0, 1.0) as f32;
        // Stable when a cell's conductances, over its capacity, sum to under 1/2 (`docs/inkmodel.md`
        // §5): eight neighbours, the diagonals 1/√2, the anisotropy up to (1 + aniso), fibre
        // density up to 1.6, capacities between 0.3 and 0.7.
        let aniso = 3.0 * f(p.feathering);
        let sum = (4.0 + 4.0 / std::f32::consts::SQRT_2) * (1.0 + aniso) * 1.6 * (0.7 / 0.3);
        Constants {
            alpha: 0.02 + 0.4 * f(p.absorbency),
            // Within the bound for the mean cell; each exchange is capped as well (§5), so the
            // wettest, least absorbent cells can't overshoot.
            kd: 0.45 / sum * 6.0 * f(p.spread),
            aniso,
            pin: 0.05 + 0.35 * f(p.feathering),
            give: 0.02,
            beta: 0.0005 + 0.012 * f(p.fixing),
            beta_s: 0.001 + 0.01 * f(p.fixing),
            gamma: f(p.granulation),
            eps: 0.0002 + 0.003 * f(p.drying),
            eta: 16.0 * f(p.dark_edge),
            surface: 2.0,
            tooth: 0.6 * f(p.granulation),
            blur: 6,
            // Transparent ink: transmittance over white e^{-k x} gives the ink's colour at x = FULL.
            absorb_k: p.color.map(|c| (-(c.clamp(0.02, 1.0)).ln() / FULL) as f32),
        }
    }
}

/// A hash of two integers to 0..1.
fn hash01(x: i64, y: i64, seed: u64) -> f32 {
    let mut v = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ seed;
    v ^= v >> 31;
    v = v.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v ^= v >> 29;
    (v >> 40) as f32 / (1u64 << 24) as f32
}

/// Smooth value noise at (`x`, `y`) with lattice cells of `cell` units → 0..1.
fn noise(x: f64, y: f64, cell: f64, seed: u64) -> f32 {
    let (fx, fy) = (x / cell, y / cell);
    let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
    let s = |t: f64| (t * t * (3.0 - 2.0 * t)) as f32;
    let (tx, ty) = (s(fx - fx.floor()), s(fy - fy.floor()));
    let a = hash01(ix, iy, seed) + (hash01(ix + 1, iy, seed) - hash01(ix, iy, seed)) * tx;
    let b = hash01(ix, iy + 1, seed) + (hash01(ix + 1, iy + 1, seed) - hash01(ix, iy + 1, seed)) * tx;
    a + (b - a) * ty
}

impl InkSim {
    /// Wet ink for a splotch of `w` × `h` pixels placed by `xf` (pixels → document points), at
    /// `px_per_point` splotch pixels a point.
    pub fn new(p: InkParams, w: u32, h: u32, xf: Affine, px_per_point: f64) -> InkSim {
        let k = Constants::of(&p);
        let b = ((px_per_point * FIBRE_POINTS).floor() as u32).max(1);
        let (gw, gh) = (i64::from(w).div_euclid(i64::from(b)) + 1, i64::from(h).div_euclid(i64::from(b)) + 1);
        InkSim {
            p,
            b,
            gw,
            gh,
            xf,
            x0: 0,
            y0: 0,
            w: 0,
            h: 0,
            water: Vec::new(),
            sat: Vec::new(),
            sus: Vec::new(),
            flow: Vec::new(),
            dep: Vec::new(),
            wet: Vec::new(),
            near: Vec::new(),
            paper: Vec::new(),
            active: None,
            owed: 0.0,
            since_blur: 0,
            changed: None,
            k,
        }
    }

    /// The paper at cell (`cx`, `cy`), from the document point at its centre (fixed to the canvas).
    fn paper_at(&self, cx: i64, cy: i64) -> Paper {
        let b = f64::from(self.b);
        let at = self.xf * Point::new((cx as f64 + 0.5) * b, (cy as f64 + 0.5) * b);
        let grain = inkmaps::paper_grain();
        // The tooth from the paper grain; capacity from the tooth (Curtis 4.1).
        let h = inkmaps::sample_grain(grain, at.x / 0.5, at.y / 0.5) as f32;
        let c = 0.3 + 0.4 * h;
        // Fibre density: uniform ±(0.2 + 0.4 × feathering) about 1 (Wang and Rokne eq. 1), per
        // fibre-sized patch of paper; direction: a slow field, so fibres run in streaks.
        let spread = 0.2 + 0.4 * self.p.feathering.clamp(0.0, 1.0) as f32;
        let rho = 1.0 + 2.0 * spread * (hash01((at.x / FIBRE_POINTS).floor() as i64, (at.y / FIBRE_POINTS).floor() as i64, 7) - 0.5);
        let theta = noise(at.x, at.y, 24.0, 11) * std::f32::consts::PI * 2.0;
        Paper { c, rho, theta, h }
    }

    /// Hold the cells covering splotch pixels (`x0`, `y0`)–(`x1`, `y1`) and a margin round them.
    fn ensure(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        let b = i64::from(self.b);
        let (cx0, cy0) = ((i64::from(x0) / b - MARGIN).max(0), (i64::from(y0) / b - MARGIN).max(0));
        let (cx1, cy1) = ((i64::from(x1) / b + MARGIN + 1).min(self.gw), (i64::from(y1) / b + MARGIN + 1).min(self.gh));
        if self.w > 0 && cx0 >= self.x0 && cy0 >= self.y0 && cx1 <= self.x0 + self.w && cy1 <= self.y0 + self.h {
            return;
        }
        let (nx0, ny0) = if self.w > 0 { (cx0.min(self.x0), cy0.min(self.y0)) } else { (cx0, cy0) };
        let (nx1, ny1) = if self.w > 0 { (cx1.max(self.x0 + self.w), cy1.max(self.y0 + self.h)) } else { (cx1, cy1) };
        let (nw, nh) = (nx1 - nx0, ny1 - ny0);
        if (nw * nh) as usize > MAX_CELLS {
            return;
        }
        let n = (nw * nh) as usize;
        let mut grown = InkSim {
            water: vec![0.0; n],
            sat: vec![0.0; n],
            sus: vec![0.0; n],
            flow: vec![0.0; n],
            dep: vec![0.0; n],
            wet: vec![0; n],
            near: vec![0.0; n],
            paper: vec![Paper::default(); n],
            x0: nx0,
            y0: ny0,
            w: nw,
            h: nh,
            ..InkSim::new(self.p.clone(), 0, 0, self.xf, 1.0)
        };
        for y in 0..nh {
            for x in 0..nw {
                let (cx, cy) = (nx0 + x, ny0 + y);
                let i = (y * nw + x) as usize;
                if cx >= self.x0 && cy >= self.y0 && cx < self.x0 + self.w && cy < self.y0 + self.h {
                    let j = ((cy - self.y0) * self.w + (cx - self.x0)) as usize;
                    grown.water[i] = self.water[j];
                    grown.sat[i] = self.sat[j];
                    grown.sus[i] = self.sus[j];
                    grown.flow[i] = self.flow[j];
                    grown.dep[i] = self.dep[j];
                    grown.wet[i] = self.wet[j];
                    grown.near[i] = self.near[j];
                    grown.paper[i] = self.paper[j];
                } else {
                    grown.paper[i] = self.paper_at(cx, cy);
                }
            }
        }
        self.x0 = nx0;
        self.y0 = ny0;
        self.w = nw;
        self.h = nh;
        self.water = grown.water;
        self.sat = grown.sat;
        self.sus = grown.sus;
        self.flow = grown.flow;
        self.dep = grown.dep;
        self.wet = grown.wet;
        self.near = grown.near;
        self.paper = grown.paper;
    }

    /// Get the cells under splotch pixels (`x0`, `y0`)–(`x1`, `y1`) ready for a dab.
    pub fn reach(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        self.ensure(x0, y0, x1, y1);
    }

    /// A dab covered splotch pixel (`x`, `y`) `f` more (0..1), with `ink` of the brush's ink
    /// left (0..1): lay water and pigment there (`docs/inkmodel.md` §3). A nearly dry brush lays
    /// nothing on the paper's high points.
    pub fn deposit(&mut self, x: u32, y: u32, f: f32, ink: f32) {
        let b = i64::from(self.b);
        let (cx, cy) = (i64::from(x) / b - self.x0, i64::from(y) / b - self.y0);
        if f <= 0.0 || cx < 0 || cy < 0 || cx >= self.w || cy >= self.h {
            return;
        }
        let i = (cy * self.w + cx) as usize;
        if ink < 0.35 && self.paper[i].h > 0.35 + ink {
            return;
        }
        let per_cell = 1.0 / (self.b * self.b) as f32;
        let water = self.p.load as f32 * 2.0 * f * ink * per_cell;
        self.water[i] += water;
        self.sus[i] += water * self.p.density as f32 * 1.6;
        self.wet[i] = 1;
        let a = self.active.get_or_insert([cx, cy, cx + 1, cy + 1]);
        *a = [a[0].min(cx), a[1].min(cy), a[2].max(cx + 1), a[3].max(cy + 1)];
        self.mark([cx, cy, cx + 1, cy + 1]);
    }

    /// Note cells (x0, y0, x1, y1) as changed for the canvas.
    fn mark(&mut self, r: [i64; 4]) {
        self.changed = Some(match self.changed {
            Some(c) => [c[0].min(r[0]), c[1].min(r[1]), c[2].max(r[2]), c[3].max(r[3])],
            None => r,
        });
    }

    /// Whether every cell is dry.
    pub fn is_dry(&self) -> bool {
        self.active.is_none()
    }

    /// Let `ms` milliseconds of wall time pass → the splotch pixels changed since last asked
    /// ([x0, y0, x1, y1]), if any.
    pub fn advance(&mut self, ms: f64) -> Option<[u32; 4]> {
        self.owed += ms.max(0.0) * STEPS_PER_MS;
        let n = self.owed.floor() as u32;
        self.owed -= f64::from(n);
        for _ in 0..n {
            if self.active.is_none() {
                break;
            }
            self.step();
        }
        self.take_changed()
    }

    /// Run until dry (at most `max_steps`): the ink as it will settle.
    pub fn settle(&mut self, max_steps: u32) {
        for _ in 0..max_steps {
            if self.active.is_none() {
                break;
            }
            self.step();
        }
        // Whatever is still wet fixes where it is.
        for i in 0..self.dep.len() {
            self.dep[i] += self.sus[i] + self.flow[i];
            self.sus[i] = 0.0;
            self.flow[i] = 0.0;
            self.water[i] = 0.0;
            self.sat[i] = 0.0;
        }
        if let Some(a) = self.active.take() {
            self.mark(a);
        }
    }

    /// The splotch pixels changed since last asked.
    pub fn take_changed(&mut self) -> Option<[u32; 4]> {
        let b = i64::from(self.b);
        self.changed.take().map(|[x0, y0, x1, y1]| {
            [((self.x0 + x0) * b).max(0) as u32, ((self.y0 + y0) * b).max(0) as u32, ((self.x0 + x1) * b) as u32, ((self.y0 + y1) * b) as u32]
        })
    }

    /// One step of the model over the active cells (`docs/inkmodel.md` §4–7).
    fn step(&mut self) {
        let Some([ax0, ay0, ax1, ay1]) = self.active else { return };
        let k = self.k;
        let w = self.w;
        // The region worked on: the active cells and a ring round them for the flow to reach.
        let (rx0, ry0, rx1, ry1) = ((ax0 - 1).max(0), (ay0 - 1).max(0), (ax1 + 1).min(self.w), (ay1 + 1).min(self.h));
        if self.since_blur == 0 {
            self.blur_wet(rx0, ry0, rx1, ry1);
        }
        self.since_blur = (self.since_blur + 1) % BLUR_EVERY;
        // §4 Absorption: fast at first, slowing as the pores fill; the pigment goes with the water.
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                let i = (y * w + x) as usize;
                let wt = self.water[i];
                if wt <= 0.0 {
                    continue;
                }
                let room = (self.paper[i].c - self.sat[i]).max(0.0);
                let a = wt.min(k.alpha * room);
                if a > 0.0 {
                    let g = self.sus[i] * a / wt;
                    self.water[i] = (self.water[i] - a).max(0.0);
                    self.sat[i] += a;
                    self.sus[i] = (self.sus[i] - g).max(0.0);
                    self.flow[i] += g;
                }
            }
        }
        // Surface water runs over the paper towards its low spots, within the wet area (its edge
        // held by surface tension), carrying its pigment: granulation (Curtis's paper slope, 4.3).
        if k.tooth > 0.0 {
            let mut dw = vec![0f32; ((rx1 - rx0) * (ry1 - ry0)) as usize];
            let mut dg = vec![0f32; dw.len()];
            let rw = rx1 - rx0;
            let at = |x: i64, y: i64| ((y - ry0) * rw + (x - rx0)) as usize;
            for y in ry0..ry1 {
                for x in rx0..rx1 {
                    let i = (y * w + x) as usize;
                    for (dx, dy, _, len) in FORWARD {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx >= rx1 || ny >= ry1 || nx < rx0 {
                            continue;
                        }
                        let j = (ny * w + nx) as usize;
                        if self.wet[i] == 0 || self.wet[j] == 0 || (self.water[i] <= 0.0 && self.water[j] <= 0.0) {
                            continue;
                        }
                        // Down the paper's tooth only: water drains locally into the low spots,
                        // at a rate set by how much water stands there.
                        let (hi, hj) = (self.paper[i].h, self.paper[j].h);
                        let (g, r, gx, gy, rxx, ryy, d) = if hi > hj { (i, j, x, y, nx, ny, hi - hj) } else { (j, i, nx, ny, x, y, hj - hi) };
                        let f = (k.surface * k.tooth * d / len as f32 * self.water[g]).min(self.water[g] / 8.0);
                        if f <= 0.0 {
                            continue;
                        }
                        let q = f * self.sus[g] / self.water[g].max(1e-6);
                        dw[at(gx, gy)] -= f;
                        dw[at(rxx, ryy)] += f;
                        dg[at(gx, gy)] -= q;
                        dg[at(rxx, ryy)] += q;
                        let _ = r;
                    }
                }
            }
            for y in ry0..ry1 {
                for x in rx0..rx1 {
                    let i = (y * w + x) as usize;
                    let l = at(x, y);
                    self.water[i] = (self.water[i] + dw[l]).max(0.0);
                    self.sus[i] = (self.sus[i] + dg[l]).max(0.0);
                }
            }
        }
        // §5 Spreading: Darcy flow between neighbours by their relative saturation, the
        // conductivity rising steeply with saturation; a dry cell takes water only once its wet
        // neighbour is past the pin; pigment goes with the water at the giver's concentration.
        let mut ds = vec![0f32; ((rx1 - rx0) * (ry1 - ry0)) as usize];
        let mut dq = vec![0f32; ds.len()];
        let rw = rx1 - rx0;
        let local = |x: i64, y: i64| ((y - ry0) * rw + (x - rx0)) as usize;
        let mut newly_wet = Vec::new();
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                let i = (y * w + x) as usize;
                let pi = self.paper[i];
                let si = self.sat[i];
                for (dx, dy, dir, len) in FORWARD {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < rx0 || ny < ry0 || nx >= rx1 || ny >= ry1 {
                        continue;
                    }
                    let j = (ny * w + nx) as usize;
                    let pj = self.paper[j];
                    let sj = self.sat[j];
                    if si <= 0.0 && sj <= 0.0 {
                        continue;
                    }
                    let (psi_i, psi_j) = (si / pi.c, sj / pj.c);
                    // Giver and receiver.
                    let (g, r, pg, pr, psi_g, psi_r, sg, sr) = if psi_i > psi_j { (i, j, pi, pj, psi_i, psi_j, si, sj) } else { (j, i, pj, pi, psi_j, psi_i, sj, si) };
                    if self.wet[r] == 0 && psi_g < k.pin {
                        continue;
                    }
                    let along = (dir as f32 - pg.theta).cos();
                    let kappa = 0.5 * (pg.rho + pr.rho) * (1.0 + k.aniso * along * along) / len as f32;
                    // Conductivity rising with saturation (linear: wetter paper conducts better).
                    let mean = 0.5 * (psi_g + psi_r);
                    let mut f = kappa * k.kd * mean * 0.5 * (pg.c + pr.c) * (psi_g - psi_r);
                    f = f.min(((sg - k.give * pg.c) / 8.0).max(0.0)).min(((pr.c - sr) / 8.0).max(0.0));
                    if f <= 0.0 {
                        continue;
                    }
                    let q = f * self.flow[g] / sg.max(1e-6);
                    let (gx, gy, rxx, ryy) = if g == i { (x, y, nx, ny) } else { (nx, ny, x, y) };
                    ds[local(gx, gy)] -= f;
                    ds[local(rxx, ryy)] += f;
                    dq[local(gx, gy)] -= q;
                    dq[local(rxx, ryy)] += q;
                    if self.wet[r] == 0 {
                        newly_wet.push(r);
                    }
                }
            }
        }
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                let i = (y * w + x) as usize;
                let l = local(x, y);
                self.sat[i] = (self.sat[i] + ds[l]).max(0.0);
                self.flow[i] = (self.flow[i] + dq[l]).max(0.0);
            }
        }
        if k.eta > 0.0 {
            self.edge_flow(rx0, ry0, rx1, ry1);
        }
        let mut active: Option<[i64; 4]> = None;
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                let i = (y * w + x) as usize;
                if self.wet[i] == 0 && self.sat[i] <= 0.0 && self.water[i] <= 0.0 {
                    continue;
                }
                let p = self.paper[i];
                // §6 Fixing: the fibres take pigment in proportion to their density; pigment in
                // the surface water settles, more in the paper's low spots.
                let fix = (k.beta * p.rho * self.flow[i]).max(0.0).min(self.flow[i]);
                self.flow[i] -= fix;
                let settle = (k.beta_s * self.sus[i] * (1.0 - k.gamma * p.h)).max(0.0).min(self.sus[i]);
                self.sus[i] -= settle;
                self.dep[i] += fix + settle;
                // §7 Evaporation; the edge's extra share is drawn from inside (`edge_flow`).
                let e = k.eps;
                let from_surface = self.water[i].min(e);
                self.water[i] -= from_surface;
                self.sat[i] = (self.sat[i] - (e - from_surface)).max(0.0);
                if self.water[i] + self.sat[i] < DRY {
                    // Dry: what is left fixes here.
                    self.dep[i] += self.sus[i] + self.flow[i];
                    self.sus[i] = 0.0;
                    self.flow[i] = 0.0;
                    self.water[i] = 0.0;
                    self.sat[i] = 0.0;
                    continue;
                }
                active = Some(match active {
                    Some(a) => [a[0].min(x), a[1].min(y), a[2].max(x + 1), a[3].max(y + 1)],
                    None => [x, y, x + 1, y + 1],
                });
            }
        }
        for r in newly_wet {
            self.wet[r] = 1;
        }
        self.active = active;
        self.mark([rx0, ry0, rx1, ry1]);
    }

    /// §7 The dark edge (Deegan et al. 1997): evaporation is fastest at the wet area's edge,
    /// and while the edge is held, water flows out from inside to replace it, carrying its
    /// pigment, which is left at the edge. Each wet cell near the edge evaporates
    /// ε·η·(1 − M̃) more, taken from its most inward wet neighbour with that neighbour's pigment.
    fn edge_flow(&mut self, rx0: i64, ry0: i64, rx1: i64, ry1: i64) {
        let k = self.k;
        let w = self.w;
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                let i = (y * w + x) as usize;
                if self.water[i] + self.sat[i] <= DRY || self.near[i] >= 1.0 {
                    continue;
                }
                let extra = k.eps * k.eta * (1.0 - self.near[i]);
                // The most inward wet neighbour.
                let mut from: Option<usize> = None;
                for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= self.h {
                        continue;
                    }
                    let j = (ny * w + nx) as usize;
                    if self.near[j] > self.near[i] && self.water[j] + self.sat[j] > DRY && from.is_none_or(|f| self.near[j] > self.near[f]) {
                        from = Some(j);
                    }
                }
                let Some(j) = from else { continue };
                // From the surface water first, then the pores, with the pigment each carries.
                let a = extra.min(self.water[j]);
                if a > 0.0 {
                    let g = self.sus[j] * a / self.water[j];
                    self.water[j] -= a;
                    self.sus[j] -= g;
                    self.sus[i] += g;
                }
                let b = (extra - a).min(self.sat[j]);
                if b > 0.0 {
                    let g = self.flow[j] * b / self.sat[j];
                    self.sat[j] -= b;
                    self.flow[j] -= g;
                    self.flow[i] += g;
                }
            }
        }
    }

    /// The wet area blurred over about [`Constants::blur`] cells (two box blurs): 1 deep inside
    /// the ink, falling towards its edge.
    fn blur_wet(&mut self, x0: i64, y0: i64, x1: i64, y1: i64) {
        let r = self.k.blur;
        let (bx0, by0, bx1, by1) = ((x0 - r).max(0), (y0 - r).max(0), (x1 + r).min(self.w), (y1 + r).min(self.h));
        let (bw, bh) = ((bx1 - bx0) as usize, (by1 - by0) as usize);
        let mut a: Vec<f32> = (0..bw * bh)
            .map(|k| {
                let (x, y) = (bx0 + (k % bw) as i64, by0 + (k / bw) as i64);
                let i = (y * self.w + x) as usize;
                if self.water[i] + self.sat[i] > DRY { 1.0 } else { 0.0 }
            })
            .collect();
        let half = (r / 2).max(1) as usize;
        for _ in 0..2 {
            // Rows, then columns.
            let mut t = vec![0f32; a.len()];
            for y in 0..bh {
                let mut run = 0.0;
                for x in 0..bw + half {
                    if x < bw {
                        run += a[y * bw + x];
                    }
                    if x >= 2 * half + 1 && x - 2 * half - 1 < bw {
                        run -= a[y * bw + x - 2 * half - 1];
                    }
                    if x >= half && x - half < bw {
                        t[y * bw + x - half] = run / (2 * half + 1) as f32;
                    }
                }
            }
            for x in 0..bw {
                let mut run = 0.0;
                for y in 0..bh + half {
                    if y < bh {
                        run += t[y * bw + x];
                    }
                    if y >= 2 * half + 1 && y - 2 * half - 1 < bh {
                        run -= t[(y - 2 * half - 1) * bw + x];
                    }
                    if y >= half && y - half < bh {
                        a[(y - half) * bw + x] = run / (2 * half + 1) as f32;
                    }
                }
            }
        }
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * self.w + x) as usize;
                self.near[i] = a[((y - by0) as usize) * bw + (x - bx0) as usize];
            }
        }
    }

    /// The pigment at splotch pixel (`x`, `y`), between cells interpolated.
    fn pigment_at(&self, x: u32, y: u32) -> f32 {
        let b = self.b as f32;
        let (fx, fy) = ((x as f32 + 0.5) / b - 0.5 - self.x0 as f32, (y as f32 + 0.5) / b - 0.5 - self.y0 as f32);
        let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
        let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
        let at = |cx: i64, cy: i64| -> f32 {
            if cx < 0 || cy < 0 || cx >= self.w || cy >= self.h {
                return 0.0;
            }
            let i = (cy * self.w + cx) as usize;
            self.dep[i] + self.flow[i] + self.sus[i]
        };
        let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * tx;
        let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * tx;
        top + (bottom - top) * ty
    }

    /// What the ink at splotch pixel (`x`, `y`) lets through per channel at `opacity`,
    /// 1 − opacity·(1 − e^{-k x}): a transparent ink multiplies what is under it (§9), so ink
    /// over ink darkens (glazing). None where there is no ink.
    pub fn transmittance(&self, x: u32, y: u32, opacity: f64) -> Option<[f64; 3]> {
        let pig = f64::from(self.pigment_at(x, y));
        if pig <= 1e-5 || opacity <= 0.0 {
            return None;
        }
        Some(self.k.absorb_k.map(|k| 1.0 - opacity * (1.0 - (-f64::from(k) * pig).exp())))
    }

    /// The splotch pixels the ink covers (x0, y0, x1, y1), if any.
    pub fn bounds(&self) -> Option<[u32; 4]> {
        if self.w == 0 {
            return None;
        }
        let b = i64::from(self.b);
        Some([(self.x0 * b) as u32, (self.y0 * b) as u32, ((self.x0 + self.w) * b) as u32, ((self.y0 + self.h) * b) as u32])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> InkParams {
        InkParams { load: 0.8, density: 0.8, absorbency: 0.5, spread: 0.6, feathering: 0.5, fixing: 0.3, granulation: 0.3, drying: 0.2, dark_edge: 0.5, color: [0.0, 0.0, 0.0] }
    }

    /// A 40-pixel disc of ink on a 200-pixel splotch at 1 px a point, settled.
    fn disc(p: InkParams) -> InkSim {
        let mut sim = InkSim::new(p, 200, 200, Affine::IDENTITY, 1.0);
        sim.reach(80, 80, 120, 120);
        for y in 80..120u32 {
            for x in 80..120u32 {
                if (f64::from(x) - 100.0).hypot(f64::from(y) - 100.0) <= 20.0 {
                    sim.deposit(x, y, 1.0, 1.0);
                }
            }
        }
        sim.settle(20_000);
        sim
    }

    #[test]
    fn ink_spreads_past_where_it_was_laid_and_dries() {
        let sim = disc(params());
        assert!(sim.is_dry());
        let inside = sim.pigment_at(100, 100);
        let beyond = (0..360).step_by(10).map(|a| {
            let a = f64::from(a).to_radians();
            sim.pigment_at((100.0 + 24.0 * a.cos()) as u32, (100.0 + 24.0 * a.sin()) as u32)
        });
        let spread: Vec<f32> = beyond.collect();
        assert!(inside > 0.3, "ink in the middle: {inside}");
        assert!(spread.iter().filter(|v| **v > 0.01).count() > 6, "ink ran past the stroke: {spread:?}");
        let far = sim.pigment_at(100, 160);
        assert!(far < 0.01, "but not far: {far}");
    }

    #[test]
    fn no_spread_keeps_the_ink_where_it_was_laid() {
        let sim = disc(InkParams { spread: 0.0, ..params() });
        let beyond = sim.pigment_at(124, 100);
        assert!(beyond < 0.01, "no spread: {beyond}");
    }

    #[test]
    fn the_edge_is_darker_than_the_middle_with_a_dark_edge() {
        let dark = disc(InkParams { dark_edge: 1.0, spread: 0.3, ..params() });
        let plain = disc(InkParams { dark_edge: 0.0, spread: 0.3, ..params() });
        // The rim forms where the wet front stopped: the most pigment out to 12 px past the disc,
        // against the mean in its middle.
        let ratio = |s: &InkSim| {
            let rim = (0..360).step_by(10).map(|a| {
                let a = f64::from(a).to_radians();
                (16..32).map(|r| s.pigment_at((100.0 + f64::from(r) * a.cos()) as u32, (100.0 + f64::from(r) * a.sin()) as u32)).fold(0f32, f32::max)
            }).sum::<f32>() / 36.0;
            let mut mid = 0f32;
            for y in 92..108u32 {
                for x in 92..108u32 {
                    mid += s.pigment_at(x, y);
                }
            }
            rim / (mid / 256.0).max(1e-6)
        };
        assert!(ratio(&dark) > ratio(&plain) * 1.1, "the rim gathers pigment: {} vs {}", ratio(&dark), ratio(&plain));
    }

    #[test]
    fn the_colour_is_the_inks_at_full_density_over_white() {
        let mut sim = InkSim::new(InkParams { color: [0.2, 0.5, 0.1], ..params() }, 10, 10, Affine::IDENTITY, 1.0);
        sim.reach(0, 0, 10, 10);
        sim.dep[((5 - sim.y0) * sim.w + (5 - sim.x0)) as usize] = FULL as f32;
        let over_white = sim.transmittance(5, 5, 1.0).unwrap();
        assert!((over_white[0] - 0.2).abs() < 0.02 && (over_white[1] - 0.5).abs() < 0.02 && (over_white[2] - 0.1).abs() < 0.02, "{over_white:?}");
    }
}

// GLOSSARY
// - `InkParams`: the ink's settings (load, density, absorbency, spread, feathering, fixing, granulation, drying, dark edge, colour).
// - `STEPS_PER_MS`: simulation steps a millisecond. `FIBRE_POINTS`: the fibre length scale, 1 pt. `MAX_CELLS`: the grid's most cells. `MARGIN`: cells held past the ink. `DRY`: dry below this water. `BLUR_EVERY`: steps between edge blurs. `FULL`: pigment showing the full colour.
// - `FORWARD`: the 4 forward neighbours with direction and length. `Paper`: a cell's capacity, fibre density, direction and tooth.
// - `InkSim`: a stroke's wet ink: the grid's fields, the active cells, steps owed, changed cells, constants.
// - `Constants`, `Constants::of`: the model's constants from the settings.
// - `hash01`, `noise`: hashed and smooth noise for the paper's fibres.
// - `InkSim::new`: wet ink for a splotch. `paper_at`: the paper at a cell, fixed to the document. `ensure`, `reach`: hold the cells round some pixels.
// - `deposit`: a dab lays water and pigment. `mark`, `take_changed`: cells changed for the canvas. `is_dry`, `advance`, `settle`: time passing, and running until dry.
// - `step`: one step: absorption, Darcy flow with pinning, pigment carried, fixing, evaporation with the dark edge, drying.
// - `edge_flow`: the dark edge, water drawn out to the edge to replace its faster evaporation, with its pigment (Deegan).
// - `blur_wet`: the wet area blurred (the edge's distance). `pigment_at`: pigment at a pixel. `transmittance`: what the ink lets through (it multiplies what is under it) at a pixel. `bounds`: the pixels the grid covers.
