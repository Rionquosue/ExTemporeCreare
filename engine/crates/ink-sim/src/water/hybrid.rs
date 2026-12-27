//! Optional GPU transport. Only frozen, independent rim transfers leave the CPU.
use super::{Around, Edges, Job, SIDE};
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, Ordering},
};

type Dispatch = Arc<dyn Fn(&mut [f32]) -> bool + Send + Sync>;
static DEVICE: RwLock<Option<Dispatch>> = RwLock::new(None);
static ENABLED: AtomicBool = AtomicBool::new(false);
// Five input vec4s and one output vec4. Keep scratch bounded on large sheets.
const STRIDE: usize = 24;
const LIMIT: usize = 32768;

/// Install an Android compute callback. None is the default and bypasses packing.
pub fn set_hybrid_ink(device: Option<Dispatch>) {
    if let Ok(mut current) = DEVICE.write() {
        *current = device;
        ENABLED.store(current.is_some(), Ordering::Release);
    }
}

pub(super) fn exchange(x: &Around, jobs: &[Job], edges: &mut [Edges]) -> bool {
    if !ENABLED.load(Ordering::Acquire) {
        return false;
    }
    let Ok(current) = DEVICE.read() else {
        return false;
    };
    let Some(device) = current.clone() else {
        return false;
    };
    drop(current);
    let mut rows = Vec::new();
    let mut keys = Vec::new();
    let mut checks = Vec::new();
    let s = &x.s;
    for (slot, job) in jobs.iter().enumerate() {
        x.each_edge(job.place as usize, slot, |d, k, sender, b, f, l| {
            if keys.len() == LIMIT {
                return;
            }
            let a = sender.pool;
            let axis = d / 2;
            // Check the first lanes and periodic samples against the frozen CPU state.
            if keys.len() < 8 || keys.len() % 256 == 0 {
                checks.push((keys.len(), sender.sends(d, b, f, l, s).unwrap_or([-1.; 4])));
            }
            keys.push((slot, d, k));
            rows.extend_from_slice(&[
                a.w,
                a.c,
                a.flow[0],
                a.flow[1],
                b.w,
                b.c,
                b.bound,
                d as f32,
                sender.bed[axis],
                sender.bed[2],
                f.bed[axis][l],
                f.bed[2][l],
                f.grain[l],
                f.runs.as_ref().map_or(1., |r| r[axis][l]),
                s.diffusion,
                s.storage,
                s.wick,
                s.entrainment,
                s.mixing,
                s.pinning.unwrap_or(0.),
                f32::NAN,
                f32::NAN,
                f32::NAN,
                f32::NAN,
            ]);
        });
        if keys.len() == LIMIT {
            return false;
        }
    }
    if keys.is_empty() {
        return false;
    }
    if device(&mut rows) && unpack(&rows, &keys, &checks, edges) {
        return true;
    }
    // A late failure must not disable a newly installed device.
    if let Ok(mut current) = DEVICE.write() {
        if current.as_ref().is_some_and(|c| Arc::ptr_eq(c, &device)) {
            *current = None;
            ENABLED.store(false, Ordering::Release);
        }
    }
    false
}

fn unpack(
    rows: &[f32],
    keys: &[(usize, usize, usize)],
    checks: &[(usize, [f32; 4])],
    edges: &mut [Edges],
) -> bool {
    for &(i, expected) in checks {
        if rows[i * STRIDE + 20..(i + 1) * STRIDE]
            .iter()
            .zip(expected)
            .any(|(a, b)| a.to_bits() != b.to_bits())
        {
            return false;
        }
    }
    edges.fill([[None; SIDE]; 4]);
    for (row, &(slot, d, k)) in rows.chunks_exact(STRIDE).zip(keys) {
        let v = [row[20], row[21], row[22], row[23]];
        if v == [-1.; 4] {
            continue;
        }
        if !v.iter().all(|x| x.is_finite()) || v[0] < 0. || v[1] < 0. || v[0] > row[0] {
            return false;
        }
        edges[slot][d][k] = Some(v);
    }
    true
}

// GLOSSARY
// - DEVICE, ENABLED: process-wide opt-in and quick CPU bypass. Dispatch: one synchronous batch.
// - STRIDE, LIMIT: floats per face and scratch bound. exchange, unpack: prepare and check one tick.
