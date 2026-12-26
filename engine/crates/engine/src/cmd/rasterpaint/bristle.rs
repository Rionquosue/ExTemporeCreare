//! Live bridge to the same sparse wet sheet as the tuning executable.
use super::inkflow::grain::Grain;
use super::*;
use etc_ink::{Area, Paper, Settings, Sheet, join, share};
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
    const OBSERVED: bool = false;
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
    /// The pixels that look different since the app was last told, and since the opening's sheet.
    changed: Option<Area>,
    since: Option<Area>,
}
/// Fewer rows of pixels than this are worked out on the calling thread.
const FEW_ROWS: usize = 24;
/// How far (ms) a pause's drying stays behind the pause: a stroke's first sample is a little older
/// than the call that brings it.
const BEHIND_MS: f64 = 120.;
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
        if b.tip != Tip::Bristle || (b.taper_out > 0. && b.bristle_count.is_none()) || b.dryness > 0. {
            return None;
        }
        let (scale, gain) = b.grain.unwrap_or((1., 0.));
        let mut settings = Settings::default();
        settings.bristles.count = b.bristle_count.unwrap_or(settings.bristles.count);
        settings.bristles.length = b.bristle_length;
        settings.bristles.stiffness = b.bristle_stiffness;
        // The closest spacing is an unbroken stroke.
        settings.bristles.spacing = if b.spacing > 0.01 { b.spacing } else { 0. };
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
            // At full hardness solid ink to a hard edge, no pale rim. A softer brush lets the edge
            // run, and so does paper that carries ink farther than Fine Xuan (less sized).
            let soft = 1. - b.hardness;
            let bleed = ((ink.spread - PaperStock::Xuan.ink().spread / 100.) / 0.7).clamp(0., 1.);
            settings.gradient *= soft;
            let sized = 1. - (ink.spread / PaperStock::Xuan.ink().spread * 100.).min(1.);
            settings.pinning = (0.8 + 0.2 * sized) * (1. - bleed) * b.hardness;
            settings.diffusion *= 1. + 2. * soft;
            // Carbon held as it travels fades the running edge out.
            settings.fixing *= 1. + 0.4 * soft;
            // Feathering past Fine Xuan's holds dry fibres back; far past it, the front runs along the
            // sheet's fibres.
            let frayed = ink.feathering.min(0.55);
            settings.wick = 24. * frayed * 4f64.powf((PaperStock::Xuan.ink().feathering / 100. - frayed).min(0.) / 0.3);
            settings.runs = ((ink.feathering - 0.55) / 0.35).max(0.);
            // Sized paper keeps ink on its tooth: a dry hair misses the hollows, most on coarse grain.
            settings.bristles.tooth = 3. * sized * (ink.granulation - 0.25).max(0.);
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
                grain: Grain::new(ink.stock, ink.seed, xf),
                xf,
                scale,
            },
            under: Arc::new(base.clone()),
            color: b.color,
            opacity: b.opacity,
            layer,
            down: true,
            changed: None,
            since: None,
        })
    }
    fn rect(&self) -> Option<[u32; 4]> {
        self.sheet
            .bounds
            .map(|[x, y, r, b]| [x as u32, y as u32, (r - x) as u32, (b - y) as u32])
    }
    /// Take note of the pixels the sheet changed.
    fn note(&mut self) {
        let now = self.sheet.take_changed();
        self.changed = join(self.changed, now);
        self.since = join(self.since, now);
    }
    /// The pixels that look different since the last call (x, y, width, height).
    fn take_changed(&mut self) -> Option<[u32; 4]> {
        self.note();
        self.changed.take().map(|[x, y, r, b]| [x as u32, y as u32, (r - x) as u32, (b - y) as u32])
    }
    /// The stroke is kept as the sheet looks once dry: only wet ink still looks different from that.
    pub(super) fn keep(&mut self) {
        self.note();
        (self.changed, self.since) = (self.sheet.wet_area(), None);
    }
    /// Dry on into a pause of `ms` since the sheet was kept, until `enough` says so → whether there
    /// is more to do. The sheet's time stays where it was, so a stroke that comes after the pause
    /// finds the ink as if it had dried as the stroke began.
    pub(super) fn dry_ahead(&mut self, ms: f64, enough: impl FnMut() -> bool) -> bool {
        self.sheet.run_ahead(self.sheet.time + ms - BEHIND_MS, &mut self.paper, enough)
    }
    /// Whether the ink has dried no further than a stroke `idle` ms after the sheet was kept wants.
    pub(super) fn within(&self, idle: f64) -> bool {
        self.sheet.clock() + 1. <= self.sheet.time + idle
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
        self.take_changed()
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
    /// The pixel as the ink shows now (premultiplied), or `None` where none has been.
    fn preview(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if !self.sheet.pixel(x as usize, y as usize, false).3 {
            return None;
        }
        let mut c = self.rgba(x, y, false);
        let a = c[3] as u16;
        for v in &mut c[..3] {
            *v = ((*v as u16 * a + 127) / 255) as u8;
        }
        Some(c)
    }
    /// The rows of `out` (`width` pixels each) from (x, y) on: what the ink adds over `base`.
    pub(super) fn show(&self, base: &image::RgbaImage, [x, y, w, h]: [u32; 4], width: u32, out: &mut [u8]) {
        let mut rows: Vec<(u32, &mut [u8])> = (y..y + h).zip(out.chunks_exact_mut(width as usize * 4)).collect();
        share(&mut rows, FEW_ROWS, |(yy, row)| {
            for (xx, out) in (x..x + w).zip(row.chunks_exact_mut(4)) {
                if let Some(shown) = self.preview(xx, *yy) {
                    out.copy_from_slice(&added(shown, base.get_pixel(xx, *yy).0));
                }
            }
        });
    }
    /// Lay the ink as it shows once dry into `img`, and where water has been into `memory`.
    pub(super) fn bake(&self, img: &mut image::RgbaImage, memory: Option<&mut Vec<u8>>) {
        let Some([x, y, w, h]) = self.rect() else {
            return;
        };
        let width = img.width() as usize;
        let mut maps = memory.map(|m| m.chunks_exact_mut(width).skip(y as usize));
        let mut rows: Vec<_> = (y..y + h)
            .zip(img.chunks_exact_mut(width * 4).skip(y as usize))
            .map(|(yy, row)| (yy, row, maps.as_mut().and_then(Iterator::next)))
            .collect();
        share(&mut rows, FEW_ROWS, |(yy, row, map)| {
            for xx in x..x + w {
                // Where no ink has been the pixel is as it was.
                if !self.sheet.pixel(xx as usize, *yy as usize, true).3 {
                    continue;
                }
                let i = xx as usize;
                row[i * 4..i * 4 + 4].copy_from_slice(&self.rgba(xx, *yy, true));
                if let Some(map) = map {
                    map[i] = 255;
                }
            }
        });
    }
}
/// A pen sample as read: where (splotch pixels), its pressure, its time on the sheet's clock and
/// the pen's tilt; the length, speed and direction of the stroke there.
#[derive(Clone, Copy)]
struct Read {
    at: Point,
    pressure: f64,
    time: f64,
    tilt: Option<(f64, f64)>,
    along: f64,
    speed: f64,
    dir: f64,
}

