//! Source fire.ts/Sprites on simulation steps, water.ts on completed frames.
//! Seeded emission draws remain in Source order; sprite rotation/water jitter
//! use an independent cosmetic stream, like Source Math.random, never Game RNG.
#[path="native_debris.rs"]
mod debris;
pub(crate) use debris::Hit;
use crate::native_fires::Body;
use std::collections::VecDeque;
use sop_core::{
    fire::{Blaze, Key},
    network::{DriveGraph, GraphMemory, NetworkError},
};
use sop_render::fire_particles::Packet;
const CAPS: [usize; 5] = [700, 400, 700, 900, 1536];
const BYTES: usize = 2 * 1024 * 1024;
#[derive(Clone, Copy)]
struct Puff {
    key: Option<Key>,
    point: [f64; 3],
    velocity: [f64; 3],
    r0: f64,
    r1: f64,
    age: f64,
    life: f64,
    rgb: [f64; 3],
    alpha: f64,
    rotation: f64,
    spin: f64,
    seed: f64,
    fall: f64,
    drag: f64,
    floor: Option<f64>,
    bounce: f64,
    flat: bool,
    glass: bool,
    pane: bool,
    lift: f64,
}
impl Puff {
    fn new(key: Option<Key>, point: [f64; 3], r0: f64, life: f64, rgb: [f64; 3], alpha: f64) -> Self {
        Self {
            key,
            point,
            velocity: [0.; 3],
            r0,
            r1: r0,
            age: 0.,
            life,
            rgb,
            alpha,
            rotation: 0.,
            spin: 0.,
            seed: 0.,
            fall: 0.,
            drag: 0.,
            floor: None,
            bounce: 0.,
            flat: false,
            glass: false,
            pane: false,
            lift: 0.,
        }
    }
}
pub(crate) struct Particles {
    lists: [VecDeque<Puff>; 5],
    rows: Vec<Packet>,
    cosmetic: u32,
    epoch:u32,
    _memory: GraphMemory,
}
impl Particles {
    pub const fn capacity_bytes() -> usize {
        std::mem::size_of::<Self>()
            + (CAPS[0] + CAPS[1] + CAPS[2] + CAPS[3] + CAPS[4])
                * (std::mem::size_of::<Puff>() + std::mem::size_of::<Packet>())
    }
    pub fn new(graph: &DriveGraph, epoch: u32) -> Result<Self, NetworkError> {
        let bytes = Self::capacity_bytes();
        if bytes > BYTES {
            return Err(NetworkError::Limit("Source fire particle retained invoice"));
        }
        let memory = graph.budget().reserve_memory(bytes)?;
        Ok(Self {
            lists: CAPS.map(VecDeque::with_capacity),
            rows: Vec::with_capacity(CAPS.iter().sum()),
            cosmetic: epoch.wrapping_add(0x9e3779b9),
            epoch,
            _memory: memory,
        })
    }
    /// debris.ts reset removes sparks and chips only. Smoke, glow and
    /// cannon spray keep their original lifetimes and random streams.
    pub(crate) fn reset_debris(&mut self) {
        self.lists[2].clear();
        self.lists[3].clear();
        self.rows.clear();
    }
    #[cfg(test)]
    fn counts(&self) -> [usize;5] { self.lists.each_ref().map(VecDeque::len) }
    fn cosmetic(&mut self) -> f64 {
        self.cosmetic ^= self.cosmetic << 13;
        self.cosmetic ^= self.cosmetic >> 17;
        self.cosmetic ^= self.cosmetic << 5;
        f64::from(self.cosmetic) / 4294967296.
    }
    fn add(&mut self, kind: usize, mut p: Puff) {
        // Water writes only a launch velocity and birth offset. The other
        // four lists use Sprites.add's extra rotation and pattern draws.
        if kind != 4 {
            p.rotation = self.cosmetic() * std::f64::consts::TAU;
            p.seed = self.cosmetic();
        }
        if self.lists[kind].len() == CAPS[kind] {
            self.lists[kind].pop_front();
        }
        self.lists[kind].push_back(p);
    }
    pub fn emit(
        &mut self,
        c: Body,
        b: &mut Blaze,
        dt: f64,
        fire: f64,
        thick: f64,
        r: &mut impl FnMut() -> f64,
    ) {
        let (fx, fy) = (c.heading.cos(), c.heading.sin());
        let x = c.point[0] + fx * c.length * 0.3;
        let y = c.point[1] + fy * c.length * 0.3;
        let z = c.ground + c.height * 0.75;
        b.emit += dt * (2.5 + 3.5 * thick + 2.5 * fire) * b.rate;
        while b.emit >= 1. {
            let grey = if fire > 0. {
                0.07 + r() * 0.07
            } else {
                0.6 - thick * 0.35 + r() * 0.1
            };
            let point = [x + (r() - 0.5) * 0.6, y + (r() - 0.5) * 0.6, z + fire * 0.6];
            let velocity = [
                (r() - 0.5) * 0.8 + 0.8,
                (r() - 0.5) * 0.8 + 0.6,
                2.6 + r() + fire * 1.5,
            ];
            let mut p = Puff::new(
                Some(c.key),
                point,
                0.45 + fire * 0.3,
                2.2 + r() * 1.4 + fire * 1.5,
                [grey * 1.04, grey, grey * 0.95],
                0.55 + 0.45 * thick.max(fire),
            );
            p.velocity = velocity;
            p.r1 = 1.8 + thick * 1.5 + fire * 2.;
            p.spin = (r() - 0.5) * 1.2;
            p.drag = 0.25;
            self.add(0, p);
            b.emit -= 1.;
        }
        b.flame += dt * 34. * fire * b.rate;
        while b.flame >= 1. {
            let along = if r() < 0.65 { 0.3 } else { -0.05 };
            let point = [
                c.point[0] + fx * c.length * along + (r() - 0.5) * c.width * 0.7,
                c.point[1] + fy * c.length * along + (r() - 0.5) * c.width * 0.7,
                z - 0.15 + r() * 0.2,
            ];
            let velocity = [
                0.3 + (r() - 0.5) * 0.4,
                0.2 + (r() - 0.5) * 0.4,
                1.6 + r() * 1.4,
            ];
            let r0 = 0.35 + r() * 0.35;
            let r1 = 0.7 + r() * 0.5;
            let life = 0.35 + r() * 0.35;
            let rgb = [1.3, 0.45 + r() * 0.3, 0.08];
            let mut p = Puff::new(Some(c.key), point, r0, life, rgb, 0.8);
            p.velocity = velocity;
            p.r1 = r1;
            p.spin = (r() - 0.5) * 3.;
            self.add(1, p);
            b.flame -= 1.;
        }
        if fire > 0.3 && r() < dt * 6. * b.rate {
            let mut p = Puff::new(
                Some(c.key),
                [x, y, z + 0.4],
                1.4,
                0.35,
                [1., 0.4, 0.08],
                0.22 * fire,
            );
            p.r1 = 1.8;
            self.add(1, p);
            let point = [
                x + (r() - 0.5) * c.width,
                y + (r() - 0.5) * c.width,
                z + 0.5,
            ];
            let velocity = [
                (r() - 0.5) * 1.5 + 0.5,
                (r() - 0.5) * 1.5 + 0.4,
                2. + r() * 3.,
            ];
            let mut p = Puff::new(Some(c.key), point, 0.015, 1. + r() * 1.2, [1.6, 1., 0.5], 1.);
            p.velocity = velocity;
            p.fall = 1.;
            p.drag = 0.8;
            self.add(2, p);
        }
    }
    pub fn steam(&mut self, c: Body, b: &mut Blaze, dt: f64, r: &mut impl FnMut() -> f64) {
        let (fx, fy) = (c.heading.cos(), c.heading.sin());
        let z = c.ground + c.height * 0.8;
        b.emit += dt * 10.;
        while b.emit >= 1. {
            let point = [
                c.point[0] + fx * c.length * 0.2 + (r() - 0.5) * c.width,
                c.point[1] + fy * c.length * 0.2 + (r() - 0.5) * c.width,
                z,
            ];
            let velocity = [(r() - 0.5) * 0.8 + 0.6, (r() - 0.5) * 0.8 + 0.4, 1.6 + r()];
            let r1 = 1.6 + r();
            let mut p = Puff::new(Some(c.key), point, 0.5, 1.4 + r(), [0.92, 0.94, 0.96], 0.45);
            p.velocity = velocity;
            p.r1 = r1;
            p.spin = (r() - 0.5) * 0.8;
            self.add(0, p);
            b.emit -= 1.;
        }
    }
    pub fn fireball(&mut self, c: Body, r: &mut impl FnMut() -> f64) {
        self.fireball_at(Some(c.key),[c.point[0],c.point[1],c.ground],r);
    }
    pub fn aircraft_fireball(&mut self,key:sop_core::helicopter::Key,point:[f64;3],r:&mut impl FnMut()->f64)->Result<(),NetworkError>{
        if key.epoch()!=self.epoch||key.serial()==0||point.into_iter().any(|v|!v.is_finite()){return Err(NetworkError::Invalid("actual aircraft fireball owner"));}
        self.fireball_at(None,point,r);Ok(())
    }
    fn fireball_at(&mut self,key:Option<Key>,point:[f64;3],r:&mut impl FnMut()->f64){
        let [cx,cy,ground]=point;let z=ground+0.6;
        let mut p = Puff::new(key, [cx, cy, z + 1.], 2.5, 0.2, [1.7, 1.5, 1.1], 0.9);
        p.r1 = 6.;
        self.add(1, p);
        let mut p = Puff::new(
            key,
            [cx, cy, ground + 0.05],
            7.,
            0.8,
            [1., 0.45, 0.1],
            0.3,
        );
        p.r1 = 10.;
        p.flat = true;
        self.add(1, p);
        for _ in 0..26 {
            let point = [cx + (r() - 0.5) * 3., cy + (r() - 0.5) * 3., z];
            let a = r() * std::f64::consts::TAU;
            let v = 4. + r() * 7.;
            let point = [point[0], point[1], point[2] + r() * 1.5];
            let velocity = [a.cos() * v, a.sin() * v, 3. + r() * 6.];
            let r0 = 1. + r() * 0.8;
            let r1 = 2.6 + r() * 2.2;
            let life = 0.55 + r() * 0.6;
            let rgb = [1.4, 0.42 + r() * 0.3, 0.08];
            let mut p = Puff::new(key, point, r0, life, rgb, 0.7);
            p.velocity = velocity;
            p.r1 = r1;
            p.spin = (r() - 0.5) * 2.;
            p.drag = 3.;
            self.add(1, p);
        }
        for _ in 0..8 {
            let point = [
                cx + (r() - 0.5) * 1.5,
                cy + (r() - 0.5) * 1.5,
                z + 1. + r() * 1.5,
            ];
            let velocity = [r() - 0.5, r() - 0.5, 4. + r() * 2.];
            let r1 = 3. + r() * 1.5;
            let life = 0.9 + r() * 0.5;
            let mut p = Puff::new(key, point, 1.4, life, [1.4, 0.55, 0.12], 0.6);
            p.velocity = velocity;
            p.r1 = r1;
            p.spin = (r() - 0.5) * 1.5;
            p.drag = 1.2;
            self.add(1, p);
        }
        for i in 0..12 {
            let point = [cx + (r() - 0.5) * 4., cy + (r() - 0.5) * 4., z];
            let a = r() * std::f64::consts::TAU;
            let v = 2. + r() * 4.;
            let point = [point[0], point[1], point[2] + 0.5 + r() * 2.5];
            let velocity = [a.cos() * v, a.sin() * v, 2.5 + r() * 3.];
            let r1 = 3.2 + r() * 2.3;
            let life = 5. + r() * 4.;
            let mut p = Puff::new(
                key,
                point,
                1.3,
                life,
                if i < 5 {
                    [0.2, 0.11, 0.06]
                } else {
                    [0.075, 0.07, 0.065]
                },
                1.,
            );
            p.velocity = velocity;
            p.r1 = r1;
            p.spin = (r() - 0.5) * 0.6;
            p.drag = 1.1;
            self.add(0, p);
        }
        for i in 0..8 {
            let a = f64::from(i) / 8. * std::f64::consts::TAU + r() * 0.5;
            let v = 8. + r() * 5.;
            let r1 = 2.5 + r();
            let life = 1.6 + r();
            let mut p = Puff::new(
                key,
                [cx, cy, ground + 0.6],
                0.8,
                life,
                [0.38, 0.35, 0.32],
                0.35,
            );
            p.velocity = [a.cos() * v, a.sin() * v, 0.3];
            p.r1 = r1;
            p.spin = r() - 0.5;
            p.drag = 2.2;
            self.add(0, p);
        }
        for _ in 0..60 {
            let a = r() * std::f64::consts::TAU;
            let v = 3. + r() * 13.;
            let point = [
                cx + (r() - 0.5) * 2.,
                cy + (r() - 0.5) * 2.,
                ground + 0.6 + r(),
            ];
            let velocity = [a.cos() * v, a.sin() * v, 3. + r() * 12.];
            let r0 = 0.012 + r() * 0.015;
            let mut p = Puff::new(key, point, r0, 0.8 + r() * 1.6, [1.7, 1.15, 0.6], 1.);
            p.velocity = velocity;
            p.fall = 9.8;
            p.drag = 0.5;
            p.floor = Some(ground);
            p.bounce = 0.3;
            self.add(2, p);
        }
        for i in 0..110 {
            let a = r() * std::f64::consts::TAU;
            let v = 2. + r() * 10.;
            let glass = i < 70;
            let g = 0.05 + r() * 0.06;
            let big = r();
            let lift = 0.004 + r() * 0.008;
            let point = [
                cx + (r() - 0.5) * 2.,
                cy + (r() - 0.5) * 2.,
                ground + 0.5 + r(),
            ];
            let velocity = [a.cos() * v, a.sin() * v, 3. + r() * 7.];
            let r0 = if glass {
                0.006 + r() * 0.01
            } else {
                0.015 + big * big * 0.08
            };
            let mut p = Puff::new(
                key,
                point,
                r0,
                20. + r() * 10.,
                if glass {
                    [0.78 * 0.8, 0.86 * 0.8, 0.9 * 0.8]
                } else {
                    [g, g * 0.95, g * 0.9]
                },
                1.,
            );
            p.velocity = velocity;
            p.spin = (r() - 0.5) * 24.;
            p.fall = 9.8;
            p.drag = 0.1;
            p.floor = Some(ground + lift);
            p.lift = lift;
            p.bounce = 0.25;
            p.glass = glass;
            self.add(3, p);
        }
        let mut p = Puff::new(key, [cx, cy, ground + 0.05], 3.4, 60., [0.03; 3], 0.7);
        p.r1 = 3.6;
        p.flat = true;
        self.add(0, p);
    }
    pub fn advance(
        &mut self,
        dt: f64,
        mut floor: impl FnMut(Option<Key>, [f64; 2]) -> Option<f64>,
    ) -> Result<(), NetworkError> {
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("Source fire particle fixed credit"));
        }
        for (kind, list) in self.lists[..4].iter_mut().enumerate() {
            for p in list.iter_mut() {
                p.age += dt;
                if p.age >= p.life {
                    continue;
                }
                let k = (-p.drag * dt).exp();
                for v in &mut p.velocity {
                    *v *= k;
                }
                p.velocity[2] -= p.fall * dt;
                for a in 0..3 {
                    p.point[a] += p.velocity[a] * dt;
                }
                p.rotation += p.spin * dt;
                if let Some(old) = p.floor {
                    if p.point[2] < old
                        && p.velocity[2] < 0.
                        && kind==3
                        && let Some(height) = floor(p.key, [p.point[0], p.point[1]])
                    {
                        p.floor = Some(height + p.lift);
                    }
                    if p.point[2] <= p.floor.unwrap() {
                        p.point[2] = p.floor.unwrap();
                        if p.velocity[2] < 0. {
                            p.velocity[2] *= -p.bounce;
                            p.velocity[0] *= 0.55;
                            p.velocity[1] *= 0.55;
                            p.spin *= 0.5;
                            if p.velocity[2] < 0.4 {
                                p.velocity[2] = 0.;
                                p.fall = 0.;
                                p.velocity[0] *= 0.6;
                                p.velocity[1] *= 0.6;
                                if kind == 3 {
                                    p.flat = true;
                                    p.spin = 0.;
                                    p.drag = 0.;
                                } else {
                                    p.spin *= 0.3;
                                }
                            }
                        }
                        if kind == 3 && p.flat {
                            let v = p.velocity[0].hypot(p.velocity[1]);
                            let factor = if v <= 6. * dt { 0. } else { 1. - 6. * dt / v };
                            p.velocity[0] *= factor;
                            p.velocity[1] *= factor;
                        }
                    }
                }
            }
            list.retain(|p| p.age < p.life);
        }
        Ok(())
    }
    pub fn water(&mut self, dt: f64, jets: impl Iterator<Item = (Key, sop_core::cannon::Jet)>) {
        if dt <= 0. {
            return;
        }
        // Keep launch data unchanged for the arc. Water advances even
        // after the last crew stops, once per accepted picture.
        self.lists[4].retain_mut(|p| {
            p.age += dt;
            p.age < p.life
        });
        let each = (140. * dt).round().max(1.) as usize;
        let mut thrown = 0;
        for (key, jet) in jets {
            for _ in 0..each {
                if thrown == CAPS[4] {
                    return;
                }
                let dx = self.cosmetic() - 0.5;
                let dy = self.cosmetic() - 0.5;
                let dz = self.cosmetic() - 0.5;
                let mut p = Puff::new(Some(key), jet.from, 0.22, 0.4, [1.; 3], 0.3);
                p.age = self.cosmetic() * dt;
                p.velocity = [
                    (jet.to[0] - jet.from[0]) / 0.4 + dx,
                    (jet.to[1] - jet.from[1]) / 0.4 + dy,
                    (jet.to[2] - jet.from[2]) / 0.4 + 4.9 * 0.4 + dz,
                ];
                self.add(4, p);
                thrown += 1;
            }
        }
    }
    pub fn packets(&mut self, tint: [f64; 3], exposure: f64, pixels:u32) -> Result<&[Packet], NetworkError> {
        if pixels==0 || !exposure.is_finite() || !tint.into_iter().all(|v| v.is_finite() && v >= 0.) {
            return Err(NetworkError::Invalid("actual Source sprite tint"));
        }
        self.rows.clear();
        for (kind, list) in self.lists.iter().enumerate() {
            for p in list {
                // A fast wait can span more than one whole flight.
                // Preserve launch order and jitter draws for expired drops.
                if kind == 4 && p.age >= p.life { continue; }
                let k = p.age / p.life;
                let radius = p.r0 + (p.r1 - p.r0) * k.sqrt();
                let (mut rgb, mut alpha) = (p.rgb, p.alpha);
                if kind == 2 {
                    let h = 1. - k;
                    rgb[0] *= 0.55 + 0.45 * h;
                    rgb[1] *= h * h;
                    rgb[2] *= h * h * h;
                    alpha *= if k < 0.75 { 1. } else { (1. - k) / 0.25 };
                } else if kind != 4 {
                    let fade = if kind == 3 {
                        ((1. - k) / 0.25).min(1.)
                    } else if kind == 0 {
                        ((1. - k) * 1.6).min(1.)
                    } else {
                        1. - k
                    };
                    alpha *= fade
                        * if kind == 3 {
                            1.
                        } else {
                            (p.age / (0.12_f64.min(p.life * 0.2))).min(1.)
                        };
                }
                if kind == 0 {
                    for a in 0..3 {
                        rgb[a] *= (tint[a] * 1.5).clamp(0.12, 1.15);
                    }
                } else if kind == 4 {
                    rgb =
                        std::array::from_fn(|a| (tint[a] * 1.1).max([0.26, 0.28, 0.3][a]).min(0.9));
                }
                let row = [
                    [
                        p.point[0],
                        p.point[2],
                        -p.point[1],
                        if p.flat { -radius } else { radius },
                    ],
                    [rgb[0], rgb[1], rgb[2], alpha],
                    // Keep the draw-kind tag in column two. Only flakes use a
                    // three-dimensional turn and a material discriminator.
                    match kind {
                        3 => [p.rotation, p.seed, f64::from(p.glass), 3.],
                        2 => [0., 0., 0., 2.],
                        4 => [p.age, exposure, 0., 4.],
                        _ => [p.rotation.cos(), p.rotation.sin(), p.seed, kind as f64],
                    },
                    match kind {
                        2 => [p.velocity[0], p.velocity[2], -p.velocity[1], f64::from(pixels)],
                        3 => [0.55 + 0.45 * (p.seed * 7.31).fract(), f64::from(pixels), 0., k],
                        4 => [p.velocity[0], p.velocity[2], -p.velocity[1], k],
                        _ => [exposure, 0., 0., k],
                    },
                ]
                .map(|r| r.map(|v| v as f32));
                if !row.iter().flatten().all(|v| v.is_finite()) {
                    return Err(NetworkError::Invalid("Source fire finite picture"));
                }
                self.rows.push(row);
            }
        }
        Ok(&self.rows)
    }
    pub fn actual_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self
                .lists
                .iter()
                .map(|l| l.capacity() * std::mem::size_of::<Puff>())
                .sum::<usize>()
            + self.rows.capacity() * std::mem::size_of::<Packet>()
    }
}

