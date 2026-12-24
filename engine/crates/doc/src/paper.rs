//! A document may omit paper. A wet stroke always resolves to a stock.
//! Every sheet is endless and drawn from the document's paper seed
//! ([`crate::setup::DocSetup::paper_seed`]), so a file always opens with the same sheet and no part
//! of it repeats. Fine Xuan and Gold Fleck relief is noise (`etc_ink::field`). The other stocks and
//! the gold foil are painted tiles, scattered: the page is covered by soft patches, each taking the
//! tile at its own random offset.
use etc_ink::field::{BLOCK, FAR, Field, threads};
use std::cell::RefCell;
use std::sync::{Arc, Mutex, OnceLock};

/// Emboss strengths: brightness change at one RMS slope of the paper surface, lit from the upper
/// left, for the bare paper and for ink on it.
pub const EMBOSS_PAPER: f32 = 0.015;
pub const EMBOSS_INK: f32 = 0.015;
/// Blocks kept in memory, and the most one picture may ask for before it is drawn from afar.
const KEPT: usize = 48;
const CLOSE: usize = 40;
/// Side of the triangles the scattered patches meet in, in points.
const PATCH: f64 = 230.;
/// Pictures are cut to multiples of this many pixels, so small pans reuse them.
const CUT: i64 = 256;
/// The widest picture, in pixels.
const WIDEST: usize = 32_768;

/// How a paper takes ink, each 0 to 100 %: how hard its fibres draw ink in, how far it travels, how
/// uneven its front is, how fast carbon is held, how much that follows the grain, how fast it dries.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PaperInk {
    pub absorbency: f64,
    pub spread: f64,
    pub feathering: f64,
    pub fixing: f64,
    pub granulation: f64,
    pub drying: f64,
}
impl PaperInk {
    const fn new([absorbency, spread, feathering, fixing, granulation, drying]: [f64; 6]) -> Self {
        Self { absorbency, spread, feathering, fixing, granulation, drying }
    }
}
impl Default for PaperInk {
    fn default() -> Self {
        PaperStock::Soft.ink()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperStock { Soft, Xuan, Yunlong, Cotton, Fine, Felt, Gold }

/// One block of a sheet: its colour as lit, brush relief and emboss slope.
struct Page {
    colour: Vec<[u8; 3]>,
    relief: Vec<u8>,
    /// Emboss slope in 1/32 RMS; empty on painted stocks.
    slope: Vec<i8>,
}

/// A part of a sheet for the renderer, in pixels of 2^`level` points: aligned to [`CUT`], so small
/// pans ask for the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    level: usize,
    left: i64,
    top: i64,
    pub width: usize,
    pub height: usize,
}
impl Cut {
    /// The part over the page rectangle (x0, y0)–(x1, y1) for a view of `zoom` pixels a point.
    pub fn new([x0, y0, x1, y1]: [f64; 4], zoom: f64) -> Self {
        let mut level = (-zoom.max(1e-9).log2()).round().clamp(0., 40.) as usize;
        loop {
            let side = (1u64 << level) as f64 * CUT as f64;
            let (left, top) = ((x0 / side).floor() as i64 * CUT, (y0 / side).floor() as i64 * CUT);
            let (right, bottom) = ((x1 / side).ceil() as i64 * CUT, (y1 / side).ceil() as i64 * CUT);
            let (width, height) = ((right - left).max(CUT) as usize, (bottom - top).max(CUT) as usize);
            if width.max(height) <= WIDEST || level >= 40 {
                return Self { level, left, top, width: width.min(WIDEST), height: height.min(WIDEST) };
            }
            level += 1;
        }
    }

    /// Whether `other` lies inside this part, at the same scale.
    pub fn holds(&self, other: &Self) -> bool {
        self.level == other.level
            && self.left <= other.left
            && self.top <= other.top
            && self.left + self.width as i64 >= other.left + other.width as i64
            && self.top + self.height as i64 >= other.top + other.height as i64
    }

