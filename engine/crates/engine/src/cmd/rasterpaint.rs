//! Raster painting: the app's Brush tool paints into **splotches** (paint blocks), embedded images
//! on the canvas whose pixels it paints with round dabs, as a raster painting app's brush does.
//! Nothing it paints is vector art.
//!
//! - A splotch is an image object whose image key starts with [`BLOCK_KEY_PREFIX`]. It keeps the
//!   resolution it was started at: the zoom of the view, in pixels per point.
//! - When the pen goes down ([`begin`]) the stroke's splotch is ready at once: the view's frame
//!   plus a buffer ([`BUFFER_SHARE`] of it on each side). It is the top object of the layer
//!   new art goes into when that is a splotch covering the view at a resolution within
//!   [`ZOOM_TOLERANCE`] of the zoom, else a new one above what the layer holds. A locked splotch is
//!   always the one painted; when the view goes past it, it grows to take in the view's frame and
//!   buffer (up to [`MAX_SIDE`] pixels a side and [`MAX_PIXELS`] in all).
//! - The brush's size is in screen pixels, or with a locked splotch in the splotch's own pixels, so
//!   it no longer changes with the zoom.
//! - The stroke is painted dab by dab as the pen moves ([`Stroke::add`]) into its own layer, which
//!   the app draws over the canvas while the stroke lasts ([`Stroke::layer_pixels`]). Within a
//!   stroke the dabs build up by their flow and never past its opacity. On release
//!   ([`Stroke::finish`]) the layer is laid over the splotch's pixels as one undo step.
//! - Ink (all off by default): the pen's speed can thin the dabs and lower their flow; a stroke can
//!   taper in and out over set lengths, with its last stretch held back until release so the end
//!   tapers ([`Stroke::finish`]); streamline smooths the pen's path; the dab can take the shape of a
//!   bristle tip ([`inkmaps`]) turned by the stroke's direction or the pen's tilt; a paper grain
//!   fixed to the canvas can thin its ink; with dryness the tip's bristles run out of ink along the
//!   stroke, faster when quick and light, leaving white streaks; wet edges leave the stroke's edges
//!   darker than its middle; and the pen's pressure can set each dab's flow and opacity.
//! - Wet ink (`inkLoad` above 0, [`inkflow`], `docs/inkmodel.md`): each dab adds ink to a source
//!   reservoir, which diffuses into the paper along its capillaries (Wang & Rokne 2007); the fibres
//!   take up its carbon as it runs, and what is left deposits when it dries. Time moves it on ([`Stroke::add`],
//!   [`Stroke::tick`]); on release it settles ([`Stroke::finish`]).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

use serde_json::{Value, json};
use vectorcraft_color::Paint;
use vectorcraft_doc::paper::PaperStock;
use vectorcraft_doc::{ImageBlob, ImageObject, Node, NodeId, NodeKind};
use vectorcraft_geom::{Affine, Point, Rect};

use super::{CommandSpec, Result, Session, bad, cmd, has_doc};

mod bristle;
mod inkflow;
mod inkmaps;

pub use inkflow::{InkParams, InkSim, Wetted};

/// The image key prefix that marks a splotch.
pub const BLOCK_KEY_PREFIX: &str = "paint-block-";

/// The most pixels a splotch may have on a side.
pub const MAX_SIDE: u32 = 16_384;

/// The most pixels a splotch may have in all.
pub const MAX_PIXELS: u64 = 64 * 1024 * 1024;

/// The resolutions a new splotch may have, in pixels per point.
pub const RESOLUTIONS: (f64, f64) = (0.25, 64.0);

/// The buffer round the view's frame a splotch takes in: this share of the view's width (and
/// height) on each side. It also lets the view jitter that far while a splotch is reused.
pub const BUFFER_SHARE: f64 = 0.1;

/// How far the zoom may be from a splotch's resolution (as a share of it) for the splotch to be
/// painted again without the lock.
pub const ZOOM_TOLERANCE: f64 = 0.05;

/// The time between two pen samples when they carry none, in milliseconds (a 120 Hz pen).
const DEFAULT_SAMPLE_MS: f64 = 8.0;

/// The pen speed that counts as fast, in screen pixels a millisecond: speed dynamics reach their
/// full effect there.
const FAST_SPEED: f64 = 2.5;

/// How many bristles a dry brush's tip has across it.
const BRISTLES: usize = 24;

/// The paper grain's pixels at 100 % scale, in document points.
const GRAIN_POINTS: f64 = 0.5;

/// The thinnest a taper leaves a dab, as a share of its size.
const TAPER_MIN: f64 = 0.05;

/// The most steps wet ink runs to settle on release.
const SETTLE_STEPS: u32 = 6000;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "paint.stroke",
        "Brush Stroke",
        [],
        None,
        "{points: [[x, y] | [x, y, pressure 0..1]…] (document points), view: {x, y, width, height} (the view's frame, document points), zoom: screen pixels per point (0.25–64 for a new splotch's resolution), locked?: id (the locked splotch: always painted, grown to take in the view), size: screen px (20; 0.5–5000, the dab's diameter; with locked: the splotch's pixels), hardness?: % (100), spacing?: % (25; 1–1000 of the dab's diameter; wet strands: 1 is an unbroken stroke), flow?: % (100; 1–100), opacity?: % (100; 1–100), pressureSize?: bool (true), color?: \"#rrggbb\" (default: the stroke colour, else the fill colour, else black), speedSize?: % (0–100, how much speed thins the dabs; it and the settings after it are off by default), speedFlow?: % (0–100, how much speed lowers their flow), taperIn?, taperOut?: screen px (0–2000, the lengths the stroke tapers over), streamline?: % (0–95, smoothing of the pen's path), pressureFlow?, pressureOpacity?: % (0–100, how much light pressure lowers each dab's flow and opacity), tip?: round|bristle, bristleCount?: integer (1–512, enables wet strands), bristleLength?, bristleStiffness?: % (100; 25–300, the strands' hair length and stiffness), tipAngleFrom?: fixed|direction|tilt, tipAngle?: degrees, tipRoundness?: % (5–100), grain?: none|paper, grainScale?: % (10–1000), grainStrength?: % (0–100), dryness?: % (0–100, how fast the bristles run dry), wetEdges?: % (0–100), inkPaper?: document|soft|xuan|gold|yunlong|cotton|fine|felt, inkLoad?: % (0–100, the water a dab lays for wet ink, 0 off; shown as Water load), momentum?: % (wet bristle motion, 100), inkDensity? (shown as Ink load), absorbency?, spread?, feathering?, fixing?, granulation?, drying?: % (default: the paper's own), darkEdge?: % (docs/inkmodel.md)}; a point may also carry [x, y, pressure, time ms, tiltX, tiltY (degrees)] paint one whole stroke as the Brush tool does (begin, add, finish), one undo step → {id, created: bool, width, height}",
        has_doc,
        stroke_cmd
    )]
}

/// A stroke's brush: the round brush's settings and the ink settings (shares 0..1 unless noted).
#[derive(Clone, Debug)]
struct Brush {
    size: f64,
    hardness: f64,
    spacing: f64,
    flow: f64,
    opacity: f64,
    pressure_size: bool,
    color: [f64; 3],
    /// How much speed thins the dabs and lowers their flow.
    speed_size: f64,
    speed_flow: f64,
    /// The lengths the stroke tapers in and out over, screen pixels.
    taper_in: f64,
    taper_out: f64,
    /// How much of the pen's path the stroke lags behind to smooth it.
    streamline: f64,
    /// How much light pressure lowers each dab's flow and opacity.
    pressure_flow: f64,
    pressure_opacity: f64,
    tip: Tip,
    angle_from: AngleFrom,
    /// The tip's angle (radians) and roundness.
    angle: f64,
    roundness: f64,
    /// The paper grain's scale and strength, when on.
    grain: Option<(f64, f64)>,
    /// How fast the bristles run dry, and how dark the wet edges are.
    dryness: f64,
    wet_edges: f64,
    /// Wet ink on absorbent paper, when on (`inkLoad` above 0).
    bristle_count: Option<usize>,
    /// Strand hair length and bending stiffness relative to the defaults (1 = neutral).
    bristle_length: f64,
    bristle_stiffness: f64,
    ink: Option<InkParams>,
}

/// A dab's shape: round (soft by its hardness) or the bristle tip ([`inkmaps::bristle_tip`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tip {
    Round,
    Bristle,
}

/// What turns the tip: its own angle, the stroke's direction, or the pen's tilt.
#[derive(Clone, Copy, Debug, PartialEq)]
enum AngleFrom {
    Fixed,
    Direction,
    Tilt,
}

/// One pen sample: where (document points), its pressure, when (milliseconds) and the pen's tilt
/// (degrees, document axes), when known.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub at: Point,
    pub pressure: f64,
    pub time: Option<f64>,
    pub tilt: Option<(f64, f64)>,
}

/// One dab as placed: its centre (splotch pixels), radius before any taper, the tip's angle and the
/// stroke's direction (radians), its flow, the opacity it builds towards, how far along the stroke
/// it is (screen pixels), and for a dry brush each bristle's ink then.
#[derive(Clone, Debug)]
struct Dab {
    c: Point,
    r: f64,
    angle: f64,
    dir: f64,
    flow: f64,
    ceiling: f64,
    along: f64,
    ink: Option<Vec<f32>>,
    /// The brush's ink left when it was placed (1 without dryness), for wet ink.
    left: f32,
}

/// A choice `key` of `p` among `names` (`default` when absent or null) → its index.
fn choice(p: &Value, key: &str, names: &[&str], default: usize, c: &str) -> Result<usize> {
    match p.get(key).filter(|v| !v.is_null()) {
        None => Ok(default),
        Some(v) => v.as_str().and_then(|t| names.iter().position(|n| *n == t)).ok_or_else(|| bad(c, format!("`{key}` must be one of {}", names.join(", ")))),
    }
}

