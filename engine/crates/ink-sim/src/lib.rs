//! Wet bristle simulation. Coordinates are backing pixels, time is milliseconds.
use std::f64::consts::PI;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub gradient: f64,
    pub gain: f64,
    pub wetting: f64,
    pub diffusion: f64,
    pub pores: f64,
    pub strength: f64,
    pub fibre: f64,
    pub wick: f64,
    pub momentum: f64,
    pub decay_ms: f64,
    pub load: f64,
    pub fixing: f64,
    pub drying: f64,
    pub uptake: f64,
    pub edge: f64,
    /// Fraction of suspended pigment carried by capillary seepage.
    pub entrainment: f64,
    /// Water held locally before lateral seepage, in deposited water units.
    pub storage: f64,
    /// Increase in adsorption rate in deep surface pools.
    pub pooling: f64,
    pub mixing: f64,
    /// Contact response below the belly of the brush. Neutral values are zero.
    pub tip_trim: f64,
    pub fan: f64,
    pub open_ms: f64,
    pub lift_ms: f64,
    pub lag_gain: f64,
    pub rebound_ms: f64,
    pub refill_rate: f64,
    pub contact_depth: f64,
    /// Filtration at the edge of a pigmented film. Water can wick ahead.
    pub pinning: f64,
    /// Fraction of fine paper relief filled as a wash coats the fibres.
    pub coating: f64,
    pub belly_gain: f64,
    pub light_release: f64,
    /// Signed tip displacement along the shaft in contact radii.
    pub flex: f64,
    pub pressure_curve: f64,
    pub width: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            gradient: 0.49,
            gain: 1.96,
            wetting: 195.,
            diffusion: 0.57,
            pores: 0.76,
            strength: 0.86,
            fibre: 0.46,
            wick: 12.,
            momentum: 1.,
            decay_ms: 120.,
            load: 1.,
            fixing: 1.,
            drying: 1.,
            uptake: 1.,
            edge: 0.,
            entrainment: 1.,
            storage: 0.,
            pooling: 0.,
            mixing: 1.,
            tip_trim: 0.,
            fan: 0.,
            open_ms: 24.,
            lift_ms: 48.,
            lag_gain: 0.115,
            rebound_ms: 42.,
            refill_rate: 0.029,
            contact_depth: 3.8,
            pinning: 0.,
            coating: 0.,
            belly_gain: 0.,
            light_release: 0.,
            flex: 0.,
            pressure_curve: 1.,
            width: 1.,
        }
    }
}
impl Settings {
    // Piecewise-linear pressure remap with continuous, monotone contact
    // through the fine tip, opening tuft and full body of the brush.
    fn contact(&self, pressure: f64) -> (f64, f64) {
        let p = pressure.clamp(0., 1.);
        let tip = 0.1 * (1. - self.tip_trim.clamp(-0.25, 0.85));
        let belly = 0.28 * (1. + self.belly_gain.clamp(-0.25, 0.25));
        let mapped = if p <= 0.1 {
            p * tip / 0.1
        } else if p < 0.28 {
            tip + (belly - tip) * (p - 0.1) / 0.18
        } else if p < 0.6 {
            belly + (0.6 - belly) * (p - 0.28) / 0.32
        } else {
            p
        };
        let ratio = if self.tip_trim == 0. && self.belly_gain == 0. {
            1.
        } else if p > 0. {
            mapped / p
        } else {
            tip / 0.1
        };
        let t = (p / 0.2).min(1.);
        let transfer = 1. - self.light_release.clamp(0., 1.) * (1. - t * t * (3. - 2. * t));
        (ratio, transfer)
    }
}