    /// Points per pixel.
    pub fn step(&self) -> f64 {
        (1u64 << self.level) as f64
    }

    /// The top left corner in points.
    pub fn origin(&self) -> (f64, f64) {
        (self.left as f64 * self.step(), self.top as f64 * self.step())
    }

    /// The blocks a near picture averages (columns, rows), or `None` when it is drawn from afar.
    fn blocks(&self) -> Option<[i64; 4]> {
        let side = (BLOCK >> self.level.min(2)) as i64;
        let last = |from: i64, n: usize| (from + n as i64 - 1).div_euclid(side);
        let b = [self.left.div_euclid(side), self.top.div_euclid(side), last(self.left, self.width), last(self.top, self.height)];
        (self.level <= 2 && (b[2] - b[0] + 1) * (b[3] - b[1] + 1) <= CLOSE as i64).then_some(b)
    }
}

/// A paper type the user made: a stock's sheet under their own name, taking ink their way.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CustomPaper {
    pub name: String,
    #[serde(flatten)]
    pub ink: PaperInk,
}

/// The noise sheet's maker with its saved calibration (InkLab `sheet` writes it).
fn field() -> &'static Field {
    static FIELD: OnceLock<Field> = OnceLock::new();
    FIELD.get_or_init(|| {
        let saved: Vec<f64> = include_bytes!("paper/xuan.cal").as_chunks::<8>().0.iter().map(|c| f64::from_le_bytes(*c)).collect();
        Field::saved(&etc_ink::paper::PaperParams::default(), &saved)
    })
}