/// A number `key` of `p` within `range` (`default` when absent or null).
fn number(p: &Value, key: &str, default: f64, (lo, hi): (f64, f64), c: &str) -> Result<f64> {
    match p.get(key).filter(|v| !v.is_null()) {
        None => Ok(default),
        Some(v) => v.as_f64().filter(|n| (lo..=hi).contains(n)).ok_or_else(|| bad(c, format!("`{key}` must be a number from {lo} to {hi}"))),
    }
}

/// Pen samples `[[x, y, pressure?, time?, tiltX?, tiltY?]…]` (pressure 1 when not given; time in
/// milliseconds; tilt in degrees, document axes; any may be null).
pub fn points_of(list: &Value, c: &str) -> Result<Vec<Sample>> {
    let list = list.as_array().ok_or_else(|| bad(c, "`points` must be a list of [x, y, pressure?, time?, tiltX?, tiltY?]"))?;
    list.iter()
        .map(|e| {
            let a = e.as_array().ok_or_else(|| bad(c, "each point is [x, y, pressure?, time?, tiltX?, tiltY?]"))?;
            let n = |i: usize| a.get(i).and_then(Value::as_f64).filter(|v| v.is_finite());
            let (x, y) = n(0).zip(n(1)).ok_or_else(|| bad(c, "a point's x and y must be numbers"))?;
            Ok(Sample { at: Point::new(x, y), pressure: n(2).unwrap_or(1.0).clamp(0.0, 1.0), time: n(3), tilt: n(4).zip(n(5)) })
        })
        .collect()
}

/// The colour `p` gives (`#rrggbb`), else the current stroke colour, else the fill colour, else black.
fn color(s: &Session, p: &Value, c: &str) -> Result<[f64; 3]> {
    if let Some(v) = p.get("color").filter(|v| !v.is_null()) {
        let hex = v.as_str().and_then(|t| t.strip_prefix('#')).filter(|h| h.len() == 6 && h.chars().all(|ch| ch.is_ascii_hexdigit()));
        let hex = hex.ok_or_else(|| bad(c, "`color` must be \"#rrggbb\""))?;
        let byte = |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
        return Ok([byte(0), byte(2), byte(4)]);
    }
    let solid = |paint: &Paint| match paint {
        Paint::Solid { color, .. } => Some(color.to_rgb()),
        _ => None,
    };
    let rgb = solid(&s.paint.stroke).or_else(|| solid(&s.paint.fill)).unwrap_or([0.0, 0.0, 0.0]);
    Ok(rgb.map(f64::from))
}

/// A rectangle `{x, y, width, height}` (width and height above 0).
fn rect_of(v: Option<&Value>, key: &str, c: &str) -> Result<Rect> {
    let v = v.ok_or_else(|| bad(c, format!("`{key}` is needed: {{x, y, width, height}}")))?;
    let n = |k: &str| v.get(k).and_then(Value::as_f64).filter(|n| n.is_finite());
    match (n("x"), n("y"), n("width").filter(|w| *w > 0.0), n("height").filter(|h| *h > 0.0)) {
        (Some(x), Some(y), Some(w), Some(h)) => Ok(Rect::new(x, y, x + w, y + h)),
        _ => Err(bad(c, format!("`{key}` must be {{x, y, width, height}}, with a size above 0"))),
    }
}

/// Whether `n` is a splotch: (its image key, pixel size, pixels → document map).
pub fn block_of(n: &Node) -> Option<(&str, u32, u32, Affine)> {
    match &n.kind {
        NodeKind::Image(im) if im.key.starts_with(BLOCK_KEY_PREFIX) && im.link.is_none() => Some((&im.key, im.width, im.height, im.xf)),
        _ => None,
    }
}

/// A splotch's pixels per point.
fn resolution_of(xf: Affine) -> f64 {
    let c = xf.as_coeffs();
    1.0 / c[0].hypot(c[1]).max(1e-12)
}

/// The document area a splotch of `w` × `h` pixels placed by `xf` covers.
fn area_of(w: u32, h: u32, xf: Affine) -> Rect {
    xf.transform_rect_bbox(Rect::new(0.0, 0.0, f64::from(w), f64::from(h)))
}

/// The top object of `parent`, where new art goes, when it is an editable splotch that covers `view`
/// at a resolution within [`ZOOM_TOLERANCE`] of `zoom` and is [`paintable`]. One under other art is
/// not reused: the stroke would land beneath what was drawn before it.
fn reusable(doc: &vectorcraft_doc::Document, parent: Option<NodeId>, view: Rect, zoom: f64) -> Option<NodeId> {
    let eps = 1e-6;
    let n = doc.children(parent)?.last()?;
    let (_, w, h, xf) = block_of(n)?;
    let a = area_of(w, h, xf);
    let covers = a.x0 <= view.x0 + eps && a.y0 <= view.y0 + eps && a.x1 + eps >= view.x1 && a.y1 + eps >= view.y1;
    let fits = covers && (resolution_of(xf) / zoom - 1.0).abs() <= ZOOM_TOLERANCE;
    (fits && doc.is_editable(n.id) && paintable(doc, n.id)).then_some(n.id)
}

/// Whether splotch `id` can take a stroke now: while a mask (a pattern, a symbol) is edited, only
/// what is in its editing layer.
fn paintable(doc: &vectorcraft_doc::Document, id: NodeId) -> bool {
    super::shaper::editing_layer(doc).is_none_or(|layer| doc.ancestry(id).is_some_and(|a| a.contains(&layer)))
}

/// The pixels of a splotch's image `bytes` that hold paint (x0, y0, x1, y1), or `None` when none
/// do. Kept while the image is, so it is decoded once.
fn painted_box(bytes: &Arc<Vec<u8>>) -> Option<[u32; 4]> {
    type Kept = Vec<(Weak<Vec<u8>>, Option<[u32; 4]>)>;
    static KEPT: Mutex<Kept> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|(of, _)| of.strong_count() > 0);
    if let Some((_, found)) = kept.iter().find(|(of, _)| std::ptr::eq(of.as_ptr(), Arc::as_ptr(bytes))) {
        return *found;
    }
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let mut found: Option<[u32; 4]> = None;
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 0 {
            found = union(found, Some([x, y, x + 1, y + 1]));
        }
    }
    kept.push((Arc::downgrade(bytes), found));
    found
}

/// `doc` with each splotch cut to its paint, one without paint hidden, for measuring the art: a
/// splotch is as large as the view it was painted in.
pub(crate) fn cut_to_paint(doc: &vectorcraft_doc::Document) -> std::borrow::Cow<'_, vectorcraft_doc::Document> {
    let mut cuts = Vec::new();
    doc.walk(|n| {
        if let Some((key, _, _, xf)) = block_of(n)
            && let Some(blob) = doc.images.get(key)
        {
            cuts.push((n.id, xf, painted_box(&blob.bytes)));
        }
    });
    if cuts.is_empty() {
        return std::borrow::Cow::Borrowed(doc);
    }
    let mut cut = doc.clone();
    for (id, xf, paint) in cuts {
        let Some(n) = cut.node_mut(id) else { continue };
        match (paint, &mut n.kind) {
            (Some([x0, y0, x1, y1]), NodeKind::Image(im)) => {
                im.xf = xf * Affine::translate((f64::from(x0), f64::from(y0)));
                (im.width, im.height) = (x1 - x0, y1 - y0);
            }
            _ => n.visible = false,
        }
    }
    std::borrow::Cow::Owned(cut)
}