/// A sample held until the stroke is past it: how far along it lies, its share of the width while
/// the stroke tapers in, and the pen's lean on the hairs.
pub(super) struct Held {
    along: f64,
    taper: f64,
    lean: [f64; 2],
    sample: etc_ink::Sample,
}

/// The stroke's first stretch, painted afresh from the sheet as it was as the pen's speed and
/// direction become known.
#[derive(Default)]
pub(super) struct Opening {
    /// The sheet as the pen came down.
    from: Option<Sheet>,
    reads: Vec<Read>,
    /// The number of samples to repaint it at next.
    next: usize,
}
impl Opening {
    /// The samples with their speed smoothed both ways and their direction from the path about them,
    /// `near` pixels to each side.
    fn resolved(&self, near: f64) -> Vec<Read> {
        let mut out = self.reads.clone();
        for i in (1..out.len()).rev() {
            out[i - 1].speed = out[i].speed * 0.7 + out[i - 1].speed * 0.3;
        }
        for (i, read) in out.iter_mut().enumerate() {
            let far = |r: &&Read| r.at.distance(self.reads[i].at) >= near;
            let a = self.reads[..i].iter().rev().find(far).unwrap_or(&self.reads[0]);
            let b = self.reads[i..].iter().find(far).unwrap_or(&self.reads[self.reads.len() - 1]);
            let d = b.at - a.at;
            if d.hypot() > 1e-6 {
                read.dir = d.y.atan2(d.x);
            }
        }
        out
    }
}

/// A strand brush's taper at `t` of its length (0..1): opens straight from the tip, joins the body smoothly.
fn pointed(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * (2. - t)
}

/// The shortest and longest an opening lasts, milliseconds.
const OPENING_MS: (f64, f64) = (60., 500.);
/// How far a strand brush opens before its taper setting counts, in brush sizes: its tuft reaches behind the pen.
const OPENING_WIDTHS: f64 = 0.8;

