//! Wet bristle simulation. Coordinates are backing pixels, time is milliseconds.
use std::f64::consts::PI;
mod filaments;
pub mod field;
pub mod paper;
pub mod profile;
use filaments::{Contact, Pose};
pub const MAX_BRISTLES: usize = 512;

/// Strand mechanics. Times are milliseconds, lateral distances are strand pitches.
/// The count changes the resolution of the brush, not its total supply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BristleSettings {
    pub count: usize,
    pub attraction: f64,
    pub spread_gap: f64,
    pub join_ms: f64,
    pub break_ms: f64,
    pub exchange_ms: f64,
    pub pull: f64,
    pub contact_radius: f64,
    pub gap_loss: f64,
    pub capacity: f64,
    pub pigment_release: f64,
    pub load_variation: f64,
    pub dwell_ms: f64,
    pub base_transfer: f64,
    pub pressure_transfer: f64,
    pub dwell_transfer: f64,
    pub outer_reach: f64,
    pub outer_threshold: f64,
    pub outer_width: f64,
    pub outer_flow: f64,
    /// Free length of the hairs relative to the brush radius. 1 is neutral.
    pub length: f64,
    /// Bending stiffness of every hair relative to its material default. 1 is neutral.
    pub stiffness: f64,
    /// How long a splayed tuft keeps its spread through a fast lift, in ms at neutral length
    /// and stiffness. A slow lift lets the paper comb it back to a point.
    pub hold_ms: f64,
    /// How far the tips flick outwards as the tuft frays, in contact radii.
    pub flare: f64,
    /// Dry brush (flying white): how readily gaps open from speed, light pressure and spent ink.
    pub dry_brush: f64,
    /// Stroke length one load lasts, in brush diameters, before the belly runs dry.
    pub reserve: f64,
    /// Contact time in ms that wets the paper to about 60% of a flood. Longer: speed thins
    /// the ink sooner.
    pub film_ms: f64,
    /// Share of the hairs that throw ink as they spring off the paper in a fast lift.
    pub splatter: f64,
    /// Distance between the tuft's stamps along the stroke, as a share of its width there. 0 sweeps it over
    /// the paper without a break.
    pub spacing: f64,
    /// How far a hair running dry lifts off the paper's hollows. 0 is neutral.
    pub tooth: f64,
}
impl Default for BristleSettings {
    fn default() -> Self {
        Self {
            count: 64,
            attraction: 2.1,
            spread_gap: 0.52,
            join_ms: 28.0,
            break_ms: 12.0,
            exchange_ms: 18.0,
            pull: 0.38,
            contact_radius: 0.56,
            gap_loss: 2.5,
            capacity: 1.0,
            pigment_release: 0.977,
            load_variation: 0.045,
            dwell_ms: 14.0,
            base_transfer: 0.73,
            pressure_transfer: 0.24,
            dwell_transfer: 0.19,
            outer_reach: 1.0,
            outer_threshold: 0.09,
            outer_width: 1.0,
            outer_flow: 0.78,
            length: 1.0,
            stiffness: 1.0,
            hold_ms: 80.,
            flare: 0.3,
            dry_brush: 1.5,
            reserve: 9.,
            film_ms: 83.,
            splatter: 0.12,
            spacing: 0.,
            tooth: 0.,
        }
    }
}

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
    /// How strongly ink keeps to the sheet's fibres as it spreads. 0 is neutral.
    pub runs: f64,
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
    pub bristles: BristleSettings,
    /// Resolve wet strands with capillary bridges and independent longitudinal loads.
    pub strands: bool,
    /// Earlier four-tuft approximation. Strand mode supersedes it.
    pub split_tufts: bool,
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
            runs: 0.,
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
            bristles: BristleSettings::default(),
            strands: false,
            split_tufts: false,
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
    mechanics: BristleSettings,
    contact_order: Vec<usize>,
    bundles: Vec<filaments::Bundle>,
    rods: Vec<filaments::Rod>,
    rows: Vec<[Reservoir; 10]>,
    bridges: Vec<f64>,
    centers: Vec<f64>,
    pigment_feed: f64,
    splay: f64,
    velocity: [f64; 2],
    lag: [f64; 2],
    feed: f64,
    // The spread tuft through a lift: pressure and radius it still holds, how
    // far the pen has left it behind (0 seated, 1 clear of the paper), the
    // stroke's travel and how much of its load is spent.
    grip: f64,
    girth: f64,
    fray: f64,
    travel: f64,
    spent: f64,
    // Sheet pixels left until the next stamp.
    next: f64,
    // Ink a spot can take from this pass, in full loads, from how long hairs stay on it.
    film: f64,
    // Direction the tuft lies in, following the hand.
    lay: f64,
    // Sheet pixels per unit of hand movement, and the ink held relative to the reference brush.
    unit: f64,
    supply: f64,
}
impl Brush {
    /// Follow the pen's pressure and radius. Pressing spreads the tuft at once; a fast lift
    /// outruns its elastic recovery, so the footprint stays wide while hairs leave the paper.
    fn hold(&mut self, dt: f64, pressure: f64, r: f64, speed: f64) {
        let m = self.mechanics;
        let u = ((speed - 1.2) / 3.0).clamp(0., 1.);
        let tau = 5. + m.hold_ms * u * u * (3. - 2. * u) * m.length.max(0.1) / m.stiffness.max(0.05);
        let keep = (-dt / tau).exp();
        self.grip = pressure.max(pressure + (self.grip - pressure) * keep);
        self.girth = r.max(r + (self.girth - r) * keep);
        self.fray = (1. - pressure / self.grip.max(1e-6)).clamp(0., 1.);
        self.travel += speed * dt;
        // The film left behind grows with contact time: a slow hand floods, a fast one skims.
        let [vx, vy] = self.velocity;
        let pace = 0.5 * speed + 0.5 * vx.hypot(vy);
        let contact = (self.girth / self.unit + 40.) / pace.max(0.05);
        self.film = 0.3 + 1.9 * (1. - (-contact / m.film_ms.max(1.)).exp());
        self.spent += self.film * speed * dt / (self.girth / self.unit + 100.) / m.reserve.max(0.1);
    }
    /// The stamps due over the next `ds` sheet pixels by a tuft `size` wide, as shares of that way.
    /// The first falls where the pen comes down.
    fn stamps(&mut self, ds: f64, size: f64) -> Vec<f64> {
        let every = (self.mechanics.spacing * size).max(0.5);
        let mut due = vec![];
        while self.next <= ds {
            due.push(if ds > 0. { self.next / ds } else { 1. });
            self.next += every;
        }
        self.next -= ds;
        due
    }
    fn geometry(&mut self) {
        let count = self.rows.len();
        for (b, row) in self.rows.iter_mut().enumerate() {
            let z = if self.rods.is_empty() {
                (b as f64 + 0.5) / (count as f64 / 2.) - 1.
            } else {
                let [x, y] = self.rods[b].section;
                x.hypot(y)
            };
            for (j, t) in row.iter_mut().enumerate() {
                let u = (j as f64 + 0.5) / 10.;
                let r = 0.36 + 0.64 * (u * PI * 0.62).sin();
                let f = self.splay * (1. - u).powf(1.6);
                let solid = 0.42 * PI * r * r;
                let area = PI * r * r * (1. + 0.82 * f) * (1. - 0.55 * f) - solid;
                t.cap = area * (1. - 0.38 * z * z) * 1130000. * self.mechanics.capacity
                    / (10 * count) as f64;
                t.gap = (area / solid).sqrt();
            }
        }
    }
    fn new(s: Settings) -> Self {
        let n = if s.strands {
            s.bristles.count.clamp(1, MAX_BRISTLES)
        } else {
            8
        };
        let mut a = Self {
            mechanics: if s.strands {
                s.bristles
            } else {
                BristleSettings::default()
            },
            rods: if s.strands {
                (0..n)
                    .map(|i| filaments::Rod::new(i, s.bristles.stiffness))
                    .collect()
            } else {
                vec![]
            },
            rows: vec![[Reservoir::default(); 10]; n],
            centers: (0..n).map(|i| i as f64 + 0.5).collect(),
            bridges: vec![0.; n + 1],
            unit: 1.,
            supply: 1.,
            ..Self::default()
        };
        a.pack();
        a.geometry();
        for (b, row) in a.rows.iter_mut().enumerate() {
            for (j, t) in row.iter_mut().enumerate() {
                t.water = t.cap;
                t.ink = t.water
                    * 0.84
                    * s.strength
                    * (1.
                        + s.gradient
                            * (1. - 1.85 * j as f64 / 9.
                                + if s.strands {
                                    s.bristles.load_variation * (b as f64 * 2.4).cos()
                                } else {
                                    0.23 * (b as f64 * 2.4).cos()
                                }));
            }
        }
        if s.strands {
            a.clump(140.);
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
                let dm = dv * 0.84 * s.strength * (1. - 0.85 * s.gradient);
                self.pigment_feed += dm;
                root.ink += dm;
            }
            if s.strands {
                self.mix_bases(dt);
                self.clump(dt);
            }
        }
    }
    // Each bridge contracts the gap between neighbouring hairs. Elastic
    // resistance increases with spread and the strand's fixed rest spacing.
    fn clump(&mut self, dt: f64) {
        for i in 1..self.rows.len() {
            if self.rods[i].bundle != self.rods[i - 1].bundle {
                continue;
            }
            let (left, right) = self.rows.split_at_mut(i);
            let a = &mut left[i - 1];
            let b = &mut right[0];
            let wet = (a[0].water / a[0].cap)
                .min(b[0].water / b[0].cap)
                .clamp(0., 1.);
            let spacing = 1. + 0.32 * (i as f64 * 1.72).sin() + 0.15 * (i as f64 * 3.77).cos();
            let separation = self.rods[i].gap;
            let gap = spacing * (1. + self.mechanics.spread_gap * self.splay) * separation;
            // Bico et al. (2004): L_dry^4 = 9 B d²/(2 gamma).
            // Normalized pitch, rigidity and surface tension. A meniscus
            // can bind the tips only if they have enough free length.
            let rigidity = (self.rods[i - 1].stiffness + self.rods[i].stiffness) * 0.5;
            let tension = self.mechanics.attraction * wet;
            let dry = (4.5 * rigidity * gap * gap / tension.max(1e-8))
                .sqrt()
                .sqrt();
            let free = 1.6 - 0.45 * self.splay;
            let target = ((free - dry) * 3.).clamp(0., 1.);
            let bridge = &mut self.bridges[i];
            *bridge += (target - *bridge)
                * (1.
                    - (-dt
                        / if target > *bridge {
                            self.mechanics.join_ms
                        } else {
                            self.mechanics.break_ms
                        })
                    .exp());
            // Equalize saturation locally, advecting the donor concentration.
            for j in 0..3 {
                let (x, y) = (&mut a[j], &mut b[j]);
                let ds = x.water / x.cap - y.water / y.cap;
                let (from, to) = if ds > 0. { (x, y) } else { (y, x) };
                let dv = (ds.abs()
                    * from.cap.min(to.cap)
                    * 0.5
                    * *bridge
                    * (1. - (-dt / self.mechanics.exchange_ms).exp()))
                .min(from.water)
                .min((to.cap - to.water).max(0.));
                let dm = dv * from.ink / from.water.max(1e-14);
                from.water -= dv;
                from.ink -= dm;
                to.water += dv;
                to.ink += dm;
            }
        }
        for (i, x) in self.centers.iter_mut().enumerate() {
            *x = i as f64
                + 0.5
                + self.mechanics.pull.clamp(0., 0.49) * (self.bridges[i + 1] - self.bridges[i]);
        }
    }
    fn draw(&mut self, b: usize, j: usize, demand: f64) -> (f64, f64) {
        let a = &mut self.rows[b][j];
        // A hair prints at full strength until it is nearly empty; dryness opens gaps instead.
        let give = if self.rods.is_empty() {
            (a.water / a.cap).clamp(0., 1.2).sqrt()
        } else {
            (3. * a.water / a.cap).min(1.)
        };
        let v = a.water.min(demand / self.supply * give);
        let m = a
            .ink
            .min(v * a.ink / a.water.max(1e-9) * self.mechanics.pigment_release);
        a.water -= v;
        a.ink -= m;
        (v * self.supply, m * self.supply)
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
    // Fraction of local wetting time accumulated since this cell became wet.
    // Pressure primes it at contact. It resets only after the cell dries.
    hydration: f32,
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
    /// The tuft's share of its width for the next samples: 1, or less as a stroke tapers out.
    pub taper: f64,
    /// The share at the sample before, which a segment narrows from.
    tapered: f64,
    /// Which way the held pen points the hairs for the next samples (sheet axes), as long as the
    /// sine of its tilt; zero for an upright pen, whose hairs simply trail the hand.
    pub lean: [f64; 2],
    /// The share of the tuft still off the paper as it sets down: a leaning brush meets the paper
    /// with its hairs' tips first, that far out from the pen.
    pub raised: f64,
    /// The share at the sample before.
    rising: f64,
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
    // Hairs that have thrown ink.
    thrown: usize,
}
/// Angle `a` brought to -π..π.
fn wrap(a: f64) -> f64 {
    (a + PI).rem_euclid(2. * PI) - PI
}
impl Sheet {
    pub fn new(width: usize, height: usize, settings: Settings) -> Self {
        Self {
            taper: 1.,
            tapered: 1.,
            lean: [0.; 2],
            raised: 0.,
            rising: 0.,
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
            thrown: 0,
        }
    }
    /// The strand brush in the hand: its full contact radius and the sheet pixels per screen pixel.
    /// Speeds and lengths are judged as the hand moves, whatever the canvas resolution, and a
    /// bigger brush holds more ink. Neutral at 115 px and 1.2.
    pub fn hold_brush(&mut self, nib: f64, resolution: f64) {
        let unit = resolution.max(1e-3) / 1.2;
        let nib = nib.max(0.5) / unit;
        self.brush.unit = unit;
        self.brush.supply = unit * unit * nib / 115. * (nib + 120.) / 235.;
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
    /// Tip center in strand pitches, right-hand bridge strength, tip water
    /// saturation, tip pigment concentration and total strand water/pigment.
    pub fn strand_profile(&self) -> impl Iterator<Item = [f64; 6]> + '_ {
        self.brush.rows.iter().enumerate().map(|(i, row)| {
            let tip = row[0];
            [
                self.brush.centers[i],
                self.brush.bridges[i + 1],
                tip.water / tip.cap,
                tip.ink / tip.water.max(1e-14),
                row.iter().map(|a| a.water).sum(),
                row.iter().map(|a| a.ink).sum(),
            ]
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
                if s.runs > 0. {
                    f *= (s.runs as f32 * (14. * (b.bed[2] - 1.) + 4. * (b.bed[axis] - 1.))).exp();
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
                // Prewetting precedes rapid film development. As the visible
                // fraction grows, only slow absorption remains. This affects
                // optical depth, never the water or pigment transport budget.
                let tau = s.wetting as f32 * (0.7 + 0.6 * a.grain);
                let rate = if s.strands {
                    let film = ((a.w - 0.24) / 0.5).clamp(0., 1.);
                    let fresh = (1. - a.developed / mass.max(1e-6)).clamp(0., 1.);
                    a.hydration = (a.hydration + 15. / tau).min(1.);
                    let open = ((a.hydration - 0.31) / 0.015).clamp(0., 1.);
                    0.34 * (0.15 + 0.85 * open) + 38.5 * film * fresh.powi(4) * open
                } else {
                    1.
                };
                a.developed += (mass - a.developed) * (1. - (-15. * rate / tau).exp())
            }
            p.observe(x, y, self.clock, a.depth(a.developed, s.coating));
            if a.w <= 1e-6 {
                self.evaporated += a.w as f64;
                a.w = 0.;
                a.bound = mass;
                a.c = 0.;
                a.hydration = 0.;
                a.listed = false;
                a.flow = [0.; 2];
            } else {
                self.active[kept] = k;
                kept += 1;
            }
        }
        self.active.truncate(kept);
    }
    /// Keep the wet pixels outside `area` (x0, y0, x1, y1) still, until [`Sheet::resume`] takes them back.
    pub fn still(&mut self, area: [f64; 4]) -> Vec<usize> {
        let width = self.width;
        let inside = |k: &usize| {
            let (x, y) = ((k % width) as f64, (k / width) as f64);
            x >= area[0] && y >= area[1] && x <= area[2] && y <= area[3]
        };
        let (near, far) = std::mem::take(&mut self.active).into_iter().partition(inside);
        self.active = near;
        far
    }
    pub fn resume(&mut self, still: Vec<usize>) {
        self.active.extend(still);
    }
    pub fn advance(&mut self, ms: f64, p: &mut impl Paper) {
        let target = self.time + ms.max(0.);
        while self.clock + 15. <= target && !self.dry() {
            self.clock += 15.;
            let _t = profile::time(profile::Section::SheetTick);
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
            for rod in &mut self.brush.rods {
                rod.initialized = false;
                rod.gap = 1.;
                rod.gone = false;
            }
            (self.brush.grip, self.brush.girth, self.brush.fray) = (0., 0., 0.);
            (self.brush.travel, self.brush.spent, self.brush.next) = (0., 0., 0.);
            self.brush.advance(
                (b.time
                    - if s.strands {
                        self.last.map_or(self.time, |a| a.time)
                    } else {
                        self.time
                    })
                .max(0.),
                0.,
                [0.; 2],
                true,
                s,
            );
            self.last = Some(b);
            self.tapered = self.taper;
            self.rising = self.raised;
            // The tuft has no lay until the hand moves or presses on the spot.
            if s.strands {
                return;
            }
        }
        let mut a = self.last.unwrap();
        // A leaning pen sets the hairs down along its own axis and keeps a light pull on them; it
        // counts from about 5 degrees on.
        let lean = self.lean[0].hypot(self.lean[1]).min(1.);
        let held = ((lean - 0.09) / 0.17).clamp(0., 1.);
        let held = held * held * (3. - 2. * held);
        let pen = self.lean[1].atan2(self.lean[0]) - PI / 2.;
        let stiffness = s.bristles.stiffness.max(0.05);
        let pull = 0.3 * lean * held * stiffness.powf(0.25);
        if s.strands && self.brush.travel == 0. {
            self.brush.lay = b.angle + held * wrap(pen - b.angle);
            a.angle = b.angle;
        }
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let n = (dx.hypot(dy) / 1.9).ceil().max(1.) as usize;
        let dt = (b.time - a.time).max(0.);
        let vel = [dx / dt.max(1.), dy / dt.max(1.)];
        let hand = if s.strands { vel.map(|v| v / self.brush.unit) } else { vel };
        let turn = wrap(b.angle - a.angle);
        // The texture is the legacy stamp. In strand mode the actual
        // geometry supplies coverage; an empty tool still cannot deposit.
        let has_tip = !s.strands || tip.iter().any(|&a| a > 0.);
        for h in 1..=n {
            let t = h as f64 / n as f64;
            self.advance(a.time + dt * t - self.time, p);
            let (sn, cs) = if s.strands {
                // Paper drag swings the tuft round to trail the hand over part of its length, sooner
                // for stiff hairs; without a lean it finds its trail at once.
                let brush = &mut self.brush;
                let (sn, cs) = (a.angle + turn * t).sin_cos();
                let off = wrap((sn + pull * pen.sin()).atan2(cs + pull * pen.cos()) - brush.lay);
                let ds = dx.hypot(dy) / n as f64;
                let reach = 0.8 * brush.girth * s.bristles.length.max(0.1) * stiffness.powf(-0.5 * held);
                let early = brush.travel * brush.unit < 0.3 * reach;
                brush.lay += off * (1. - (-ds / if early { (reach * held).max(1e-9) } else { reach.max(1.) }).exp());
                brush.lay.sin_cos()
            } else {
                b.angle.sin_cos()
            };
            let pressure = a.pressure + (b.pressure - a.pressure) * t;
            let (ratio, transfer) = s.contact(pressure);
            let mut r = ((a.radius + (b.radius - a.radius) * t) * ratio).max(0.5);
            let mut pressure = pressure;
            let share = self.tapered + (self.taper - self.tapered) * t;
            // Stamps close up as the tuft tapers, so none stands alone at the stroke's tip.
            let stamps = (s.strands && s.bristles.spacing > 0.).then(|| self.brush.stamps(dx.hypot(dy) / n as f64, 2. * r * share));
            if s.strands {
                self.brush.hold(dt / n as f64, pressure, r, hand[0].hypot(hand[1]));
                (pressure, r) = (self.brush.grip, (self.brush.girth * share).max(0.5));
            }
            {
                let _t = profile::time(profile::Section::BrushAdvance);
                self.brush.advance(dt / n as f64, pressure, hand, false, s);
            }
            let bend = s.flex.clamp(-0.3, 0.3) * r * (1. - self.brush.splay);
            let tips = if s.strands {
                0.9 * self.brush.girth * s.bristles.length * lean * held * (self.rising + (self.raised - self.rising) * t)
            } else {
                0.
            };
            let x = a.x + dx * t + bend * cs - tips * sn;
            let y = a.y + dy * t + bend * sn + tips * cs;
            // Spread across the shaft follows the tuft, including its relaxation.
            let aspect = b.aspect
                * (1. + s.fan.clamp(-0.5, 0.6) * self.brush.splay)
                * if s.strands { 1. + 0.55 * self.brush.splay } else { 1. };
            let dwell = if s.strands {
                let speed = self.brush.velocity[0].hypot(self.brush.velocity[1]);
                1. - (-r / (s.bristles.dwell_ms * self.brush.unit * speed.max(0.01))).exp()
            } else {
                0.
            };
            if s.strands {
                if b.flow > 0. && has_tip {
                    self.trace_filaments(
                        Pose {
                            v: hand,
                            x,
                            y,
                            r,
                            aspect,
                            sn,
                            cs,
                            pressure,
                            dt: dt / n as f64,
                            flow: b.flow,
                            dwell,
                            transfer,
                        },
                        stamps.as_deref(),
                        p,
                    );
                } else {
                    for rod in &mut self.brush.rods {
                        rod.initialized = false;
                    }
                }
                continue;
            }
            let _stamp = profile::time(profile::Section::Stamp);
            // Stable outer tuft coordinates in the shaft frame. Index zero is the belly.
            // A paper peak can engage an otherwise raised tip (Strassmann, sec. 4.4).
            let opening = self.brush.splay.clamp(0., 1.);
            for (du, side, reach, width, threshold) in [
                (0., 0., 0., 0., 0.),
                (-0.19, -1., 0.19, 0.036, 0.755),
                (0.12, 1., 0.16, 0.041, 0.735),
                (0.08, -1., 0.31, 0.025, 0.845),
                (-0.24, 1., 0.29, 0.028, 0.825),
            ] {
                let fine = side != 0.;
                if fine && (!s.split_tufts || tip[48 * 96 + 48] <= 0.) {
                    break;
                }
                let dv = aspect * side * (0.89 + opening * reach);
                let x = x + r * (du * cs - dv * sn);
                let y = y + r * (du * sn + dv * cs);

                let extent = if fine {
                    (r * width * self.brush.mechanics.outer_width).min(2.4)
                } else {
                    r * aspect.max(1.)
                };
                for yy in (y - extent) as usize..=((y + extent) as usize).min(self.height - 1) {
                    for xx in (x - extent) as usize..=((x + extent) as usize).min(self.width - 1) {
                        let rx = (xx as f64 + 0.5 - x) / r;
                        let ry = (yy as f64 + 0.5 - y) / r;
                        let u = rx * cs + ry * sn;
                        let v = (ry * cs - rx * sn) / aspect;
                        let mask = if fine {
                            let d2 = (rx * rx + ry * ry) * (r / extent).powi(2);
                            if d2 >= 1. {
                                continue;
                            }
                            let contact = p.relief(xx, yy) as f64 + 0.18 * pressure - threshold;
                            (1. - d2)
                                * (contact * 8.).clamp(0., 1.)
                                * self.brush.mechanics.outer_flow
                        } else {
                            if u * u + v * v >= 1. {
                                continue;
                            }
                            let tx = (47.5 + 48. * u).clamp(0., 94.999);
                            let ty = (47.5 + 48. * v).clamp(0., 94.999);
                            let k = ty as usize * 96 + tx as usize;
                            let fx = tx.fract();
                            let fy = ty.fract();
                            let line =
                                |k: usize| (1. - fx) * tip[k] as f64 + fx * tip[k + 1] as f64;
                            (1. - fy) * line(k) + fy * line(k + 96)
                        };
                        let mask = mask * b.flow;
                        let (u, v) = if fine { (du, side) } else { (u, v) };
                        if mask <= 0. || (s.split_tufts && !fine && mask < 0.045 * b.flow) {
                            continue;
                        }
                        let hair = (((v + 1.) * 4.) as usize).min(7);
                        let level = (((u + 1.) * 0.5 * (1. + s.contact_depth * self.brush.splay))
                            as usize)
                            .min(9);
                        self.deposit(
                            Contact {
                                xx,
                                yy,
                                rx,
                                ry,
                                u,
                                v,
                                mask,
                                pressure,
                                dwell,
                                transfer,
                                hair,
                                level,
                                height: 0.,
                                coupling: 1.,
                                dry: 0.,
                                film: 1.,
                            },
                            p,
                        );
                    }
                }
            }
        }
        self.last = Some(b);
        self.tapered = self.taper;
        self.rising = self.raised;
    }
    fn deposit(&mut self, hit: Contact, p: &mut impl Paper) {
        let Contact {
            xx,
            yy,
            rx,
            ry,
            u,
            v,
            mask,
            pressure,
            dwell,
            transfer,
            hair,
            level,
            height,
            coupling,
            dry,
            film,
        } = hit;
        let s = self.settings;
        let i = self.open(xx, yy, p);
        let c = &mut self.cells[i];
        let mask = if s.strands {
            // A recessed fibre must press further to touch a valley.
            // The liquid bridge releases over a thin band of paper relief: ink
            // lands at full strength or not at all, and a drying hair reaches
            // only the peaks.
            let support = (0.5 + 14.0 * (1.65 * (c.grain as f64 - 0.5) - height - dry)).clamp(0., 1.);
            if support <= 0. {
                return;
            }
            mask * support
        } else {
            mask
        };
        if c.stroke != self.stroke {
            c.stroke = self.stroke;
            c.coverage = 0.;
        }
        let coverage = if s.strands {
            // Loaded hair prints solid wherever it touches.
            (mask * 2.5).min(1.) * (film - c.coverage as f64).max(0.)
        } else {
            mask * (1. - c.coverage as f64)
        };
        if !s.strands {
            c.coverage += coverage as f32;
        }
        // Finite contact on low paper relief. Overlapping dabs share
        // coverage so a missed fraction cannot accumulate to full ink.
        // A flooding brush fills the pores; only a thin film bridges them.
        let flood = if s.strands { (film - 0.4).clamp(0.15, 1.) } else { 0.15 };
        let contact = ((c.grain as f64 + 0.07 * pressure - 0.10) * 7.).clamp(flood, 1.);
        let da = if s.split_tufts || s.strands {
            coverage * contact
        } else {
            coverage
        };
        if da < 1e-7 {
            return;
        }
        let brush = &mut self.brush;
        let squeeze = (1. + 0.7 * (pressure - brush.splay) + brush.lag[0] * rx + brush.lag[1] * ry)
            .clamp(if s.strands { 1. } else { 0.48 }, 1.48);
        let wet = (c.w as f64 / 0.76).min(1.);
        let contact_load = if s.strands {
            let compression = (0.65 * pressure + 0.35 * brush.splay).clamp(0., 1.);
            coupling
                * (s.bristles.base_transfer
                    + s.bristles.pressure_transfer * (compression / 0.62).min(1.)
                    + s.bristles.dwell_transfer * dwell)
        } else {
            1.
        };
        let demand = da
            * contact_load
            * (0.97 + 0.20 * (c.grain as f64 - 0.5))
            * squeeze
            * (1. - 0.528 * wet)
            * s.load
            * transfer;
        let (water, ink) = brush.draw(hair, level, demand);
        if water <= 0. {
            return;
        }
        // An exhausted hair must not block a loaded neighbour: only ink delivered counts.
        if s.strands {
            c.coverage += (coverage * (water / demand).min(1.)) as f32;
        }
        self.deposited[0] += water;
        self.deposited[1] += ink;
        let bound =
            ((0.13 + 0.27 * c.grain as f64) * (1. - 0.75 * (c.w as f64).min(1.)) * s.uptake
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
        if s.strands {
            c.hydration = c
                .hydration
                .max(((pressure as f32 - 0.2) * 1.6).clamp(0., 0.155));
        }
        c.w += water as f32;
        c.c += ((1. - bound) * ink) as f32;
        c.bound += (bound * ink) as f32;
        // Momentum is water mass times displacement per step. Saturate fast flicks.
        let [vx, vy] = brush.velocity;
        for (d, value) in [vx, vy].into_iter().enumerate() {
            c.flow[d] += (water * s.momentum * value / (1. + vx.abs() + vy.abs())) as f32;
        }
        if s.wetting == 0. {
            c.developed = c.bound + c.c;
            p.observe(xx, yy, self.time, c.depth(c.developed, s.coating));
        }
        self.touch(i, xx, yy);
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

#[cfg(test)]
mod strand_tests {
    use super::*;
    fn inventory(b: &Brush) -> [f64; 2] {
        b.rows
            .iter()
            .flatten()
            .fold([0.; 2], |[w, m], t| [w + t.water, m + t.ink])
    }
    fn settings() -> Settings {
        Settings {
            strands: true,
            ..Settings::default()
        }
    }
    #[test]
    fn clumps_open_and_reform_without_crossing() {
        let s = settings();
        let mut b = Brush::new(s);
        b.advance(150., 0., [0.; 2], true, s);
        let wet = b.bridges.iter().sum::<f64>();
        assert!(wet > 0.);
        b.advance(200., 1., [1., 0.], false, s);
        assert!(b.bridges.iter().sum::<f64>() < wet);
        assert!(b.centers.windows(2).all(|x| x[0] < x[1]));
        b.advance(400., 0., [0.; 2], true, s);
        assert!(b.bridges.iter().sum::<f64>() > wet * 0.95);
    }
    #[test]
    fn strand_load_is_local_then_replenished_and_conserved() {
        let s = settings();
        let mut b = Brush::new(s);
        let start = inventory(&b);
        let other = b.rows[9][0];
        let (water, pigment) = b.draw(8, 0, 1e6);
        assert_eq!(b.rows[8][0].water, 0.);
        assert_eq!(other.water, b.rows[9][0].water);
        assert_eq!(other.ink, b.rows[9][0].ink);
        b.advance(250., 0., [0.; 2], true, s);
        assert!(b.rows[8][0].water > 0.);
        let end = inventory(&b);
        assert!((end[0] + water - start[0] - b.feed).abs() < 1e-6);
        assert!((end[1] + pigment - start[1] - b.pigment_feed).abs() < 1e-6);
        assert!(
            b.rows
                .iter()
                .flatten()
                .all(|r| r.water >= 0. && r.ink >= 0.)
        );
    }
    #[test]
    fn bridge_transfers_only_between_connected_hairs() {
        let mut b = Brush::new(settings());
        b.draw(10, 0, b.rows[10][0].cap * 0.2);
        b.bridges[10] = 1.;
        let before = b.rows[9][0];
        b.clump(1.);
        assert!(b.rows[9][0].water < before.water && b.rows[9][0].ink < before.ink);
        assert_eq!(b.rows[0][0].water, b.rows[0][0].cap);
    }
}

#[cfg(test)]
mod wet_front_tests {
    use super::*;

    struct Flat;
    impl Paper for Flat {
        fn relief(&self, _: usize, _: usize) -> f32 {
            0.5
        }
        fn factors(&self, _: usize, _: usize) -> [f32; 3] {
            [1.; 3]
        }
    }
    fn swatch(pressure: f64, wetting: f64) -> Sheet {
        let mut sheet = Sheet::new(
            24,
            24,
            Settings {
                strands: true,
                wetting,
                diffusion: 0.,
                momentum: 0.,
                ..Settings::default()
            },
        );
        sheet.push(
            Sample {
                x: 12.5,
                y: 12.5,
                radius: 5.,
                aspect: 1.,
                angle: 0.,
                pressure,
                flow: 1.,
                time: 0.,
            },
            true,
            &mut Flat,
            &[1.; 9216],
        );
        sheet
    }
    #[test]
    fn pressure_primes_the_visible_front() {
        let early = |pressure| {
            let mut sheet = swatch(pressure, 340.);
            sheet.advance(75., &mut Flat);
            sheet.pixel(12, 12, false).1 / sheet.pixel(12, 12, true).1
        };
        assert!(early(0.8) > early(0.1));
    }
    #[test]
    fn development_preserves_load_and_resets_on_drying() {
        let mut slow = swatch(0.6, 340.);
        let mut instant = swatch(0.6, 0.);
        assert_eq!(instant.deposited, slow.deposited);
        for dt in [15., 90., 450., 30000.] {
            for sheet in [&mut slow, &mut instant] {
                sheet.advance(dt, &mut Flat);
            }
            assert_eq!(slow.totals(), instant.totals());
            assert_eq!(slow.pixel(12, 12, true), instant.pixel(12, 12, true));
        }
        assert!(slow.dry());
        assert_eq!(slow.cells[slow.index(12, 12)].hydration, 0.);
        assert_eq!(slow.pixel(12, 12, false), slow.pixel(12, 12, true));
    }
}

#[cfg(test)]
mod strand_count_tests {
    use super::*;
    #[test]
    fn count_bounds_and_contacts() {
        for count in [0, 1, 2, 3, 64, 512, 513, usize::MAX] {
            let mut s = Settings::default();
            s.strands = true;
            s.bristles.count = count;
            let b = Brush::new(s);
            assert_eq!(b.rows.len(), count.clamp(1, 512));
            assert_eq!(b.rods.len(), b.rows.len());
        }
    }
}

// GLOSSARY
// - MAX_BRISTLES: the most strands a brush can have.
// - BristleSettings: strand mechanics (count, length, stiffness, clumping, loads; hold_ms, flare, dry_brush, reserve, film_ms, splatter: lift, flying white and flung ink; spacing: distance between stamps, placed by Brush::stamps; tooth: how much a dry hair misses the paper's hollows).
// - Settings, contact(pressure): the brush and paper settings (runs: how much the wet front follows the fibres); the footprint at a pressure.
// - Reservoir, pressure(): the ink and water a strand holds; its pressure.
// - Brush: the strands' geometry, advance (timed as brush.advance), clump, draw (ink drawn for a demand), hold (pressure and width kept through a fast lift: grip, girth, fray; film from contact time; travel, spent and lay of the stroke).
// - response(words, axes): pen reading to pressure and tilt.
// - Paper (relief, factors, observe): what the sheet asks of the paper under it.
// - Cell, depth: one pixel's wet state; how deep its ink sits.
// - Sample: one pen sample.
// - Sheet: the wet sheet: new, dry, pixel, totals, strand_profile, profile, advance (sheet.tick per step), still / resume (wet pixels away from an area wait), hold_brush (the nib's radius and canvas resolution), taper / tapered (the tuft's share of its width at the next and the last sample), lean (which way the held pen points the hairs), raised / rising (the share of the tuft still off the paper as it sets down, now and at the last sample), push (stamp.dab per sample), tick, deposit; thrown counts flung drops.
// - wrap(a): an angle brought to -π..π.
// - profile: per-section timing (see profile.rs); paper: the seeded paper generator; field: the same paper without edges, a block at a time; filaments: strand tracing and splatter.
