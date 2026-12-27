//! Isolated process because the compute preference is shared by all sheets.
use etc_ink::{Paper, Sample, Settings, Sheet, set_hybrid_ink};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Flat;
impl Paper for Flat {
    fn relief(&self, _: usize, _: usize) -> f32 {
        0.5
    }
    fn factors(&self, _: usize, _: usize) -> [f32; 3] {
        [1.; 3]
    }
}

fn replay() -> Vec<(u32, u32, bool, bool)> {
    let mut sheet = Sheet::new(33, 29, Settings::default());
    let mut pixels = Vec::new();
    for tick in 0..12 {
        if tick == 0 || tick == 6 {
            sheet.push(
                Sample {
                    x: 15.5 + tick as f64,
                    y: 15.5,
                    time: 15. * tick as f64,
                    pressure: 0.85,
                    radius: 4.,
                    angle: 0.,
                    flow: 1.,
                    aspect: 1.,
                },
                true,
                &mut Flat,
                &[1.; 9216],
            );
        }
        sheet.advance(15., &mut Flat);
        for y in 0..29 {
            for x in 0..33 {
                for final_mass in [false, true] {
                    let (m, d, laid, reached) = sheet.pixel(x, y, final_mass);
                    pixels.push((m.to_bits(), d.to_bits(), laid, reached));
                }
            }
        }
    }
    pixels
}

#[test]
fn missing_or_corrupt_compute_replays_the_same_tick_and_stays_on_cpu() {
    let expected = replay();
    assert!(expected.iter().any(|p| p.0 != 0));
    for success in [false, true] {
        let count = Arc::new(AtomicUsize::new(0));
        let calls = count.clone();
        set_hybrid_ink(Some(Arc::new(move |rows| {
            calls.fetch_add(1, Ordering::Relaxed);
            assert_eq!(rows.len() % 24, 0);
            rows[20..24].fill(f32::NAN);
            success
        })));
        assert_eq!(expected, replay());
        assert_eq!(count.load(Ordering::Relaxed), 1);
    }
    set_hybrid_ink(Some(Arc::new(|_| panic!("disabled backend called"))));
    set_hybrid_ink(None);
    assert_eq!(expected, replay());
}