fn hash(seed: u64, a: i64, b: i64) -> u64 {
    let mut z = seed ^ (a as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ (b as u64).rotate_left(32).wrapping_mul(0xA076_1D64_78BD_642F);
    for m in [0xBF58_476D_1CE4_E5B9u64, 0x94D0_49BB_1331_11EB] {
        z = (z ^ (z >> 30)).wrapping_mul(m);
    }
    z ^ (z >> 31)
}

/// The three patches over (x, y): each one's tile offset and weight. Patches keep to themselves
/// except in a narrow band where they meet.
fn patches(seed: u64, x: f64, y: f64) -> [([f64; 2], f32); 3] {
    // Skew the plane so the triangles' corners fall on whole numbers.
    let v = y / (PATCH * 0.866_025_403_784_438_6);
    let u = x / PATCH - 0.5 * v;
    let (iu, iv) = (u.floor(), v.floor());
    let (fu, fv) = (u - iu, v - iv);
    let (iu, iv) = (iu as i64, iv as i64);
    let corners = if fu + fv < 1. {
        [((iu, iv), 1. - fu - fv), ((iu + 1, iv), fu), ((iu, iv + 1), fv)]
    } else {
        [((iu + 1, iv + 1), fu + fv - 1.), ((iu, iv + 1), 1. - fu), ((iu + 1, iv), 1. - fv)]
    };
    let mut out = corners.map(|((a, b), w)| {
        let h = hash(seed, a, b);
        ([(h & 0xFFFF) as f64, (h >> 16 & 0xFFFF) as f64], w.powi(7) as f32)
    });
    let sum: f32 = out.iter().map(|p| p.1).sum();
    out.iter_mut().for_each(|p| p.1 /= sum);
    out
}

/// The offset of the patch that lies on top at (x, y), for maps that cannot be blended.
pub fn scattered(seed: u64, x: f64, y: f64) -> [f64; 2] {
    let p = patches(seed, x, y);
    let top = p.iter().fold(p[0], |a, b| if b.1 > a.1 { *b } else { a });
    [x + top.0[0], y + top.0[1]]
}

/// A painted tile and its half-size copies, `N` channels.
struct Painted<const N: usize> {
    levels: Vec<(usize, Vec<[f32; N]>)>,
    mean: [f32; N],
}
impl<const N: usize> Painted<N> {
    fn new(side: usize, bytes: &[u8]) -> Self {
        let mut levels = vec![(side, bytes.as_chunks::<N>().0.iter().map(|p| p.map(f32::from)).collect::<Vec<_>>())];
        while let Some((n, last)) = levels.last().filter(|l| l.0 > 1) {
            let (n, half) = (*n, *n / 2);
            let next = (0..half * half)
                .map(|i| {
                    let at = i / half * 2 * n + i % half * 2;
                    std::array::from_fn(|c| 0.25 * (last[at][c] + last[at + 1][c] + last[at + n][c] + last[at + n + 1][c]))
                })
                .collect();
            levels.push((half, next));
        }
        let mean = levels[levels.len() - 1].1[0];
        Self { levels, mean }
    }

    /// The scattered tile at (x, y), averaged over about 2^`level` points. Blending would flatten
    /// the contrast where patches meet; dividing by the weights' length keeps it.
    fn at(&self, patches: &[([f64; 2], f32); 3], x: f64, y: f64, level: usize) -> [f32; N] {
        let (side, px) = &self.levels[level.min(self.levels.len() - 1)];
        let scale = *side as f64 / self.levels[0].0 as f64;
        let wrap = |v: f64| ((v * scale).floor() as i64).rem_euclid(*side as i64) as usize;
        let (mut sum, mut power) = ([0f32; N], 0f32);
        for ([dx, dy], w) in patches {
            if *w < 0.004 {
                continue;
            }
            let p = px[wrap(y + dy) * side + wrap(x + dx)];
            (0..N).for_each(|c| sum[c] += w * (p[c] - self.mean[c]));
            power += w * w;
        }
        let gain = power.max(1e-6).sqrt().recip();
        std::array::from_fn(|c| self.mean[c] + gain * sum[c])
    }
}

/// A block's place: stock, seed, column, row.
type Key = (PaperStock, u64, i64, i64);
type Slot = Arc<OnceLock<Page>>;

/// Block `key`, made on first use; the ones used longest ago are let go.
fn page(key: Key) -> Slot {
    static PAGES: Mutex<Vec<(Key, Slot)>> = Mutex::new(Vec::new());
    let slot = {
        let mut kept = PAGES.lock().unwrap_or_else(|e| e.into_inner());
        let slot = match kept.iter().position(|(k, _)| *k == key) {
            Some(i) => kept.remove(i).1,
            None => Slot::default(),
        };
        kept.push((key, slot.clone()));
        if kept.len() > KEPT {
            kept.remove(0);
        }
        slot
    };
    // Outside the lock, so blocks are made side by side; a second caller waits for the first.
    slot.get_or_init(|| key.0.make(key.1, key.2, key.3));
    slot
}

impl PaperStock {
    pub const ALL: [Self; 7] = [Self::Soft, Self::Xuan, Self::Yunlong, Self::Cotton, Self::Fine, Self::Felt, Self::Gold];
    pub const SIDE: usize = 512;

    /// Whether the relief is noise (Fine Xuan, Gold Fleck) rather than a painted tile.
    pub fn seeded(self) -> bool {
        matches!(self, Self::Xuan | Self::Gold)
    }

    /// How the stock takes ink. The order and direction follow makers', sellers' and conservators'
    /// descriptions; the numbers are fitted by eye.
    pub fn ink(self) -> PaperInk {
        PaperInk::new(match self {
            // absorbency, spread, feathering, fixing, granulation, drying
            // Raw xuan, unsized: drinks fast, spreads widest; the fibres hold the carbon as it runs.
            Self::Soft => [60., 100., 55., 60., 25., 30.],
            // Half-sized xuan: between raw and sized.
            Self::Xuan => [50., 30., 40., 40., 30., 30.],
            // Glue that holds the foil sizes the sheet further.
            Self::Gold => [35., 20., 25., 35., 25., 25.],
            // Unsized long bark fibres: thirsty, the front runs along them.
            Self::Yunlong => [70., 100., 90., 45., 35., 35.],
            // Gelatin-sized cotton: ink rests on the surface, stays wet longest, settles in the tooth.
            Self::Cotton => [30., 12., 15., 28., 60., 18.],
            // Fine grain, harder sized: crisp, less tooth to settle in, dries sooner.
            Self::Fine => [22., 9., 10., 22., 42., 32.],
            // Deep felt marks: as cotton, the most granulation.
            Self::Felt => [32., 14., 18., 30., 75., 20.],
        })
    }

    /// Makes a page's sheet ahead of first use.
    pub fn prepare(self, seed: u64, width: f64, height: f64) {
        let side = BLOCK as f64;
        let (cols, rows) = ((width / side).ceil().max(1.) as i64, (height / side).ceil().max(1.) as i64);
        if cols.saturating_mul(rows) <= CLOSE as i64 {
            threads((0..cols * rows).map(|i| (self, seed, i % cols, i / cols)), |k| drop(page(k)));
        }
    }

    fn painted(self) -> &'static Painted<2> {
        static TILES: [OnceLock<Painted<2>>; 5] = [const { OnceLock::new() }; 5];
        let (i, bytes): (usize, &[u8]) = match self {
            Self::Yunlong => (1, include_bytes!("paper/yunlong.bin")),
            Self::Cotton => (2, include_bytes!("paper/cotton.bin")),
            Self::Fine => (3, include_bytes!("paper/fine.bin")),
            Self::Felt => (4, include_bytes!("paper/felt.bin")),
            Self::Soft | Self::Xuan | Self::Gold => (0, include_bytes!("paper/soft.bin")),
        };
        TILES[i].get_or_init(|| Painted::new(Self::SIDE, bytes))
    }

    fn foil() -> &'static Painted<3> {
        static FOIL: OnceLock<Painted<3>> = OnceLock::new();
        FOIL.get_or_init(|| Painted::new(2 * Self::SIDE, include_bytes!("paper/gold.rgb")))
    }

    fn tinted(self, grey: f32) -> [u8; 3] {
        let (warm, cool) = self.tint();
        let g = grey.round().clamp(0., 255.) as u8;
        [g.saturating_add(warm), g, g.saturating_sub(cool)]
    }

    fn make(self, seed: u64, bx: i64, by: i64) -> Page {
        let point = |i: usize| ((bx * BLOCK as i64 + (i % BLOCK) as i64) as f64, (by * BLOCK as i64 + (i / BLOCK) as i64) as f64);
        if !self.seeded() {
            let tile = self.painted();
            let (colour, relief) = (0..BLOCK * BLOCK)
                .map(|i| {
                    let (x, y) = point(i);
                    let [grey, relief] = tile.at(&patches(seed, x, y), x, y, 0);
                    (self.tinted(grey), relief.round().clamp(0., 255.) as u8)
                })
                .unzip();
            return Page { colour, relief, slope: Vec::new() };
        }
        let block = field().block(seed, bx, by);
        let colour = (0..BLOCK * BLOCK)
            .map(|i| {
                let lit = 1. + EMBOSS_PAPER * block.slope(i);
                if self == Self::Gold {
                    let (x, y) = point(i);
                    Self::foil().at(&patches(seed, x, y), x, y, 0).map(|v| (v * lit).round().clamp(0., 255.) as u8)
                } else {
                    self.tinted(f32::from(block.display[i]) * lit)
                }
            })
            .collect();
        Page { colour, relief: block.relief, slope: block.slope }
    }

    /// The pixels of `cut`, row by row.
    pub fn picture(self, seed: u64, cut: &Cut) -> Vec<[u8; 3]> {
        let Cut { level, left, top, width, height } = *cut;
        let blocks = cut.blocks();
        let near = blocks.is_some();
        // Blocks of `side` pixels, near ones averaged down from the sheet itself.
        let side = if near { BLOCK >> level } else { FAR } as i64;
        let [c0, r0, c1, r1] = blocks.unwrap_or_else(|| {
            let last = |from: i64, n: usize| (from + n as i64 - 1).div_euclid(side);
            [left.div_euclid(side), top.div_euclid(side), last(left, width), last(top, height)]
        });
        let places = (r0..=r1).flat_map(|r| (c0..=c1).map(move |c| (c, r)));
        let parts = threads(places, |(c, r)| {
            (c, r, if near { self.shrunk(seed, c, r, 1 << level) } else { self.far(seed, c, r, level) })
        });
        let mut pixels = vec![[0; 3]; width * height];
        for (c, r, part) in parts {
            let (ox, oy) = (c * side - left, r * side - top);
            let (from, to) = (ox.max(0), (ox + side).min(width as i64));
            for y in oy.max(0)..(oy + side).min(height as i64) {
                let row = (y - oy) * side - ox;
                let out = y as usize * width;
                pixels[out + from as usize..out + to as usize].copy_from_slice(&part[(row + from) as usize..(row + to) as usize]);
            }
        }
        pixels
    }

    /// Makes the blocks round `cut` ahead of a pan, when they fit in memory beside its own.
    pub fn surround(self, seed: u64, cut: &Cut) {
        let Some([c0, r0, c1, r1]) = cut.blocks() else { return };
        if (c1 - c0 + 3) * (r1 - r0 + 3) <= KEPT as i64 {
            let ring = (r0 - 1..=r1 + 1).flat_map(move |r| (c0 - 1..=c1 + 1).map(move |c| (self, seed, c, r)));
            threads(ring, |k| drop(page(k)));
        }
    }

    /// Block (c, r) averaged over `by` × `by` points.
    fn shrunk(self, seed: u64, c: i64, r: i64, by: usize) -> Vec<[u8; 3]> {
        let slot = page((self, seed, c, r));
        let Some(page) = slot.get() else { return Vec::new() };
        if by == 1 {
            return page.colour.clone();
        }
        let side = BLOCK / by;
        (0..side * side)
            .map(|i| {
                let mut sum = [0u32; 3];
                for y in 0..by {
                    let at = (i / side * by + y) * BLOCK + i % side * by;
                    for p in &page.colour[at..at + by] {
                        (0..3).for_each(|k| sum[k] += u32::from(p[k]));
                    }
                }
                let n = (by * by) as u32;
                sum.map(|v| ((v + n / 2) / n) as u8)
            })
            .collect()
    }

    /// A far block: [`FAR`] pixels a side, 2^`level` points each.
    fn far(self, seed: u64, c: i64, r: i64, level: usize) -> Vec<[u8; 3]> {
        let step = (1u64 << level) as f64;
        if self == Self::Xuan {
            return field().far(seed, c, r, step).into_iter().map(|g| self.tinted(f32::from(g))).collect();
        }
        (0..FAR * FAR)
            .map(|i| {
                let x = ((c * FAR as i64 + (i % FAR) as i64) as f64 + 0.5) * step;
                let y = ((r * FAR as i64 + (i / FAR) as i64) as f64 + 0.5) * step;
                let p = patches(seed, x, y);
                if self == Self::Gold {
                    Self::foil().at(&p, x, y, level).map(|v| v.round().clamp(0., 255.) as u8)
                } else {
                    self.tinted(self.painted().at(&p, x, y, level)[0])
                }
            })
            .collect()
    }

    pub fn tint(self) -> (u8, u8) {
        match self {
            Self::Soft => (3,3), Self::Xuan | Self::Gold => (2,6), Self::Yunlong => (6,11),
            Self::Cotton => (2,6), Self::Fine => (1,4), Self::Felt => (2,6),
        }
    }

    /// The sheet's own colour: its average.
    pub fn colour(self) -> [u8; 3] {
        static KNOWN: [OnceLock<[u8; 3]>; 7] = [const { OnceLock::new() }; 7];
        *KNOWN[self as usize].get_or_init(|| {
            let part = self.far(0, 0, 0, 4);
            let mut sum = [0u64; 3];
            for p in &part {
                (0..3).for_each(|k| sum[k] += u64::from(p[k]));
            }
            sum.map(|v| (v / part.len().max(1) as u64) as u8)
        })
    }

    /// `pixels` of this sheet dyed so that its average is `colour`; the fibres, foil and light on
    /// the relief stay, lighter and darker around it.
    pub fn dye(self, pixels: &mut [[u8; 3]], colour: [u8; 3]) {
        let own = self.colour();
        let maps: [[u8; 256]; 3] = std::array::from_fn(|k| {
            let gain = f32::from(colour[k]) / f32::from(own[k].max(1));
            std::array::from_fn(|v| (v as f32 * gain).round().min(255.) as u8)
        });
        for p in pixels {
            (0..3).for_each(|k| p[k] = maps[k][usize::from(p[k])]);
        }
    }

    /// The stock's sheet for `seed`. The paper origin stays at document zero across layers, zoom
    /// and negative pans.
    pub fn sheet(self, seed: u64) -> PaperSheet {
        PaperSheet { stock: self, seed }
    }
}

