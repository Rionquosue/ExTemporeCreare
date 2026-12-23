//! Wet ink on absorbent paper, after Wang and Rokne's pressure-based ink diffusion model
//! (GRAPP 2007; `docs/inkmodel.md`). The paper is a grid of square cells; each cell is a node (a
//! reservoir) joined to its 4 neighbours by edges (bundles of capillaries) whose fibre density is
//! random (eq. 1). The Brush's dabs make the source region, a reservoir at pressure 0; the cells
//! on the wet front draw ink in by capillary attraction at a fixed suction; the pressures of the
//! full cells between are solved from Darcy's law and conservation at every node (eqs. 2–14), and
//! the ink flows along each edge in proportion to its pressure difference (eq. 4), less what
//! evaporates. A front cell joins the network once full. The fibres absorb carbon from the ink
//! arriving at each cell in proportion to its fibre density (§6), and what is left in the water
//! deposits when it dries. The dark edge at the source's boundary is balanced (eqs. 15, 16).
//!
//! The grid covers a region of the stroke's splotch, grown as the ink reaches further, in cells
//! of `b` × `b` splotch pixels. The paper is fixed to the document, so it is the same in every
//! splotch and at every zoom. Paper that water has been through before (the layer's saved paper
//! memory) has lost its sizing, and its capillaries carry ink more freely: it wicks.

use std::sync::Arc;

use vectorcraft_geom::{Affine, Point};

use vectorcraft_doc::paper::PaperStock;
pub(super) mod grain;

