use etc_ink::{Paper, Sample, Settings, Sheet, response};
struct Flat;
impl Paper for Flat {
    fn relief(&self, _: usize, _: usize) -> f32 {
        0.5
    }
    fn factors(&self, _: usize, _: usize) -> [f32; 3] {
        [1.; 3]
    }
}
const TIP: [f32; 9216] = [1.; 9216];
fn point(x: f64, time: f64) -> Sample {
    Sample {
        x,
        y: 16.,
        time,
        pressure: 0.85,
        radius: 4.,
        angle: 0.,
        flow: 1.,
        aspect: 1.,
    }
}
fn swipe(direction: f64, momentum: f64) -> Sheet {
    let mut sheet = Sheet::new(
        64,
        32,
        Settings {
            momentum,
            ..Default::default()
        },
    );
    sheet.push(point(32. - direction * 12., 0.), true, &mut Flat, &TIP);
    sheet.push(point(32. + direction * 12., 45.), false, &mut Flat, &TIP);
    sheet
}
fn center(s: &Sheet) -> f64 {
    let mut m = 0.;
    let mut x = 0.;
    for i in 0..64 {
        for j in 0..32 {
            let mass = s.pixel(i, j, true).0 as f64;
            m += mass;
            x += mass * i as f64;
        }
    }
    x / m
}
#[test]
fn after_lift_ink_follows_velocity_and_drag_stops_it() {
    for d in [-1., 1.] {
        let mut s = swipe(d, 1.);
        let mut control = swipe(d, 0.);
        let delta = center(&s) - center(&control);
        s.advance(240., &mut Flat);
        control.advance(240., &mut Flat);
        let moved = (center(&s) - center(&control) - delta) * d;
        assert!(moved > 0.5);
        s.advance(1800., &mut Flat);
        let before = center(&s);
        s.advance(240., &mut Flat);
        assert!((center(&s) - before).abs() < 0.05);
    }
}
#[test]
fn stationary_contact_has_no_impulse() {
    let mut a = swipe(0., 0.);
    let mut b = swipe(0., 1.);
    a.advance(300., &mut Flat);
    b.advance(300., &mut Flat);
    assert_eq!(center(&a), center(&b));
}
#[test]
fn frame_cadence_and_layer_isolation() {
    let mut a = swipe(1., 1.);
    let mut b = a.clone();
    a.advance(600., &mut Flat);
    for _ in 0..100 {
        b.advance(6., &mut Flat)
    }
    for x in 0..64 {
        for y in 0..32 {
            assert_eq!(a.pixel(x, y, false), b.pixel(x, y, false));
        }
    }
    a.advance(30000., &mut Flat);
    assert!(a.dry());
    assert!(!b.dry());
    let old = a.pixel(44, 16, true).0;
    a.push(point(44., 32000.), true, &mut Flat, &TIP);
    a.advance(15., &mut Flat);
    assert!(a.pixel(44, 16, true).0 > old);
    for (out, total) in a.deposited.into_iter().zip(a.totals()) {
        assert!((out - total).abs() / out < 1e-5)
    }
}
#[test]
fn crossing_tiles_and_fibres() {
    let straight = 31 | (15 << 6);
    let f = response([straight; 2], [[1., 0.], [0., 1.]]);
    assert!(f[1] > f[0]);
    assert!(response([straight | (31 << 11); 2], [[1., 0.], [0., 1.]])[2] > f[2]);
    let mut a = Sheet::new(16, 16, Settings::default());
    a.push(
        Sample {
            y: 7.5,
            radius: 0.5,
            ..point(7.5, 0.)
        },
        true,
        &mut Flat,
        &TIP,
    );
    a.advance(15., &mut Flat);
    assert!(a.pixel(8, 7, true).0 > 0. && a.pixel(7, 8, true).0 > 0.);
}
// Flat isolates transport from variations in the paper.

#[test]
fn seepage_can_leave_pigment_behind() {
    for (entrainment, carries) in [(0., false), (1., true)] {
        let mut s = Sheet::new(
            16,
            16,
            Settings {
                entrainment,
                mixing: 0.,
                pooling: 6.,
                storage: 0.05,
                ..Default::default()
            },
        );
        s.push(
            Sample {
                y: 7.5,
                radius: 0.5,
                ..point(7.5, 0.)
            },
            true,
            &mut Flat,
            &TIP,
        );
        s.advance(15., &mut Flat);
        let (mass, _, _, wet) = s.pixel(8, 7, true);
        assert!(wet);
        assert_eq!(mass > 0., carries);
        s.advance(2000., &mut Flat);
        for (out, total) in s.deposited.into_iter().zip(s.totals()) {
            assert!((out - total).abs() < 1e-5);
        }
    }
}

#[test]
fn a_pinned_front_filters_colour_but_allows_water() {
    for pinning in [0., 1.] {
        let mut s = Sheet::new(
            16,
            16,
            Settings {
                pinning,
                coating: 0.6,
                ..Default::default()
            },
        );
        s.push(
            Sample {
                y: 7.5,
                radius: 0.5,
                ..point(7.5, 0.)
            },
            true,
            &mut Flat,
            &TIP,
        );
        s.advance(45., &mut Flat);
        let (m, _, _, wet) = s.pixel(8, 7, true);
        assert!(wet);
        assert_eq!(m > 0., pinning == 0.);
        for (out, total) in s.deposited.into_iter().zip(s.totals()) {
            assert!((out - total).abs() < 1e-5);
        }
    }
}

/// The same deposits must settle identically inside a tile and across tile seams.
/// Different origins also make the final, partly occupied tile a different size.
#[test]
fn translating_wet_ink_across_tile_seams_preserves_each_tick() {
    let mut sheets = [0, 3].map(|offset| {
        let mut sheet = Sheet::new(49 + offset, 51 + offset, Settings::default());
        for (n, (x, y)) in [(23.5, 23.5), (25.5, 23.5), (23.5, 25.5), (25.5, 25.5)].into_iter().enumerate() {
            let sample = Sample {
                x: x + offset as f64,
                y: y + offset as f64,
                radius: 1.5,
                ..point(x, n as f64)
            };
            sheet.push(sample, true, &mut Flat, &TIP);
        }
        sheet
    });
    for tick in 1..=12 {
        for sheet in &mut sheets {
            sheet.advance(15., &mut Flat);
        }
        for y in 8..41 {
            for x in 8..41 {
                for final_mass in [false, true] {
                    let (mass, depth, laid, reached) = sheets[0].pixel(x, y, final_mass);
                    let (other, optical, dab, wet) = sheets[1].pixel(x + 3, y + 3, final_mass);
                    assert_eq!(
                        (mass.to_bits(), depth.to_bits(), laid, reached),
                        (other.to_bits(), optical.to_bits(), dab, wet),
                        "tick {tick}, ({x}, {y}), final_mass={final_mass}"
                    );
                }
            }
        }
    }
}
