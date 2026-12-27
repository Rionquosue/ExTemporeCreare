//! The wet cells of a sheet and how their water moves. A cell is one backing pixel; cells lie in
//! tiles of 8 x 8, made when ink first comes near. A copy of the sheet shares its tiles and only the
//! ones that change are copied.
//!
//! One tick ([`Water::tick`]) works tile by tile, side by side on several threads ([`crew`]). What a
//! cell sends depends only on the sheet before the tick, so each tile takes its neighbours' rims as
//! they were ([`Rim`]). What a cell receives is added in the order the senders became wet, so the
//! result is the same to the bit for any number of threads.
use crate::{Paper, Settings};
use rayon::prelude::*;
use std::sync::{Arc, OnceLock};

mod hybrid;
pub use hybrid::set_hybrid_ink;

/// Side of a tile and its cells.
const SIDE: usize = 8;
const CELLS: usize = SIDE * SIDE;
/// A tile's first and last column and row, a bit per cell.
const LEFT: u64 = 0x0101_0101_0101_0101;
const RIGHT: u64 = LEFT << 7;
const TOP: u64 = 0xFF;
const BOTTOM: u64 = TOP << 56;
/// The four neighbours: left, right, up, down. The side a neighbour sees this tile from is `d ^ 1`.
const EDGES: [u64; 4] = [LEFT, RIGHT, TOP, BOTTOM];
/// Fewer wet tiles than this move on the calling thread.
const FEW: usize = 24;
/// A cell with less water sends none, and with less than the second it is dry.
const SENDS: f32 = 0.001;
const DRY: f32 = 1e-6;
/// No tile.
const NONE: u32 = u32::MAX;

/// What the paper does in each cell of a tile, fixed once the tile is made.
struct Fibres {
    grain: [f32; CELLS],
    tooth: [f32; CELLS],
    bed: [[f32; CELLS]; 3],
    /// The part of a cell's momentum a tick leaves, and of its pigment the fibres take (shallow water).
    drag: [f32; CELLS],
    fix: [f32; CELLS],
    /// How much of the pigment not yet showing develops in a tick, once wet through and without a film.
    slow: [f32; CELLS],
    /// How much freer ink runs into a cell along the fibres, by axis, when it keeps to them.
    runs: Option<Box<[[f32; CELLS]; 2]>>,
    /// The cells that lie on the sheet.
    inside: u64,
}

/// A tile's ink.
#[derive(Clone)]
struct Tile {
    /// Water, mobile and fixed pigment, and momentum.
    w: [f32; CELLS],
    c: [f32; CELLS],
    bound: [f32; CELLS],
    flow: [[f32; CELLS]; 2],
    /// The pigment that shows.
    developed: [f32; CELLS],
    /// Fraction of local wetting time accumulated since the cell became wet. Pressure primes it at
    /// contact. It resets only after the cell dries.
    hydration: [f32; CELLS],
    coverage: [f32; CELLS],
    stroke: [u32; CELLS],
    /// When each wet cell became wet: the order they add up in.
    order: [u64; CELLS],
    /// Cells that are wet, wet but kept still ([`Water::still`]), and ever reached.
    wet: u64,
    still: u64,
    reached: u64,
    /// What cells kept still have been sent meanwhile: water, pigment, momentum.
    owed: Option<Box<[[f32; 4]; CELLS]>>,
}
impl Tile {
    fn new() -> Self {
        Self {
            w: [0.; CELLS],
            c: [0.; CELLS],
            bound: [0.; CELLS],
            flow: [[0.; CELLS]; 2],
            developed: [0.; CELLS],
            hydration: [0.; CELLS],
            coverage: [0.; CELLS],
            stroke: [0; CELLS],
            order: [0; CELLS],
            wet: 0,
            still: 0,
            reached: 0,
            owed: None,
        }
    }
    /// The cells that move.
    fn moving(&self) -> u64 {
        self.wet & !self.still
    }
}

/// A cell as a neighbour sees it.
#[derive(Clone, Copy, Default)]
struct Pool {
    w: f32,
    c: f32,
    bound: f32,
    flow: [f32; 2],
}
/// A tile's four edges before the tick, in the order of [`EDGES`]: the cells, when they became wet
/// and which of them move.
#[derive(Clone, Copy, Default)]
struct Rim {
    pools: [[Pool; SIDE]; 4],
    order: [[u64; SIDE]; 4],
    moving: [u8; 4],
}
/// The cell at place `k` along edge `d`.
fn on_edge(d: usize, k: usize) -> usize {
    match d {
        0 => k * SIDE,
        1 => k * SIDE + SIDE - 1,
        2 => k,
        _ => CELLS - SIDE + k,
    }
}
impl Tile {
    fn pool(&self, i: usize) -> Pool {
        Pool { w: self.w[i], c: self.c[i], bound: self.bound[i], flow: [self.flow[0][i], self.flow[1][i]] }
    }
    fn rim(&self, rim: &mut Rim) {
        let moving = self.moving();
        for d in 0..4 {
            rim.moving[d] = 0;
            for k in 0..SIDE {
                let i = on_edge(d, k);
                rim.pools[d][k] = self.pool(i);
                rim.order[d][k] = self.order[i];
                rim.moving[d] |= ((moving >> i & 1) as u8) << k;
            }
        }
    }
}