/// The ink's settings, each 0..1 unless noted (`docs/inkmodel.md` §8).
#[derive(Clone, Debug)]
pub struct InkParams {
    pub stock: PaperStock,
    /// The document's paper seed (seeded stocks generate their sheet from it).
    pub seed: u64,
    /// The amount of ink a fully covered pixel gets, and the carbon in it.
    pub load: f64,
    pub density: f64,
    /// The front's capillary suction (p0), the capillaries' conductance (K0·S0), the spread of the
    /// edges' fibre density (Stddev), the fibres' absorption rate, how much the absorption varies
    /// with the paper's grain, the evaporation taken from each edge's flux, and how much of the
    /// dark edge at the source's boundary is kept (0: balanced by eqs. 15–16).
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

/// The ink a cell holds when full (all cells have the same volume).
const CAP: f32 = 1.0;

/// The ink a fully covered cell gets at 100% load, in cell volumes.
const WATER: f64 = 4.0;

/// How many times more freely the capillaries of fully wetted paper carry ink.
const WICK: f32 = 4.0;

/// The most conjugate gradient iterations a pressure solve takes, and its tolerance.
const CG_ITERS: usize = 40;
const CG_TOL: f64 = 1e-4;

/// The carbon density at which the ink shows its full colour.
const FULL: f64 = 1.0;

/// The 4 neighbours: east, south, west, north.
const DIRS: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// Cell flags: the brush laid ink here this stroke, the cell is in a source region, it is full,
/// it is listed in the network, it is listed as touched by this stroke.
const ORIGIN: u8 = 1;
const SRC: u8 = 2;
const FULLED: u8 = 4;
const NET: u8 = 8;
const TOUCHED: u8 = 16;

/// No index (scratch arrays).
const NONE: u32 = u32::MAX;

/// The paper at one cell: the fibre density of its east and south edges (eq. 1), its own fibre
/// uptake (mean density scaled by fibre size and depth), the paper's grain, and how wet it has ever been (0..1).
#[derive(Clone, Copy, Default)]
struct Paper {
    e: f32,
    s: f32,
    den: f32,
    grain: f32,
    mem: f32,
}

/// One cell: its paper, the source ink laid in it and that ink's carbon, the ink it holds and the
/// carbon suspended in it, the carbon deposited in the fibres, its pressure, the wettest it has
/// been this stroke (0..1) and its flags.
#[derive(Clone, Copy, Default)]
struct Cell {
    paper: Paper,
    src_w: f32,
    src_c: f32,
    held: f32,
    sus: f32,
    dep: f32,
    pres: f32,
    reached: f32,
    flags: u8,
}

/// A splotch's paper memory read back ([`InkSim::new`]): how wet each of its pixels has ever been
/// (0..255, row by row), and the map from document points to its pixels.
#[derive(Clone)]
pub struct Wetted {
    pub pixels: Arc<Vec<u8>>,
    pub w: u32,
    pub h: u32,
    pub to_px: Affine,
}

/// A stroke's wet ink.
pub struct InkSim {
    p: InkParams,
    /// The paper's sheet for the document seed.
    sheet: vectorcraft_doc::paper::PaperSheet,
    k: Constants,
    fibres: grain::Grain,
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
    cells: Vec<Cell>,
    /// The source and full cells (the network), and every cell this stroke has wetted.
    net: Vec<usize>,
    touched: Vec<usize>,
    /// The bounds of the touched cells (x0, y0, x1, y1).
    touched_box: Option<[i64; 4]>,
    /// Where water has been before: the paper memories of the layer's splotches.
    wetted: Arc<Vec<Wetted>>,
    /// Whether any source still has ink to give.
    live: bool,
    /// The dark edge balance: the factor on the diffused region and the carbon added to the source.
    beta: f32,
    add: f32,
    /// Steps owed (a fraction carried over), and the cells changed since the canvas last asked.
    owed: f64,
    changed: Option<[i64; 4]>,
    /// Scratch: visit stamps and the stamp in use, each cell's source region this step, its index
    /// among the solved cells, and the ink that reached it this step.
    mark: Vec<u32>,
    stamp: u32,
    comp: Vec<u32>,
    mid: Vec<u32>,
    got: Vec<f32>,
}

/// The model's constants (`docs/inkmodel.md` §8), from [`InkParams`].
#[derive(Clone, Copy)]
struct Constants {
    k0: f32,
    p0: f32,
    sigma: f32,
    absorb: f32,
    gran: f32,
    evap: f32,
    keep_edge: f32,
}

impl Constants {
    fn of(p: &InkParams) -> Constants {
        let f = |v: f64| v.clamp(0.0, 1.0) as f32;
        Constants {
            k0: 0.8 * f(p.spread),
            p0: 0.25 + 1.5 * f(p.absorbency),
            sigma: 0.4 * f(p.feathering),
            absorb: 0.4 * f(p.fixing),
            gran: f(p.granulation),
            evap: 0.002 + 0.03 * f(p.drying),
            keep_edge: f(p.dark_edge),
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

/// Grow box `b` to take in cell (`x`, `y`).
fn take_in(b: Option<[i64; 4]>, x: i64, y: i64) -> Option<[i64; 4]> {
    Some(match b {
        Some(c) => [c[0].min(x), c[1].min(y), c[2].max(x + 1), c[3].max(y + 1)],
        None => [x, y, x + 1, y + 1],
    })
}

/// A source region found in a step: its cells (a range of the step's list), the ink and carbon in
/// its reservoir, and the ink and carbon that left it this step.
struct Source {
    from: usize,
    to: usize,
    water: f64,
    carbon: f64,
    out_w: f64,
    out_c: f64,
    alive: bool,
}

impl InkSim {
    /// Wet ink for a splotch of `w` × `h` pixels placed by `xf` (pixels → document points), at
    /// `px_per_point` splotch pixels a point, on paper that remembers where water has been
    /// (`wetted`).
    pub fn new(p: InkParams, w: u32, h: u32, xf: Affine, px_per_point: f64, wetted: Vec<Wetted>) -> InkSim {
        let k = Constants::of(&p);
        let b = ((px_per_point * FIBRE_POINTS).floor() as u32).max(1);
        let (gw, gh) = (i64::from(w).div_euclid(i64::from(b)) + 1, i64::from(h).div_euclid(i64::from(b)) + 1);
        InkSim {
            sheet: p.stock.sheet(p.seed),
            fibres: grain::Grain::new(p.stock, p.seed, xf),
            p,
            k,
            b,
            gw,
            gh,
            xf,
            x0: 0,
            y0: 0,
            w: 0,
            h: 0,
            cells: Vec::new(),
            net: Vec::new(),
            touched: Vec::new(),
            touched_box: None,
            wetted: Arc::new(wetted),
            live: false,
            beta: 1.0,
            add: 0.0,
            owed: 0.0,
            changed: None,
            mark: Vec::new(),
            stamp: 0,
            comp: Vec::new(),
            mid: Vec::new(),
            got: Vec::new(),
        }
    }

    /// The fibre density of an edge whose midpoint is at document point `at` (eq. 1:
    /// Den_ave + 2·Stddev·(rand − 0.5), Den_ave = 1), fixed to the document.
    fn edge_density(&self, at: Point, seed: u64) -> f32 {
        let r = hash01((at.x * 2.0 / FIBRE_POINTS).floor() as i64, (at.y * 2.0 / FIBRE_POINTS).floor() as i64, seed);
        let relief = self.sheet.relief(at.x, at.y);
        1.0 + 2.0 * self.k.sigma * (0.8 * r + 0.2 * relief - 0.5)
    }

    /// The paper at cell (`cx`, `cy`), fixed to the document.
    fn paper_at(&self, cx: i64, cy: i64) -> Paper {
        let b = f64::from(self.b);
        let pt = |x: f64, y: f64| self.xf * Point::new(x * b, y * b);
        let (fx, fy) = (cx as f64, cy as f64);
        let e = self.edge_density(pt(fx + 1.0, fy + 0.5), 7);
        let s = self.edge_density(pt(fx + 0.5, fy + 1.0), 13);
        let west = self.edge_density(pt(fx, fy + 0.5), 7);
        let north = self.edge_density(pt(fx + 0.5, fy), 13);
        let at = pt(fx + 0.5, fy + 0.5);
        let grain = self.sheet.relief(at.x, at.y);
        // How wet it has been: the most any of the layer's splotches remembers here.
        let mem = self
            .wetted
            .iter()
            .filter_map(|m| {
                let q = m.to_px * at;
                let (x, y) = (q.x.floor(), q.y.floor());
                (x >= 0.0 && y >= 0.0 && x < f64::from(m.w) && y < f64::from(m.h)).then(|| f32::from(m.pixels[(y as usize) * (m.w as usize) + x as usize]) / 255.0)
            })
            .fold(0.0, f32::max);
        // Each shared edge has one owner. Cache squared density times
        // directional mobility here, outside the iterative pressure solve.
        let [east, south, uptake] = self.fibres.sample(at);
        Paper { e: e * e * east, s: s * s * south, den: uptake * (e + s + west + north) * 0.25, grain, mem }
    }

    /// Hold the cells covering splotch pixels (`x0`, `y0`)–(`x1`, `y1`) and a margin round them.
    fn ensure(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        let b = i64::from(self.b);
        let (cx0, cy0) = ((i64::from(x0) / b - MARGIN).max(0), (i64::from(y0) / b - MARGIN).max(0));
        let (cx1, cy1) = ((i64::from(x1) / b + MARGIN + 1).min(self.gw), (i64::from(y1) / b + MARGIN + 1).min(self.gh));
        self.hold(cx0, cy0, cx1, cy1);
    }

    /// Hold cells (`cx0`, `cy0`)–(`cx1`, `cy1`) as well as those held now.
    fn hold(&mut self, cx0: i64, cy0: i64, cx1: i64, cy1: i64) {
        if self.w > 0 && cx0 >= self.x0 && cy0 >= self.y0 && cx1 <= self.x0 + self.w && cy1 <= self.y0 + self.h {
            return;
        }
        let (nx0, ny0) = if self.w > 0 { (cx0.min(self.x0), cy0.min(self.y0)) } else { (cx0, cy0) };
        let (nx1, ny1) = if self.w > 0 { (cx1.max(self.x0 + self.w), cy1.max(self.y0 + self.h)) } else { (cx1, cy1) };
        let (nw, nh) = (nx1 - nx0, ny1 - ny0);
        if nw <= 0 || nh <= 0 || (nw * nh) as usize > MAX_CELLS {
            return;
        }
        let mut cells = vec![Cell::default(); (nw * nh) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let (cx, cy) = (nx0 + x, ny0 + y);
                let i = (y * nw + x) as usize;
                if cx >= self.x0 && cy >= self.y0 && cx < self.x0 + self.w && cy < self.y0 + self.h {
                    cells[i] = self.cells[((cy - self.y0) * self.w + (cx - self.x0)) as usize];
                } else {
                    cells[i].paper = self.paper_at(cx, cy);
                }
            }
        }
        let (ox, oy, ow) = (self.x0, self.y0, self.w.max(1));
        let remap = |i: usize| -> usize {
            let (x, y) = (i as i64 % ow + ox, i as i64 / ow + oy);
            ((y - ny0) * nw + (x - nx0)) as usize
        };
        for i in self.net.iter_mut().chain(self.touched.iter_mut()) {
            *i = remap(*i);
        }
        if let Some(t) = self.touched_box {
            let (dx, dy) = (self.x0 - nx0, self.y0 - ny0);
            self.touched_box = Some([t[0] + dx, t[1] + dy, t[2] + dx, t[3] + dy]);
        }
        if let Some(t) = self.changed {
            let (dx, dy) = (self.x0 - nx0, self.y0 - ny0);
            self.changed = Some([t[0] + dx, t[1] + dy, t[2] + dx, t[3] + dy]);
        }
        self.x0 = nx0;
        self.y0 = ny0;
        self.w = nw;
        self.h = nh;
        self.cells = cells;
        self.mark = vec![0; self.cells.len()];
        self.stamp = 0;
        self.comp = vec![NONE; self.cells.len()];
        self.mid = vec![NONE; self.cells.len()];
        self.got = vec![0.0; self.cells.len()];
    }

    /// Get the cells under splotch pixels (`x0`, `y0`)–(`x1`, `y1`) ready for a dab.
    pub fn reach(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        let _t = etc_ink::profile::time(etc_ink::profile::Section::InkReach);
        self.ensure(x0, y0, x1, y1);
    }

    /// A dab covered splotch pixel (`x`, `y`) `f` more (0..1), with `ink` of the brush's ink
    /// left (0..1): the cell joins the source region and its reservoir gets the ink and its carbon.
    pub fn deposit(&mut self, x: u32, y: u32, f: f32, ink: f32) {
        let b = i64::from(self.b);
        let (cx, cy) = (i64::from(x) / b - self.x0, i64::from(y) / b - self.y0);
        if f <= 0.0 || ink <= 0.0 || cx < 0 || cy < 0 || cx >= self.w || cy >= self.h {
            return;
        }
        let i = (cy * self.w + cx) as usize;
        let water = (self.p.load * WATER) as f32 * f * ink / (self.b * self.b) as f32;
        let carbon = water * self.p.density as f32;
        let c = &mut self.cells[i];
        if c.flags & SRC == 0 {
            // The ink already in the cell joins the reservoir.
            c.src_w = c.held;
            c.src_c = c.sus;
            c.held = 0.0;
            c.sus = 0.0;
            c.flags &= !FULLED;
        }
        c.src_w += water;
        c.src_c += carbon;
        c.flags |= SRC | ORIGIN;
        c.reached = 1.0;
        self.list(i);
        self.live = true;
        self.mark_changed([cx, cy, cx + 1, cy + 1]);
    }

    /// List cell `i` in the network and as touched, if it isn't yet.
    fn list(&mut self, i: usize) {
        let c = &mut self.cells[i];
        if c.flags & NET == 0 {
            c.flags |= NET;
            self.net.push(i);
        }
        if c.flags & TOUCHED == 0 {
            c.flags |= TOUCHED;
            self.touched.push(i);
            self.touched_box = take_in(self.touched_box, i as i64 % self.w, i as i64 / self.w);
        }
    }

    /// Note cells (x0, y0, x1, y1) as changed for the canvas.
    fn mark_changed(&mut self, r: [i64; 4]) {
        self.changed = Some(match self.changed {
            Some(c) => [c[0].min(r[0]), c[1].min(r[1]), c[2].max(r[2]), c[3].max(r[3])],
            None => r,
        });
    }

    /// Whether the diffusion has stopped: no source has ink left to give.
    pub fn is_dry(&self) -> bool {
        !self.live
    }

    /// Let `ms` milliseconds of wall time pass → the splotch pixels changed since last asked
    /// ([x0, y0, x1, y1]), if any.
    pub fn advance(&mut self, ms: f64) -> Option<[u32; 4]> {
        let _t = etc_ink::profile::time(etc_ink::profile::Section::InkAdvance);
        self.owed += ms.max(0.0) * STEPS_PER_MS;
        let n = self.owed.floor() as u32;
        self.owed -= f64::from(n);
        for _ in 0..n {
            if !self.live {
                break;
            }
            self.step();
        }
        self.take_changed()
    }

    /// Run until the diffusion stops (at most `max_steps`): the ink as it will settle.
    pub fn settle(&mut self, max_steps: u32) {
        let _t = etc_ink::profile::time(etc_ink::profile::Section::InkSettle);
        for _ in 0..max_steps {
            if !self.live {
                break;
            }
            self.step();
        }
        if self.live {
            self.dry();
        }
    }

    /// The splotch pixels changed since last asked.
    pub fn take_changed(&mut self) -> Option<[u32; 4]> {
        let b = i64::from(self.b);
        self.changed.take().map(|[x0, y0, x1, y1]| {
            [((self.x0 + x0) * b).max(0) as u32, ((self.y0 + y0) * b).max(0) as u32, ((self.x0 + x1) * b) as u32, ((self.y0 + y1) * b) as u32]
        })
    }

    /// The neighbour of cell `i` in direction `d`, if held.
    fn neighbour(&self, i: usize, d: usize) -> Option<usize> {
        let (x, y) = (i as i64 % self.w + DIRS[d].0, i as i64 / self.w + DIRS[d].1);
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    /// The conductance c = K·S/L of the edge from cell `i` to its neighbour `j` in direction `d`
    /// (eq. 10): K and S linear in the edge's fibre density, L one cell; wetted paper carries more.
    fn conductance(&self, i: usize, j: usize, d: usize) -> f32 {
        let mobility = match d {
            0 => self.cells[i].paper.e,
            1 => self.cells[i].paper.s,
            2 => self.cells[j].paper.e,
            _ => self.cells[j].paper.s,
        };
        let mem = 0.5 * (self.cells[i].paper.mem + self.cells[j].paper.mem);
        self.k.k0 * mobility * (1.0 + (WICK - 1.0) * mem)
    }

    /// A fresh visit stamp.
    fn next_stamp(&mut self) -> u32 {
        if self.stamp == u32::MAX - 1 {
            self.mark.fill(0);
            self.stamp = 0;
        }
        self.stamp += 1;
        self.stamp
    }

    /// A source region whose reservoir is spent (or can't flow) stops being one: the ink left is
    /// shared evenly by its cells, and its carbon stays where it was laid.
    fn retire(&mut self, cells: &[usize], water: f64) {
        let each = (water / cells.len().max(1) as f64) as f32;
        for &i in cells {
            let c = &mut self.cells[i];
            c.held = each.min(CAP);
            c.sus += c.src_c;
            c.src_w = 0.0;
            c.src_c = 0.0;
            c.flags &= !SRC;
            if c.held >= CAP * 0.999 {
                c.held = CAP;
                c.flags |= FULLED;
            }
        }
    }

    /// One step of the model (the algorithm of §5.3, `docs/inkmodel.md` §4–6).
    fn step(&mut self) {
        // Step 1: the source regions, each a reservoir (cells joined by edges).
        let st = self.next_stamp();
        let mut order: Vec<usize> = Vec::new();
        let mut sources: Vec<Source> = Vec::new();
        for n in 0..self.net.len() {
            let i0 = self.net[n];
            if self.cells[i0].flags & SRC == 0 || self.mark[i0] == st {
                continue;
            }
            let from = order.len();
            self.mark[i0] = st;
            order.push(i0);
            let mut q = from;
            let (mut water, mut carbon) = (0.0, 0.0);
            while q < order.len() {
                let i = order[q];
                q += 1;
                water += f64::from(self.cells[i].src_w);
                carbon += f64::from(self.cells[i].src_c);
                for d in 0..4 {
                    if let Some(j) = self.neighbour(i, d) {
                        if self.cells[j].flags & SRC != 0 && self.mark[j] != st {
                            self.mark[j] = st;
                            order.push(j);
                        }
                    }
                }
            }
            sources.push(Source { from, to: order.len(), water, carbon, out_w: 0.0, out_c: 0.0, alive: true });
        }
        // A reservoir holding no more than its own cells can (all full) has nothing to give.
        for k in 0..sources.len() {
            let s = &sources[k];
            if s.water <= f64::from(CAP) * (s.to - s.from) as f64 * (1.0 + 1e-4) + 1e-3 {
                let (cells, water) = (order[s.from..s.to].to_vec(), s.water);
                sources[k].alive = false;
                self.retire(&cells, water);
            } else {
                for &i in &order[s.from..s.to] {
                    self.comp[i] = k as u32;
                }
            }
        }
        let cells = &mut self.cells;
        self.net.retain(|&i| {
            let keep = cells[i].flags & (SRC | FULLED) != 0;
            if !keep {
                cells[i].flags &= !NET;
            }
            keep
        });
        if !sources.iter().any(|s| s.alive) {
            self.dry();
            return;
        }

        // Step 2: the front, the cells not yet full beside the network, at the capillary suction
        // −p0 × the cell's fibre density. Step 3: the full cells between, whose pressures are solved.
        let fs = self.next_stamp();
        let mut front: Vec<usize> = Vec::new();
        let mut mids: Vec<usize> = Vec::new();
        for n in 0..self.net.len() {
            let i = self.net[n];
            if self.cells[i].flags & SRC == 0 {
                self.mid[i] = mids.len() as u32;
                mids.push(i);
            } else {
                self.cells[i].pres = 0.0;
            }
            for d in 0..4 {
                if let Some(j) = self.neighbour(i, d) {
                    if self.cells[j].flags & (SRC | FULLED) == 0 && self.mark[j] != fs {
                        self.mark[j] = fs;
                        self.cells[j].pres = -self.k.p0 * self.cells[j].paper.den;
                        front.push(j);
                    }
                }
            }
        }

        // Step 4: solve Â·P̂ = B (eq. 14): at each full cell Σ c_i (p_i − p) = 0 (eq. 11).
        self.solve(&mids);

        // Step 5: the flux of each edge (eq. 4), less the evaporation, and the carbon it carries.
        let conc: Vec<f32> = self
            .net
            .iter()
            .map(|&i| match self.comp[i] {
                NONE => self.cells[i].sus / self.cells[i].held.max(1e-6),
                k => (sources[k as usize].carbon / sources[k as usize].water.max(1e-12)) as f32,
            })
            .collect();
        let mut edges: Vec<(usize, usize, usize, f32)> = Vec::new();
        let mut out = vec![0f32; self.net.len()];
        for (n, &i) in self.net.iter().enumerate() {
            let pi = self.cells[i].pres;
            for d in 0..4 {
                let Some(j) = self.neighbour(i, d) else { continue };
                let cj = &self.cells[j];
                if cj.flags & SRC != 0 || cj.pres >= pi {
                    continue;
                }
                let q = self.conductance(i, j, d) * (pi - cj.pres);
                if q > 0.0 {
                    edges.push((n, i, j, q));
                    out[n] += q;
                }
            }
        }
        // The step's length (step 6 times each step): short enough that a full cell passes on no
        // more than it holds and a reservoir gives no more than it holds beyond filling its own
        // cells. Every edge's flux is scaled alike, so the full cells still conserve ink (eq. 9).
        let mut g = 1f32;
        for (n, &i) in self.net.iter().enumerate() {
            if self.comp[i] == NONE {
                if out[n] > CAP {
                    g = g.min(CAP / out[n]);
                }
            } else {
                sources[self.comp[i] as usize].out_w += f64::from(out[n]);
            }
        }
        for s in sources.iter_mut().filter(|s| s.alive) {
            let spare = s.water - f64::from(CAP) * (s.to - s.from) as f64;
            if s.out_w > spare {
                g = g.min((spare / s.out_w) as f32);
            }
            s.out_w = 0.0;
        }
        // The ink moves from the highest pressure to the lowest, so each full cell is reached after
        // every cell feeding it: it passes on what reached it (in proportion to its edges' fluxes),
        // and each edge loses the evaporation on the way.
        let evap = self.k.evap * g;
        let mut first = vec![0usize; self.net.len() + 1];
        for &(n, ..) in &edges {
            first[n + 1] += 1;
        }
        for n in 0..self.net.len() {
            first[n + 1] += first[n];
        }
        let mut by_pressure: Vec<usize> = (0..self.net.len()).collect();
        by_pressure.sort_unstable_by(|&a, &b| self.cells[self.net[b]].pres.total_cmp(&self.cells[self.net[a]].pres));
        let mut changed: Option<[i64; 4]> = None;
        for n in by_pressure {
            let i = self.net[n];
            let k = self.comp[i];
            let share = if k == NONE { if out[n] > 0.0 { (self.got[i] / (out[n] * g)).min(1.0) } else { 0.0 } } else { 1.0 };
            for e in first[n]..first[n + 1] {
                let (_, _, j, q) = edges[e];
                let q = q * g * share;
                let kept = (q - evap).max(0.0);
                let carbon = q * conc[n];
                let carried = kept * conc[n];
                if k == NONE {
                    self.cells[i].sus = (self.cells[i].sus - carbon).max(0.0);
                } else {
                    sources[k as usize].out_w += f64::from(q);
                    sources[k as usize].out_c += f64::from(carbon);
                }
                // The carbon in the water that evaporated on the way stays in the fibres it left.
                self.cells[i].dep += carbon - carried;
                // Step 7: the fibres absorb part of the carbon arriving, in proportion to their density.
                let pj = self.cells[j].paper;
                let a = (self.k.absorb * pj.den * (1.0 + self.k.gran * (2.0 * pj.grain - 1.0))).clamp(0.0, 1.0);
                let cj = &mut self.cells[j];
                cj.dep += carried * a;
                cj.sus += carried * (1.0 - a);
                if cj.flags & FULLED == 0 {
                    cj.held += kept;
                }
                self.got[j] += kept;
                changed = take_in(changed, j as i64 % self.w, j as i64 / self.w);
            }
        }
        for &(_, _, j, _) in &edges {
            self.got[j] = 0.0;
        }
        // Step 6: a front cell full of ink joins the network.
        for &j in &front {
            let c = &mut self.cells[j];
            if c.held <= 0.0 {
                continue;
            }
            if c.held >= CAP * 0.999 {
                c.held = CAP;
                c.flags |= FULLED;
            }
            c.reached = c.reached.max(c.held / CAP);
            self.list(j);
        }
        for &i in &mids {
            self.mid[i] = NONE;
        }
        // Step 8: the reservoirs lose what flowed out (evenly, so each cell keeps its share of the
        // carbon laid); one that can't flow stops being a source.
        for s in sources.iter().filter(|s| s.alive) {
            let cells = order[s.from..s.to].to_vec();
            for &i in &cells {
                self.comp[i] = NONE;
                changed = take_in(changed, i as i64 % self.w, i as i64 / self.w);
            }
            if s.out_w <= 0.0 {
                self.retire(&cells, s.water);
                continue;
            }
            let fw = ((s.water - s.out_w) / s.water).max(0.0) as f32;
            let fc = ((s.carbon - s.out_c) / s.carbon.max(1e-12)).max(0.0) as f32;
            for &i in &cells {
                self.cells[i].src_w *= fw;
                self.cells[i].src_c *= fc;
            }
        }
        if let Some(r) = changed {
            self.mark_changed(r);
        }
        self.balance();
        self.grow_to_front();
    }

    /// Solve the pressures of the full cells `mids` by conjugate gradients (Jacobi preconditioned),
    /// starting from their last pressures. The source cells' and the front's pressures are given.
    fn solve(&mut self, mids: &[usize]) {
        let m = mids.len();
        if m == 0 {
            return;
        }
        let mut diag = vec![0f64; m];
        let mut rhs = vec![0f64; m];
        let mut nb = vec![[NONE; 4]; m];
        let mut cn = vec![[0f64; 4]; m];
        for (k, &i) in mids.iter().enumerate() {
            for d in 0..4 {
                let Some(j) = self.neighbour(i, d) else { continue };
                let c = f64::from(self.conductance(i, j, d));
                diag[k] += c;
                let cj = &self.cells[j];
                if cj.flags & SRC != 0 {
                    // p = 0 in the source.
                } else if cj.flags & FULLED != 0 {
                    nb[k][d] = self.mid[j];
                    cn[k][d] = c;
                } else {
                    rhs[k] += c * f64::from(cj.pres);
                }
            }
        }
        let apply = |x: &[f64], out: &mut [f64]| {
            for k in 0..m {
                let mut v = diag[k] * x[k];
                for d in 0..4 {
                    if nb[k][d] != NONE {
                        v -= cn[k][d] * x[nb[k][d] as usize];
                    }
                }
                out[k] = v;
            }
        };
        let mut x: Vec<f64> = mids.iter().map(|&i| f64::from(self.cells[i].pres)).collect();
        let mut ap = vec![0f64; m];
        apply(&x, &mut ap);
        let mut r: Vec<f64> = (0..m).map(|k| rhs[k] - ap[k]).collect();
        let inv: Vec<f64> = diag.iter().map(|d| if *d > 0.0 { 1.0 / d } else { 0.0 }).collect();
        let mut z: Vec<f64> = (0..m).map(|k| r[k] * inv[k]).collect();
        let mut p = z.clone();
        let mut rz: f64 = (0..m).map(|k| r[k] * z[k]).sum();
        let norm_b = rhs.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        for _ in 0..CG_ITERS {
            if r.iter().map(|v| v * v).sum::<f64>().sqrt() <= CG_TOL * norm_b {
                break;
            }
            apply(&p, &mut ap);
            let pap: f64 = (0..m).map(|k| p[k] * ap[k]).sum();
            if pap <= 0.0 {
                break;
            }
            let alpha = rz / pap;
            for k in 0..m {
                x[k] += alpha * p[k];
                r[k] -= alpha * ap[k];
                z[k] = r[k] * inv[k];
            }
            let rz_new: f64 = (0..m).map(|k| r[k] * z[k]).sum();
            let beta = rz_new / rz.max(1e-300);
            rz = rz_new;
            for k in 0..m {
                p[k] = z[k] + beta * p[k];
            }
        }
        for (k, &i) in mids.iter().enumerate() {
            self.cells[i].pres = x[k] as f32;
        }
    }

    /// Hold more cells when the network nears the region's edge.
    fn grow_to_front(&mut self) {
        let mut near = None::<[i64; 4]>;
        for &i in &self.net {
            let (x, y) = (i as i64 % self.w, i as i64 / self.w);
            if x < 3 || y < 3 || x >= self.w - 3 || y >= self.h - 3 {
                near = take_in(near, x, y);
            }
        }
        if let Some([x0, y0, x1, y1]) = near {
            let (ax, ay) = (self.x0, self.y0);
            self.hold((ax + x0 - MARGIN).max(0), (ay + y0 - MARGIN).max(0), (ax + x1 + MARGIN).min(self.gw), (ay + y1 + MARGIN).min(self.gh));
        }
    }

    /// The diffusion has stopped: the water evaporates and the carbon left in it deposits.
    fn dry(&mut self) {
        for n in 0..self.touched.len() {
            let c = &mut self.cells[self.touched[n]];
            c.dep += c.sus + c.src_c;
            c.sus = 0.0;
            c.src_c = 0.0;
            c.src_w = 0.0;
            c.held = 0.0;
            c.flags &= !(SRC | FULLED | NET);
        }
        self.net.clear();
        self.live = false;
        self.balance();
        if let Some(t) = self.touched_box {
            self.mark_changed(t);
        }
    }

    /// The dark edge balance (eqs. 15, 16): β = (d_s + Σd/N_s) / (d_0 + Σd/N_s), from the mean
    /// carbon of the source region d_s, the mean at the initial boundary d_0 and the diffused
    /// region's total Σd; the diffused region is scaled by β and the carbon taken is shared by the
    /// source's N_s cells. The Dark edge setting keeps part of the edge.
    fn balance(&mut self) {
        let (mut ns, mut ds, mut n0, mut d0, mut sum) = (0usize, 0f64, 0usize, 0f64, 0f64);
        for &i in &self.touched {
            let c = &self.cells[i];
            let v = f64::from(c.src_c + c.sus + c.dep);
            if c.flags & ORIGIN != 0 {
                ns += 1;
                ds += v;
            } else {
                sum += v;
                if (0..4).any(|d| self.neighbour(i, d).is_some_and(|j| self.cells[j].flags & ORIGIN != 0)) {
                    n0 += 1;
                    d0 += v;
                }
            }
        }
        let (beta, add) = if ns == 0 || n0 == 0 {
            (1.0, 0.0)
        } else {
            let m = sum / ns as f64;
            let beta = ((ds / ns as f64 + m) / (d0 / n0 as f64 + m).max(1e-12)).clamp(0.0, 1.0) as f32;
            let beta = 1.0 - (1.0 - beta) * (1.0 - self.k.keep_edge);
            (beta, ((1.0 - f64::from(beta)) * m) as f32)
        };
        if (beta - self.beta).abs() > 1e-3 || (add - self.add).abs() > 1e-3 {
            if let Some(t) = self.touched_box {
                self.mark_changed(t);
            }
        }
        self.beta = beta;
        self.add = add;
    }

    /// The carbon density shown at cell `i`, balanced.
    fn shade(&self, i: usize) -> f32 {
        let c = &self.cells[i];
        let v = c.src_c + c.sus + c.dep;
        if c.flags & ORIGIN != 0 {
            v + self.add
        } else {
            v * self.beta
        }
    }

    /// The carbon density at splotch pixel (`x`, `y`), interpolated between cells.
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
            if self.cells[i].flags & TOUCHED == 0 {
                return 0.0;
            }
            self.shade(i)
        };
        let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * tx;
        let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * tx;
        top + (bottom - top) * ty
    }

    /// Add where this stroke's water went to the splotch's paper memory `px` (`w` × `h`, 0..255,
    /// row by row): each pixel keeps the wettest it has been.
    pub fn record_wetted(&self, px: &mut [u8], w: u32, h: u32) {
        let b = i64::from(self.b);
        for &i in &self.touched {
            let r = self.cells[i].reached;
            if r <= 0.0 {
                continue;
            }
            let v = (r * 255.0).round().clamp(1.0, 255.0) as u8;
            let (cx, cy) = (i as i64 % self.w, i as i64 / self.w);
            let (x0, y0) = ((self.x0 + cx) * b, (self.y0 + cy) * b);
            for y in y0.max(0)..(y0 + b).min(i64::from(h)) {
                for x in x0.max(0)..(x0 + b).min(i64::from(w)) {
                    let o = (y as usize) * (w as usize) + x as usize;
                    px[o] = px[o].max(v);
                }
            }
        }
    }

    /// What the ink at splotch pixel (`x`, `y`) lets through per channel at `opacity`: the colour
    /// intensity is proportional to the carbon density (§6), reaching the ink's colour at `FULL`.
    /// A transparent ink multiplies what is under it, so ink over ink darkens (glazing). None where
    /// there is no ink.
    pub fn transmittance(&self, x: u32, y: u32, opacity: f64) -> Option<[f64; 3]> {
        let carbon = f64::from(self.pigment_at(x, y));
        if carbon <= 1e-5 || opacity <= 0.0 {
            return None;
        }
        let t = (carbon / FULL).min(1.0) * opacity;
        Some(self.p.color.map(|c| 1.0 - t * (1.0 - c.clamp(0.0, 1.0))))
    }

    /// The splotch pixels the grid covers (x0, y0, x1, y1), if any.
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
        InkParams { stock: PaperStock::Soft, seed: 0, load: 0.6, density: 1.0, absorbency: 0.5, spread: 0.5, feathering: 0.5, fixing: 0.5, granulation: 0.0, drying: 0.2, dark_edge: 0.0, color: [0.0, 0.0, 0.0] }
    }