/// A stock's endless sheet for one seed.
#[derive(Clone, Copy)]
pub struct PaperSheet {
    stock: PaperStock,
    seed: u64,
}

impl PaperSheet {
    fn look(self, x: f64, y: f64, read: impl Fn(&Page, usize) -> f32) -> f32 {
        // Neighbouring samples share a block: keep the last one at hand, past the shared list's lock.
        thread_local!(static LAST: RefCell<Option<(Key, Slot)>> = const { RefCell::new(None) });
        let (x, y) = (x.floor() as i64, y.floor() as i64);
        let side = BLOCK as i64;
        let key = (self.stock, self.seed, x.div_euclid(side), y.div_euclid(side));
        let i = (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
        LAST.with_borrow_mut(|last| {
            if last.as_ref().is_none_or(|(k, _)| *k != key) {
                *last = Some((key, page(key)));
            }
            last.as_ref().and_then(|(_, slot)| slot.get()).map_or(0., |p| read(p, i))
        })
    }

    /// Relief 0..1 at document point (x, y).
    pub fn relief(self, x: f64, y: f64) -> f32 {
        self.look(x, y, |p, i| f32::from(p.relief[i]) / 255.)
    }

    /// Emboss slope term at (x, y) (unit RMS); 0 for painted stocks.
    pub fn emboss_slope(self, x: f64, y: f64) -> f32 {
        if !self.stock.seeded() {
            return 0.;
        }
        self.look(x, y, |p, i| f32::from(p.slope[i]) / 32.)
    }
}
// GLOSSARY
// PaperStock pairs reflected colour with the wet brush's relief field. PaperInk / ink: how a stock takes ink.
// EMBOSS_PAPER / EMBOSS_INK: emboss light strengths on noise sheets.
// KEPT / CLOSE / CUT: blocks kept, the most a near picture uses, picture alignment. PATCH: size of the scattered patches.
// Page / page / Key / Slot: one block of a sheet, made once and kept while in use.
// field: the noise sheet's maker. hash / patches / scattered / Painted: painted tiles laid as random overlapping patches; the top patch's offset; a tile with its half-size copies.
// Cut (new, holds, step, origin, blocks): the part of a sheet the renderer asks for. WIDEST: its widest side.
// CustomPaper: a paper type the user made (name and PaperInk), kept in the document.
// prepare / surround / make / shrunk / far / picture: a page's blocks ahead of use, those round a view, one block, a block averaged down, a far block, and a cut's pixels.
// colour / dye: a stock's own average colour, and its sheet in another colour.
// sheet / PaperSheet (look, relief, emboss_slope): a stock's sheet for one seed, for per-sample lookups.