/// How much of a dab of `radius` pixels covers a pixel `d` pixels from its centre, at `hardness` 0..1.
fn dab_cover(d: f64, radius: f64, hardness: f64) -> f64 {
    if d >= radius + 0.5 {
        return 0.0;
    }
    let solid = radius * hardness;
    if hardness >= 0.999 || d <= solid {
        // The solid part, its edge antialiased over a pixel.
        return (radius - d + 0.5).clamp(0.0, 1.0);
    }
    let t = ((d - solid) / (radius - solid).max(1e-9)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// What a splotch's image key is followed by to name its paper memory in `Document::images`.
const WETTED_SUFFIX: &str = "~wet";

/// A splotch's decoded pixels kept between strokes, so painting the same splotch again doesn't
/// decode it again: its image key, the image bytes they were decoded from, and the pixels; and its
/// paper memory's image bytes and pixels, if it has one.
pub struct Decoded {
    /// The wet sheet as the stroke left it, and as it has dried since ([`Decoded::take_drying`]).
    wet: Option<bristle::Wet>,
    drying: Option<bristle::Wet>,
    pub key: String,
    pub bytes: Arc<Vec<u8>>,
    pub pixels: image::RgbaImage,
    pub wetted: Option<(Arc<Vec<u8>>, Arc<Vec<u8>>)>,
}

impl Decoded {
    /// Take the retained ink out to dry through the pause after its stroke; `None` when it is dry,
    /// when there is none, or once the splotch's pixels in `doc` are no longer the ones kept (undo).
    pub fn take_drying(&mut self, doc: &vectorcraft_doc::Document) -> Option<Drying> {
        let kept = self.wet.as_ref().filter(|w| !w.dry())?;
        if !doc.images.get(&self.key).is_some_and(|blob| Arc::ptr_eq(&self.bytes, &blob.bytes)) {
            self.drying = None;
            return None;
        }
        Some(Drying(self.drying.take().unwrap_or_else(|| kept.clone()), self.bytes.clone()))
    }
    /// Put it back, unless another stroke was kept meanwhile.
    pub fn put_drying(&mut self, drying: Drying) {
        if Arc::ptr_eq(&self.bytes, &drying.1) {
            self.drying = Some(drying.0);
        }
    }
}
/// A stroke's retained ink on its way through the pause after it, and the splotch bytes it is of.
pub struct Drying(bristle::Wet, Arc<Vec<u8>>);
impl Drying {
    /// Dry on, up to `ms` after the stroke was kept, until `enough` says so → whether there is more
    /// to do now, and whether the ink is dry.
    pub fn run(&mut self, ms: f64, enough: impl FnMut() -> bool) -> (bool, bool) {
        let more = self.0.dry_ahead(ms, enough);
        (more, self.0.dry())
    }
}

/// The paper memories ([`Wetted`]) of the splotches in `layer` (`None`: the document's top
/// level): where water has been on the layer. `cache` saves decoding the last splotch's again.
fn wetted_of(doc: &vectorcraft_doc::Document, layer: Option<NodeId>, cache: Option<&Decoded>) -> Vec<Wetted> {
    let Some(children) = doc.children(layer) else { return Vec::new() };
    children
        .iter()
        .filter_map(|n| {
            let (_, w, h, xf) = block_of(n)?;
            let blob = doc.images.get(n.extras().wetted.as_deref()?)?;
            let pixels = match cache.and_then(|c| c.wetted.as_ref()).filter(|(bytes, _)| Arc::ptr_eq(bytes, &blob.bytes)) {
                Some((_, px)) => px.clone(),
                None => Arc::new(image::load_from_memory(&blob.bytes).ok()?.to_luma8().into_raw()),
            };
            (pixels.len() == (w as usize) * (h as usize)).then(|| Wetted { pixels, w, h, to_px: xf.inverse() })
        })
        .collect()
}

/// A stroke being painted ([`begin`]), from the pen going down to [`Stroke::finish`].
pub struct Stroke {
    /// The splotch painted, or `None` for a new one.
    target: Option<NodeId>,
    /// Its image key (`None`: new).
    key: Option<String>,
    /// Its pixels → document map, size, and pixels before the stroke (grown as needed).
    xf: Affine,
    w: u32,
    h: u32,
    base: image::RgbaImage,
    /// How much of each pixel the stroke covers, 0..1.
    cover: Vec<f32>,
    brush: Brush,
    /// The splotch's pixels per screen pixel of brush size.
    size_scale: f64,
    /// The last point painted (splotch pixels, pressure) and how far past its last dab it is.
    last: Option<(Point, f64)>,
    carry: f64,
    /// The pixels the stroke has painted so far: x0, y0, x1, y1.
    painted: Option<[u32; 4]>,
    /// The stroke's last stretch (`taper_out` long), held back so it can taper on release: its
    /// dabs, painted afresh into `tail_cover` at each step, and the pixels they covered.
    tail: VecDeque<Dab>,
    tail_cover: Vec<f32>,
    tail_box: Option<[u32; 4]>,
    /// The strand brush's held stretch, and its opening while that is still repainted.
    wet_tail: VecDeque<bristle::Held>,
    opening: Option<bristle::Opening>,
    /// The last sample's time on the sheet's clock.
    wet_time: Option<f64>,
    /// The time since the last stroke was kept (ms), when the caller keeps it: the sheet's ink moves
    /// on by it as the stroke starts.
    idle: Option<f64>,
    /// The streamlined position (splotch pixels), and the last raw sample (splotch pixels, time,
    /// pressure, tilt).
    smooth: Option<Point>,
    last_raw: Option<(Point, Option<f64>, f64, Option<(f64, f64)>)>,
    /// The pen's speed (screen pixels a millisecond, smoothed), the length painted so far (screen
    /// pixels), the stroke's direction (radians) and the pen's tilt.
    speed: f64,
    along: f64,
    dir: f64,
    tilt: Option<(f64, f64)>,
    /// A dry brush's ink left, 1 to 0, and each bristle's (the reserve it runs dry at, its strength).
    reserve: f64,
    bristles: Vec<(f64, f64)>,
    /// The stroke's wet ink, with wet ink on, and the last sample's time (ms) it has moved on to.
    wet: Option<bristle::Wet>,
    sim: Option<InkSim>,
    sim_time: Option<f64>,
    /// The splotch's paper memory (`w` × `h`, 0..255), grown with it: where water has been.
    /// `None`: it has none and the stroke lays no water.
    wetted: Option<Vec<u8>>,
}

/// Smoothstep of `t`, clamped to 0..1.
fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A dry brush's bristle `u` across the tip (−1..1) from each bristle's `ink`, between bristles blended.
fn bristle_at(ink: &[f32], u: f64) -> f64 {
    let x = ((u.clamp(-1.0, 1.0) + 1.0) / 2.0 * (ink.len() as f64 - 1.0)).max(0.0);
    let i = (x.floor() as usize).min(ink.len() - 1);
    let j = (i + 1).min(ink.len() - 1);
    let t = x - x.floor();
    f64::from(ink[i]) * (1.0 - t) + f64::from(ink[j]) * t
}

/// Paint `dab` into `buf` (`w` × `h` splotch pixels placed by `xf`) at `scale` of its radius,
/// building towards its opacity → the pixels touched (x0, y0, x1, y1).
fn paint_dab(buf: &mut [f32], w: u32, h: u32, xf: Affine, b: &Brush, d: &Dab, scale: f64, mut sim: Option<&mut InkSim>) -> Option<[u32; 4]> {
    let r = (d.r * scale).max(0.5);
    let c = d.c;
    let (bx0, by0) = ((c.x - r - 1.0).floor().max(0.0) as u32, (c.y - r - 1.0).floor().max(0.0) as u32);
    let (bx1, by1) = (((c.x + r + 1.0).ceil().max(0.0) as u32).min(w), ((c.y + r + 1.0).ceil().max(0.0) as u32).min(h));
    if bx0 >= bx1 || by0 >= by1 {
        return None;
    }
    let (sa, ca) = d.angle.sin_cos();
    let (sd, cd) = d.dir.sin_cos();
    let tip = (b.tip == Tip::Bristle).then(inkmaps::bristle_tip);
    let grain = b.grain.map(|g| (inkmaps::paper_grain(), g));
    let roundness = b.roundness.max(0.05);
    if let Some(sim) = sim.as_deref_mut() {
        sim.reach(bx0, by0, bx1, by1);
    }
    for y in by0..by1 {
        for x in bx0..bx1 {
            let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let (dx, dy) = (px - c.x, py - c.y);
            // Across the tip, turned by its angle and squeezed by its roundness.
            let lx = dx * ca + dy * sa;
            let ly = (-dx * sa + dy * ca) / roundness;
            // How strongly the dab paints here, and the most ink it can leave. The texture (the
            // bristle tip, the paper grain, dry bristles) caps the ink rather than thinning each
            // dab, so it survives dabs laid closely over each other.
            let (mut v, mut target) = match tip {
                Some(t) => {
                    let shape = inkmaps::sample_tip(t, lx / r, ly / r);
                    (if shape > 0.0 { d.flow } else { 0.0 }, d.ceiling * shape)
                }
                None => (dab_cover(lx.hypot(ly), r, b.hardness) * d.flow, d.ceiling),
            };
            if v <= 0.0 {
                continue;
            }
            if let Some((g, (gs, strength))) = grain {
                let at = xf * Point::new(px, py);
                let gv = inkmaps::sample_grain(g, at.x / (GRAIN_POINTS * gs), at.y / (GRAIN_POINTS * gs));
                target *= 1.0 - strength * (1.0 - gv);
            }
            if let Some(ink) = &d.ink {
                // Across the stroke, from one side of the tip to the other.
                let left = bristle_at(ink, (-dx * sd + dy * cd) / r);
                target *= left;
                v *= left.sqrt();
            }
            let m = &mut buf[(y as usize) * (w as usize) + x as usize];
            if f64::from(*m) < target {
                let before = *m;
                *m += (v * (target - f64::from(*m))) as f32;
                // Wet ink: the dab lays water and pigment where it covers more.
                if let Some(sim) = sim.as_deref_mut() {
                    sim.deposit(x, y, *m - before, d.left);
                }
            }
        }
    }
    Some([bx0, by0, bx1, by1])
}

/// The union of two pixel boxes (x0, y0, x1, y1).
fn union(a: Option<[u32; 4]>, b: Option<[u32; 4]>) -> Option<[u32; 4]> {
    match (a, b) {
        (Some([a0, a1, a2, a3]), Some([b0, b1, b2, b3])) => Some([a0.min(b0), a1.min(b1), a2.max(b2), a3.max(b3)]),
        (x, None) => x,
        (None, y) => y,
    }
}

/// Get a stroke ready as the pen goes down: its splotch (reused, locked or new, see the module
/// notes) with its pixels, `cache` saving their decoding when it holds them. `p` as `paint.stroke`
/// takes it, without `points`.
pub fn begin(s: &Session, p: &Value, cache: Option<&Decoded>) -> Result<Stroke> {
    const C: &str = "paint.stroke";
    let brush = Brush {
        size: number(p, "size", 20.0, (0.5, 5000.0), C)?,
        hardness: number(p, "hardness", 100.0, (0.0, 100.0), C)? / 100.0,
        spacing: number(p, "spacing", 25.0, (1.0, 1000.0), C)? / 100.0,
        flow: number(p, "flow", 100.0, (1.0, 100.0), C)? / 100.0,
        opacity: number(p, "opacity", 100.0, (1.0, 100.0), C)? / 100.0,
        pressure_size: p.get("pressureSize").and_then(Value::as_bool).unwrap_or(true),
        color: color(s, p, C)?,
        speed_size: number(p, "speedSize", 0.0, (0.0, 100.0), C)? / 100.0,
        speed_flow: number(p, "speedFlow", 0.0, (0.0, 100.0), C)? / 100.0,
        taper_in: number(p, "taperIn", 0.0, (0.0, 2000.0), C)?,
        taper_out: number(p, "taperOut", 0.0, (0.0, 2000.0), C)?,
        streamline: number(p, "streamline", 0.0, (0.0, 95.0), C)? / 100.0,
        pressure_flow: number(p, "pressureFlow", 0.0, (0.0, 100.0), C)? / 100.0,
        pressure_opacity: number(p, "pressureOpacity", 0.0, (0.0, 100.0), C)? / 100.0,
        tip: [Tip::Round, Tip::Bristle][choice(p, "tip", &["round", "bristle"], 0, C)?],
        angle_from: [AngleFrom::Fixed, AngleFrom::Direction, AngleFrom::Tilt][choice(p, "tipAngleFrom", &["fixed", "direction", "tilt"], 0, C)?],
        angle: number(p, "tipAngle", 0.0, (-360.0, 360.0), C)?.to_radians(),
        roundness: number(p, "tipRoundness", 100.0, (5.0, 100.0), C)? / 100.0,
        grain: match choice(p, "grain", &["none", "paper"], 0, C)? {
            0 => None,
            _ => Some((number(p, "grainScale", 100.0, (10.0, 1000.0), C)? / 100.0, number(p, "grainStrength", 60.0, (0.0, 100.0), C)? / 100.0)),
        },
        dryness: number(p, "dryness", 0.0, (0.0, 100.0), C)? / 100.0,
        wet_edges: number(p, "wetEdges", 0.0, (0.0, 100.0), C)? / 100.0,
        bristle_count: if p.get("bristleCount").is_some_and(|v| !v.is_null()) {
            Some(number(p, "bristleCount", 64., (1., 512.), C)?.round() as usize)
        } else { None },
        bristle_length: number(p, "bristleLength", 100.0, (25.0, 300.0), C)? / 100.0,
        bristle_stiffness: number(p, "bristleStiffness", 100.0, (25.0, 300.0), C)? / 100.0,
        ink: None,
    };
    let mut brush = brush;
    let load = number(p, "inkLoad", 0.0, (0.0, 100.0), C)? / 100.0;
    if load > 0.0 {
        let pc = |k: &str, d: f64| number(p, k, d, (0.0, 100.0), C).map(|v| v / 100.0);
        let stock = match p.get("inkPaper").and_then(Value::as_str).unwrap_or("document") {
            "document" => s.doc()?.doc.setup.paper.unwrap_or(PaperStock::Soft),
            name => serde_json::from_value::<PaperStock>(json!(name)).map_err(|_| bad(C, "unknown ink paper"))?,
        };
        let paper = if p.get("inkPaper").and_then(Value::as_str).is_none_or(|n| n == "document") { s.doc()?.doc.setup.paper_ink() } else { stock.ink() };
        brush.ink = Some(InkParams {
            stock,
            seed: s.doc()?.doc.setup.paper_seed,
            load,
            density: pc("inkDensity", 80.0)?,
            absorbency: pc("absorbency", paper.absorbency)?,
            spread: pc("spread", paper.spread)?,
            feathering: pc("feathering", paper.feathering)?,
            fixing: pc("fixing", paper.fixing)?,
            granulation: pc("granulation", paper.granulation)?,
            drying: pc("drying", paper.drying)?,
            dark_edge: pc("darkEdge", 30.0)?,
            color: brush.color,
        });
    }
    // Each bristle runs dry at its own point and prints at its own strength.
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let bristles = if brush.dryness > 0.0 { (0..BRISTLES).map(|_| (next() * 0.85, 0.8 + 0.2 * next())).collect() } else { Vec::new() };
    let view = rect_of(p.get("view"), "view", C)?;
    let zoom = number(p, "zoom", 1.0, (1e-6, 1e6), C)?;
    let frame = view.inflate(view.width() * BUFFER_SHARE, view.height() * BUFFER_SHARE);
    let doc = &s.doc()?.doc;
    let locked = match p.get("locked").filter(|v| !v.is_null()) {
        Some(v) => {
            let id = NodeId(v.as_u64().ok_or_else(|| bad(C, "`locked` must be an object id"))?);
            doc.node(id).and_then(block_of).ok_or_else(|| bad(C, format!("{} is not a paint splotch", id.0)))?;
            // A mask being painted takes the stroke, not the canvas locked outside it.
            Some(id).filter(|id| paintable(doc, *id))
        }
        None => None,
    };
    let target = locked.or_else(|| reusable(doc, s.doc().ok()?.target_parent().ok()?, view, zoom));
    let (key, old, xf) = match target.and_then(|id| doc.node(id)).and_then(block_of) {
        Some((key, w, h, xf)) => {
            let blob = doc.images.get(key).ok_or_else(|| bad(C, "the paint splotch's pixels are missing"))?;
            let img = match cache.filter(|c| c.key == key && Arc::ptr_eq(&c.bytes, &blob.bytes)) {
                Some(c) => c.pixels.clone(),
                None => image::load_from_memory(&blob.bytes).map_err(|e| bad(C, format!("the paint splotch can't be read: {e}")))?.to_rgba8(),
            };
            if img.width() != w || img.height() != h {
                return Err(bad(C, "the paint splotch's pixels don't match its size"));
            }
            (Some(key.to_string()), img, xf)
        }
        None => {
            let res = zoom.clamp(RESOLUTIONS.0, RESOLUTIONS.1);
            let origin = Point::new((frame.x0 * res).floor() / res, (frame.y0 * res).floor() / res);
            (None, image::RgbaImage::new(0, 0), Affine::translate(origin.to_vec2()) * Affine::scale(1.0 / res))
        }
    };
    let (old_xf, old_w, old_h) = (xf, old.width(), old.height());
    // A new splotch takes in the frame; a locked one grows to take it in when the view goes past it.
    let needed = if target.is_none() || locked.is_some() { Some(xf.inverse().transform_rect_bbox(frame)) } else { None };
    let (x0, y0, x1, y1) = match needed {
        Some(b) => (b.x0.floor().min(0.0), b.y0.floor().min(0.0), b.x1.ceil().max(f64::from(old.width())), b.y1.ceil().max(f64::from(old.height()))),
        None => (0.0, 0.0, f64::from(old.width()), f64::from(old.height())),
    };
    let (w, h) = ((x1 - x0) as u64, (y1 - y0) as u64);
    if w > u64::from(MAX_SIDE) || h > u64::from(MAX_SIDE) || w * h > MAX_PIXELS {
        return Err(bad(C, if locked.is_some() { "the locked canvas would grow too large: unlock it, or move the view back over it" } else { "the view takes in too much to paint on: zoom in" }));
    }
    let (w, h) = (w.max(1) as u32, h.max(1) as u32);
    let base = if (x0, y0, u64::from(w), u64::from(h)) == (0.0, 0.0, u64::from(old.width()), u64::from(old.height())) {
        old
    } else {
        let mut grown = image::RgbaImage::new(w, h);
        image::imageops::replace(&mut grown, &old, -(x0 as i64), -(y0 as i64));
        grown
    };
    let xf = xf * Affine::translate((x0, y0));
    let on_screen = resolution_of(xf) / zoom;
    let size_scale = if locked.is_some() { 1.0 } else { on_screen };
    let tail_cover = if brush.taper_out > 0.0 && brush.bristle_count.is_none() { vec![0.0; (w as usize) * (h as usize)] } else { Vec::new() };
    // Where water has been on the layer, which the wet ink wicks along; the splotch's own memory,
    // grown with it, takes in what this stroke's water does.
    let layer = match target {
        Some(id) => doc.parent_of(id),
        None => s.doc()?.target_parent().ok().flatten(),
    };
    let sources = wetted_of(doc, layer, cache);
    let own = target.and_then(|id| doc.node(id)).and_then(|n| {
        let blob = doc.images.get(n.extras().wetted.as_deref()?)?;
        let _ = blob;
        sources.iter().find(|m| m.to_px == old_xf.inverse() && m.w == old_w && m.h == old_h)
    });
    let wetted = match own {
        Some(m) => {
            let mut grown = vec![0u8; (w as usize) * (h as usize)];
            for y in 0..m.h {
                let gy = i64::from(y) - y0 as i64;
                for x in 0..m.w {
                    let gx = i64::from(x) - x0 as i64;
                    if gx >= 0 && gy >= 0 && gx < i64::from(w) && gy < i64::from(h) {
                        grown[(gy as usize) * (w as usize) + gx as usize] = m.pixels[(y as usize) * (m.w as usize) + x as usize];
                    }
                }
            }
            Some(grown)
        }
        None => brush.ink.as_ref().map(|_| vec![0u8; (w as usize) * (h as usize)]),
    };
    let idle = p.get("idle").and_then(Value::as_f64).filter(|v| v.is_finite()).map(|v| v.max(0.0));
    // The ink as it has dried through the pause, when that went no further than this stroke wants.
    let prior = cache.filter(|c| key.as_ref() == Some(&c.key)
        && doc.images.get(&c.key).is_some_and(|blob| Arc::ptr_eq(&c.bytes, &blob.bytes)))
        .and_then(|c| c.drying.as_ref().filter(|w| idle.is_some_and(|ms| w.within(ms))).or(c.wet.as_ref()));
    let momentum = number(p, "momentum", 100.0, (0.0, 100.0), C)? / 100.0;
    let mut wet = bristle::Wet::begin(&brush, &base, xf, layer, prior, momentum);
    if let Some(wet) = &mut wet {
        wet.sheet.hold_brush(brush.size * size_scale / 2.0, on_screen);
    }
    let opening = wet.as_ref().filter(|_| brush.bristle_count.is_some()).map(|_| bristle::Opening::default());
    let sim = brush.ink.clone().filter(|_| wet.is_none()).map(|ink| InkSim::new(ink, w, h, xf, resolution_of(xf), sources));
    Ok(Stroke {
        target,
        key,
        xf,
        w,
        h,
        base,
        cover: if wet.is_some() { Vec::new() } else { vec![0.0; (w as usize) * (h as usize)] },
        brush,
        size_scale,
        last: None,
        carry: 0.0,
        painted: None,
        tail: VecDeque::new(),
        tail_cover,
        tail_box: None,
        wet_tail: VecDeque::new(),
        opening,
        wet_time: None,
        idle,
        smooth: None,
        last_raw: None,
        speed: 0.0,
        along: 0.0,
        dir: 0.0,
        tilt: None,
        reserve: 1.0,
        bristles,
        wet,
        sim,
        sim_time: None,
        wetted,
    })
}

impl Stroke {
    /// The splotch's document area, its size in pixels, and its id (`None`: new until the stroke
    /// finishes).
    pub fn frame(&self) -> (Rect, u32, u32, Option<NodeId>) {
        (area_of(self.w, self.h, self.xf), self.w, self.h, self.target)
    }

    /// A dab's radius in the splotch's pixels at `pressure`.
    fn radius(&self, pressure: f64) -> f64 {
        let b = &self.brush;
        (b.size * self.size_scale / 2.0 * if b.pressure_size { pressure } else { 1.0 }).max(0.5)
    }

    /// The speed this far, 0..1 of [`FAST_SPEED`].
    fn speed01(&self) -> f64 {
        (self.speed / FAST_SPEED).clamp(0.0, 1.0)
    }

    /// Place one dab at `c` (splotch pixels) with `pressure`, `step` screen pixels past the last
    /// one: its size, flow, opacity and angle from the brush's dynamics, a dry brush's ink spent.
    /// Held back in the tail while the brush tapers out, else painted.
    fn place(&mut self, c: Point, pressure: f64, step: f64) {
        let b = self.brush.clone();
        self.along += step;
        let fast = self.speed01();
        let mut r = self.radius(pressure) * (1.0 - b.speed_size * fast);
        if b.taper_in > 0.0 {
            r *= ease(self.along / b.taper_in).max(TAPER_MIN);
        }
        let flow = b.flow * (1.0 - b.pressure_flow * (1.0 - pressure)) * (1.0 - b.speed_flow * fast);
        let ceiling = 1.0 - b.pressure_opacity * (1.0 - pressure);
        let angle = match (b.angle_from, self.tilt) {
            (AngleFrom::Direction, _) => self.dir + b.angle,
            (AngleFrom::Tilt, Some((tx, ty))) if tx.hypot(ty) > 0.5 => ty.atan2(tx) + b.angle,
            _ => b.angle,
        };
        let ink = (b.dryness > 0.0).then(|| {
            // Ink runs out with length, faster when quick and light.
            self.reserve = (self.reserve - b.dryness * 0.0025 * step * (1.0 + 3.0 * fast) * (1.2 - pressure)).max(0.0);
            self.bristles.iter().map(|(dry_at, strength)| (((self.reserve - dry_at) / 0.12).clamp(0.0, 1.0) * strength) as f32).collect()
        });
        let dab = Dab { c, r: r.max(0.5), angle, dir: self.dir, flow, ceiling, along: self.along, ink, left: if b.dryness > 0.0 { self.reserve as f32 } else { 1.0 } };
        if b.taper_out > 0.0 {
            self.tail.push_back(dab);
        } else {
            let painted = paint_dab(&mut self.cover, self.w, self.h, self.xf, &self.brush, &dab, 1.0, self.sim.as_mut());
            self.painted = union(self.painted, painted);
        }
    }

    /// Lay dabs along from where the stroke got to on to `at` (splotch pixels) with `pressure`.
    fn walk_to(&mut self, at: Point, pressure: f64) {
        let Some((from, pf)) = self.last else {
            self.place(at, pressure, 0.0);
            self.last = Some((at, pressure));
            return;
        };
        let len = from.distance(at);
        if len > 1e-9 {
            self.dir = (at.y - from.y).atan2(at.x - from.x);
        }
        let mut along = -self.carry;
        loop {
            let t = if len > 0.0 { (along.max(0.0) / len).min(1.0) } else { 1.0 };
            let step = (self.brush.spacing * 2.0 * self.radius(pf + (pressure - pf) * t)).max(0.5);
            if along + step > len {
                self.carry = len - along;
                break;
            }
            along += step;
            let u = along / len;
            // Each dab is one step past the last.
            self.place(from.lerp(at, u), pf + (pressure - pf) * u, step / self.size_scale);
        }
        self.last = Some((at, pressure));
    }

    /// Paint the stroke on to `pts` (pen samples): streamlined, dabs spaced along it from where it
    /// got to. → the splotch pixels this call changed (x, y, width, height), if any.
    pub fn add(&mut self, pts: &[Sample]) -> Option<[u32; 4]> {
        let _t = etc_ink::profile::time(etc_ink::profile::Section::StrokeAdd);
        if self.wet.is_some() { return self.add_wet(pts); }
        let before = self.painted;
        self.painted = None;
        let to_px = self.xf.inverse();
        for s in pts {
            let raw = to_px * s.at;
            // The pen's speed in screen pixels a millisecond, smoothed.
            if let Some((prev, prev_time, ..)) = self.last_raw {
                let dt = match (s.time, prev_time) {
                    (Some(a), Some(b)) if a > b => a - b,
                    _ => DEFAULT_SAMPLE_MS,
                };
                let now = prev.distance(raw) / self.size_scale / dt;
                self.speed = self.speed * 0.7 + now * 0.3;
            }
            self.last_raw = Some((raw, s.time, s.pressure, s.tilt));
            if s.tilt.is_some() {
                self.tilt = s.tilt;
            }
            // Streamline: the stroke follows the pen at a lag.
            let at = match self.smooth {
                Some(prev) if self.brush.streamline > 0.0 => prev.lerp(raw, 1.0 - self.brush.streamline * 0.9),
                _ => raw,
            };
            self.smooth = Some(at);
            self.walk_to(at, s.pressure);
        }
        let changed = self.settle_tail(false);
        // Wet ink moves on by the time the samples took.
        let mut wet = None;
        if let Some(sim) = self.sim.as_mut() {
            let mut ms = 0.0;
            for s in pts {
                ms += match (s.time, self.sim_time) {
                    (Some(t), Some(prev)) if t > prev => t - prev,
                    (Some(_), Some(_)) => 0.0,
                    _ => DEFAULT_SAMPLE_MS,
                };
                if s.time.is_some() {
                    self.sim_time = s.time;
                }
            }
            wet = sim.advance(ms);
        }
        let now = union(self.painted, changed);
        self.painted = union(before, now);
        union(self.widen(now), wet).map(|[x0, y0, x1, y1]| [x0, y0, x1.min(self.w) - x0, y1.min(self.h) - y0])
    }

    /// Let `ms` milliseconds pass for the stroke's wet ink → the splotch pixels it changed (x, y,
    /// width, height), if any.
    pub fn tick(&mut self, ms: f64) -> Option<[u32; 4]> {
        let (w, h) = (self.w, self.h);
        if let Some(wet) = &mut self.wet { return wet.tick(ms); }
        self.sim.as_mut()?.advance(ms).map(|[x0, y0, x1, y1]| [x0, y0, x1.min(w) - x0, y1.min(h) - y0])
    }

    /// Whether the stroke's ink is dry (always, without wet ink).
    pub fn is_dry(&self) -> bool {
        self.wet.as_ref().is_none_or(bristle::Wet::dry) && self.sim.as_ref().is_none_or(InkSim::is_dry)
    }

    /// Paint the tail: its dabs past the taper's length go into the stroke for good; the rest are
    /// painted afresh at full size, or on release (`end`) tapered to the stroke's end. → the pixels
    /// changed.
    fn settle_tail(&mut self, end: bool) -> Option<[u32; 4]> {
        if self.brush.taper_out <= 0.0 || self.wet.is_some() {
            return None;
        }
        let mut changed = self.tail_box.take();
        // Clear what the tail painted last time.
        if let Some([x0, y0, x1, y1]) = changed {
            for y in y0..y1 {
                let row = (y as usize) * (self.w as usize);
                self.tail_cover[row + x0 as usize..row + x1 as usize].fill(0.0);
            }
        }
        let keep_from = if end { f64::INFINITY } else { self.along - self.brush.taper_out };
        while self.tail.front().is_some_and(|d| d.along < keep_from) {
            let d = self.tail.pop_front().expect("a dab");
            let scale = if end { ease((self.along - d.along) / self.brush.taper_out).max(TAPER_MIN) } else { 1.0 };
            changed = union(changed, paint_dab(&mut self.cover, self.w, self.h, self.xf, &self.brush, &d, scale, self.sim.as_mut()));
        }
        let mut tail_box = None;
        for d in &self.tail {
            tail_box = union(tail_box, paint_dab(&mut self.tail_cover, self.w, self.h, self.xf, &self.brush, d, 1.0, None));
        }
        self.tail_box = tail_box;
        union(changed, tail_box)
    }

    /// How far wet edges reach, in splotch pixels (0 without them).
    fn wet_reach(&self) -> u32 {
        if self.brush.wet_edges > 0.0 { (self.brush.size * self.size_scale * 0.25).max(2.0).ceil() as u32 } else { 0 }
    }

    /// `b` widened by the wet edges' reach, within the splotch.
    fn widen(&self, b: Option<[u32; 4]>) -> Option<[u32; 4]> {
        let k = self.wet_reach();
        b.map(|[x0, y0, x1, y1]| [x0.saturating_sub(k), y0.saturating_sub(k), (x1 + k).min(self.w), (y1 + k).min(self.h)])
    }

    /// The stroke's alpha over splotch pixels `x`, `y`, `width` × `height` (within the splotch):
    /// its coverage with the held tail, at its opacity, and with wet edges the middle of the stroke
    /// lighter than its edges.
    fn alphas(&self, x: u32, y: u32, width: u32, height: u32) -> Vec<f32> {
        let w = self.w as usize;
        let cover = |i: usize| -> f64 {
            let c = f64::from(self.cover[i]);
            match self.tail_cover.get(i) {
                Some(t) => c + f64::from(*t) * (1.0 - c),
                None => c,
            }
        };
        let mut out = vec![0f32; (width as usize) * (height as usize)];
        let k = self.wet_reach();
        if k == 0 {
            for row in 0..height as usize {
                for col in 0..width as usize {
                    out[row * width as usize + col] = (cover((y as usize + row) * w + x as usize + col) * self.brush.opacity) as f32;
                }
            }
            return out;
        }
        // Wet edges: the box-blurred coverage round each pixel; where it is as strong as the pixel
        // (the stroke's middle) the ink is lighter, near the edges it stays dark.
        let (ex0, ey0) = (x.saturating_sub(k) as usize, y.saturating_sub(k) as usize);
        let (ex1, ey1) = ((x + width + k).min(self.w) as usize, (y + height + k).min(self.h) as usize);
        let ew = ex1 - ex0;
        let mut sum = vec![0f64; (ew + 1) * (ey1 - ey0 + 1)];
        for (j, yy) in (ey0..ey1).enumerate() {
            let mut run = 0.0;
            for (i, xx) in (ex0..ex1).enumerate() {
                run += cover(yy * w + xx);
                sum[(j + 1) * (ew + 1) + i + 1] = sum[j * (ew + 1) + i + 1] + run;
            }
        }
        let k = k as usize;
        for row in 0..height as usize {
            for col in 0..width as usize {
                let (px, py) = (x as usize + col, y as usize + row);
                let c = cover(py * w + px);
                if c <= 0.0 {
                    continue;
                }
                let (a0, b0) = (px.saturating_sub(k).max(ex0) - ex0, py.saturating_sub(k).max(ey0) - ey0);
                let (a1, b1) = ((px + k + 1).min(ex1) - ex0, (py + k + 1).min(ey1) - ey0);
                let total = sum[b1 * (ew + 1) + a1] - sum[b0 * (ew + 1) + a1] - sum[b1 * (ew + 1) + a0] + sum[b0 * (ew + 1) + a0];
                let blur = total / ((a1 - a0) * (b1 - b0)).max(1) as f64;
                let middle = (blur / c).clamp(0.0, 1.0);
                out[row * width as usize + col] = (c * self.brush.opacity * (1.0 - self.brush.wet_edges * 0.6 * middle * middle)) as f32;
            }
        }
        out
    }

    /// The stroke's own layer over the splotch pixels `x`, `y`, `width` × `height` (clipped to the
    /// splotch): premultiplied RGBA, rows top to bottom, as an Android `ARGB_8888` bitmap holds
    /// them. The app draws it over the canvas while the stroke lasts, so it holds only what the
    /// stroke adds: the splotch's kept pixels are in the canvas already.
    pub fn layer_pixels(&self, x: u32, y: u32, width: u32, height: u32) -> Vec<u8> {
        let _t = etc_ink::profile::time(etc_ink::profile::Section::StrokePixels);
        let mut out = vec![0u8; (width as usize) * (height as usize) * 4];
        let c = self.brush.color;
        if x >= self.w || y >= self.h {
            return out;
        }
        let (cw, ch) = (width.min(self.w - x), height.min(self.h - y));
        if let Some(wet) = &self.wet {
            wet.show(&self.base, [x, y, cw, ch], width, &mut out);
            return out;
        }
        if let Some(sim) = &self.sim {
            // Wet ink glazing what the layer already holds, with the held tail drawn plainly
            // over it. Where the layer holds paint, the result is that paint darkened by the ink.
            let q = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
            for row in 0..ch {
                for col in 0..cw {
                    let (px, py) = (x + col, y + row);
                    let [r, g, b, a] = match sim.transmittance(px, py, self.brush.opacity) {
                        Some(t) => {
                            let [r, g, b, a] = glaze(straight(self.base.get_pixel(px, py).0), t);
                            [r * a, g * a, b * a, a]
                        }
                        None => [0.0; 4],
                    };
                    let t = self.tail_cover.get((py as usize) * (self.w as usize) + px as usize).map_or(0.0, |v| f64::from(*v) * self.brush.opacity);
                    let (r, g, b, a) = (c[0] * t + r * (1.0 - t), c[1] * t + g * (1.0 - t), c[2] * t + b * (1.0 - t), t + a * (1.0 - t));
                    if a <= 0.0 {
                        continue;
                    }
                    let o = ((row as usize) * (width as usize) + col as usize) * 4;
                    out[o..o + 4].copy_from_slice(&[q(r), q(g), q(b), q(a)]);
                }
            }
            return out;
        }
        let alphas = self.alphas(x, y, cw, ch);
        for row in 0..ch {
            for col in 0..cw {
                let a = f64::from(alphas[(row as usize) * (cw as usize) + col as usize]);
                if a <= 0.0 {
                    continue;
                }
                let o = ((row as usize) * (width as usize) + col as usize) * 4;
                let q = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
                out[o..o + 4].copy_from_slice(&[q(c[0] * a), q(c[1] * a), q(c[2] * a), q(a)]);
            }
        }
        out
    }

    /// Lay the stroke over the splotch's pixels and keep them in the document, a new splotch on the
    /// layer new art goes into, as one undo step named Brush. → `({id, created, width, height}, the
    /// pixels kept)`.
    pub fn finish(mut self, s: &mut Session) -> Result<(Value, Decoded)> {
        const C: &str = "paint.stroke";
        self.lay_tail(true);
        // Streamline catches up with the pen, and the tail tapers to the stroke's end.
        if let (Some(at), Some((raw, _, pressure, _))) = (self.smooth, self.last_raw)
            && at.distance(raw) > 0.5
        {
            self.walk_to(raw, pressure);
        }
        let tail = self.settle_tail(true);
        self.painted = union(self.painted, tail);
        // Wet ink settles (runs until dry) and is laid over the splotch as it shows.
        if let Some(sim) = self.sim.as_mut() {
            sim.settle(SETTLE_STEPS);
            if let Some([x0, y0, x1, y1]) = sim.bounds() {
                let (x1, y1) = (x1.min(self.w), y1.min(self.h));
                for py in y0..y1 {
                    for px in x0..x1 {
                        let Some(t) = sim.transmittance(px, py, self.brush.opacity) else { continue };
                        let p = self.base.get_pixel_mut(px, py);
                        let [r, g, b, a] = glaze(straight(p.0), t);
                        let q = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
                        p.0 = [q(r), q(g), q(b), q(a)];
                    }
                }
            }
        }
        // The paper remembers where this stroke's water went.
        if let (Some(sim), Some(map)) = (self.sim.as_ref(), self.wetted.as_mut()) {
            sim.record_wetted(map, self.w, self.h);
        }
        let mut retained = self.wet.take();
        if let Some(wet) = &mut retained {
            wet.bake(&mut self.base, self.wetted.as_mut());
            wet.keep();
        }
        let area = if retained.is_some() || self.sim.is_some() { None } else { self.widen(self.painted) };
        let alphas = area.map(|[x0, y0, x1, y1]| ([x0, y0, x1, y1], self.alphas(x0, y0, x1 - x0, y1 - y0)));
        let Stroke { target, key, xf, w, h, mut base, brush, wetted, .. } = self;
        for ([x0, y0, x1, _], region) in alphas.iter() {
            let rw = (x1 - x0) as usize;
            for (i, a) in region.iter().enumerate() {
            let a = f64::from(*a);
            if a <= 0.0 {
                continue;
            }
            let px = base.get_pixel_mut(x0 + (i % rw) as u32, y0 + (i / rw) as u32);
            let da = f64::from(px[3]) / 255.0;
            let oa = a + da * (1.0 - a);
            for k in 0..3 {
                let dc = f64::from(px[k]) / 255.0;
                px[k] = ((brush.color[k] * a + dc * da * (1.0 - a)) / oa.max(1e-9) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            px[3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        let png = png_of(&base).map_err(|e| bad(C, format!("the paint splotch can't be written: {e}")))?;
        let st = s.doc()?;
        // A splotch whose pixels another object shares (a copy) takes pixels of its own.
        let shared = key.as_ref().is_some_and(|k| {
            let mut users = 0;
            st.doc.walk(|n| {
                if matches!(&n.kind, NodeKind::Image(im) if &im.key == k) {
                    users += 1;
                }
            });
            users > 1
        });
        let parent = st.target_parent()?;
        let bytes = Arc::new(png);
        let kept = bytes.clone();
        // The pixels are at hand: the renderer needn't decode them, nor hold the ones they replace.
        let blob = ImageBlob { mime: "image/png".into(), bytes, proxy: None };
        if let Some(old) = key.as_ref().filter(|_| !shared).and_then(|k| st.doc.images.get(k))
            && st.doc.images.values().filter(|b| Arc::ptr_eq(&b.bytes, &old.bytes)).count() == 1
        {
            vectorcraft_render::forget_image(old);
        }
        vectorcraft_render::keep_decoded_image(&blob, image::DynamicImage::ImageRgba8(base.clone()));
        // The paper memory, as a greyscale image the splotch's size.
        let wet = match wetted.filter(|m| m.iter().any(|v| *v > 0)) {
            Some(m) => {
                let img = image::GrayImage::from_raw(w, h, m).ok_or_else(|| bad(C, "the paper memory doesn't match the splotch"))?;
                let png = png_of(&img).map_err(|e| bad(C, format!("the paper memory can't be written: {e}")))?;
                Some((Arc::new(png), Arc::new(img.into_raw())))
            }
            None => None,
        };
        let wet_bytes = wet.as_ref().map(|(png, _)| png.clone());
        let (id, key) = s.edit("Brush", |d, sel| {
            let key = match key.filter(|_| !shared) {
                Some(k) => k,
                None => {
                    let mut k = format!("{BLOCK_KEY_PREFIX}{}", d.alloc_id().0);
                    while d.images.contains_key(&k) {
                        k.push('+');
                    }
                    k
                }
            };
            d.images.insert(key.clone(), blob);
            // The paper memory beside the pixels, in the same undo step.
            let wet_key = wet_bytes.map(|png| {
                let k = format!("{key}{WETTED_SUFFIX}");
                d.images.insert(k.clone(), ImageBlob { mime: "image/png".into(), bytes: png, proxy: None });
                k
            });
            let image = ImageObject { key: key.clone(), width: w, height: h, xf, link: None, placement: Default::default(), pixels: None };
            match target {
                Some(id) => {
                    let n = d.node_mut(id).ok_or(crate::EngineError::NoNode(id))?;
                    n.kind = NodeKind::Image(Box::new(image));
                    if wet_key.is_some() {
                        n.extras_mut().wetted = wet_key;
                    }
                    Ok((id, key))
                }
                None => {
                    let id = d.alloc_id();
                    let mut n = Node::new(id, NodeKind::Image(Box::new(image)));
                    n.name = Some("Paint".into());
                    n.extras_mut().wetted = wet_key;
                    d.insert(parent, usize::MAX, n)?;
                    sel.clear();
                    Ok((id, key))
                }
            }
        })?;
        let answer = json!({ "id": id.0, "created": target.is_none(), "width": w, "height": h });
        Ok((answer, Decoded { wet: retained, drying: None, key, bytes: kept, pixels: base, wetted: wet }))
    }
}

fn stroke_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    let pts = points_of(p.get("points").unwrap_or(&Value::Null), "paint.stroke")?;
    if pts.is_empty() {
        return Err(bad("paint.stroke", "`points` must not be empty"));
    }
    let mut stroke = begin(s, p, None)?;
    stroke.add(&pts);
    Ok(stroke.finish(s)?.0)
}

/// A straight-alpha RGBA pixel as 0..1.
fn straight(p: [u8; 4]) -> [f64; 4] {
    p.map(|v| f64::from(v) / 255.0)
}

/// What has to lie over the straight-alpha pixel `base` for it to show `shown` (premultiplied) →
/// premultiplied, transparent where nothing changed or `shown` holds less than `base`.
fn added(shown: [u8; 4], base: [u8; 4]) -> [u8; 4] {
    let a = u16::from(base[3]);
    let under = [0, 1, 2].map(|k| ((u16::from(base[k]) * a + 127) / 255) as u8);
    if a == 0 || shown[3] < base[3] || (shown[3] == base[3] && shown[..3] == under) {
        return if a == 0 { shown } else { [0; 4] };
    }
    let f = |v: u8| f32::from(v) / 255.0;
    let mut cover = if base[3] < 255 { 1.0 - (1.0 - f(shown[3])) / (1.0 - f(base[3])) } else { 0.0 };
    for k in 0..3 {
        let (t, b) = (f(shown[k]), f(under[k]));
        cover = cover.max(if t < b { 1.0 - t / b } else if b < 1.0 { (t - b) / (1.0 - b) } else { 0.0 });
    }
    let q = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let alpha = q(cover);
    let c = |k: usize| q(f(shown[k]) - (1.0 - cover) * f(under[k])).min(alpha);
    [c(0), c(1), c(2), alpha]
}

/// Transparent ink letting through `t` per channel over the straight-alpha pixel `base` → the
/// straight-alpha result: over white it shows the base (over white) times `t`, so ink over ink
/// darkens and ink over nothing shows the ink alone (`docs/inkmodel.md` §9).
fn glaze(base: [f64; 4], t: [f64; 3]) -> [f64; 4] {
    let da = base[3];
    let m = t[0].min(t[1]).min(t[2]);
    let oa = (1.0 - m) + da * m;
    if oa <= 1e-9 {
        return [0.0; 4];
    }
    let c = |k: usize| (((base[k] * da + 1.0 - da) * t[k] - (1.0 - oa)) / oa).clamp(0.0, 1.0);
    [c(0), c(1), c(2), oa]
}

/// `img` as a PNG, quickly: with one filter for every row, which takes half the time of choosing the
/// best for each and makes about the same size for paint.
fn png_of<P, C>(img: &image::ImageBuffer<P, C>) -> image::ImageResult<Vec<u8>>
where
    P: image::PixelWithColorType,
    [P::Subpixel]: image::EncodableLayout,
    C: std::ops::Deref<Target = [P::Subpixel]>,
{
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut png = Vec::new();
    img.write_with_encoder(PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Sub))?;
    Ok(png)
}

/// `doc` without its layers and what never shows in them (names, views, the current brush), and
/// without the painted splotches `node` doesn't show.
pub fn beside(doc: &vectorcraft_doc::Document, node: &Node) -> vectorcraft_doc::Document {
    let mut rest = doc.clone();
    rest.layers = Vec::new();
    rest.title = String::new();
    rest.views = Vec::new();
    rest.metadata = Default::default();
    rest.last_view = Default::default();
    if rest.unknown.contains_key(vectorcraft_brush::CURRENT_KEY) {
        rest.unknown.remove(vectorcraft_brush::CURRENT_KEY);
    }
    let mut keys = std::collections::HashSet::new();
    image_keys(node, &mut keys);
    let elsewhere = doc.symbols.iter().map(|s| &s.art).chain(doc.graph_designs.iter().map(|g| &g.art)).chain(doc.patterns.iter().flat_map(|p| &p.art));
    elsewhere.for_each(|n| image_keys(n, &mut keys));
    for brush in vectorcraft_brush::library(doc) {
        brush.art().into_iter().for_each(|n| image_keys(n, &mut keys));
    }
    rest.images.retain(|key, _| !key.starts_with(BLOCK_KEY_PREFIX) || keys.contains(key));
    rest
}

/// Add the keys of the images in `n` (its mask's art included) to `keys`.
fn image_keys(n: &Node, keys: &mut std::collections::HashSet<String>) {
    if let NodeKind::Image(im) = &n.kind {
        keys.insert(im.key.clone());
    }
    if let Some(mask) = &n.extras().mask {
        image_keys(&mask.art, keys);
    }
    n.children().into_iter().flatten().for_each(|c| image_keys(c, keys));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(s: &Session, id: u64, at: Point) -> [u8; 4] {
        let n = s.doc().unwrap().doc.node(NodeId(id)).unwrap();
        let (key, _, _, xf) = block_of(n).unwrap();
        let img = image::load_from_memory(&s.doc().unwrap().doc.images[key].bytes).unwrap().to_rgba8();
        let q = xf.inverse() * at;
        img.get_pixel(q.x as u32, q.y as u32).0
    }

    fn view(x: f64, y: f64) -> Value {
        json!({"x": x, "y": y, "width": 200, "height": 100})
    }

    /// Pen samples (x, y, pressure) without times or tilt.
    fn samples(pts: &[(f64, f64, f64)]) -> Vec<Sample> {
        pts.iter().map(|&(x, y, pressure)| Sample { at: Point::new(x, y), pressure, time: None, tilt: None }).collect()
    }

    /// A stroke with the ink `settings` (and a 20 px black brush at 2 px a point) along `pts`
    /// (x, y, pressure, time) → its alpha along y = 50 for x in 0..200 pt, and across at x = 100.
    fn ink_stroke(settings: Value, pts: &[(f64, f64, f64, f64)]) -> (Vec<f32>, Vec<f32>) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
        let mut p = json!({"view": view(0.0, 0.0), "zoom": 2, "size": 20, "color": "#000000", "spacing": 5});
        for (k, v) in settings.as_object().unwrap() {
            p[k] = v.clone();
        }
        let mut st = begin(&s, &p, None).unwrap();
        let pts: Vec<Sample> = pts.iter().map(|&(x, y, pressure, t)| Sample { at: Point::new(x, y), pressure, time: Some(t), tilt: None }).collect();
        for chunk in pts.chunks(3) {
            st.add(chunk);
        }
        st.settle_tail(true);
        let to_px = st.xf.inverse();
        let a = to_px * Point::new(0.0, 50.0);
        let along = st.alphas(a.x as u32, a.y as u32, 400, 1);
        let b = to_px * Point::new(100.0, 30.0);
        let across = st.alphas(b.x as u32, b.y as u32, 1, 80);
        (along, across)
    }

    /// A straight stroke from x = 20 to 180 pt at y = 50, `n` samples, `ms` apart, at `pressure`.
    fn line(n: usize, ms: f64, pressure: f64) -> Vec<(f64, f64, f64, f64)> {
        (0..n).map(|i| (20.0 + 160.0 * i as f64 / (n - 1) as f64, 50.0, pressure, i as f64 * ms)).collect()
    }

    /// How wide the stroke is across (pixels with any ink).
    fn width_of(across: &[f32]) -> usize {
        across.iter().filter(|a| **a > 0.02).count()
    }

    #[test]
    fn speed_and_taper_thin_the_stroke() {
        let slow = ink_stroke(json!({"speedSize": 80}), &line(80, 16.0, 1.0));
        let fast = ink_stroke(json!({"speedSize": 80}), &line(10, 16.0, 1.0));
        assert!(width_of(&fast.1) < width_of(&slow.1), "fast is thinner: {} vs {}", width_of(&fast.1), width_of(&slow.1));
        // Tapered at both ends: thin at the start and the end, full in the middle.
        let (along, _) = ink_stroke(json!({"taperIn": 100, "taperOut": 100}), &line(80, 16.0, 1.0));
        let plain = ink_stroke(json!({}), &line(80, 16.0, 1.0)).0;
        let ends = |a: &[f32]| (a[50], a[180], a[350]);
        let (start, middle, end) = ends(&along);
        assert!(middle > 0.9 && start < plain[50] && end < plain[350], "tapered: {start} {middle} {end}");
    }

    #[test]
    fn pressure_sets_flow_and_opacity() {
        let light = ink_stroke(json!({"pressureOpacity": 100, "pressureSize": false}), &line(80, 16.0, 0.4)).0;
        let firm = ink_stroke(json!({"pressureOpacity": 100, "pressureSize": false}), &line(80, 16.0, 1.0)).0;
        assert!(light[200] < 0.5 && firm[200] > 0.9, "light pressure builds to less: {} vs {}", light[200], firm[200]);
        let thin = ink_stroke(json!({"pressureFlow": 100, "pressureSize": false, "spacing": 50}), &line(80, 16.0, 0.2)).0;
        assert!(thin[200] < firm[200], "light pressure lays less ink a dab: {}", thin[200]);
    }

    #[test]
    fn bristles_grain_and_dryness_break_the_ink_up() {
        let (_, solid) = ink_stroke(json!({}), &line(80, 16.0, 1.0));
        let (_, bristle) = ink_stroke(json!({"tip": "bristle", "tipAngleFrom": "direction", "grain": "paper", "grainStrength": 100}), &line(80, 16.0, 1.0));
        let spread = |a: &[f32]| {
            let inked: Vec<f32> = a.iter().copied().filter(|v| *v > 0.02).collect();
            inked.iter().fold(1f32, |m, v| m.min(*v))
        };
        assert!(spread(&bristle) < spread(&solid) - 0.1, "grain and bristles leave lighter spots: {} vs {}", spread(&bristle), spread(&solid));
        // A dry brush runs out along a quick light stroke: white streaks, then nothing.
        let (along, _) = ink_stroke(json!({"dryness": 100}), &line(40, 4.0, 0.3));
        let start: f32 = along[40..80].iter().sum();
        let end: f32 = along[300..340].iter().sum();
        assert!(end < start * 0.5, "dry at the end: {start} then {end}");
    }

    #[test]
    fn wet_edges_are_darker_than_the_middle() {
        let (_, across) = ink_stroke(json!({"wetEdges": 100, "hardness": 100}), &line(80, 16.0, 1.0));
        let inked: Vec<(usize, f32)> = across.iter().copied().enumerate().filter(|(_, v)| *v > 0.02).collect();
        let middle = inked[inked.len() / 2].1;
        let edge = inked.iter().map(|(_, v)| *v).fold(0f32, f32::max);
        assert!(edge > middle + 0.15, "the edge darker: edge {edge}, middle {middle}");
    }

    #[test]
    fn streamline_lags_then_catches_up() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
        let mut st = begin(&s, &json!({"view": view(0.0, 0.0), "zoom": 2, "size": 4, "streamline": 90, "color": "#000000"}), None).unwrap();
        st.add(&samples(&[(20.0, 50.0, 1.0), (60.0, 50.0, 1.0)]));
        let reached = st.xf * st.last.unwrap().0;
        assert!(reached.x < 40.0, "lags behind the pen: {reached:?}");
        let (done, _) = st.finish(&mut s).unwrap();
        let id = done["id"].as_u64().unwrap();
        assert!(pixel(&s, id, Point::new(59.0, 50.0))[3] > 200, "caught up on release");
    }

    #[test]
    fn a_splotch_covers_the_view_and_is_reused_or_locked() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
        // Pen down: a splotch of the view and its buffer, at the zoom.
        let mut st = begin(&s, &json!({"view": view(0.0, 0.0), "zoom": 2, "size": 20, "color": "#ff0000"}), None).unwrap();
        let (area, w, h, target) = st.frame();
        assert_eq!((w, h, target), (480, 240, None), "200 × 100 pt and 10 % each side, at 2 px a point");
        assert!((area.x0 + 20.0).abs() < 1e-9 && (area.y0 + 10.0).abs() < 1e-9, "{area:?}");
        let painted = st.add(&samples(&[(50.0, 50.0, 1.0), (90.0, 50.0, 1.0)])).unwrap();
        assert!(painted[2] > 80, "dabs painted as the pen moved: {painted:?}");
        let layer = st.layer_pixels(0, 0, w, h);
        assert!(layer.chunks(4).any(|p| p == [255, 0, 0, 255]), "the live layer shows the stroke");
        let (first, decoded) = st.finish(&mut s).unwrap();
        let id = first["id"].as_u64().unwrap();
        assert_eq!(pixel(&s, id, Point::new(70.0, 50.0)), [255, 0, 0, 255]);
        // Panning a little at almost the same zoom paints the same splotch (decoding skipped).
        let mut again = begin(&s, &json!({"view": view(5.0, -3.0), "zoom": 2.05, "size": 20, "color": "#0000ff"}), Some(&decoded)).unwrap();
        assert_eq!(again.frame().3, Some(NodeId(id)));
        again.add(&samples(&[(70.0, 80.0, 1.0)]));
        again.finish(&mut s).unwrap();
        assert_eq!(pixel(&s, id, Point::new(70.0, 50.0)), [255, 0, 0, 255], "earlier paint kept");
        // Zoomed in: a new splotch; locked: the old one, grown to the new view, the size its own pixels.
        let zoomed = begin(&s, &json!({"view": view(0.0, 0.0), "zoom": 4, "size": 20}), None).unwrap();
        assert_eq!(zoomed.frame().3, None);
        let locked = begin(&s, &json!({"view": view(300.0, 0.0), "zoom": 4, "size": 20, "locked": id}), None).unwrap();
        let (grown, ..) = locked.frame();
        assert_eq!(locked.frame().3, Some(NodeId(id)));
        assert!(grown.x1 >= 520.0 && grown.x0 <= -20.0 + 1e-9, "grown to take in the view: {grown:?}");
        assert!((locked.radius(1.0) - 10.0).abs() < 1e-9, "locked: 20 of the splotch's pixels across");
        // One undo step a stroke; the one-shot command paints the same way.
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(pixel(&s, id, Point::new(70.0, 80.0))[3], 0, "the second stroke undone");
        let one = s.execute("paint.stroke", &json!({"points": [[60, 20], [80, 20]], "view": view(0.0, 0.0), "zoom": 2, "hardness": 0, "opacity": 50})).unwrap();
        assert_eq!(one["id"].as_u64(), Some(id));
        assert!(s.execute("paint.stroke", &json!({"points": [], "view": view(0.0, 0.0)})).is_err());
    }

    #[test]
    fn a_dab_fades_by_its_hardness() {
        assert_eq!(dab_cover(0.0, 10.0, 0.0), 1.0);
        assert!(dab_cover(5.0, 10.0, 0.0) < 1.0 && dab_cover(5.0, 10.0, 0.0) > 0.0);
        assert_eq!(dab_cover(5.0, 10.0, 1.0), 1.0);
        assert_eq!(dab_cover(11.0, 10.0, 1.0), 0.0);
    }
}

// GLOSSARY
// - `Stroke::add` and `Stroke::layer_pixels` are timed as stroke.add and stroke.pixels (etc_ink::profile, `debug.profile`).
// - `BLOCK_KEY_PREFIX`: the image key prefix of a splotch, "paint-block-".
// - `MAX_SIDE`, `MAX_PIXELS`: the largest a splotch may grow (16 384 px a side, 64 Mi pixels).
// - `png_of`: a splotch or its paper memory as a PNG, one filter for every row.
// - `beside`, `image_keys`: the document without its layers, what never shows in them and the splotches a node doesn't show (the thumbnails' test for a change); a node's image keys.
// - `RESOLUTIONS`: a new splotch's resolution range, 0.25–64 px per point.
// - `BUFFER_SHARE`: the buffer round the view a splotch takes in, 10 % of the view on each side.
// - `ZOOM_TOLERANCE`: how far the zoom may be from a splotch's resolution for it to be reused, 5 %.
// - `specs`: the `paint.stroke` command.
// - `DEFAULT_SAMPLE_MS`: the time between pen samples without times, 8 ms. `FAST_SPEED`: a fast pen, 2.5 screen px a ms.
// - `BRISTLES`: a dry brush's bristles, 24. `GRAIN_POINTS`: a grain pixel at 100 %, 0.5 pt. `TAPER_MIN`: the thinnest a taper leaves a dab, 5 %.
// - `added`: what a stroke's pixel adds over the splotch's kept pixel, for the live layer.
// - `straight`, `glaze`: a pixel as 0..1; transparent ink multiplying what the layer holds (glazing).
// - `inkmaps`: the built-in bristle tip and paper grain. `inkflow`: wet ink on absorbent paper (`InkParams`, `InkSim`). `SETTLE_STEPS`: the most steps wet ink runs to settle on release, 6000.
// - `Brush`: a stroke's size, hardness, spacing, flow, opacity, pressure sizing and colour, and its ink settings (speed, taper, streamline, pressure flow and opacity, tip, grain, dryness, wet edges).
// - `Tip`: round or bristle. `AngleFrom`: what turns the tip (fixed, direction, tilt).
// - `Sample`: a pen sample (where, pressure, time, tilt). `Dab`: a dab as placed (centre, radius, angle, direction, flow, opacity ceiling, place along, bristles' ink).
// - `choice`: a checked choice parameter.
// - `number`: a checked number parameter.
// - `points_of`: pen samples from JSON.
// - `color`: the stroke's colour (param, stroke, fill or black).
// - `rect_of`: a checked `{x, y, width, height}`.
// - `block_of`: a node's splotch fields, if it is one.
// - `resolution_of`: a splotch's pixels per point.
// - `area_of`: the document area a splotch covers.
// - `reusable`: the top object of the layer new art goes into, when it is a splotch covering the view at about the zoom.
// - `paintable`: whether a splotch can take a stroke now (in the mask being edited, if one is).
// - `painted_box`: the pixels of a splotch that hold paint, kept while its image is. `cut_to_paint`: a document whose splotches are cut to their paint, for measuring.
// - `dab_cover`: how much of a pixel a soft or hard round dab covers.
// - `Decoded`: a splotch's decoded pixels kept between strokes.
// - `Decoded::wet`, `drying`, `take_drying`, `put_drying`, `Drying` (run): the wet sheet a stroke left, and the same sheet drying on through the pause after it, between frames.
// - `Decoded::wetted`: its paper memory's bytes and pixels. `WETTED_SUFFIX`: a paper memory's key after its splotch's, "~wet". `wetted_of`: the paper memories of a layer's splotches.
// - `Stroke::wetted`: the splotch's paper memory, grown with it; the stroke's water is added at the release and saved with the pixels in the same undo step.
// - `Stroke`: a stroke being painted (splotch, pixels, coverage, brush, position along it, the held tail, the strand brush's opening and its samples' last time on the sheet's clock, streamline, speed, direction, tilt, a dry brush's ink).
// - `ease`: clamped smoothstep. `bristle_at`: a dry brush's ink across the tip. `paint_dab`: paint one dab into a coverage buffer. `union`: two pixel boxes' union.
// - `begin`: get a stroke and its splotch ready as the pen goes down.
// - `Stroke::frame`: the splotch's area, size and id.
// - `Stroke::radius`: a dab's radius in splotch pixels.
// - `Stroke::speed01`: the pen's speed as a share of fast.
// - `Stroke::place`: place one dab with the brush's dynamics, held in the tail or painted.
// - `Stroke::walk_to`: lay dabs along to a point.
// - `Stroke::add`: paint the stroke on to more samples (streamlined, speed measured) → the pixels changed.
// - `Stroke::settle_tail`: paint the held tail, committing what is past the taper; on release tapered to the end.
// - `Stroke::wet_reach`, `Stroke::widen`: how far wet edges reach, and a box widened by it.
// - `Stroke::alphas`: the stroke's alpha over a region (coverage with the tail, opacity, wet edges).
// - `Stroke::layer_pixels`: the stroke's live layer as premultiplied RGBA.
// - `Stroke::tick`: time passes for the wet ink → the pixels it changed. `Stroke::is_dry`: whether the wet ink is dry.
// - `Stroke::finish`: catch up with the pen, taper the tail, lay the stroke over the splotch and keep it, one undo step.
// - `stroke_cmd`: `paint.stroke`, a whole stroke at once.
