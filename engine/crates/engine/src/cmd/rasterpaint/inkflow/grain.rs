//! Directional capillary transport, sampled only as wet cells open.
use super::{Affine, PaperStock, Point};

const BYTES: usize = PaperStock::SIDE * PaperStock::SIDE * 4;

#[derive(Clone, Copy)]
pub(super) struct Grain {
    map: &'static [u8; BYTES],
    axes: [[f32; 2]; 2],
}

impl Grain {
    pub(super) fn new(stock: PaperStock, xf: Affine) -> Self {
        let map = match stock {
            PaperStock::Gold | PaperStock::Xuan => include_bytes!("maps/xuan.bin"),
            PaperStock::Soft => include_bytes!("maps/soft.bin"),
            PaperStock::Yunlong => include_bytes!("maps/yunlong.bin"),
            PaperStock::Cotton => include_bytes!("maps/cotton.bin"),
            PaperStock::Fine => include_bytes!("maps/fine.bin"),
            PaperStock::Felt => include_bytes!("maps/felt.bin"),
        };
        let [a,b,c,d,_,_] = xf.as_coeffs();
        let unit = |x: f64, y: f64| {
            let length = x.hypot(y).max(f64::EPSILON);
            [(x/length) as f32, (y/length) as f32]
        };
        Self { map, axes: [unit(a,b), unit(c,d)] }
    }

    pub(super) fn sample(&self, at: Point) -> [f32; 3] {
        let wrap = |v: f64| (v.floor() as i64).rem_euclid(PaperStock::SIDE as i64) as usize;
        let i = 4 * (wrap(at.y) * PaperStock::SIDE + wrap(at.x));
        self.response([u16::from_le_bytes([self.map[i],self.map[i+1]]),
                       u16::from_le_bytes([self.map[i+2],self.map[i+3]])])
    }

    // Project each unit XYZ tangent separately. Squaring makes the fibre
    // bidirectional and preserves crossing strands. Z redirects flow into
    // the sheet. Larger bundles expose more surface to water and pigment.
    fn response(&self, words: [u16;2]) -> [f32;3] {
        let mut out = [0.0;3];
        for word in words {
            let x = (f32::from(word & 63)-31.0)*0.05;
            let z = (f32::from((word>>6)&31)-15.0)*0.05;
            let size = f32::from(word>>11)/31.0;
            let inv = 1.0/(1.0+x*x+z*z);
            for (value,[a,b]) in out.iter_mut().zip(self.axes) {
                let dot = a*x+b;
                *value += 0.5*(0.80+0.40*dot*dot*inv);
            }
            out[2] += 0.5*(0.76+0.48*size+0.30*z*z*inv);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crossing_depth_size_and_rotation() {
        let g = Grain::new(PaperStock::Gold, Affine::IDENTITY);
        let straight = 31 | (15<<6);
        let v = g.response([straight;2]);
        assert!(v[1]>v[0]);
        assert!(g.response([straight|(31<<11);2])[2]>v[2]);
        let deep = g.response([straight+(14<<6);2]);
        assert!(deep[1]<v[1] && deep[2]>v[2]);
        let cross = g.response([straight-20,straight+20]);
        assert!((cross[0]-cross[1]).abs()<1e-5);
        let r = Grain::new(PaperStock::Gold, Affine::rotate(std::f64::consts::FRAC_PI_2));
        assert_eq!(r.response([straight;2])[0],v[1]);
        assert_eq!(g.sample(Point::new(-0.5,-1.5)),g.sample(Point::new(511.5,510.5)));
    }
}
// GLOSSARY
// Grain holds a stock's two-bed map and the splotch axes in document space.
