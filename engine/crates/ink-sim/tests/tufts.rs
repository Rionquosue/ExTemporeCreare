use etc_ink::{Paper, Sample, Settings, Sheet};
struct Stock(f32);
impl Paper for Stock {
    fn relief(&self, _: usize, _: usize) -> f32 {
        self.0
    }
    fn factors(&self, _: usize, _: usize) -> [f32; 3] {
        [1.; 3]
    }
}
fn dab(relief: f32, pressure: f64, enabled: bool, value: f32) -> Sheet {
    let mut s = Sheet::new(
        128,
        128,
        Settings {
            split_tufts: enabled,
            diffusion: 0.,
            ..Default::default()
        },
    );
    let mut p = Stock(relief);
    for i in 0..=6 {
        s.push(
            Sample {
                x: 64.,
                y: 64.,
                time: i as f64 * 20.,
                pressure,
                radius: 42.,
                angle: 0.,
                flow: 1.,
                aspect: 1.,
            },
            i == 0,
            &mut p,
            &[value; 9216],
        );
    }
    s
}
fn outer(s: &Sheet) -> usize {
    (0..128)
        .flat_map(|x| (0..128).map(move |y| (x, y)))
        .filter(|&(x, y)| (y < 19 || y >= 109) && s.pixel(x, y, true).0 > 0.)
        .count()
}
#[test]
fn tips_follow_pressure_and_paper() {
    let high = dab(0.95, 1., true, 1.);
    assert!(outer(&high) > 0);
    assert_eq!(outer(&dab(0.95, 1., false, 1.)), 0);
    assert_eq!(outer(&dab(0.95, 0.1, true, 1.)), 0);
    assert_eq!(outer(&dab(0.2, 1., true, 1.)), 0);
    assert_eq!(dab(0.95, 1., true, 0.).deposited, [0.; 2]);
    for (out, total) in high.deposited.into_iter().zip(high.totals()) {
        assert!((out - total).abs() / out < 1e-5);
    }
}

#[test]
fn idle_redraw_does_not_consume_strand_refill_time() {
    let point = |x, time| Sample {
        x,
        y: 16.,
        time,
        pressure: 0.85,
        radius: 4.,
        angle: 0.,
        aspect: 1.,
        flow: 1.,
    };
    const TIP: [f32; 9216] = [1.; 9216];
    let settings = Settings {
        strands: true,
        ..Settings::default()
    };
    let mut sheet = Sheet::new(80, 40, settings);
    sheet.push(point(12., 0.), true, &mut Stock(0.5), &TIP);
    sheet.push(point(36., 35.), false, &mut Stock(0.5), &TIP);
    let mut preview = sheet.clone();
    preview.advance(85., &mut Stock(0.5));
    for s in [&mut preview, &mut sheet] {
        s.push(point(50., 120.), true, &mut Stock(0.5), &TIP);
        assert_eq!(s.strand_profile().count(), 64);
        for (out, total) in s.deposited.into_iter().zip(s.totals()) {
            assert!((out - total).abs() / out < 1e-5);
        }
    }
    assert!(preview.strand_profile().eq(sheet.strand_profile()));
}
