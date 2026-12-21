//! A document may omit paper. A wet stroke always resolves to a stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperStock { Soft, Xuan, Yunlong, Cotton, Fine, Felt, Gold }

impl PaperStock {
    pub const SIDE: usize = 512;

    pub fn tile(self) -> &'static [u8; Self::SIDE * Self::SIDE * 2] {
        match self {
            Self::Soft => include_bytes!("paper/soft.bin"),
            Self::Xuan | Self::Gold => include_bytes!("paper/xuan.bin"),
            Self::Yunlong => include_bytes!("paper/yunlong.bin"),
            Self::Cotton => include_bytes!("paper/cotton.bin"),
            Self::Fine => include_bytes!("paper/fine.bin"),
            Self::Felt => include_bytes!("paper/felt.bin"),
        }
    }

    pub fn display_side(self) -> usize {
        if self == Self::Gold { 2 * Self::SIDE } else { Self::SIDE }
    }

    pub fn display_pixels(self) -> impl Iterator<Item = [u8; 3]> {
        let (warm, cool) = self.tint();
        let foil = include_bytes!("paper/gold.rgb");
        let tile = self.tile();
        (0..self.display_side().pow(2)).map(move |i| {
            if self == Self::Gold {
                [foil[i*3], foil[i*3+1], foil[i*3+2]]
            } else {
                let g = tile[i*2];
                [g.saturating_add(warm), g, g.saturating_sub(cool)]
            }
        })
    }

    pub fn tint(self) -> (u8, u8) {
        match self {
            Self::Soft => (3,3), Self::Xuan | Self::Gold => (2,6), Self::Yunlong => (6,11),
            Self::Cotton => (2,6), Self::Fine => (1,4), Self::Felt => (2,6),
        }
    }

    /// The paper origin stays at document zero across layers, zoom and negative pans.
    pub fn relief(self, x: f64, y: f64) -> f32 {
        let wrap = |v: f64| (v.floor() as i64).rem_euclid(Self::SIDE as i64) as usize;
        f32::from(self.tile()[2*(wrap(y)*Self::SIDE+wrap(x))+1])/255.0
    }
}
// GLOSSARY
// PaperStock pairs reflected colour with the wet brush's relief field.
