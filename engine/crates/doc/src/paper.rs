//! A document may omit paper. A wet stroke always resolves to a stock.
//! Xuan and Gold Fleck relief is generated from the document's paper seed
//! ([`crate::setup::DocSetup::paper_seed`]) by `etc_ink::paper`, so a file always opens with the same
//! sheet; the other stocks are fixed tiles.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Emboss strengths: brightness change at one RMS slope of the paper surface, lit from the upper
/// left, for the bare paper and for ink on it.
pub const EMBOSS_PAPER: f32 = 0.015;
pub const EMBOSS_INK: f32 = 0.015;

/// A generated sheet: the stock tile layout (display grey, brush relief) and the emboss slope term.
struct Generated {
    tile: Vec<u8>,
    slope: Vec<f32>,
}

/// The generated sheet for `seed`, made once per process and kept.
fn generated(seed: u64) -> &'static Generated {
    static CACHE: OnceLock<Mutex<HashMap<u64, &'static Generated>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    cache.entry(seed).or_insert_with(|| {
        let stock = include_bytes!("paper/xuan.bin");
        let mut target: Vec<f64> = stock.chunks(2).map(|c| f64::from(c[1]) / 255.).collect();
        target.sort_by(f64::total_cmp);
        let params = etc_ink::paper::PaperParams { n: PaperStock::SIDE as f64, ..Default::default() };
        let t = etc_ink::paper::generate(&params, seed, &target);
        let display = etc_ink::paper::display(&t.surface, t.n);
        let slope = etc_ink::paper::slope(&t.surface, t.n);
        let tile = display.iter().zip(&t.relief).flat_map(|(&d, &r)| [d, r]).collect();
        Box::leak(Box::new(Generated { tile, slope }))
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperStock { Soft, Xuan, Yunlong, Cotton, Fine, Felt, Gold }

impl PaperStock {
    pub const SIDE: usize = 512;

    /// Whether the stock's relief is generated from the document's paper seed.
    pub fn seeded(self) -> bool {
        matches!(self, Self::Xuan | Self::Gold)
    }

    /// Makes the generated sheet for `seed` ahead of first use (no-op for fixed stocks).
    pub fn prepare(self, seed: u64) {
        if self.seeded() {
            generated(seed);
        }
    }

    pub fn tile(self, seed: u64) -> &'static [u8] {
        match self {
            Self::Soft => include_bytes!("paper/soft.bin"),
            Self::Xuan | Self::Gold => &generated(seed).tile,
            Self::Yunlong => include_bytes!("paper/yunlong.bin"),
            Self::Cotton => include_bytes!("paper/cotton.bin"),
            Self::Fine => include_bytes!("paper/fine.bin"),
            Self::Felt => include_bytes!("paper/felt.bin"),
        }
    }

    pub fn display_side(self) -> usize {
        if self == Self::Gold { 2 * Self::SIDE } else { Self::SIDE }
    }

    pub fn display_pixels(self, seed: u64) -> impl Iterator<Item = [u8; 3]> {
        let (warm, cool) = self.tint();
        let foil = include_bytes!("paper/gold.rgb");
        let tile = self.tile(seed);
        let side = self.display_side();
        (0..side.pow(2)).map(move |i| {
            // Embossed light on seeded sheets (the foil repeats the relief tile twice per side).
            let lit = 1. + EMBOSS_PAPER * self.emboss_slope(seed, (i % side) as f64, (i / side) as f64);
            let shade = |v: u8| (f32::from(v) * lit).round().clamp(0., 255.) as u8;
            if self == Self::Gold {
                [shade(foil[i*3]), shade(foil[i*3+1]), shade(foil[i*3+2])]
            } else {
                let g = shade(tile[i*2]);
                [g.saturating_add(warm), g, g.saturating_sub(cool)]
            }
        })
    }

    /// Emboss slope term at document point (x, y) on seeded sheets (unit RMS), 0 on fixed stocks.
    pub fn emboss_slope(self, seed: u64, x: f64, y: f64) -> f32 {
        self.sheet(seed).emboss_slope(x, y)
    }

    pub fn tint(self) -> (u8, u8) {
        match self {
            Self::Soft => (3,3), Self::Xuan | Self::Gold => (2,6), Self::Yunlong => (6,11),
            Self::Cotton => (2,6), Self::Fine => (1,4), Self::Felt => (2,6),
        }
    }

    /// The paper origin stays at document zero across layers, zoom and negative pans.
    pub fn relief(self, seed: u64, x: f64, y: f64) -> f32 {
        self.sheet(seed).relief(x, y)
    }

    /// The stock's sheet for `seed`, resolved once so per-sample lookups skip the seed cache.
    pub fn sheet(self, seed: u64) -> PaperSheet {
        let slope = self.seeded().then(|| generated(seed).slope.as_slice());
        PaperSheet { tile: self.tile(seed), slope }
    }
}

/// A stock's tile (and emboss slope, for seeded stocks) for one seed.
#[derive(Clone, Copy)]
pub struct PaperSheet {
    tile: &'static [u8],
    slope: Option<&'static [f32]>,
}

impl PaperSheet {
    fn at(x: f64, y: f64) -> usize {
        let wrap = |v: f64| (v.floor() as i64).rem_euclid(PaperStock::SIDE as i64) as usize;
        wrap(y) * PaperStock::SIDE + wrap(x)
    }

    /// Relief 0..1 at document point (x, y) of the tile.
    pub fn relief(self, x: f64, y: f64) -> f32 {
        f32::from(self.tile[2 * Self::at(x, y) + 1]) / 255.0
    }

    /// Emboss slope term at (x, y); 0 for fixed stocks.
    pub fn emboss_slope(self, x: f64, y: f64) -> f32 {
        self.slope.map_or(0., |s| s[Self::at(x, y)])
    }
}
// GLOSSARY
// PaperStock pairs reflected colour with the wet brush's relief field.
// EMBOSS_PAPER / EMBOSS_INK: emboss light strengths on seeded sheets.
// Generated / generated: per-seed sheet (stock tile layout and emboss slope), cached for the process.
// seeded / prepare / tile / display_pixels / emboss_slope / relief: stock queries; seeded stocks take the document seed.
// sheet / PaperSheet: a stock resolved for one seed, for per-sample relief and emboss lookups.
