//! Live bridge to the same sparse wet sheet as the tuning executable.
use super::inkflow::grain::Grain;
use super::*;
use etc_ink::{Paper, Settings, Sheet};
use vectorcraft_doc::paper::{PaperSheet, PaperStock};

#[derive(Clone, Copy)]
struct Stock {
    stock: PaperStock,
    seed: u64,
    sheet: PaperSheet,
    grain: Grain,
    xf: Affine,
    scale: f64,
}
impl Stock {
    /// Emboss slope term under backing pixel (x, y).
    fn emboss(&self, x: usize, y: usize) -> f32 {
        let at = self.xf * Point::new(x as f64 + 0.5, y as f64 + 0.5);
        self.sheet.emboss_slope(at.x / self.scale, at.y / self.scale)
    }
}
impl Paper for Stock {
    fn relief(&self, x: usize, y: usize) -> f32 {
        let at = self.xf * Point::new(x as f64 + 0.5, y as f64 + 0.5);
        self.sheet.relief(at.x / self.scale, at.y / self.scale)
    }
    fn factors(&self, x: usize, y: usize) -> [f32; 3] {
        let at = self.xf * Point::new(x as f64 + 0.5, y as f64 + 0.5);
        self.grain
            .sample(Point::new(at.x / self.scale, at.y / self.scale))
    }
}

