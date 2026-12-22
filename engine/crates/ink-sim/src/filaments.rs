//! Wet strand contact. Each elastic chain has the same tip-to-root numbering
//! as its hydraulic compartments. Position and normal clearance are in pixels.
use super::{Brush, Paper, Sheet};
// Material coordinates in the ferrule cross section (across, depth).
// A bundle shares a basal pool and a compliant spine. Its hairs retain
// their own tip reservoirs and can part when their menisci break.
#[derive(Clone)]
pub(super) struct Bundle {
    range: std::ops::Range<usize>,
    center: [f64; 2],
    bend: [f64; 2],
    saturation: f64,
}

impl Brush {
    pub(super) fn pack(&mut self) {
        let n = self.rods.len();
        let count = n.min(7);
        for k in 0..count {
            let range = n * k / count..n * (k + 1) / count;
            let phase = std::f64::consts::TAU * k as f64 / (count - 1).max(1) as f64;
            let center = if k == 0 {
                [0., 0.]
            } else {
                [0.64 * phase.cos(), 0.64 * phase.sin()]
            };
            let m = range.len();
            for (j, i) in range.clone().enumerate() {
                let u = (2. * j as f64 + 1.) / m as f64 - 1.;
                let v = if m == 1 {
                    0.
                } else {
                    (1. - u * u).sqrt() * (j as f64 * 2.39996 + phase).sin()
                };
                let r = &mut self.rods[i];
                r.bundle = k;
                r.section = [center[0] + 0.36 * u, center[1] + 0.36 * v];
            }
            self.bundles.push(Bundle {
                range,
                center,
                bend: [0.; 2],
                saturation: 1.,
            });
        }
        self.contact_order = (0..n).collect();
        self.contact_order
            .sort_unstable_by(|&a, &b| self.rods[a].section[1].total_cmp(&self.rods[b].section[1]));
    }
    pub(super) fn mix_bases(&mut self, dt: f64) {
        // Mix only at the shoulder. Redistributing both extensive quantities
        // by capacity conserves water and pigment within each bundle.
        let fraction = 1. - (-dt / self.mechanics.exchange_ms.max(0.01)).exp();
        for b in &self.bundles {
            let rows = &mut self.rows[b.range.clone()];
            let mut total = [0.; 3];
            for row in rows.iter() {
                let a = row[8];
                total[0] += a.cap;
                total[1] += a.water;
                total[2] += a.ink;
            }
            for row in rows {
                let a = &mut row[8];
                let share = a.cap / total[0];
                a.water += fraction * (share * total[1] - a.water);
                a.ink += fraction * (share * total[2] - a.ink);
            }
        }
    }
    fn bend_bundles(&mut self, q: Pose, transverse: f64, axial: f64) {
        for b in &mut self.bundles {
            let mut cap = 0.;
            let mut water = 0.;
            for row in &self.rows[b.range.clone()] {
                for a in &row[..4] {
                    cap += a.cap;
                    water += a.water;
                }
            }
            b.saturation = (water / cap).clamp(0., 1.);
            let [x, z] = b.center;
            let bearing = (q.pressure - z * 0.44).clamp(0., 1.);
            let drag = (0.045 + 0.09 * bearing) * (1.45 - 0.55 * b.saturation);
            let ease = 1. - (-q.dt / (6. + 12. * bearing)).exp();
            let fan = x * (0.056 * self.splay + 0.14 * (1. - b.saturation));
            b.bend[0] += ease * (fan - transverse * drag - b.bend[0]);
            b.bend[1] += ease * (-axial * drag - b.bend[1]);
        }
    }
}