/// The settings a tick reads, as it computes with them.
struct Laws {
    diffusion: f32,
    storage: f32,
    runs: bool,
    wick: f32,
    entrainment: f32,
    mixing: f32,
    pinning: Option<f32>,
    drying: f32,
    drag: f32,
    fixing: f32,
    pooling: f32,
    wetting: f32,
    instant: bool,
    strands: bool,
}
impl Laws {
    fn new(s: &Settings) -> Self {
        Self {
            diffusion: s.diffusion as f32,
            storage: s.storage as f32,
            runs: s.runs > 0.,
            wick: s.wick as f32,
            entrainment: s.entrainment.clamp(0., 1.) as f32,
            mixing: 0.0525 * s.mixing.clamp(0., 1.) as f32,
            pinning: (s.pinning > 0.).then(|| s.pinning.min(1.) as f32),
            drying: s.drying as f32,
            drag: -15.0f32 / s.decay_ms as f32,
            fixing: s.fixing as f32,
            pooling: s.pooling as f32,
            wetting: s.wetting as f32,
            instant: s.wetting == 0.,
            strands: s.strands,
        }
    }
    fn hold(&self, grain: f32, bed: f32) -> f32 {
        -0.0072 * (0.55 + grain) * bed * self.fixing
    }
    fn tau(&self, grain: f32) -> f32 {
        self.wetting * (0.7 + 0.6 * grain)
    }
}

/// A sending cell: its pool, bed, speed and the share of its water that moves with it.
struct Sender {
    pool: Pool,
    bed: [f32; 3],
    speed: f32,
    fraction: f32,
}
impl Sender {
    fn new(pool: Pool, f: &Fibres, i: usize) -> Self {
        let speed = pool.flow[0].abs() + pool.flow[1].abs();
        Self { pool, bed: [f.bed[0][i], f.bed[1][i], f.bed[2][i]], speed, fraction: (speed / pool.w).min(0.55) }
    }
    /// What the cell sends its neighbour `d`, cell `l` of `f` holding `b`: water, pigment and
    /// momentum; `None` when nothing crosses.
    // The outgoing budget is at most 4*(0.17+0.072)+0.03 at full diffusion. Extra headroom is kept
    // for directed flux only where needed.
    #[inline]
    fn sends(&self, d: usize, b: &Pool, f: &Fibres, l: usize, s: &Laws) -> Option<[f32; 4]> {
        let a = &self.pool;
        let axis = d / 2;
        let push = a.flow[axis] * if d % 2 == 0 { -1. } else { 1. };
        // The pore reservoir holds water against lateral flow. A moving
        // surface film can still carry its suspended load over a dry edge.
        let capacity = s.storage * self.bed[2];
        let diff = (a.w - b.w.max(capacity)).max(0.);
        if diff == 0. && push <= 0. {
            return None;
        }
        let grain = f.grain[l];
        let mut open = 0.09 * (grain * 0.75 + 0.55) * (self.bed[axis] + f.bed[axis][l]) * 0.5 * f.bed[2][l] * s.diffusion;
        if b.w < 0.06 {
            open *= (s.wick * (0.015 + 0.14 * ((grain - 0.57) * 5.).clamp(0., 1.))).min(1.);
        }
        if let Some(runs) = &f.runs {
            open *= runs[axis][l];
        }
        let adv = if push > 0. { self.fraction * push / self.speed } else { 0. };
        let seep = open.min(0.17 - self.fraction * 0.25) * diff;
        let dv = seep + adv * a.w;
        let mut dc = (seep * s.entrainment + adv * a.w) * a.c / a.w;
        if diff > 0. && b.w > 0.02 {
            dc += s.mixing * b.w * (a.c / a.w - b.c / b.w).max(0.);
        }
        // A continuous pigment film exchanges suspended colour freely.
        // Across its contact line, fibres strain pigment from the water.
        // Retain the rejected mass in the donor. The two fluxes still
        // use equal and opposite increments on both sides of the face.
        if let Some(pinning) = s.pinning {
            let film = ((b.bound + b.c) * 2.5 * f.bed[2][l]).clamp(0., 1.);
            dc *= 1. - pinning * (1. - film * film * (3. - 2. * film));
        }
        let share = dv / a.w;
        Some([dv, dc, a.flow[0] * share, a.flow[1] * share])
    }
}

/// A tile on its way through a tick, and what came of it.
struct Job {
    place: u32,
    tile: Arc<Tile>,
    /// Cells that became wet: when the first cell to send them water did, the way it came, the cell.
    born: Vec<(u64, u8, u8)>,
    /// Cells that moved, and whose ink looks different.
    moved: u64,
    changed: u64,
    evaporated: f64,
}