impl Stroke {
    pub(super) fn add_wet(&mut self, pts: &[Sample]) -> Option<[u32; 4]> {
        let _t = etc_ink::profile::time(etc_ink::profile::Section::WetAdd);
        let xf = self.xf.inverse();
        for s in pts {
            let raw = xf * s.at;
            let at = self.smooth.map_or(raw, |prev| prev.lerp(raw, 1. - self.brush.streamline * 0.9));
            let dt = match (s.time, self.sim_time) {
                (Some(t), Some(a)) if t > a => t - a,
                _ => DEFAULT_SAMPLE_MS,
            };
            // The first sample starts no earlier than the sheet (or `idle` past it); the others keep the hand's own timing.
            let start = self.wet.as_ref()?.sheet.time;
            let time = self.wet_time.map_or(self.idle.map_or(s.time.unwrap_or(start).max(start), |ms| start + ms), |t| t + dt);
            if let Some(prev) = self.smooth {
                let delta = at - prev;
                let step = delta.hypot() / self.size_scale;
                self.along += step;
                // The first speed read is taken as it is, later ones smoothed.
                self.speed = if self.speed == 0. { step / dt } else { self.speed * 0.7 + step / dt * 0.3 };
                if step > 0. {
                    self.dir = delta.y.atan2(delta.x);
                }
            }
            self.smooth = Some(at);
            self.sim_time = s.time;
            self.wet_time = Some(time);
            self.tilt = s.tilt.or(self.tilt);
            let read = Read { at, pressure: s.pressure, time, tilt: self.tilt, along: self.along, speed: self.speed, dir: self.dir };
            if let (Some(o), Some(wet)) = (&mut self.opening, &mut self.wet)
                && o.from.is_none()
            {
                // The time since the last stroke passes once, not at each repaint.
                wet.sheet.advance(time - wet.sheet.time, &mut wet.paper);
                wet.note();
                wet.since = None;
                o.from = Some(wet.sheet.clone());
            }
            self.hold(read);
            let length = self.taper_in().max(self.brush.size / 4.);
            if let Some(o) = &mut self.opening {
                o.reads.push(read);
                o.next = o.next.max(3);
                let ms = time - o.reads[0].time;
                if (self.along >= length && ms >= OPENING_MS.0) || ms >= OPENING_MS.1 {
                    self.reopen(true);
                }
            }
        }
        if self.opening.as_ref().is_some_and(|o| o.reads.len() >= o.next) {
            self.reopen(false);
        }
        // No samples: the pen is up, and the stretch held back tapers to the stroke's end.
        self.lay_tail(pts.is_empty());
        self.wet.as_mut()?.take_changed()
    }

    /// How far the strand brush tapers in: the setting, past the length its tuft needs to open to
    /// a point, not a bulb.
    fn taper_in(&self) -> f64 {
        let b = &self.brush;
        if b.taper_in <= 0. || b.bristle_count.is_none() { b.taper_in } else { b.taper_in + b.size * OPENING_WIDTHS * b.bristle_length.min(1.) }
    }

    /// Queue `read` for the sheet with the brush's size, flow and hair direction there.
    fn hold(&mut self, read: Read) {
        let b = &self.brush;
        let strands = b.bristle_count.is_some();
        let fast = (read.speed / FAST_SPEED).clamp(0., 1.);
        let angle = b.angle
            + match (b.angle_from, read.tilt) {
                // Hairs trail the hand; a stamped tip lies along it.
                (AngleFrom::Direction, _) if strands => read.dir + std::f64::consts::FRAC_PI_2,
                (AngleFrom::Direction, _) => read.dir,
                (AngleFrom::Tilt, Some((x, y))) if x.hypot(y) > 0.5 => y.atan2(x),
                _ => 0.,
            };
        // Hairs set down by a leaning pen carry on its handle's line, away from the side it leans to.
        let lean = match (b.angle_from, read.tilt) {
            (AngleFrom::Direction, Some((x, y))) if strands && x.hypot(y) > 0. => {
                let tilt = x.hypot(y);
                [x, y].map(|v| -v / tilt * tilt.min(90.).to_radians().sin())
            }
            _ => [0.; 2],
        };
        let mut radius = self.radius(read.pressure) * (1. - b.speed_size * fast);
        let mut taper = 1.;
        if strands && b.taper_in > 0. {
            // A tap that never travels still leaves its dot.
            taper = pointed(read.along / self.taper_in()).max(if self.along < 1. { TAPER_MIN } else { 0. });
        } else if b.taper_in > 0. {
            radius *= ease(read.along / b.taper_in).max(TAPER_MIN);
        }
        let flow = b.flow
            * (1. - b.pressure_flow * (1. - read.pressure))
            * (1. - b.speed_flow * fast)
            * (1. - b.pressure_opacity * (1. - read.pressure));
        let sample = etc_ink::Sample { x: read.at.x, y: read.at.y, pressure: read.pressure, time: read.time, angle, radius, flow, aspect: b.roundness };
        self.wet_tail.push_back(Held { along: read.along, taper, lean, sample });
    }