#[test]
fn hose_drops_keep_source_launch_jitter_clock_and_capacity() {
    let graph = DriveGraph::default();
    let mut sprites = Particles::new(&graph, 1).unwrap();
    let mut oracle = Particles::new(&graph, 1).unwrap();
    let bytes = sprites.actual_bytes();
    let jet = sop_core::cannon::Jet { from: [1., 2., 3.], to: [5., 4., 1.] };
    let stream = || std::iter::once((Key::Original, jet));
    sprites.water(0., stream());
    assert_eq!(sprites.cosmetic, oracle.cosmetic);
    sprites.water(1. / 60., stream());
    let mut expected = Vec::new();
    for _ in 0..2 {
        let [dx, dy, dz] = std::array::from_fn(|_| oracle.cosmetic() - 0.5);
        let age = oracle.cosmetic() / 60. + 0.05;
        expected.push(([10. + dx, -5. + 1.96 + dz, -5. - dy], age));
    }
    assert_eq!(sprites.cosmetic, oracle.cosmetic);
    sprites.advance(0.05, |_, _| panic!("airborne")).unwrap();
    sprites.water(0.05, std::iter::empty());
    let rows = sprites.packets([0., 0.5, 1.], 0.75, 640).unwrap();
    assert_eq!(rows.len(), 2);
    for (row, (velocity, age)) in rows.iter().zip(expected) {
        assert_eq!(row[0], [1., 3., -2., 0.22]);
        assert_eq!(row[1], [0.26, 0.55, 0.9, 0.3]);
        assert_eq!(row[2], [age as f32, 0.75, 0., 4.]);
        assert_eq!(&row[3][..3], &velocity.map(|v| v as f32));
        assert_eq!(row[3][3], (age / 0.4) as f32);
    }
    for _ in 0..8 { sprites.water(0.05, std::iter::empty()); }
    assert!(sprites.lists[4].is_empty());
    // Three 60 Hz simulation steps are one 50 ms picture. Rounding
    // emissions separately would produce six instead of seven drops.
    sprites.water(0.05, stream());
    assert_eq!(sprites.lists[4].len(), 7);
    sprites.water(0.6, stream());
    assert_eq!(sprites.lists[4].len(), 84);
    assert!(sprites.packets([1.; 3], 1., 640).unwrap().iter().all(|p| p[3][3] < 1.));
    sprites.water(0.05, std::iter::repeat_n((Key::Original, jet), 240));
    assert_eq!(sprites.lists[4].len(), 1536);
    assert_eq!(sprites.actual_bytes(), bytes);
}