type V = [f64; 3];
fn delta(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V, w: f64, b: V) -> V {
    [a[0] + w * b[0], a[1] + w * b[1], a[2] + w * b[2]]
}
fn length(d: V) -> f64 {
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}
fn mix(a: V, b: V, t: f64) -> V {
    add(a, t, delta(b, a))
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub x: f64,
    pub y: f64,
    pub sn: f64,
    pub cs: f64,
    pub r: f64,
    pub aspect: f64,
    pub pressure: f64,
    pub dt: f64,
    pub v: [f64; 2],
    pub unloading: f64,
    pub flow: f64,
    pub dwell: f64,
    pub transfer: f64,
}
pub(super) struct Contact {
    pub xx: usize,
    pub yy: usize,
    pub rx: f64,
    pub ry: f64,
    pub u: f64,
    pub v: f64,
    pub mask: f64,
    pub pressure: f64,
    pub dwell: f64,
    pub transfer: f64,
    pub hair: usize,
    pub level: usize,
    pub height: f64,
    pub coupling: f64,
}
#[derive(Clone)]
pub(super) struct Rod {
    pub(super) bundle: usize,
    pub(super) section: [f64; 2],
    node: [V; 10],
    last: [V; 10],
    velocity: [V; 10],
    rest: [V; 10],
    pub initialized: bool,
    pub gap: f64,
    pub(super) stiffness: f64,
    reach: f64,
    crimp: f64,
    clearance: f64,
    // Transverse displacement in pitches and springback within the wet tuft.
    gather: f64,
    peel: f64,
    travel: f64,
    shed: f64,
    springback: f64,
    split: f64,
}
impl Rod {
    pub fn new(i: usize, stiffness: f64) -> Self {
        // Material variation is fixed for the life of the brush, never per dab.
        let phase = (i as f64 + 1.) * 2.39996323;
        Self {
            bundle: 0,
            section: [0.; 2],
            node: [[0.; 3]; 10],
            last: [[0.; 3]; 10],
            velocity: [[0.; 3]; 10],
            rest: [[0.; 3]; 10],
            initialized: false,
            gap: 1.,
            stiffness: (0.74 + 0.25 * phase.cos()) * stiffness.max(0.05),
            reach: 0.10 * phase.sin() + 0.13 * (0.52 * phase).cos(),
            crimp: (phase * 0.83).sin(),
            gather: 0.,
            peel: 0.,
            travel: 0.,
            shed: 0.,
            springback: 0.,
            split: 0.,
            clearance: (phase * 1.38).cos(),
        }
    }
    fn integrate(&mut self, pose: Pose, drag: f64) {
        if !self.initialized {
            self.node = self.rest;
            self.velocity = [[0.; 3]; 10];
            self.initialized = true;
        }
        self.last = self.node;
        let dt = pose.dt.clamp(0.05, 8.);
        // Damped elastic return plus tangential paper drag. Projected length
        // constraints below keep a stuck end from stretching indefinitely.
        for j in 0..9 {
            let free = 1. - j as f64 / 9.;
            let stiffness = self.stiffness * (0.44 - 0.29 * free);
            let inertia = dt * 0.62 * (-dt * 0.28).exp();
            let mut q = add(self.last[j], inertia, self.velocity[j]);
            q = mix(q, self.rest[j], 1. - (-dt * stiffness).exp());
            // The imposed shaft motion is common to all nodes.
            let drive = delta(self.rest[9], self.last[9]);
            for k in 0..2 {
                q[k] += (drive[k] - inertia * self.velocity[9][k]) * (-dt * stiffness).exp();
            }
            // Minimize k|x-x_free|²/2 + mu R |x-x_old| separately in
            // longitudinal and transverse directions (Chu & Tai, 2004).
            let reaction = (-self.rest[j][2]).max(0.) + 0.07;
            if self.last[j][2] < 0.15 {
                let d = delta(q, self.last[j]);
                let stick = drag * free * reaction * (dt * 0.7).min(1.) / self.stiffness;
                let u = d[0] * pose.cs + d[1] * pose.sn;
                let v = d[1] * pose.cs - d[0] * pose.sn;
                let du = u.clamp(-0.48 * stick, 0.48 * stick);
                let dv = v.clamp(-stick, stick);
                q[0] -= du * pose.cs - dv * pose.sn;
                q[1] -= du * pose.sn + dv * pose.cs;
            }
            self.node[j] = q;
        }
        self.node[9] = self.rest[9];
        for _ in 0..3 {
            for j in (0..9).rev() {
                let segment = delta(self.node[j], self.node[j + 1]);
                let rest = delta(self.rest[j], self.rest[j + 1]);
                let dist = length(segment).max(1e-8);
                let correction = 0.82 * (length(rest) / dist - 1.);
                let fixed = if j == 8 { 1. } else { 0.65 };
                self.node[j] = add(self.node[j], fixed * correction, segment);
                if j < 8 {
                    self.node[j + 1] = add(self.node[j + 1], -(1. - fixed) * correction, segment);
                }
                // Discrete bending energy acts on change of curvature from rest.
                if j > 0 {
                    let bend = mix(
                        delta(self.node[j - 1], self.rest[j - 1]),
                        delta(self.node[j + 1], self.rest[j + 1]),
                        0.5,
                    );
                    self.node[j] = mix(
                        self.node[j],
                        add(self.rest[j], 1., bend),
                        0.44 * self.stiffness,
                    );
                }
                self.node[j][2] = self.node[j][2].max(-0.85);
            }
        }
        for j in 0..10 {
            let d = delta(self.node[j], self.last[j]);
            self.velocity[j] = add([0.; 3], 1. / dt.max(length(d) / 6.), d);
        }
    }
}
impl Brush {
    fn gather_tufts(&mut self, q: Pose, unloading: f64, shear: f64) {
        // Make contiguous subtufts from the wet bridges. A small bridge
        // carries liquid before it is strong enough to lock two hairs.
        let n = self.rods.len();
        let mut first = 0;
        while first < n {
            let mut end = first + 1;
            while end < n && self.bridges[end] > 0.28 {
                end += 1;
            }
            let center = (first + end - 1) as f64 * 0.5;
            let stiffness = self.rods[first..end]
                .iter()
                .map(|r| r.stiffness)
                .sum::<f64>()
                / (end - first) as f64;
            let wet = (self.rows[first][0].water / self.rows[first][0].cap).clamp(0., 1.);
            let separation = (1.60 * unloading + 0.42 * shear + (1. - wet) * 0.42).min(1.);
            let load = (0.96 * separation + 0.24 * (1. - q.pressure)).min(1.);
            let ease = 1. - (-q.dt.max(0.) / 4.).exp();
            // The tip contracts more than the root; joined hairs move as
            // a unit. Do not instantaneously snap after a bridge ruptures.
            for i in first..end {
                let rod = &mut self.rods[i];
                let t = if rod.initialized { ease } else { 1. };
                let bias = (center - i as f64) * load * self.mechanics.pull * 2.;
                rod.gather += (bias - rod.gather) * t;
                rod.split += (separation - rod.split) * t;
                // Use material-length variation over a tuft, not independent
                // contact noise. Long hairs can remain loaded after unloading.
                let t0 = ((i as f64 + 0.5) / n as f64) * 14.;
                let material = |k: f64| (0.5 + 0.5 * (k * 2.399963 + 0.9).cos()).powi(3);
                let length = material(t0.floor()) * (1. - t0.fract())
                    + material(t0.floor() + 1.) * t0.fract();
                let recoil = (0.91 * length + 0.25 * (0.9 - stiffness) + 0.18 * rod.reach).max(0.)
                    * separation;
                rod.springback += (recoil - rod.springback) * t;
            }
            first = end;
        }
    }
    /// How frayed the tuft is now: the hairs' mean split, 0 (one body) to 1.
    fn fray(&self) -> f64 {
        self.rods.iter().map(|r| r.split).sum::<f64>() / self.rods.len().max(1) as f64
    }
    fn solve_rods(&mut self, q: Pose, depth: f64) {
        let n = self.rods.len();
        let pitch = 2. * q.r * q.aspect / n as f64;
        let release = (self.splay - q.pressure).clamp(0., 0.5);
        let relaxation = (release / q.pressure.max(0.15)).min(0.8);
        let recoil = self.lag[0].hypot(self.lag[1]).min(0.3);
        // Brush velocity is filtered over 23 ms. Resolve drag in the
        // shaft frame so a cross stroke fans and a reversal buckles.
        let [vx, vy] = self.velocity;
        let scale = 1. / (0.65 + vx.hypot(vy));
        let transverse = (vy * q.cs - vx * q.sn) * scale;
        let axial = (vx * q.cs + vy * q.sn) * scale;
        let speed = vx.hypot(vy);
        // Blend in the current sweep: the hydraulic velocity alone lags a short flick.
        let sweep = q.v[0].hypot(q.v[1]);
        // A fast translation alone cannot fling ink from a compressed tuft.
        let fast = q.unloading * ((0.65 * sweep + 0.35 * speed - 1.6) / 2.4).clamp(0., 1.);
        let c = axial / (speed.max(1e-6) * scale);
        let d = transverse / (speed.max(1e-6) * scale);
        let light = (1. - q.pressure).clamp(0., 1.);
        self.bend_bundles(q, transverse, axial);
        self.gather_tufts(
            q,
            relaxation,
            recoil + light * (0.50 * transverse.abs() + 0.35 * axial.abs()),
        );
        let fray = self.fray();
        for (i, rod) in self.rods.iter_mut().enumerate() {
            let wet = (self.rows[i][0].water / self.rows[i][0].cap).clamp(0., 1.);
            let [side, layer] = rod.section;
            let bundle = &self.bundles[rod.bundle];
            let outer = side.abs().powi(4);
            let spread = self.mechanics.outer_reach * (0.025 + 0.06 * self.splay + 0.18 * release);
            let compressed = 0.65 * q.pressure + 0.35 * self.splay;
            let clump = self.centers[i] - i as f64 - 0.5;
            let half = (1. - side * side * 0.96).sqrt();
            // Long fibres unbend while shorter neighbours leave the sheet.
            // The tuft length at release depends on its still-loaded belly;
            // the handle radius can shrink faster than the ends spring back.
            let extension =
                self.mechanics.outer_reach * (rod.springback * (1.9 + 1.2 * relaxation)).min(0.98);
            // Correlated lay of neighbouring hairs, independent of resolution.
            let lay = (side * 24. + 0.7).sin() * 0.65 + (side * 39.).cos() * 0.35;
            let compliance = (1. + 0.55 * lay) / (0.6 + rod.stiffness);
            let len = self.mechanics.length.max(0.1);
            let flex = q.r * len * compliance * (0.055 + 0.20 * rod.split);
            // On a fast lift, contact rolls from belly to isolated tips.
            // Exposed hairs lift first. The core continues feeding the
            // centre of the stroke until pressure falls away.
            let rim = side.hypot(layer);
            let exposed = (0.08 + 1.3 * rim).min(1.);
            // Short exposed lengths stay stiffer under the same drag.
            let free_length = q.r * len / (q.r * len + 18.);
            let target = (free_length * exposed * speed / (speed + 0.9)
                * (release * 8.0 * (1. + 0.35 * layer + 0.22 * lay)))
                .clamp(0., 1.);
            if !rod.initialized {
                rod.peel = 0.;
                rod.travel = 0.;
            }
            rod.travel += sweep * q.dt;
            let flick = fast * (release * 4. + 0.38 * rim * light).min(1.);
            let target = target.max(flick * (0.63 + 0.49 * rim)).min(1.);
            let tau = if target > rod.peel {
                6. / (1. + 3. * fast)
            } else {
                21.
            };
            let previous = rod.peel;
            rod.peel += (target - rod.peel) * (1. - (-q.dt / tau).exp());
            // Only a fraction of the peripheral hairs carry a free bead;
            // a frayed tuft has more separate tips to throw one.
            let threshold = 0.53 + 0.11 * rod.reach;
            let exposed_fraction = (22. / n as f64 * (0.5 + 1.5 * fray)).min(1.);
            rod.shed = if previous < threshold
                && rod.peel >= threshold
                && flick > 0.6
                && rim > 0.52
                && ((i as f64 + 1.) * 0.61803399).fract() < exposed_fraction
            {
                flick
            } else {
                0.
            };
            let peel = rod.peel * rod.peel * (3. - 2. * rod.peel);
            // Exposed tips skip across the relief. Phase follows distance, not dabs.
            let skip = (rod.travel * (0.22 + 0.12 * rod.stiffness) + 5. * rod.crimp).sin();
            let scatter = fast * rim * peel.sqrt();
            let buckle = (-axial).max(0.) * light;
            let (mut tip_across, mut tip_along) = (0., 0.);
            for (j, pt) in rod.rest.iter_mut().enumerate() {
                let f = j as f64 / 9.;
                let free = 1. - f;
                let t = (j as f64 / 5.).min(1.);
                let reach = rod.reach * (0.20 + release * 1.35 + 0.20 * outer) + extension;
                // As the shaft stands up the bent ends spring back underneath it.
                let recovery = peel * free * free * q.r * (0.56 + 0.29 * rod.crimp + 0.18 * layer);
                let along = recovery + q.r * (0.12 * layer + bundle.bend[1] * free * free)
                    - axial * flex * free * free
                    + q.r * half * ((2. * t - 1.) * 0.89 * len + 0.18 - reach * (1. - t).powi(2));
                let mut across =
                    side * q.aspect * q.r * (0.85 + outer * spread) * (1. - 0.5 * f * f);
                across += q.r * q.aspect * bundle.bend[0] * free * free;
                across += peel * q.r * free * free * (side * 0.45 + 0.17 * lay);
                across += pitch * free * (clump * 0.55 + rod.gather);
                across += rod.crimp * q.r * free * free * (0.012 + 0.02 * release);
                across += free
                    * free
                    * (flex * (lay * buckle - transverse)
                        + q.r * rod.split * (0.12 * lay + 0.035 * rod.crimp));
                // A compressed strand lies on the sheet near the tip and
                // curves upwards towards the ferrule. Shorter hairs lift first.
                let heel =
                    3.94 + 0.43 * depth * compressed - rod.split * (1.45 + 0.75 * lay) + 0.13 * lay;
                let heel = heel * (1. - peel).powi(2);
                let rise = (j as f64 - heel).max(0.);
                let z = scatter * (-0.95 + 3.5 * skip + 2. * t)
                    + peel * (0.72 + 1.1 * rod.clearance - 0.7 * lay + 4.0 * t)
                    + layer * (0.19 + light * 0.82 + f * f * f * q.r * 0.16)
                    + rise * rise * q.r * 0.089
                    - 0.55
                    - 0.62 * compressed
                    + 0.21 * rod.clearance
                    + outer * (0.04 + self.mechanics.outer_threshold)
                    + 0.35 * (1. - wet)
                    + light * (rod.split + buckle * 0.45) * (1. - lay) * (0.20 + 0.39 * t)
                    + rod.split * (0.05 + 0.45 * t + rod.clearance * 0.4);
                // Flexible ends comb into the sweep. Reduce the transverse
                // projection of the contact segment relative to its own tip.

                let comb = (peel * 1.55).min(0.96) * free;
                let cross = if j == 0 {
                    0.
                } else {
                    (across - tip_across) * c - (along - tip_along) * d
                };
                if j == 0 {
                    tip_across = across;
                    tip_along = along;
                }
                let slip = scatter
                    * q.r
                    * free
                    * free
                    * (0.53 * rod.crimp + 0.42 * side + 1.25 * rod.crimp.powi(9));
                let along = along + (comb * cross - slip) * d;
                let across = across - (comb * cross - slip) * c;
                *pt = [
                    q.x + along * q.cs - across * q.sn,
                    q.y + along * q.sn + across * q.cs,
                    z,
                ];
            }
            rod.integrate(
                q,
                (0.10 + 0.15 * rod.stiffness + 0.1 * (1. - wet)) * (compressed + release).min(1.),
            );
        }
        // Menisci carry both mechanical traction and inter-strand liquid.
        // Measure the actual separation for the next bridge update.
        for i in 1..n {
            let (a, b) = self.rods.split_at_mut(i);
            let (a, b) = (&mut a[i - 1], &mut b[0]);
            if a.bundle != b.bundle {
                continue;
            }
            let mut gap = 0.;
            for j in 0..3 {
                let d = delta(b.node[j], a.node[j]);
                let across = d[1] * q.cs - d[0] * q.sn;
                let dz = d[2];
                gap += across.hypot(dz);
                let force = 0.20 * self.bridges[i] * (1. - j as f64 / 3.);
                let step = force * (across - 0.48 * pitch).clamp(-pitch, pitch);
                let traction = [-q.sn * step, q.cs * step, force * dz];
                a.node[j] = add(a.node[j], 1., traction);
                b.node[j] = add(b.node[j], -1., traction);
            }
            b.gap = (gap / (3. * pitch.max(0.2))).clamp(0.55, 1.6);
        }
    }
}