    /// Paint the opening afresh from the sheet before the stroke with what is known of it by now;
    /// for good with `done`.
    fn reopen(&mut self, done: bool) {
        let (Some(mut o), Some(wet)) = (self.opening.take(), &mut self.wet) else { return };
        let Some(from) = o.from.take() else { return };
        let _t = etc_ink::profile::time(etc_ink::profile::Section::WetOpen);
        let mut reads = o.resolved(4. * self.size_scale);
        if let [tap] = reads[..] {
            // Hairs meet the paper between two samples: a tap read once stays for one more.
            reads.push(Read { time: tap.time + DEFAULT_SAMPLE_MS, ..tap });
        }
        let now = wet.sheet.time;
        // Pixels only the last painting of the opening covered are cleared.
        wet.note();
        wet.changed = join(wet.changed, wet.since.take());
        if done {
            wet.sheet = from;
        } else {
            wet.sheet = from.clone();
            o.from = Some(from);
            o.next = o.reads.len() * 3;
            self.opening = Some(o);
        }
        wet.down = true;
        // Only the ink about the opening moves again; the rest of the layer skips that moment.
        let near = self.brush.size * self.size_scale * 1.5;
        let area = reads.iter().fold([f64::MAX, f64::MAX, 0., 0.], |a: [f64; 4], r| {
            [a[0].min(r.at.x - near), a[1].min(r.at.y - near), a[2].max(r.at.x + near), a[3].max(r.at.y + near)]
        });
        wet.sheet.still(area);
        self.wet_tail.clear();
        for read in reads {
            self.hold(read);
        }
        self.lay_held(false);
        // The ink moves on to where it had got to.
        if let Some(wet) = &mut self.wet {
            wet.sheet.advance(now - wet.sheet.time, &mut wet.paper);
            wet.sheet.resume();
        }
    }

    /// Paint the held samples: those farther back than the taper's length, or on release (`end`)
    /// all of them, narrowing to the stroke's end.
    pub(super) fn lay_tail(&mut self, end: bool) {
        if end && self.opening.as_ref().is_some_and(|o| !o.reads.is_empty()) {
            self.reopen(true);
        }
        self.lay_held(end);
    }

    fn lay_held(&mut self, end: bool) {
        let Some(wet) = self.wet.as_mut() else { return };
        let length = self.brush.taper_out;
        while let Some(held) = self.wet_tail.front() {
            let left = self.along - held.along;
            if !end && left < length {
                break;
            }
            let out = match left < length {
                false => 1.,
                true if self.brush.bristle_count.is_some() => pointed(left / length),
                true => ease(left / length).max(TAPER_MIN),
            };
            wet.sheet.taper = held.taper * out;
            wet.sheet.lean = held.lean;
            wet.sheet.raised = 1. - held.taper;
            wet.sheet.push(held.sample, wet.down, &mut wet.paper, inkmaps::bristle_tip());
            wet.down = false;
            self.wet_tail.pop_front();
        }
    }
}
// GLOSSARY
// Stroke::add_wet, hold, lay_tail, lay_held: the pen's samples to the sheet, the last taper_out of them held back until release. Held: a sample waiting, with its taper-in share and the pen's lean.
// Opening (from, reads, next, resolved), Read, reopen, OPENING_MS: the stroke's first stretch, repainted from the sheet before it with speed smoothed both ways and direction from the path, last when it is past the taper in, a quarter of the brush and 60 ms (500 ms at most).
// pointed: the strand brush's taper curve. taper_in, OPENING_WIDTHS: how far it tapers in, 0.8 brush sizes past the setting so its tuft opens to a point.
// Wet::begin maps the brush to etc_ink settings; coating hides bare pores; strands print to a hard edge (gradient, pinning), softened by low hardness and by paper that bleeds; far-spreading paper frays along its fibres (wick, runs); sized paper breaks dry hairs up on its tooth. hold turns strands 90° from Direction so the hairs trail the hand, and gives the sheet the pen's lean.
// Wet::begin, add_wet, reopen and tick are timed as wet.begin, wet.add, wet.open and wet.step (etc_ink::profile).
// Wet::changed, since, note, take_changed, keep: the pixels that look different since the app was told, and since the opening's sheet; after a stroke is kept, those still wet.
// Wet::dry_ahead, within, BEHIND_MS: a pause's drying done during the pause, 120 ms behind it, and whether it went no further than the next stroke wants.
// Wet::preview, show, bake, FEW_ROWS: a pixel, the live layer and the kept pixels, rows side by side when there are 24 or more.
// Wet retains a sheet and the pixels under its wash. Stock samples document-space fibres and the seed-resolved paper sheet (relief, emboss).