/// A transfer leaving each boundary cell in each outward direction, shared by both tiles.
type Edges = [[Option<[f32; 4]>; SIDE]; 4];

/// What every tile of a tick reads.
struct Around<'a> {
    exchanges: &'a [Edges],
    s: Laws,
    cols: usize,
    fibres: &'a [Option<Arc<Fibres>>],
    rims: &'a [Rim],
    slots: &'a [u32],
}
impl<'a> Around<'a> {
    /// Direction d crosses from this rim into the opposite edge of its neighbour.
    fn transfers(&self, place: usize, slot: usize, edges: &mut Edges) {
        *edges = [[None; SIDE]; 4];
        self.each_edge(place, slot, |d, k, sender, receiver, dst, to| {
            edges[d][k] = sender.sends(d, receiver, dst, to, &self.s);
        });
    }

    fn each_edge(&self, place: usize, slot: usize, mut visit: impl FnMut(usize, usize, Sender, &Pool, &Fibres, usize)) {
        let Some(f) = self.fibres[place].as_deref() else { return };
        let rim = &self.rims[slot];
        for d in 0..4 {
            let Some((other, dst)) = self.beside(place, d) else { continue };
            for k in bits(u64::from(rim.moving[d])) {
                let pool = rim.pools[d][k];
                let to = on_edge(d ^ 1, k);
                if pool.w < SENDS || dst.inside >> to & 1 == 0 {
                    continue;
                }
                visit(d, k, Sender::new(pool, f, on_edge(d, k)), &other.pools[d ^ 1][k], dst, to);
            }
        }
    }

    /// The rim and fibres of neighbour `d` of the tile at `place`, when it takes part in the tick.
    fn beside(&self, place: usize, d: usize) -> Option<(&'a Rim, &'a Fibres)> {
        let n = beside(place, d, self.cols, self.slots.len())?;
        Some((self.rims.get(self.slots[n] as usize)?, self.fibres[n].as_deref()?))
    }
}
/// The place of neighbour `d` of the tile at `place`, on a sheet `cols` tiles wide and `all` in all.
fn beside(place: usize, d: usize, cols: usize, all: usize) -> Option<usize> {
    match d {
        0 => (place % cols > 0).then(|| place - 1),
        1 => (place % cols + 1 < cols).then_some(place + 1),
        2 => place.checked_sub(cols),
        _ => Some(place + cols).filter(|n| *n < all),
    }
}
/// The set bits of `mask`.
fn bits(mut mask: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let i = mask.trailing_zeros() as usize;
        mask &= mask.wrapping_sub(1);
        (i < CELLS).then_some(i)
    })
}