#[derive(Clone, Copy, Default)]
struct Reservoir {
    water: f64,
    ink: f64,
    cap: f64,
    gap: f64,
    flux: f64,
}
impl Reservoir {
    fn pressure(self) -> f64 {
        let s = self.water / self.cap;
        -(1. - s.min(1.)) / self.gap + 3. * (s - 1.).max(0.)
    }
}
#[derive(Clone, Default)]
struct Brush {
    rows: [[Reservoir; 10]; 8],
    splay: f64,
    velocity: [f64; 2],
    lag: [f64; 2],
    feed: f64,
}
impl Brush {
    fn geometry(&mut self) {
        for (b, row) in self.rows.iter_mut().enumerate() {
            let z = (b as f64 + 0.5) / 4. - 1.;
            for (j, t) in row.iter_mut().enumerate() {
                let u = (j as f64 + 0.5) / 10.;
                let r = 0.36 + 0.64 * (u * PI * 0.62).sin();
                let f = self.splay * (1. - u).powf(1.6);
                let solid = 0.42 * PI * r * r;
                let area = PI * r * r * (1. + 0.82 * f) * (1. - 0.55 * f) - solid;
                t.cap = area * (1. - 0.38 * z * z) * 1130000. / 80.;
                t.gap = (area / solid).sqrt();
            }
        }
    }
    fn new(s: Settings) -> Self {
        let mut a = Self::default();
        a.geometry();
        for (b, row) in a.rows.iter_mut().enumerate() {
            for (j, t) in row.iter_mut().enumerate() {
                t.water = t.cap;
                t.ink = t.water
                    * 0.84
                    * s.strength
                    * (1.
                        + s.gradient * (1. - 1.85 * j as f64 / 9. + 0.23 * (b as f64 * 2.4).cos()));
            }
        }
        a
    }
    fn advance(&mut self, ms: f64, p: f64, v: [f64; 2], lift: bool, s: Settings) {
        let n = (ms.min(2000.) / 2.).ceil().max(1.) as usize;
        let dt = ms.min(2000.) / n as f64;
        for _ in 0..n {
            self.splay += (p - self.splay)
                * (1.
                    - (-dt
                        / if lift {
                            s.lift_ms.max(1.)
                        } else {
                            s.open_ms.max(1.)
                        })
                    .exp());
            self.geometry();
            for (d, value) in v.into_iter().enumerate() {
                let dv = (value - self.velocity[d]) * (1. - (-dt / 23.).exp());
                self.lag[d] = (self.lag[d] * (-dt / s.rebound_ms.max(1.)).exp() - s.lag_gain * dv)
                    .clamp(-0.38, 0.38);
                self.velocity[d] += dv;
            }
            for row in &mut self.rows {
                for j in 0..9 {
                    let (left, right) = row.split_at_mut(j + 1);
                    let a = &mut left[j];
                    let c = &mut right[0];
                    let speed = s.refill_rate
                        * a.gap.min(c.gap).powi(2)
                        * a.cap.min(c.cap)
                        * (c.pressure() - a.pressure());
                    a.flux += (speed - a.flux) * (1. - (-dt / 9.).exp());
                    let amount = a.flux.abs() * dt;
                    let (from, to) = if a.flux >= 0. { (c, a) } else { (a, c) };
                    let dv = amount.min(from.water).min((to.cap - to.water).max(0.));
                    let dm = dv * from.ink / from.water.max(1e-14);
                    from.water -= dv;
                    from.ink -= dm;
                    to.water += dv;
                    to.ink += dm;
                }
                let root = &mut row[9];
                let dv = (root.cap - root.water).max(0.);
                self.feed += dv;
                root.water += dv;
                root.ink += dv * 0.84 * s.strength * (1. - 0.85 * s.gradient);
            }
        }
    }
    fn draw(&mut self, b: usize, j: usize, demand: f64) -> (f64, f64) {
        let a = &mut self.rows[b][j];
        let v = a
            .water
            .min(demand * (a.water / a.cap).clamp(0., 1.2).sqrt());
        let m = a.ink.min(v * a.ink / a.water.max(1e-9) * 0.977);
        a.water -= v;
        a.ink -= m;
        (v, m)
    }
}
pub fn response(words: [u16; 2], axes: [[f32; 2]; 2]) -> [f32; 3] {
    let mut out = [0.0; 3];
    for word in words {
        let x = (f32::from(word & 63) - 31.0) * 0.05;
        let z = (f32::from((word >> 6) & 31) - 15.0) * 0.05;
        let size = f32::from(word >> 11) / 31.0;
        let inv = 1.0 / (1.0 + x * x + z * z);
        for (value, [a, b]) in out.iter_mut().zip(axes) {
            let dot = a * x + b;
            *value += 0.5 * (0.80 + 0.40 * dot * dot * inv);
        }
        out[2] += 0.5 * (0.76 + 0.48 * size + 0.30 * z * z * inv);
    }
    out
}
pub trait Paper {
    fn relief(&self, x: usize, y: usize) -> f32;
    fn factors(&self, x: usize, y: usize) -> [f32; 3];
    fn observe(&mut self, _x: usize, _y: usize, _time: f64, _depth: f32) {}
}
#[derive(Clone, Copy, Default)]
struct Cell {
    w: f32,
    c: f32,
    bound: f32,
    developed: f32,
    flow: [f32; 2],
    dw: f32,
    dc: f32,
    df: [f32; 2],
    grain: f32,
    tooth: f32,
    bed: [f32; 3],
    coverage: f32,
    stroke: u32,
    listed: bool,
    reached: bool,
}
impl Cell {
    fn depth(&self, mass: f32, coating: f64) -> f32 {
        // As fibre valleys fill, fine relief modulates density less. Preserve
        // the larger optical variation from local pigment mass and pooling.
        let fill = coating.clamp(0., 1.) as f32 * (mass * self.bed[2] * 1.6).clamp(0., 1.);
        2.55 * (self.tooth + fill * (1. - self.tooth)) * mass
    }
}
#[derive(Clone, Copy)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub pressure: f64,
    pub time: f64,
    pub angle: f64,
    pub radius: f64,
    pub flow: f64,
    pub aspect: f64,
}
#[derive(Clone)]
pub struct Sheet {
    pub settings: Settings,
    width: usize,
    height: usize,
    tiles: Vec<u32>,
    cells: Vec<Cell>,
    active: Vec<usize>,
    brush: Brush,
    last: Option<Sample>,
    stroke: u32,
    clock: f64,
    pub time: f64,
    pub bounds: Option<[usize; 4]>,
    pub deposited: [f64; 2],
    pub evaporated: f64,
}
impl Sheet {
    pub fn new(width: usize, height: usize, settings: Settings) -> Self {
        Self {
            settings,
            width,
            height,
            tiles: vec![0; width.div_ceil(8) * height.div_ceil(8)],
            cells: vec![Cell::default(); 64],
            active: vec![],
            brush: Brush::new(settings),
            last: None,
            stroke: 0,
            clock: 0.,
            time: 0.,
            bounds: None,
            deposited: [0.; 2],
            evaporated: 0.,
        }
    }
    fn index(&self, x: usize, y: usize) -> usize {
        self.tiles[y / 8 * self.width.div_ceil(8) + x / 8] as usize + (y % 8) * 8 + x % 8
    }
    fn open(&mut self, x: usize, y: usize, p: &impl Paper) -> usize {
        let t = &mut self.tiles[y / 8 * self.width.div_ceil(8) + x / 8];
        if *t == 0 {
            *t = self.cells.len() as u32;
            self.cells.resize(self.cells.len() + 64, Cell::default());
        }
        let i = self.index(x, y);
        let a = &mut self.cells[i];
        if a.bed[2] == 0. {
            a.grain = p.relief(x, y);
            a.bed = p.factors(x, y).map(|v| (v * 160.).round() / 160.);
            let s = self.settings;
            let g = a.grain as f64;
            let mut band = 0.;
            for k in -3i32..=3 {
                let yy = (y as i64 + k as i64).rem_euclid(self.height as i64) as usize;
                band += p.relief(x, yy) as f64 * (4 - k.abs()) as f64 / 16.;
            }
            let h = (g + s.fibre * (0.5 + 1.45 * (band - 0.5) - g)).clamp(0., 1.);
            a.tooth = ((1. + s.gain * (h - 0.5)).clamp(0.38, 1.8)
                * (1. - s.pores * ((0.26 - h) * 12.).clamp(0., 1.))) as f32;
        }
        i
    }
    fn touch(&mut self, i: usize, x: usize, y: usize) {
        let a = &mut self.cells[i];
        if a.listed {
            return;
        }
        a.listed = true;
        a.reached = true;
        self.active.push(y * self.width + x);
        let b = self.bounds.get_or_insert([x, y, x + 1, y + 1]);
        b[0] = b[0].min(x);
        b[1] = b[1].min(y);
        b[2] = b[2].max(x + 1);
        b[3] = b[3].max(y + 1);
    }
    pub fn dry(&self) -> bool {
        self.active.is_empty()
    }
    pub fn pixel(&self, x: usize, y: usize, final_mass: bool) -> (f32, f32, bool, bool) {
        let a = self.cells[self.index(x, y)];
        let mass = a.c + a.bound;
        (
            mass,
            a.depth(
                if final_mass { mass } else { a.developed },
                self.settings.coating,
            ),
            a.stroke != 0,
            a.reached,
        )
    }
    pub fn totals(&self) -> [f64; 2] {
        self.cells.iter().fold([self.evaporated, 0.], |[w, m], a| {
            [w + a.w as f64, m + a.c as f64 + a.bound as f64]
        })
    }
    pub fn profile(&self) -> [f64; 8] {
        let fill = |j: usize| {
            self.brush.rows.iter().map(|r| r[j].water).sum::<f64>()
                / self.brush.rows.iter().map(|r| r[j].cap).sum::<f64>()
        };
        [
            self.brush.splay,
            fill(0),
            fill(2),
            fill(5),
            fill(9),
            self.deposited[0],
            self.deposited[1],
            self.brush.feed,
        ]
    }
    // The outgoing budget is at most 4*(0.17+0.072)+0.03 at full
    // diffusion. Reserve extra headroom for directed flux only where needed.
    fn tick(&mut self, p: &mut impl Paper) {
        let s = self.settings;
        for j in 0..self.active.len() {
            let k = self.active[j];
            let (x, y) = (k % self.width, k / self.width);
            let i = self.index(x, y);
            let a = self.cells[i];
            if a.w < 0.001 {
                continue;
            }
            let speed = a.flow[0].abs() + a.flow[1].abs();
            let fraction = (speed / a.w).min(0.55);
            for (d, (xx, yy)) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ]
            .into_iter()
            .enumerate()
            {
                if xx >= self.width || yy >= self.height {
                    continue;
                }
                let axis = d / 2;
                let push = a.flow[axis] * if d % 2 == 0 { -1. } else { 1. };
                let l = self.open(xx, yy, p);
                let b = self.cells[l];
                // The pore reservoir holds water against lateral flow. A moving
                // surface film can still carry its suspended load over a dry edge.
                let capacity = s.storage as f32 * a.bed[2];
                let diff = (a.w - b.w.max(capacity)).max(0.);
                if diff == 0. && push <= 0. {
                    continue;
                }
                let mut f = 0.09
                    * (b.grain * 0.75 + 0.55)
                    * (a.bed[axis] + b.bed[axis])
                    * 0.5
                    * b.bed[2]
                    * s.diffusion as f32;
                if b.w < 0.06 {
                    f *= (s.wick as f32 * (0.015 + 0.14 * ((b.grain - 0.57) * 5.).clamp(0., 1.)))
                        .min(1.)
                }
                let adv = if push > 0. {
                    fraction * push / speed
                } else {
                    0.
                };
                let seep = f.min(0.17 - fraction * 0.25) * diff;
                let dv = seep + adv * a.w;
                let mut dc = (seep * s.entrainment.clamp(0., 1.) as f32 + adv * a.w) * a.c / a.w;
                if diff > 0. && b.w > 0.02 {
                    dc += 0.0525
                        * s.mixing.clamp(0., 1.) as f32
                        * b.w
                        * (a.c / a.w - b.c / b.w).max(0.);
                }
                // A continuous pigment film exchanges suspended colour freely.
                // Across its contact line, fibres strain pigment from the water.
                // Retain the rejected mass in the donor. The two fluxes still
                // use equal and opposite increments on both sides of the face.
                if s.pinning > 0. {
                    let film = ((b.bound + b.c) * 2.5 * b.bed[2]).clamp(0., 1.);
                    dc *= 1. - s.pinning.min(1.) as f32 * (1. - film * film * (3. - 2. * film));
                }
                self.cells[i].dw -= dv;
                self.cells[l].dw += dv;
                self.cells[i].dc -= dc;
                self.cells[l].dc += dc;
                for axis in 0..2 {
                    let transfer = a.flow[axis] * (dv / a.w);
                    self.cells[i].df[axis] -= transfer;
                    self.cells[l].df[axis] += transfer;
                }
                self.touch(l, xx, yy);
            }
        }
        let mut kept = 0;
        for j in 0..self.active.len() {
            let k = self.active[j];
            let (x, y) = (k % self.width, k / self.width);
            let i = self.index(x, y);
            let a = &mut self.cells[i];
            a.w += a.dw;
            a.c += a.dc;
            a.dw = 0.;
            a.dc = 0.;
            debug_assert!(a.w >= -1e-5 && a.c >= -1e-5);
            let lost = a.w.min(15. * (0.000033 + 0.00025 * a.w) * s.drying as f32);
            let drag =
                (-15.0f32 / s.decay_ms as f32 * a.bed[2]).exp() * (1. - lost / a.w.max(1e-9));
            for d in 0..2 {
                a.flow[d] = (a.flow[d] + a.df[d]) * drag;
                a.df[d] = 0.;
            }
            a.w -= lost;
            self.evaporated += lost as f64;
            let fix = if a.w < 0.004 {
                a.c
            } else {
                a.c * (1.
                    - (-0.0072
                        * (0.55 + a.grain)
                        * a.bed[2]
                        * s.fixing as f32
                        * (1. + s.pooling as f32 * a.w.min(2.).powi(2)))
                    .exp())
            };
            a.c -= fix;
            a.bound += fix;
            let mass = a.bound + a.c;
            if a.w <= 1e-6 || s.wetting == 0. {
                a.developed = mass
            } else {
                a.developed += (mass - a.developed)
                    * (1. - (-15. / (s.wetting as f32 * (0.7 + 0.6 * a.grain))).exp())
            }
            p.observe(x, y, self.clock, a.depth(a.developed, s.coating));
            if a.w <= 1e-6 {
                self.evaporated += a.w as f64;
                a.w = 0.;
                a.bound = mass;
                a.c = 0.;
                a.listed = false;
                a.flow = [0.; 2];
            } else {
                self.active[kept] = k;
                kept += 1;
            }
        }
        self.active.truncate(kept);
    }
    pub fn advance(&mut self, ms: f64, p: &mut impl Paper) {
        let target = self.time + ms.max(0.);
        while self.clock + 15. <= target && !self.dry() {
            self.clock += 15.;
            self.tick(p);
        }
        if self.dry() {
            self.clock = target - target % 15.;
        }
        self.time = target;
    }
    pub fn push(&mut self, mut b: Sample, down: bool, p: &mut impl Paper, tip: &[f32]) {
        b.radius *= self.settings.width
            * b.pressure
                .clamp(0.01, 1.)
                .powf(self.settings.pressure_curve - 1.);
        let s = self.settings;
        if down || self.last.is_none() {
            self.stroke += 1;
            self.brush
                .advance((b.time - self.time).max(0.), 0., [0.; 2], true, s);
            self.last = Some(b);
        }
        let a = self.last.unwrap();
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let n = (dx.hypot(dy) / 1.9).ceil().max(1.) as usize;
        let dt = (b.time - a.time).max(0.);
        let vel = [dx / dt.max(1.), dy / dt.max(1.)];
        let (sn, cs) = b.angle.sin_cos();
        for h in 1..=n {
            let t = h as f64 / n as f64;
            self.advance(a.time + dt * t - self.time, p);
            let pressure = a.pressure + (b.pressure - a.pressure) * t;
            self.brush.advance(dt / n as f64, pressure, vel, false, s);
            let (ratio, transfer) = s.contact(pressure);
            let r = ((a.radius + (b.radius - a.radius) * t) * ratio).max(0.5);
            let bend = s.flex.clamp(-0.3, 0.3) * r * (1. - self.brush.splay);
            let x = a.x + dx * t + bend * cs;
            let y = a.y + dy * t + bend * sn;
            // Spread across the shaft follows the tuft, including its relaxation.
            let aspect = b.aspect * (1. + s.fan.clamp(-0.5, 0.6) * self.brush.splay);
            let extent = r * aspect.max(1.);
            for yy in (y - extent) as usize..=((y + extent) as usize).min(self.height - 1) {
                for xx in (x - extent) as usize..=((x + extent) as usize).min(self.width - 1) {
                    let rx = (xx as f64 + 0.5 - x) / r;
                    let ry = (yy as f64 + 0.5 - y) / r;
                    let u = rx * cs + ry * sn;
                    let v = (ry * cs - rx * sn) / aspect;
                    if u * u + v * v >= 1. {
                        continue;
                    }
                    let tx = (47.5 + 48. * u).clamp(0., 94.999);
                    let ty = (47.5 + 48. * v).clamp(0., 94.999);
                    let k = ty as usize * 96 + tx as usize;
                    let fx = tx.fract();
                    let fy = ty.fract();
                    let line = |k: usize| (1. - fx) * tip[k] as f64 + fx * tip[k + 1] as f64;
                    let mask = ((1. - fy) * line(k) + fy * line(k + 96)) * b.flow;
                    if mask <= 0. {
                        continue;
                    }
                    let i = self.open(xx, yy, p);
                    let c = &mut self.cells[i];
                    if c.stroke != self.stroke {
                        c.stroke = self.stroke;
                        c.coverage = 0.;
                    }
                    let da = mask * (1. - c.coverage as f64);
                    c.coverage += da as f32;
                    if da < 1e-7 {
                        continue;
                    }
                    let brush = &mut self.brush;
                    let bundle = (((v + 1.) * 4.) as usize).min(7);
                    let level =
                        (((u + 1.) * 0.5 * (1. + s.contact_depth * brush.splay)) as usize).min(9);
                    let squeeze = (1.
                        + 0.7 * (pressure - brush.splay)
                        + brush.lag[0] * rx
                        + brush.lag[1] * ry)
                        .clamp(0.48, 1.48);
                    let wet = (c.w as f64 / 0.76).min(1.);
                    let demand = da
                        * (0.97 + 0.20 * (c.grain as f64 - 0.5))
                        * squeeze
                        * (1. - 0.528 * wet)
                        * s.load
                        * transfer;
                    let (water, ink) = brush.draw(bundle, level, demand);
                    if water <= 0. {
                        continue;
                    }
                    self.deposited[0] += water;
                    self.deposited[1] += ink;
                    let bound = ((0.13 + 0.27 * c.grain as f64)
                        * (1. - 0.75 * (c.w as f64).min(1.))
                        * s.uptake
                        + s.edge * (u * u + v * v))
                        .clamp(0., 1.);
                    let release = if !c.listed {
                        0.6 * (1. - (-1.6 * water).exp()).min(0.42)
                    } else {
                        0.378 * da * wet
                    };
                    let lifted = c.bound * release as f32;
                    c.bound -= lifted;
                    c.c += lifted;
                    c.w += water as f32;
                    c.c += ((1. - bound) * ink) as f32;
                    c.bound += (bound * ink) as f32;
                    // Momentum is water mass times displacement per step. Saturate fast flicks.
                    let [vx, vy] = brush.velocity;
                    for (d, value) in [vx, vy].into_iter().enumerate() {
                        c.flow[d] +=
                            (water * s.momentum * value / (1. + vx.abs() + vy.abs())) as f32;
                    }
                    if s.wetting == 0. {
                        c.developed = c.bound + c.c;
                        p.observe(xx, yy, self.time, c.depth(c.developed, s.coating));
                    }
                    self.touch(i, xx, yy);
                }
            }
        }
        self.last = Some(b);
    }
}
// Glossary: Sheet owns one layer. Reservoir is one bristle segment.
// Cell stores mobile c, fixed bound, water w and conservative flux deltas.

#[cfg(test)]
mod contact_tests {
    use super::*;
    #[test]
    fn pressure_remap_preserves_order_and_body() {
        for trim in [-0.25, 0., 0.85] {
            for gain in [-0.25, 0., 0.25] {
                let s = Settings {
                    tip_trim: trim,
                    belly_gain: gain,
                    light_release: 1.,
                    ..Default::default()
                };
                let mut last = 0.;
                for k in 0..=1000 {
                    let p = k as f64 / 1000.;
                    let (ratio, transfer) = s.contact(p);
                    assert!(p * ratio >= last && (0.0..=1.).contains(&transfer));
                    if p >= 0.6 {
                        assert_eq!((ratio, transfer), (1., 1.));
                    }
                    last = p * ratio;
                }
            }
        }
    }
}