#[derive(Clone)]
pub(super) struct Wet {
    pub(super) sheet: Sheet,
    paper: Stock,
    under: Arc<image::RgbaImage>,
    color: [f64; 3],
    opacity: f64,
    layer: Option<NodeId>,
    down: bool,
}
impl Wet {
    pub(super) fn begin(
        b: &Brush,
        base: &image::RgbaImage,
        xf: Affine,
        layer: Option<NodeId>,
        prior: Option<&Wet>,
        momentum: f64,
    ) -> Option<Self> {
        let _t = etc_ink::profile::time(etc_ink::profile::Section::WetBegin);
        let ink = b.ink.as_ref()?;
        if b.tip != Tip::Bristle || b.taper_out > 0. || b.dryness > 0. {
            return None;
        }
        let (scale, gain) = b.grain.unwrap_or((1., 0.));
        let mut settings = Settings::default();
        settings.bristles.count = b.bristle_count.unwrap_or(settings.bristles.count);
        settings.bristles.length = b.bristle_length;
        settings.bristles.stiffness = b.bristle_stiffness;
        settings.strands = b.bristle_count.is_some() || std::env::var("ETC_INK_STRANDS").as_deref() == Ok("1");
        settings.split_tufts = std::env::var("ETC_SPLIT_TUFTS").as_deref() == Ok("1");
        settings.load = ink.load / 0.6;
        settings.strength *= ink.density / 0.35;
        settings.gain *= gain / 0.7 * (0.85 + ink.granulation);
        settings.pores *= gain / 0.7;
        settings.pores = settings.pores.min(1.);
        settings.diffusion *= ink.spread / 0.3;
        settings.wick *= ink.feathering / 0.5;
        settings.uptake = ink.absorbency / 0.5;
        settings.fixing = ink.fixing / 0.5;
        settings.drying = (0.1 + ink.drying) / 0.4;
        settings.edge = ink.dark_edge + b.wet_edges;
        settings.momentum = momentum;
        // Ink fills the fibre valleys, so no white specks show through a loaded stroke.
        settings.coating = 1.;
        if settings.strands {
            // Solid ink to a hard edge, no pale rim.
            settings.gradient = 0.;
            settings.pinning = 0.8;
        }
        if let Some(w) = prior.filter(|w| {
            w.layer == layer
                && w.color == b.color
                && w.opacity == b.opacity
                && w.paper.stock == ink.stock
                && w.paper.seed == ink.seed
                && w.paper.scale == scale
                && w.paper.xf == xf
                && w.under.dimensions() == base.dimensions()
                && w.sheet.settings == settings
        }) {
            let mut next = w.clone();
            next.down = true;
            return Some(next);
        }
        Some(Self {
            sheet: Sheet::new(base.width() as usize, base.height() as usize, settings),
            paper: Stock {
                stock: ink.stock,
                seed: ink.seed,
                sheet: ink.stock.sheet(ink.seed),
                grain: Grain::new(ink.stock, xf),
                xf,
                scale,
            },
            under: Arc::new(base.clone()),
            color: b.color,
            opacity: b.opacity,
            layer,
            down: true,
        })
    }
    fn rect(&self) -> Option<[u32; 4]> {
        self.sheet
            .bounds
            .map(|[x, y, r, b]| [x as u32, y as u32, (r - x) as u32, (b - y) as u32])
    }
    pub(super) fn dry(&self) -> bool {
        self.sheet.dry()
    }
    pub(super) fn tick(&mut self, ms: f64) -> Option<[u32; 4]> {
        if self.dry() {
            return None;
        }
        let _t = etc_ink::profile::time(etc_ink::profile::Section::WetStep);
        self.sheet.advance(ms, &mut self.paper);
        self.rect()
    }
    fn rgba(&self, x: u32, y: u32, finished: bool) -> [u8; 4] {
        let base = self.under.get_pixel(x, y).0;
        let depth = self.sheet.pixel(x as usize, y as usize, finished).1;
        if depth <= 0. {
            return base;
        }
        let a = (1. - (-depth as f64).exp()) * self.opacity;
        let rest = base[3] as f64 / 255. * (1. - a);
        let alpha = a + rest;
        // Embossed light on the ink (seeded sheets; 0 elsewhere).
        let lit = 1. + f64::from(vectorcraft_doc::paper::EMBOSS_INK) * f64::from(self.paper.emboss(x as usize, y as usize));
        let mut out = [0; 4];
        out[3] = (alpha * 255.).round() as u8;
        for i in 0..3 {
            out[i] = ((self.color[i] * 255. * a * lit + base[i] as f64 * rest) / alpha).round().clamp(0., 255.) as u8;
        }
        out
    }
    pub(super) fn preview(&self, x: u32, y: u32) -> [u8; 4] {
        let mut c = self.rgba(x, y, false);
        let a = c[3] as u16;
        for v in &mut c[..3] {
            *v = ((*v as u16 * a + 127) / 255) as u8;
        }
        c
    }
    pub(super) fn bake(&self, img: &mut image::RgbaImage, mut memory: Option<&mut Vec<u8>>) {
        let Some([x, y, w, h]) = self.rect() else {
            return;
        };
        for yy in y..y + h {
            for xx in x..x + w {
                img.get_pixel_mut(xx, yy).0 = self.rgba(xx, yy, true);
                if let Some(map) = memory.as_mut()
                    && self.sheet.pixel(xx as usize, yy as usize, true).3
                {
                    map[yy as usize * img.width() as usize + xx as usize] = 255;
                }
            }
        }
    }
}
impl Stroke {
    pub(super) fn add_wet(&mut self, pts: &[Sample]) -> Option<[u32; 4]> {
        let _t = etc_ink::profile::time(etc_ink::profile::Section::WetAdd);
        let xf = self.xf.inverse();
        let b = &self.brush;
        for s in pts {
            let raw = xf * s.at;
            let at = self
                .smooth
                .map_or(raw, |prev| prev.lerp(raw, 1. - b.streamline * 0.9));
            if let Some(prev) = self.smooth {
                let dt = match (s.time, self.sim_time) {
                    (Some(t), Some(a)) if t > a => t - a,
                    _ => DEFAULT_SAMPLE_MS,
                };
                let delta = at - prev;
                let step = delta.hypot() / self.size_scale;
                self.along += step;
                self.speed = self.speed * 0.7 + step / dt * 0.3;
                if step > 0. {
                    self.dir = delta.y.atan2(delta.x);
                }
            }
            self.smooth = Some(at);
            self.sim_time = s.time;
            self.tilt = s.tilt.or(self.tilt);
            let angle = b.angle
                + match (b.angle_from, self.tilt) {
                    // Hairs trail the hand; a stamped tip lies along it.
                    (AngleFrom::Direction, _) if b.bristle_count.is_some() => self.dir + std::f64::consts::FRAC_PI_2,
                    (AngleFrom::Direction, _) => self.dir,
                    (AngleFrom::Tilt, Some((x, y))) if x.hypot(y) > 0.5 => y.atan2(x),
                    _ => 0.,
                };
            let mut radius = self.radius(s.pressure) * (1. - b.speed_size * self.speed01());
            if b.taper_in > 0. {
                radius *= ease(self.along / b.taper_in).max(TAPER_MIN)
            }
            let flow = b.flow
                * (1. - b.pressure_flow * (1. - s.pressure))
                * (1. - b.speed_flow * self.speed01())
                * (1. - b.pressure_opacity * (1. - s.pressure));
            let wet = self.wet.as_mut()?;
            let time = s
                .time
                .unwrap_or(wet.sheet.time + DEFAULT_SAMPLE_MS)
                .max(wet.sheet.time);
            wet.sheet.push(
                etc_ink::Sample {
                    x: at.x,
                    y: at.y,
                    pressure: s.pressure,
                    time,
                    angle,
                    radius,
                    flow,
                    aspect: b.roundness,
                },
                wet.down,
                &mut wet.paper,
                inkmaps::bristle_tip(),
            );
            wet.down = false;
        }
        self.wet.as_ref()?.rect()
    }
}
// GLOSSARY
// Wet::begin maps the brush to etc_ink settings; coating hides bare pores; strands print to a hard edge (gradient, pinning). add_wet turns strands 90° from Direction so the hairs trail the hand.
// Wet::begin, add_wet and tick are timed as wet.begin, wet.add and wet.step (etc_ink::profile).
// Wet retains a sheet and the pixels under its wash. Stock samples document-space fibres and the seed-resolved paper sheet (relief, emboss).
