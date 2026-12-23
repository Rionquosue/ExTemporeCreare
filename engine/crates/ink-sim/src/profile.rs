//! Section timing for the brush and wet ink path, off unless switched on ([`set_enabled`]).
//! Each section keeps its call count, total and longest time since the last [`reset`]; while off,
//! a timed section costs one relaxed atomic load. Sections nest (a wet dab's time includes the
//! brush mechanics, strand tracing and water ticks it runs), so totals are inclusive.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// The timed sections, in report order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// Wet stroke set-up at pen down (sheet, paper, base copy).
    WetBegin,
    /// One pen sample into the wet strand sheet (everything below it except the steps).
    WetAdd,
    /// The strand stroke's opening repainted (inside `WetAdd`).
    WetOpen,
    /// Time passing for the wet strand sheet between samples (`paint.step`).
    WetStep,
    /// Brush mechanics per sub-step (bristle bending, reservoirs).
    BrushAdvance,
    /// Strand tracing per sub-step: hair contacts, deposits and splatter beads.
    Strands,
    /// Splatter beads thrown by flicked hairs (inside `Strands`).
    Splatter,
    /// The stamped (non-strand) wet dab per sub-step.
    Stamp,
    /// One 15 ms water transport tick of the strand sheet.
    SheetTick,
    /// One batch of pen samples into the stroke, whatever the brush (includes `wet.add`).
    StrokeAdd,
    /// The live stroke's pixels composited for the canvas.
    StrokePixels,
    /// Pressure-model wet ink: holding the cells round new pixels.
    InkReach,
    /// Pressure-model wet ink: time passing (pressure solve and transport).
    InkAdvance,
    /// Pressure-model wet ink: settling at the stroke's end.
    InkSettle,
}

const N: usize = 14;

impl Section {
    /// Every section, in report order.
    pub const ALL: [Section; N] = [
        Section::WetBegin,
        Section::WetAdd,
        Section::WetOpen,
        Section::WetStep,
        Section::BrushAdvance,
        Section::Strands,
        Section::Splatter,
        Section::Stamp,
        Section::SheetTick,
        Section::StrokeAdd,
        Section::StrokePixels,
        Section::InkReach,
        Section::InkAdvance,
        Section::InkSettle,
    ];

    /// The section's name in reports.
    pub fn name(self) -> &'static str {
        match self {
            Section::WetBegin => "wet.begin",
            Section::WetAdd => "wet.add",
            Section::WetOpen => "wet.open",
            Section::WetStep => "wet.step",
            Section::BrushAdvance => "brush.advance",
            Section::Strands => "strands.trace",
            Section::Splatter => "strands.splatter",
            Section::Stamp => "stamp.dab",
            Section::SheetTick => "sheet.tick",
            Section::StrokeAdd => "stroke.add",
            Section::StrokePixels => "stroke.pixels",
            Section::InkReach => "ink.reach",
            Section::InkAdvance => "ink.advance",
            Section::InkSettle => "ink.settle",
        }
    }
}

static ON: AtomicBool = AtomicBool::new(false);
/// Per section: calls, total ns, longest ns.
static STATS: [[AtomicU64; 3]; N] = [const { [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)] }; N];
static SINCE: Mutex<Option<Instant>> = Mutex::new(None);

/// Switch timing on or off; switching on starts a fresh window.
pub fn set_enabled(on: bool) {
    if on && !ON.load(Relaxed) {
        reset();
    }
    ON.store(on, Relaxed);
}

/// Whether timing is on.
pub fn enabled() -> bool {
    ON.load(Relaxed)
}

/// Clear every section and start a new window.
pub fn reset() {
    for s in &STATS {
        for v in s {
            v.store(0, Relaxed);
        }
    }
    *SINCE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

/// A running timed section; records when dropped.
pub struct Timer(Option<(Section, Instant)>);

impl Drop for Timer {
    fn drop(&mut self) {
        if let Some((s, t)) = self.0 {
            let ns = t.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
            let st = &STATS[s as usize];
            st[0].fetch_add(1, Relaxed);
            st[1].fetch_add(ns, Relaxed);
            st[2].fetch_max(ns, Relaxed);
        }
    }
}

/// Time `s` until the returned guard drops (nothing while timing is off).
#[inline]
pub fn time(s: Section) -> Timer {
    Timer(ON.load(Relaxed).then(|| (s, Instant::now())))
}

/// One section's figures since the window began.
#[derive(Clone, Copy, Debug)]
pub struct Figures {
    pub name: &'static str,
    pub calls: u64,
    pub total_ms: f64,
    pub max_ms: f64,
}

/// The window's length in ms and every section that ran in it.
pub fn report() -> (f64, Vec<Figures>) {
    let window = SINCE.lock().unwrap_or_else(|e| e.into_inner()).map_or(0., |t| t.elapsed().as_secs_f64() * 1000.);
    let figures = Section::ALL
        .iter()
        .map(|&s| {
            let st = &STATS[s as usize];
            Figures {
                name: s.name(),
                calls: st[0].load(Relaxed),
                total_ms: st[1].load(Relaxed) as f64 / 1e6,
                max_ms: st[2].load(Relaxed) as f64 / 1e6,
            }
        })
        .filter(|f| f.calls > 0)
        .collect();
    (window, figures)
}

// GLOSSARY
// - Section: a timed part of the brush and wet ink path (ALL, name). N: how many there are.
// - ON, STATS, SINCE: whether timing is on; per-section calls, total and longest ns; the window's start.
// - set_enabled, enabled, reset: switch timing; whether it is on; clear and start a new window.
// - Timer, time(section): a running section recorded on drop; start one (no-op while off).
// - Figures, report(): one section's calls, total and longest ms; the window length and the sections that ran.