    /// A 40-pixel disc of ink on a 200-pixel splotch at 1 px a point, settled.
    fn disc(p: InkParams) -> InkSim {
        let mut sim = InkSim::new(p, 200, 200, Affine::IDENTITY, 1.0, Vec::new());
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

    /// The carbon at radius `r` from (100, 100), at angle `a` degrees.
    fn at(sim: &InkSim, r: f64, a: f64) -> f32 {
        let a = a.to_radians();
        sim.pigment_at((100.0 + r * a.cos()).round() as u32, (100.0 + r * a.sin()).round() as u32)
    }

    /// The mean carbon on the circle of radius `r` about (100, 100).
    fn ring(sim: &InkSim, r: f64) -> f32 {
        (0..72).map(|a| at(sim, r, f64::from(a * 5))).sum::<f32>() / 72.0
    }

    /// How far the ink reached at angle `a` degrees.
    fn reach_at(sim: &InkSim, a: f64) -> f32 {
        (20..99).find(|r| at(sim, f64::from(*r), a) < 0.005).unwrap_or(99) as f32
    }

    #[test]
    fn a_round_dab_wicks_further_along_the_press() {
        let sim = disc(InkParams { feathering: 0.0, ..params() });
        let width = reach_at(&sim,0.) + reach_at(&sim,180.);
        let height = reach_at(&sim,90.) + reach_at(&sim,270.);
        assert!(height > width, "wet disc diameter {width} x {height}");
    }

    #[test]
    fn ink_spreads_past_where_it_was_laid_and_dries() {
        let sim = disc(params());
        assert!(sim.is_dry());
        let inside = sim.pigment_at(100, 100);
        assert!(inside > 0.3, "ink in the middle: {inside}");
        assert!(ring(&sim, 23.0) > 0.01, "ink ran past the stroke: {}", ring(&sim, 23.0));
        let far = sim.pigment_at(100, 190);
        assert!(far < 0.01, "but not far: {far}");
    }

    #[test]
    fn the_ink_gets_lighter_as_it_runs_out() {
        // The fibres take carbon from the ink as it passes, so the ink fades along its path.
        let sim = disc(params());
        let (near, far) = (ring(&sim, 22.0), ring(&sim, 25.0));
        assert!(near > far, "lighter further out: {near} vs {far}");
    }

    #[test]
    fn more_ink_spreads_further() {
        let reach = |s: &InkSim| (0..72).map(|a| reach_at(s, f64::from(a * 5))).sum::<f32>() / 72.0;
        let (little, lot) = (disc(InkParams { load: 0.35, ..params() }), disc(InkParams { load: 0.9, ..params() }));
        assert!(reach(&lot) > reach(&little) + 2.0, "{} vs {}", reach(&lot), reach(&little));
    }

    #[test]
    fn the_edge_is_ragged_with_feathering() {
        // Random fibre densities (eq. 1) make the front run further along some edges than others.
        let rough = |s: &InkSim| {
            let r: Vec<f32> = (0..72).map(|a| reach_at(s, f64::from(a * 5))).collect();
            r.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / r.len() as f32
        };
        let (even, ragged) = (disc(InkParams { feathering: 0.0, ..params() }), disc(InkParams { feathering: 1.0, ..params() }));
        assert!(rough(&ragged) > rough(&even), "{} vs {}", rough(&ragged), rough(&even));
    }

    #[test]
    fn ink_wicks_along_paper_water_has_been_through() {
        // A strip of paper wetted before, from x 0 to 200 at y 95..105; ink laid at its middle.
        let mut px = vec![0u8; 200 * 200];
        for y in 95..105 {
            for x in 0..200 {
                px[y * 200 + x] = 255;
            }
        }
        let memory = Wetted { pixels: Arc::new(px), w: 200, h: 200, to_px: Affine::IDENTITY };
        let lay = |wetted: Vec<Wetted>| {
            let mut sim = InkSim::new(params(), 200, 200, Affine::IDENTITY, 1.0, wetted);
            sim.reach(90, 90, 110, 110);
            for y in 92..108u32 {
                for x in 92..108u32 {
                    if (f64::from(x) - 100.0).hypot(f64::from(y) - 100.0) <= 8.0 {
                        sim.deposit(x, y, 1.0, 1.0);
                    }
                }
            }
            sim.settle(20_000);
            sim
        };
        let along = |s: &InkSim| (12..40).map(|d| s.pigment_at(100 + d, 100) + s.pigment_at(100 - d, 100)).sum::<f32>();
        let across = |s: &InkSim| (12..40).map(|d| s.pigment_at(100, 100 + d) + s.pigment_at(100, 100 - d)).sum::<f32>();
        let wicked = lay(vec![memory]);
        let plain = lay(Vec::new());
        assert!(along(&wicked) > 1.5 * along(&plain).max(0.01), "the ink runs along the wetted strip: {} vs {}", along(&wicked), along(&plain));
        assert!(along(&wicked) > 1.5 * across(&wicked).max(0.01), "more than across it: {} vs {}", along(&wicked), across(&wicked));
        // And the paper remembers where this water went.
        let mut mem = vec![0u8; 200 * 200];
        wicked.record_wetted(&mut mem, 200, 200);
        assert!(mem[100 * 200 + 100] > 200 && mem[100 * 200 + 110] > 0 && mem[160 * 200 + 160] == 0, "{} {} {}", mem[100 * 200 + 100], mem[100 * 200 + 110], mem[160 * 200 + 160]);
    }

    #[test]
    fn no_spread_keeps_the_ink_where_it_was_laid() {
        let sim = disc(InkParams { spread: 0.0, ..params() });
        assert!(sim.is_dry());
        let beyond = sim.pigment_at(124, 100);
        assert!(beyond < 0.01, "no spread: {beyond}");
        assert!(sim.pigment_at(100, 100) > 0.3);
    }

    #[test]
    fn the_dark_edge_at_the_source_is_balanced_unless_kept() {
        // Just outside the source the fibres absorb the most carbon: a dark edge, which eqs. 15–16
        // balance; with the Dark edge setting at 100% it stays.
        let edge = |s: &InkSim| ring(s, 21.0) / s.pigment_at(100, 100).max(1e-6);
        let kept = disc(InkParams { dark_edge: 1.0, ..params() });
        let balanced = disc(InkParams { dark_edge: 0.0, ..params() });
        assert!(edge(&kept) > edge(&balanced) * 1.1, "{} vs {}", edge(&kept), edge(&balanced));
        assert!(edge(&balanced) < 1.3, "balanced: {}", edge(&balanced));
    }

    #[test]
    fn the_colour_is_the_inks_at_full_density_over_white() {
        let mut sim = InkSim::new(InkParams { color: [0.2, 0.5, 0.1], ..params() }, 10, 10, Affine::IDENTITY, 1.0, Vec::new());
        sim.reach(0, 0, 10, 10);
        let i = ((5 - sim.y0) * sim.w + (5 - sim.x0)) as usize;
        sim.cells[i].dep = FULL as f32;
        sim.cells[i].flags |= ORIGIN | TOUCHED;
        sim.touched.push(i);
        let over_white = sim.transmittance(5, 5, 1.0).unwrap();
        assert!((over_white[0] - 0.2).abs() < 0.02 && (over_white[1] - 0.5).abs() < 0.02 && (over_white[2] - 0.1).abs() < 0.02, "{over_white:?}");
    }
}

// GLOSSARY
// - `InkParams`: the ink's settings (load, density, absorbency p0, spread K0·S0, feathering Stddev, fixing absorption rate, granulation, drying evaporation, dark edge kept, colour).
// - `STEPS_PER_MS`: simulation steps a millisecond. `FIBRE_POINTS`: the fibre length scale, 1 pt. `MAX_CELLS`: the grid's most cells. `MARGIN`: cells held past the ink.
// - `CAP`: the ink a full cell holds. `WATER`: the ink a fully covered cell gets at 100% load. `WICK`: how much more freely wetted paper's capillaries carry ink. `CG_ITERS`, `CG_TOL`: the pressure solve's limits. `FULL`: the carbon density showing the full colour.
// - `DIRS`: the 4 neighbours. `ORIGIN`, `SRC`, `FULLED`, `NET`, `TOUCHED`: cell flags. `NONE`: no index.
// - `Paper`: a cell's east and south edge fibre densities, its own density, grain and memory. `Cell`: a cell's paper, source ink and carbon, held ink and suspended carbon, deposit, pressure, wettest this stroke, flags.
// - `Wetted`: a splotch's paper memory read back (pixels, size, document → pixel map). `record_wetted`: add where this stroke's water went to it.
// - `reach`, `advance`, `settle` are timed as ink.reach, ink.advance, ink.settle (etc_ink::profile).
// - `InkSim`: a stroke's wet ink: its paper sheet (resolved for the seed), the cells, the network and touched lists, the balance, steps owed, changed cells, scratch.
// - `Constants`, `Constants::of`: the model's constants from the settings. `hash01`: hashed noise for the fibre densities. `take_in`: grow a box to take in a cell. `Source`: a source region found in a step, with its reservoir and outflow.
// - `InkSim::new`: wet ink for a splotch. `edge_density`: an edge's fibre density (eq. 1). `paper_at`: the paper at a cell, fixed to the document. `ensure`, `hold`, `reach`: hold the cells round some pixels.
// - `deposit`: a dab adds a cell to the source region. `list`: list a cell in the network and as touched. `mark_changed`, `take_changed`: cells changed for the canvas. `is_dry`, `advance`, `settle`: time passing, and running until the diffusion stops.
// - `neighbour`: a cell's neighbour. `conductance`: an edge's c = K·S/L (eq. 10). `next_stamp`: a fresh visit stamp. `retire`: a spent reservoir stops being a source.
// - `step`: one step of the algorithm (§5.3): sources, front, pressures, fluxes with evaporation, absorption, filling, reservoirs. `solve`: the pressures of the full cells (eq. 14) by conjugate gradients.
// - `grow_to_front`: hold more cells as the network nears the edge. `dry`: the water evaporates and its carbon deposits. `balance`: the dark edge balance (eqs. 15, 16).
// - `shade`: the balanced carbon at a cell. `pigment_at`: carbon at a pixel. `transmittance`: what the ink lets through (proportional to carbon; it multiplies what is under it). `bounds`: the pixels the grid covers.