impl Job {
    /// Move the tile on by one tick.
    fn run(&mut self, x: &Around) {
        let place = self.place as usize;
        let Some(f) = x.fibres[place].as_deref() else { return };
        let moving = self.tile.moving();
        // What the tile's own cells send, by way; `sent` tells which do, `inner` what stays in the tile.
        let mut out = [[[0f32; 4]; CELLS]; 4];
        let mut sent = [0u64; 4];
        let near: [_; 4] = std::array::from_fn(|d| x.beside(place, d));
        let old = &*self.tile;
        let edges = &x.exchanges[x.slots[place] as usize];
        for i in bits(moving) {
            if old.w[i] < SENDS {
                continue;
            }
            let a = Sender::new(old.pool(i), f, i);
            for (d, out) in out.iter_mut().enumerate() {
                let sends = if EDGES[d] >> i & 1 == 0 {
                    let l = step(i, d);
                    if f.inside >> l & 1 == 0 {
                        continue;
                    }
                    a.sends(d, &old.pool(l), f, l, &x.s)
                } else {
                    let (k, _) = across(i, d);
                    edges[d][k]
                };
                if let Some(sends) = sends {
                    out[i] = sends;
                    sent[d] |= 1 << i;
                }
            }
        }
        // What comes in over the edges, by the way it comes.
        let mut over = [[[0f32; 4]; SIDE]; 4];
        let mut came = [0u64; 4];
        for d in 0..4 {
            // From neighbour `d ^ 1`, going way `d`.
            let Some(n) = beside(place, d ^ 1, x.cols, x.slots.len()) else { continue };
            let Some(edges) = x.exchanges.get(x.slots[n] as usize) else { continue };
            for k in 0..SIDE {
                if let Some(sends) = edges[d][k] {
                    over[d][k] = sends;
                    came[d] |= 1 << on_edge(d ^ 1, k);
                }
            }
        }
        // Cells reached from within the tile, by the way it goes.
        let within = [(sent[0] & !LEFT) >> 1, (sent[1] & !RIGHT) << 1, sent[2] >> 8, sent[3] << 8];
        let taken = (0..4).fold(0, |a, d| a | within[d] | came[d]);
        if moving | taken == 0 {
            return;
        }
        let tile = Arc::make_mut(&mut self.tile);
        let mut gifts = [(0u64, 0u8, [0f32; 4]); 4];
        for i in bits(moving | taken) {
            let bit = 1u64 << i;
            // Everything sent to the cell, by when its sender became wet.
            let mut turn = 0;
            let mut n = 0;
            for d in 0..4 {
                let (order, gift) = if within[d] & bit != 0 {
                    let from = step(i, d ^ 1);
                    (tile.order[from], out[d][from])
                } else if came[d] & bit != 0 {
                    let k = across(i, d ^ 1).0;
                    (near[d ^ 1].map_or(0, |(rim, _)| rim.order[d][k]), over[d][k])
                } else {
                    continue;
                };
                turn += usize::from(order < tile.order[i]);
                let mut at = n;
                while at > 0 && gifts[at - 1].0 > order {
                    gifts[at] = gifts[at - 1];
                    at -= 1;
                }
                gifts[at] = (order, d as u8, gift);
                n += 1;
            }
            let gifts = &gifts[..n];
            let (is_wet, is_still) = (tile.wet & bit != 0, tile.still & bit != 0);
            let mut sum = tile.owed.as_ref().map_or([0f32; 4], |o| o[i]);
            // A cell gives in its own turn.
            let turn = if is_wet && !is_still { turn } else { 0 };
            for g in &gifts[..turn] {
                (0..4).for_each(|k| sum[k] += g.2[k]);
            }
            // Unsent entries are positive zero. Keep the direction order of the subtractions.
            for d in 0..4 {
                (0..4).for_each(|k| sum[k] -= out[d][i][k]);
            }
            for g in &gifts[turn..] {
                (0..4).for_each(|k| sum[k] += g.2[k]);
            }
            if is_still {
                tile.owed.get_or_insert_with(|| Box::new([[0.; 4]; CELLS]))[i] = sum;
                continue;
            }
            if let Some(o) = &mut tile.owed {
                o[i] = [0.; 4];
            }
            self.moved |= bit;
            if !is_wet {
                self.born.extend(gifts.first().map(|g| (g.0, g.1, i as u8)));
            }
            let before = tile.developed[i];
            let (wet, evaporated) = settle(tile, i, sum, f, &x.s);
            self.evaporated += evaporated;
            if tile.developed[i] != before {
                self.changed |= bit;
            }
            if wet { tile.wet |= bit } else { tile.wet &= !bit }
        }
        tile.reached |= self.moved;
        self.born.retain(|b| tile.wet >> b.2 & 1 != 0);
        if tile.owed.is_some() && tile.still == 0 {
            tile.owed = None;
        }
    }
}
/// Cell `i`'s neighbour `d` within the tile.
fn step(i: usize, d: usize) -> usize {
    match d {
        0 => i - 1,
        1 => i + 1,
        2 => i - SIDE,
        _ => i + SIDE,
    }
}
/// Cell `i` on edge `d`: its place along the edge, and its neighbour in the tile beside.
fn across(i: usize, d: usize) -> (usize, usize) {
    let k = if d < 2 { i / SIDE } else { i % SIDE };
    (k, on_edge(d ^ 1, k))
}

/// Give cell `i` the `sum` of what reached and left it, and let it dry, fix and develop for a tick →
/// whether it is still wet, and the water it lost to the air.
fn settle(a: &mut Tile, i: usize, sum: [f32; 4], f: &Fibres, s: &Laws) -> (bool, f64) {
    let (grain, bed) = (f.grain[i], f.bed[2][i]);
    let mut w = a.w[i] + sum[0];
    let mut c = a.c[i] + sum[1];
    debug_assert!(w >= -1e-5 && c >= -1e-5);
    let lost = w.min(15. * (0.000033 + 0.00025 * w) * s.drying);
    let drag = f.drag[i] * (1. - lost / w.max(1e-9));
    for d in 0..2 {
        a.flow[d][i] = (a.flow[d][i] + sum[2 + d]) * drag;
    }
    w -= lost;
    let mut evaporated = lost as f64;
    let fix = if w < 0.004 {
        c
    } else if s.pooling == 0. {
        c * f.fix[i]
    } else {
        c * (1. - (s.hold(grain, bed) * (1. + s.pooling * w.min(2.).powi(2))).exp())
    };
    c -= fix;
    a.bound[i] += fix;
    let mass = a.bound[i] + c;
    if w <= DRY || s.instant {
        a.developed[i] = mass;
    } else {
        // Prewetting precedes rapid film development. As the visible
        // fraction grows, only slow absorption remains. This affects
        // optical depth, never the water or pigment transport budget.
        let tau = s.tau(grain);
        let shown = a.developed[i];
        if s.strands {
            a.hydration[i] = (a.hydration[i] + 15. / tau).min(1.);
        }
        if shown != mass {
            let share = if s.strands {
                let film = ((w - 0.24) / 0.5).clamp(0., 1.);
                let open = ((a.hydration[i] - 0.31) / 0.015).clamp(0., 1.);
                if film == 0. && open == 1. {
                    f.slow[i]
                } else {
                    let fresh = (1. - shown / mass.max(1e-6)).clamp(0., 1.);
                    let rate = 0.34 * (0.15 + 0.85 * open) + 38.5 * film * fresh.powi(4) * open;
                    1. - (-15. * rate / tau).exp()
                }
            } else {
                f.slow[i]
            };
            a.developed[i] += (mass - shown) * share;
        }
    }
    let wet = w > DRY;
    if !wet {
        evaporated += w as f64;
        w = 0.;
        a.bound[i] = mass;
        c = 0.;
        a.hydration[i] = 0.;
        a.flow[0][i] = 0.;
        a.flow[1][i] = 0.;
    }
    a.w[i] = w;
    a.c[i] = c;
    (wet, evaporated)
}