impl Sheet {
    // A loaded tip can shed a bead as it springs clear. Project its short
    // flight in the current travel direction, then use normal paper transfer
    // so every drop is debited to the originating tip.
    /// A peeled hair throws its bead(s) ahead of the tip: more, farther apart and
    /// wider with a faster flick (`strength`, the speed it was flung at) and a more
    /// frayed tuft (this hair's split and the tuft's).
    fn shed(&mut self, q: Pose, p: &mut impl Paper, i: usize, strength: f64) {
        let _t = crate::profile::time(crate::profile::Section::Splatter);
        let r = &self.brush.rods[i];
        let speed = q.v[0].hypot(q.v[1]);
        let tip = self.brush.rows[i][0];
        let wet = (tip.water / tip.cap).clamp(0., 1.);
        let [side, depth] = r.section;
        let seed = (r.crimp + 1.) * 0.5;
        let fray = (0.5 * r.split + 0.5 * self.brush.fray()).clamp(0., 1.);
        let fling = ((speed - 1.6) / 4.).clamp(0., 1.);
        let flight = (5. + 10. * seed) * strength * (5.5 / speed).min(1.) * (0.8 + 0.5 * fling);
        let spread = (side + 0.45 * r.clearance) * 0.65 * (1. + 1.2 * fray);
        let radius = (0.52 + 2.6 * depth.abs().powi(2)) * wet * (speed / 4.).min(1.);
        let beads = 1 + (3. * strength * fling.max(0.25) * fray).round() as usize;
        let node = r.node[0];
        for b in 0..beads {
            // Correlated, repeatable scatter along and across the throw.
            let k = ((i as f64 + 1.) * 0.754877666 + b as f64 * 0.569840291).fract();
            let reach = flight * if beads > 1 { 0.45 + 1.1 * k } else { 1. };
            let across = spread + (k - 0.5) * 0.5 * fray;
            let x = node[0] + reach * (q.v[0] - across * q.v[1]);
            let y = node[1] + reach * (q.v[1] + across * q.v[0]);
            let radius = radius * if b == 0 { 1. } else { 0.85 - 0.4 * k };
            self.bead(q, p, i, x, y, radius);
        }
    }