#[test]
fn packet_projection_material_and_weather_preserve_the_sprite_stream() {
    let mut sprites = Particles::new(&DriveGraph::default(), 1).unwrap();
    for kind in 0..5 {
        let mut p = Puff::new(None, [1., 2., 3.], 0.1, 4., [1.; 3], 1.);
        p.age = 1.;
        p.glass = kind == 3;
        p.flat = kind == 3;
        p.velocity = [4., 5., 6.];
        sprites.add(kind, p);
    }
    sprites.lists[3][0].rotation = 13.;
    let seed = sprites.cosmetic;
    let bytes = sprites.actual_bytes();
    let rows = sprites.packets([0., 0.5, 1.], -0.75, 640).unwrap();
    assert_eq!(rows.len(), 5);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row[2][3], i as f32);
        assert_eq!(&row[0][..3], &[1., 3., -2.]);
    }
    assert_eq!(rows[0][1], [0.12, 0.75, 1.15, 1.]);
    assert_eq!(rows[0][3], [-0.75, 0., 0., 0.25]);
    assert_eq!(rows[1][1], [1., 1., 1., 0.75]);
    assert_eq!(rows[2][3], [4., 6., -5., 640.]);
    assert_eq!(rows[3][0][3], -0.1);
    assert_eq!(rows[3][1], [1.; 4]);
    assert_eq!(rows[3][2][0], 13.);
    assert_eq!(rows[3][2][2], 1.);
    assert_eq!(rows[3][3][1], 640.);
    assert_eq!(sprites.cosmetic, seed);
    assert_eq!(sprites.actual_bytes(), bytes);
    assert!(sprites.packets([1.; 3], f64::NAN, 640).is_err());
    assert!(sprites.packets([1.; 3], 1., 0).is_err());
}

#[test]
fn arrival_resets_only_sparks_and_chips_without_draws() {
    let graph = DriveGraph::default();
    let mut p = Particles::new(&graph, 1).unwrap();
    let before = p.actual_bytes();
    for kind in 0..5 {
        p.add(kind,Puff::new(None,[0.;3],1.,1.,[1.;3],1.));
    }
    let seed = p.cosmetic;
    p.reset_debris();
    assert_eq!(p.counts(), [1,1,0,0,1]);
    assert_eq!(p.cosmetic, seed);
    assert_eq!(p.actual_bytes(), before);
}