/// The threads ticks run on: one core stays free for the app's own thread. `None` on a machine
/// without cores to spare.
fn crew() -> Option<&'static rayon::ThreadPool> {
    static CREW: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    CREW.get_or_init(|| {
        let n = std::env::var("ETC_INK_THREADS").ok().and_then(|v| v.parse().ok());
        let n = n.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get() - 1).min(6));
        (n > 1).then(|| rayon::ThreadPoolBuilder::new().num_threads(n).thread_name(|i| format!("ink-{i}")).build().ok()).flatten()
    })
    .as_ref()
}
/// Run `work` over `items`, side by side when there are enough of them.
pub fn share<T: Send>(items: &mut [T], few: usize, work: impl Fn(&mut T) + Sync) {
    match crew().filter(|_| items.len() >= few) {
        Some(crew) => crew.install(|| items.par_iter_mut().with_min_len(few.div_ceil(6)).for_each(&work)),
        None => items.iter_mut().for_each(work),
    }
}

/// Room a tick works in, kept for the next; a copy of the sheet starts with none.
#[derive(Default)]
struct Room {
    exchanges: Vec<Edges>,
    rims: Vec<Rim>,
    /// Each place's rim, or [`NONE`].
    slots: Vec<u32>,
    born: Vec<(u64, u8, u32, u8)>,
}
impl Clone for Room {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// A box of cells: x0, y0, x1, y1.
pub type Area = [usize; 4];
/// The box round both.
pub fn join(a: Option<Area>, b: Option<Area>) -> Option<Area> {
    match (a, b) {
        (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
        (a, b) => a.or(b),
    }
}

/// The sheet's cells.
#[derive(Clone)]
pub(crate) struct Water {
    width: usize,
    height: usize,
    /// Tiles across.
    cols: usize,
    /// The tile at each place, row by row, and its fibres; `None` where no ink came near.
    tiles: Vec<Option<Arc<Tile>>>,
    fibres: Vec<Option<Arc<Fibres>>>,
    /// The places of the tiles with cells that move.
    busy: Vec<u32>,
    /// The turn the next cell to become wet gets.
    next: u64,
    /// Every cell reached, and the cells that look different since [`Water::take_changed`].
    pub(crate) bounds: Option<Area>,
    changed: Option<Area>,
    pub(crate) evaporated: f64,
    room: Room,
}
impl Water {
    pub(crate) fn new(width: usize, height: usize) -> Self {
        let cols = width.div_ceil(SIDE);
        let all = cols * height.div_ceil(SIDE);
        Self {
            width,
            height,
            cols,
            tiles: vec![None; all],
            fibres: vec![None; all],
            busy: vec![],
            next: 0,
            bounds: None,
            changed: None,
            evaporated: 0.,
            room: Room::default(),
        }
    }
    fn spot(&self, x: usize, y: usize) -> (usize, usize) {
        (y / SIDE * self.cols + x / SIDE, y % SIDE * SIDE + x % SIDE)
    }
    /// The cells of `mask` in the tile at `place`, as a box on the sheet.
    fn area(&self, place: usize, mask: u64) -> Option<Area> {
        if mask == 0 {
            return None;
        }
        let across = mask.to_le_bytes().into_iter().fold(0, |a, b| a | b);
        let (x, y) = (place % self.cols * SIDE, place / self.cols * SIDE);
        Some([
            x + across.trailing_zeros() as usize,
            y + mask.trailing_zeros() as usize / SIDE,
            x + SIDE - across.leading_zeros() as usize,
            y + SIDE - mask.leading_zeros() as usize / SIDE,
        ])
    }
    /// Read the paper under the tile at `place`, if it hasn't been.
    fn open(&mut self, place: usize, s: &Settings, p: &impl Paper) {
        if self.fibres[place].is_some() {
            return;
        }
        let laws = Laws::new(s);
        let (x0, y0) = (place % self.cols * SIDE, place / self.cols * SIDE);
        let mut f = Fibres {
            grain: [0.; CELLS],
            tooth: [0.; CELLS],
            bed: [[0.; CELLS]; 3],
            drag: [0.; CELLS],
            fix: [0.; CELLS],
            slow: [0.; CELLS],
            runs: laws.runs.then(|| Box::new([[0.; CELLS]; 2])),
            inside: 0,
        };
        for x in x0..(x0 + SIDE).min(self.width) {
            let rows = y0..(y0 + SIDE).min(self.height);
            // The column's relief, three cells past the tile either way.
            let relief: [f32; SIDE + 6] = std::array::from_fn(|k| {
                if k >= rows.len() + 6 {
                    return 0.;
                }
                p.relief(x, (y0 as i64 + k as i64 - 3).rem_euclid(self.height as i64) as usize)
            });
            for y in rows {
                let i = (y - y0) * SIDE + x - x0;
                let grain = relief[y - y0 + 3];
                let bed = p.factors(x, y).map(|v| (v * 160.).round() / 160.);
                let g = grain as f64;
                let mut band = 0.;
                for k in 0..7usize {
                    band += relief[y - y0 + k] as f64 * (4 - k.abs_diff(3)) as f64 / 16.;
                }
                let h = (g + s.fibre * (0.5 + 1.45 * (band - 0.5) - g)).clamp(0., 1.);
                f.tooth[i] = ((1. + s.gain * (h - 0.5)).clamp(0.38, 1.8) * (1. - s.pores * ((0.26 - h) * 12.).clamp(0., 1.))) as f32;
                f.grain[i] = grain;
                (0..3).for_each(|k| f.bed[k][i] = bed[k]);
                f.drag[i] = (laws.drag * bed[2]).exp();
                f.fix[i] = 1. - laws.hold(grain, bed[2]).exp();
                // Wet through, without a film; without strands ink always develops at the full rate.
                let rate = if laws.strands { 0.34 * (0.15 + 0.85 * 1f32) } else { 1. };
                f.slow[i] = 1. - (-15. * rate / laws.tau(grain)).exp();
                if let Some(runs) = &mut f.runs {
                    for axis in 0..2 {
                        runs[axis][i] = (s.runs as f32 * (14. * (bed[2] - 1.) + 4. * (bed[axis] - 1.))).exp();
                    }
                }
                f.inside |= 1 << i;
            }
        }
        self.fibres[place] = Some(Arc::new(f));
        self.tiles[place] = Some(Arc::new(Tile::new()));
    }
    /// How much of `stroke`'s ink the cell at (x, y) has had.
    pub(crate) fn coverage(&self, x: usize, y: usize, stroke: u32) -> Option<f32> {
        let (place, i) = self.spot(x, y);
        self.tiles[place].as_ref().filter(|t| t.stroke[i] == stroke).map(|t| t.coverage[i])
    }
    /// The cell at (x, y), whose tile is made if need be.
    pub(crate) fn cell(&mut self, x: usize, y: usize, s: &Settings, p: &impl Paper) -> Cell {
        let (place, i) = self.spot(x, y);
        self.open(place, s, p);
        let (Some(t), Some(f)) = (&self.tiles[place], &self.fibres[place]) else { return Cell::default() };
        Cell {
            w: t.w[i],
            c: t.c[i],
            bound: t.bound[i],
            flow: [t.flow[0][i], t.flow[1][i]],
            developed: t.developed[i],
            hydration: t.hydration[i],
            coverage: t.coverage[i],
            stroke: t.stroke[i],
            wet: t.wet >> i & 1 != 0,
            grain: f.grain[i],
        }
    }
    /// Note what `stroke` has laid at (x, y) without wetting the cell.
    pub(crate) fn mark(&mut self, x: usize, y: usize, cell: &Cell) {
        let (place, i) = self.spot(x, y);
        let Some(tile) = &mut self.tiles[place] else { return };
        if tile.stroke[i] != cell.stroke || tile.coverage[i] != cell.coverage {
            let tile = Arc::make_mut(tile);
            (tile.stroke[i], tile.coverage[i]) = (cell.stroke, cell.coverage);
        }
    }
    /// Put `cell` back at (x, y) with ink laid in it: it is wet now.
    pub(crate) fn wet(&mut self, x: usize, y: usize, cell: &Cell) {
        let (place, i) = self.spot(x, y);
        let Some(tile) = &mut self.tiles[place] else { return };
        let tile = Arc::make_mut(tile);
        if tile.developed[i] != cell.developed {
            self.changed = join(self.changed, Some([x, y, x + 1, y + 1]));
        }
        (tile.w[i], tile.c[i], tile.bound[i]) = (cell.w, cell.c, cell.bound);
        (tile.flow[0][i], tile.flow[1][i]) = (cell.flow[0], cell.flow[1]);
        (tile.developed[i], tile.hydration[i]) = (cell.developed, cell.hydration);
        (tile.stroke[i], tile.coverage[i]) = (cell.stroke, cell.coverage);
        let bit = 1u64 << i;
        if tile.wet & bit != 0 {
            return;
        }
        if tile.moving() == 0 {
            self.busy.push(place as u32);
        }
        tile.wet |= bit;
        tile.reached |= bit;
        tile.order[i] = self.next;
        self.next += 1;
        self.bounds = join(self.bounds, Some([x, y, x + 1, y + 1]));
    }
    /// Whether nothing moves.
    pub(crate) fn dry(&self) -> bool {
        self.busy.is_empty()
    }
    /// The pigment at (x, y), how deep it lies as it shows (or, with `final_mass`, once dry), whether a
    /// brush laid ink there, and whether ink reached it.
    pub(crate) fn pixel(&self, x: usize, y: usize, final_mass: bool, coating: f64) -> (f32, f32, bool, bool) {
        let (place, i) = self.spot(x, y);
        let (Some(t), Some(f)) = (&self.tiles[place], &self.fibres[place]) else { return (0., 0., false, false) };
        let mass = t.c[i] + t.bound[i];
        (mass, f.depth(i, if final_mass { mass } else { t.developed[i] }, coating), t.stroke[i] != 0, t.reached >> i & 1 != 0)
    }
    pub(crate) fn totals(&self) -> [f64; 2] {
        self.tiles.iter().flatten().fold([self.evaporated, 0.], |[w, m], t| {
            let of = |v: &[f32; CELLS]| v.iter().map(|v| *v as f64).sum::<f64>();
            [w + of(&t.w), m + of(&t.c) + of(&t.bound)]
        })
    }
    /// The box round the cells that look different since the last call.
    pub(crate) fn take_changed(&mut self) -> Option<Area> {
        self.changed.take()
    }
    /// The box round the cells that hold water.
    pub(crate) fn wet_area(&self) -> Option<Area> {
        self.busy.iter().fold(None, |a, &place| {
            let wet = self.tiles[place as usize].as_ref().map_or(0, |t| t.wet);
            join(a, self.area(place as usize, wet))
        })
    }
    /// Keep the wet cells outside `area` (x0, y0, x1, y1) still, until [`Water::resume`].
    pub(crate) fn still(&mut self, area: [f64; 4]) {
        let (cols, tiles) = (self.cols, &mut self.tiles);
        self.busy.retain(|&place| {
            let place = place as usize;
            let Some(tile) = &mut tiles[place] else { return false };
            let (x0, y0) = (place % cols * SIDE, place / cols * SIDE);
            let far = bits(tile.moving()).filter(|i| {
                let (x, y) = ((x0 + i % SIDE) as f64, (y0 + i / SIDE) as f64);
                !(x >= area[0] && y >= area[1] && x <= area[2] && y <= area[3])
            });
            let far = far.fold(0u64, |a, i| a | 1 << i);
            if far == 0 {
                return true;
            }
            let tile = Arc::make_mut(tile);
            tile.still |= far;
            tile.moving() != 0
        });
    }
    /// The cells kept still move again, after the ones that went on.
    pub(crate) fn resume(&mut self) {
        let next = self.next;
        for (place, tile) in self.tiles.iter_mut().enumerate() {
            let Some(tile) = tile.as_mut().filter(|t| t.still != 0) else { continue };
            let tile = Arc::make_mut(tile);
            if tile.moving() == 0 {
                self.busy.push(place as u32);
            }
            for i in bits(tile.still) {
                tile.order[i] += next;
            }
            tile.still = 0;
        }
        self.next = 2 * next;
        if self.next > 1 << 62 {
            self.renumber();
        }
    }
    /// Number the wet cells' turns afresh from 0.
    fn renumber(&mut self) {
        let mut all = vec![];
        for &place in &self.busy {
            if let Some(t) = &self.tiles[place as usize] {
                all.extend(bits(t.wet).map(|i| (t.order[i], place, i)));
            }
        }
        all.sort_unstable();
        self.next = all.len() as u64;
        for (n, (_, place, i)) in all.into_iter().enumerate() {
            if let Some(t) = &mut self.tiles[place as usize] {
                Arc::make_mut(t).order[i] = n as u64;
            }
        }
    }

    /// 15 ms pass at `clock`: water runs to the neighbouring cells and dries.
    pub(crate) fn tick<P: Paper>(&mut self, s: &Settings, clock: f64, p: &mut P) {
        let mut room = std::mem::take(&mut self.room);
        room.slots.resize(self.tiles.len(), NONE);
        // The tiles that take part: the ones with moving cells, and those their edges touch.
        let mut places = std::mem::take(&mut self.busy);
        for (n, &place) in places.iter().enumerate() {
            room.slots[place as usize] = n as u32;
        }
        for n in 0..places.len() {
            let place = places[n] as usize;
            let moving = self.tiles[place].as_ref().map_or(0, |t| t.moving());
            for d in 0..4 {
                if moving & EDGES[d] == 0 {
                    continue;
                }
                let Some(by) = beside(place, d, self.cols, self.tiles.len()) else { continue };
                if room.slots[by] == NONE {
                    self.open(by, s, p);
                    room.slots[by] = places.len() as u32;
                    places.push(by as u32);
                }
            }
        }
        let mut jobs: Vec<Job> = places
            .iter()
            .filter_map(|&place| Some(Job { place, tile: self.tiles[place as usize].take()?, born: vec![], moved: 0, changed: 0, evaporated: 0. }))
            .collect();
        room.rims.resize(jobs.len(), Rim::default());
        let mut pairs: Vec<(&mut Rim, &Tile)> = room.rims.iter_mut().zip(jobs.iter().map(|j| &*j.tile)).collect();
        share(&mut pairs, 4 * FEW, |(rim, tile)| tile.rim(rim));
        drop(pairs);
        let mut around = Around { exchanges: &[], s: Laws::new(s), cols: self.cols, fibres: &self.fibres, rims: &room.rims, slots: &room.slots };
        // Freeze each directed transfer once. Both jobs must see the same old pools.
        room.exchanges.resize(jobs.len(), [[None; SIDE]; 4]);
        let compute = |(i, edges): (usize, &mut Edges)| around.transfers(jobs[i].place as usize, i, edges);
        if hybrid::exchange(&around, &jobs, &mut room.exchanges) {
            // The whole batch passed. A rejected batch is overwritten in full below.
        } else if let Some(pool) = crew().filter(|_| jobs.len() >= FEW) {
            pool.install(|| room.exchanges.par_iter_mut().enumerate().with_min_len(FEW.div_ceil(6)).for_each(compute));
        } else {
            room.exchanges.iter_mut().enumerate().for_each(compute);
        }
        around.exchanges = &room.exchanges;
        share(&mut jobs, FEW, |job| job.run(&around));
        room.born.clear();
        for mut job in jobs {
            let place = job.place as usize;
            room.slots[place] = NONE;
            self.evaporated += job.evaporated;
            self.changed = join(self.changed, self.area(place, job.changed));
            self.bounds = join(self.bounds, self.area(place, job.moved));
            room.born.extend(job.born.drain(..).map(|(order, way, i)| (order, way, job.place, i)));
            if P::OBSERVED && let Some(f) = &self.fibres[place] {
                for i in bits(job.moved) {
                    let (x, y) = (place % self.cols * SIDE + i % SIDE, place / self.cols * SIDE + i / SIDE);
                    p.observe(x, y, clock, f.depth(i, job.tile.developed[i], s.coating));
                }
            }
            if job.tile.moving() != 0 {
                self.busy.push(job.place);
            }
            self.tiles[place] = Some(job.tile);
        }
        // Cells wetted together take their turns in the order the water reached them.
        room.born.sort_unstable();
        for &(_, _, place, i) in &room.born {
            if let Some(t) = &mut self.tiles[place as usize] {
                Arc::make_mut(t).order[i as usize] = self.next;
                self.next += 1;
            }
        }
        self.room = room;
    }
}
impl Fibres {
    fn depth(&self, i: usize, mass: f32, coating: f64) -> f32 {
        // As fibre valleys fill, fine relief modulates density less. Preserve
        // the larger optical variation from local pigment mass and pooling.
        let fill = coating.clamp(0., 1.) as f32 * (mass * self.bed[2][i] * 1.6).clamp(0., 1.);
        2.55 * (self.tooth[i] + fill * (1. - self.tooth[i])) * mass
    }
}

/// One cell's ink, for a brush to lay more in.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cell {
    pub(crate) w: f32,
    pub(crate) c: f32,
    pub(crate) bound: f32,
    pub(crate) flow: [f32; 2],
    pub(crate) developed: f32,
    pub(crate) hydration: f32,
    pub(crate) coverage: f32,
    pub(crate) stroke: u32,
    pub(crate) wet: bool,
    pub(crate) grain: f32,
}

// GLOSSARY
// - SIDE, CELLS, LEFT, RIGHT, TOP, BOTTOM, EDGES: a tile's size and edges. FEW: wet tiles below which one thread does. SENDS, DRY: the water a cell needs to send any, and to stay wet. NONE: no rim.
// - Fibres (depth): a tile's paper and what follows from it: grain, tooth, bed, drag, fix, slow, runs, inside; how deep ink sits.
// - Tile (new, moving, pool, rim): a tile's water, pigment, momentum, development and strokes, which cells are wet, still and reached, when each became wet, and what still ones are owed.
// - Pool, Rim, on_edge: a cell as its neighbour sees it; a tile's edges before a tick; a cell on an edge.
// - Laws (new, hold, tau): the settings as a tick computes with them. Sender (new, sends): what one cell sends a neighbour.
// - Job (run): a tile's tick. Edges: directed boundary transfers. Around (beside, transfers): what every tile of a tick reads. beside, bits, step, across: neighbouring places and cells. settle: a cell dries, fixes and develops.
// - crew: the ticks' threads, one core left free (ETC_INK_THREADS sets their number). share: run work over items on them.
// - Room (rims, exchanges, slots, born): a tick's working room, kept for the next.
// - Area, join: a box of cells, and the box round two.
// - Water: the sheet's cells: new, spot, area, open (a tile's paper), coverage, cell, mark, wet (a brush lays ink), dry, pixel, totals, bounds, take_changed (what looks different), wet_area, still / resume, renumber, evaporated, tick.
// - Cell: one cell's ink as the brush sees it.