    /// One ink bead of `radius` at (`x`, `y`) from hair `i`.
    fn bead(&mut self, q: Pose, p: &mut impl Paper, i: usize, x: f64, y: f64, radius: f64) {
        if radius <= 0. || x < -radius || y < -radius {
            return;
        }
        for yy in (y - radius - 1.).max(0.) as usize..((y + radius + 1.) as usize).min(self.height) {
            for xx in (x - radius - 1.).max(0.) as usize..((x + radius + 1.) as usize).min(self.width) {
                let dx = xx as f64 + 0.5 - x;
                let dy = yy as f64 + 0.5 - y;
                let mask = (radius + 0.5 - dx.hypot(dy)).clamp(0., 1.) * q.flow;
                if mask > 0. {
                    self.deposit(
                        Contact {
                            xx,
                            yy,
                            rx: dx,
                            ry: dy,
                            u: 0.,
                            v: 0.,
                            mask,
                            pressure: q.pressure,
                            dwell: 0.,
                            transfer: q.transfer,
                            hair: i,
                            level: 0,
                            height: -0.55,
                            coupling: 1.4,
                        },
                        p,
                    );
                }
            }
        }
    }
    pub(super) fn trace_filaments(&mut self, q: Pose, p: &mut impl Paper) {
        let _t = crate::profile::time(crate::profile::Section::Strands);
        // Local y is the direction of the free ends, local x spans the bundle.
        let axis = Pose {
            cs: q.sn,
            sn: -q.cs,
            ..q
        };
        self.brush.solve_rods(axis, self.settings.contact_depth);
        let n = self.brush.rods.len();
        let m = self.brush.mechanics;
        let pitch = 2. * q.r * q.aspect / n as f64;
        // Lower fibres touch the paper before upper fibres can take
        // the remaining unpainted fraction. Use precomputed material order.
        let speed_factor = q.unloading * ((q.v[0].hypot(q.v[1]) - 1.6) / 2.4).clamp(0., 1.);
        for rank in 0..n {
            let i = self.brush.contact_order[rank];
            // Retain subpixel trails from the fastest lifted hairs.
            let cutoff =
                (0.67 - 0.60 * self.brush.rods[i].peel * speed_factor) * q.flow * pitch.min(1.);
            let shed = self.brush.rods[i].shed;
            if shed > 0. {
                self.shed(q, p, i, shed);
            }
            let side = self.brush.rods[i].section[0];
            let saturation = self.brush.bundles[self.brush.rods[i].bundle].saturation;
            let outer = side.powi(4);
            let bridge = self.brush.bridges[i].max(self.brush.bridges[i + 1]);
            let width = pitch
                * (1. - 0.72 * self.brush.rods[i].peel.powi(2))
                * (0.27 + 0.88 * saturation)
                * (1. - 0.52 * self.brush.rods[i].split)
                * (m.contact_radius + 0.10 * q.pressure)
                * (1. + outer * (m.outer_width - 1.))
                * (1. + 0.16 * bridge);
            // Lower bundles take more of the normal load; the reservoir
            // still limits each hair independently.
            let bearing = (q.pressure - self.brush.rods[i].section[1] * 0.48).clamp(0., 1.);
            let coupling =
                (1. + 0.19 * bearing) * (1. + 0.10 * bridge) * (1. - outer * (1. - m.outer_flow));
            for j in 0..9 {
                let rod = &self.brush.rods[i];
                let a = rod.node[j];
                let b = rod.node[j + 1];
                let old_a = rod.last[j];
                let old_b = rod.last[j + 1];
                if a[2].min(b[2]).min(old_a[2]).min(old_b[2]) > 1.33 {
                    continue;
                }
                // Sweep each tapered segment, never across a pen-up. Limit
                // substeps on teleports and use a single pass for a static dab.
                let travel = |u: V, v: V| (u[0] - v[0]).hypot(u[1] - v[1]);
                let steps = (travel(a, old_a).max(travel(b, old_b)) / 1.4)
                    .ceil()
                    .clamp(1., 12.) as usize;
                for step in 1..=steps {
                    let t = step as f64 / steps as f64;
                    let start = mix(old_a, a, t);
                    let end = mix(old_b, b, t);
                    let d = delta(end, start);
                    let len = d[0].hypot(d[1]);
                    if len < 1e-6 {
                        continue;
                    }
                    let nx = d[0] / len;
                    let ny = d[1] / len;
                    let pad = width + 0.6;
                    let x0 = (start[0].min(end[0]) - pad) as usize;
                    let y0 = (start[1].min(end[1]) - pad) as usize;
                    let x1 = ((start[0].max(end[0]) + pad).ceil() as usize).min(self.width);
                    let y1 = ((start[1].max(end[1]) + pad).ceil() as usize).min(self.height);
                    for yy in y0..y1 {
                        for xx in x0..x1 {
                            let dx = xx as f64 + 0.5 - start[0];
                            let dy = yy as f64 + 0.5 - start[1];
                            let along = nx * dx + ny * dy;
                            if along < -0.5 || along > len + 0.5 {
                                continue;
                            }
                            let f = (along / len).clamp(0., 1.);
                            let height = start[2] + f * d[2];
                            if height > 1.33 {
                                continue;
                            }
                            let u = j as f64 + f;
                            let half = width * (0.42 + 0.58 * (u / 1.75).min(1.));
                            let lateral = (nx * dy - ny * dx).abs();
                            let cross = ((half + 0.5 - lateral) * m.gap_loss / 2.5)
                                .clamp(0., (2. * half).min(1.));
                            if cross <= 0. {
                                continue;
                            }
                            let axial = (along + 0.5).min(len + 0.5 - along).clamp(0., len.min(1.));
                            // Keep partial pixel shoulders narrow on a fanned strand.
                            let mask = q.flow
                                * (cross * axial * 3.65).min(1.)
                                * (1. - 0.04 * (1. - bridge));
                            if mask < cutoff {
                                continue;
                            }
                            if mask < 1e-5 {
                                continue;
                            }
                            let rx = (xx as f64 + 0.5 - q.x) / q.r;
                            let ry = (yy as f64 + 0.5 - q.y) / q.r;
                            let level = j + usize::from(f > 0.5);
                            self.deposit(
                                Contact {
                                    xx,
                                    yy,
                                    rx,
                                    ry,
                                    u: rx * q.cs + ry * q.sn,
                                    v: side,
                                    mask,
                                    pressure: q.pressure,
                                    dwell: q.dwell,
                                    transfer: q.transfer,
                                    hair: i,
                                    level,
                                    height,
                                    coupling,
                                },
                                p,
                            );
                        }
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn wet_flick_sheds_ink_only_at_speed() {
        for dt in [1., 12.] {
            let mut s = sheet(64);
            let mut drops = 0;
            for i in 0..=16 {
                let pressure = (0.8 - 0.09 * ((i - 7) as f64).max(0.)).max(0.05);
                let mut point = sample(24. + 6. * i as f64, pressure, 80. + dt * i as f64);
                point.radius = 24. * pressure.sqrt();
                s.push(point, i == 0, &mut Flat, &TIP);
                drops += s.brush.rods.iter().filter(|r| r.shed > 0.).count();
            }
            assert_eq!(drops > 0, dt == 1.);
            for k in 0..2 {
                assert!((s.totals()[k] - s.deposited[k]).abs() < s.deposited[k] * 1e-5);
            }
        }
    }
    #[test]
    fn moving_lift_leaves_multiple_ink_tracks() {
        let mut s = Sheet::new(
            800,
            320,
            Settings {
                strands: true,
                ..Settings::default()
            },
        );
        for i in 0..=120 {
            let t = i as f64 / 120.;
            let wave = (std::f64::consts::TAU * t).sin();
            let pressure = 0.12 + 0.71 * (std::f64::consts::PI * t).sin().powf(0.8);
            let mut p = sample(46. + 698. * t, pressure, 3. * i as f64);
            p.y = 150. - 56. * wave;
            p.radius = 76. * pressure.sqrt();
            p.angle = 1. + 0.42 * wave;
            s.push(p, i == 0, &mut Flat, &TIP);
        }
        // Count ink runs across the trailing sweep, before the very end.
        // A solid belly with only a split last dab must fail.
        let runs = |x| {
            (1..320)
                .filter(|&y| s.pixel(x, y, true).1 > 0.53 && s.pixel(x, y - 1, true).1 <= 0.53)
                .count()
        };
        assert!((670..711).filter(|&x| runs(x) >= 3).count() > 20);
    }
    #[test]
    fn depleted_shoulder_draws_only_from_its_own_bundle() {
        let mut b = sheet(64).brush;
        assert_eq!(b.bundles.len(), 7);
        let edge = b.bundles[0].range.end;
        let other = b.rows[edge][0];
        b.draw(edge - 1, 0, 1e6);
        b.draw(edge - 1, 8, 1e6);
        let before = b.rows[0][8];
        b.mix_bases(40.);
        b.clump(40.);
        assert!(b.rows[edge - 1][8].water > 0. && b.rows[edge - 1][8].ink > 0.);
        assert!(b.rows[0][8].water < before.water && b.rows[0][8].ink < before.ink);
        assert_eq!(b.bridges[edge], 0.);
        assert_eq!(other.water, b.rows[edge][0].water);
        assert_eq!(other.ink, b.rows[edge][0].ink);
    }
    #[test]
    fn sideways_drag_loads_and_bends_bundles_unequally() {
        let mut s = sheet(64);
        for i in 0..16 {
            s.push(
                sample(40. + 4. * i as f64, 0.5, i as f64 * 4.),
                i == 0,
                &mut Flat,
                &TIP,
            );
        }
        let b = &s.brush.bundles;
        assert!(
            b.iter()
                .any(|a| (a.saturation - b[0].saturation).abs() > 1e-5)
        );
        assert!(b.iter().any(|a| (a.bend[0] - b[0].bend[0]).abs() > 0.01));
    }

    #[test]
    fn cross_stroke_bends_tips_behind_shaft_in_both_directions() {
        for direction in [-1., 1.] {
            let mut s = sheet(37);
            for i in 0..=12 {
                let x = 75. + direction * (i as f64 - 6.) * 3.;
                s.push(sample(x, 0.35, i as f64 * 4.), i == 0, &mut Flat, &TIP);
            }
            let offset = s
                .brush
                .rods
                .iter()
                .map(|r| r.node[0][0] - 75. - direction * 18.)
                .sum::<f64>()
                / 37.;
            assert!(direction * offset < 0., "tip offset {offset}");
        }
    }
    use super::*;
    use crate::{Sample, Settings};
    const TIP: [f32; 9216] = [1.; 9216];
    struct Flat;
    impl Paper for Flat {
        fn relief(&self, _: usize, _: usize) -> f32 {
            0.5
        }
        fn factors(&self, _: usize, _: usize) -> [f32; 3] {
            [1.; 3]
        }
    }
    fn sheet(n: usize) -> Sheet {
        let mut s = Settings {
            strands: true,
            diffusion: 0.,
            momentum: 0.,
            ..Settings::default()
        };
        s.bristles.count = n;
        Sheet::new(160, 120, s)
    }
    fn sample(x: f64, pressure: f64, time: f64) -> Sample {
        Sample {
            x,
            y: 60.,
            radius: 34. * pressure,
            pressure,
            time,
            angle: 0.,
            flow: 1.,
            aspect: 1.,
        }
    }
    #[test]
    fn lift_splits_contact_and_resets_sweep() {
        let mut s = sheet(64);
        s.push(sample(36., 0.85, 0.), true, &mut Flat, &TIP);
        s.push(sample(38., 0.85, 90.), false, &mut Flat, &TIP);
        let held = s.brush.rods.iter().map(|r| r.split).sum::<f64>();
        s.push(sample(43., 0.22, 105.), false, &mut Flat, &TIP);
        let released = s.brush.rods.iter().map(|r| r.split).sum::<f64>();
        assert!(released > held + 5.);
        let deflection = |r: &Rod| length(delta(r.node[0], r.rest[0]));
        assert!(s.brush.rods.iter().any(|r| deflection(r) > 0.1));
        s.push(sample(132., 0.45, 210.), true, &mut Flat, &TIP);
        assert!((0..120).all(|y| s.pixel(87, y, true).0 == 0.));
    }
    #[test]
    fn arbitrary_counts_transfer_from_local_reservoirs() {
        for count in [1, 3, 37, 64, 390, 512] {
            let mut s = sheet(count);
            let inventory = |b: &Brush| {
                b.rows
                    .iter()
                    .flatten()
                    .fold([0.; 2], |[w, c], r| [w + r.water, c + r.ink])
            };
            let start = inventory(&s.brush);
            for i in 0..8 {
                let mut point = sample(20. + i as f64 * 8., 0.71, i as f64 * 5.);
                point.angle = i as f64 * 0.16;
                s.push(point, i == 0, &mut Flat, &TIP);
            }
            let end = inventory(&s.brush);
            for k in 0..2 {
                let supply = [s.brush.feed, s.brush.pigment_feed][k];
                assert!(s.deposited[k] > 0.);
                assert!((start[k] + supply - end[k] - s.deposited[k]).abs() < 1e-5);
                assert!((s.deposited[k] - s.totals()[k]).abs() / s.deposited[k] < 1e-5);
            }
            assert!(
                s.brush
                    .rods
                    .iter()
                    .all(|r| r.node.iter().flatten().all(|x| x.is_finite()))
            );
        }
    }
}

// GLOSSARY
// - Bundle: a group of hairs bending together. Brush::pack, mix_bases, bend_bundles: lay out, share ink between, and bend bundles.
// - delta, add, length, mix: 2-D vector helpers. Pose: the brush pose for one solve. Contact: one hair-paper contact for deposit.
// - Rod: one hair (nodes, stiffness, split, peel, shed bead strength); Rod::new, integrate.
// - Brush::gather_tufts: hairs clump and split as the tuft unloads. fray: the tuft's mean split (0 one body .. 1 frayed).
// - Brush::solve_rods: per-hair bend, peel and shedding (more hairs shed from a frayed tuft).
// - Sheet::shed: a peeled hair's splatter, beads by flick speed and fray (timed as strands.splatter). bead: one bead deposited.
// - trace_filaments is timed as strands.trace (crate::profile).
// - Sheet::trace_filaments: the hairs' contacts painted into the sheet.
// - tests: flick shedding, lift tracks, bundle loading and bending, reservoirs.
