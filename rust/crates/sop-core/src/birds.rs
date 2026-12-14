//! Source birds.ts. Ambient wildlife owns a private Park–Miller stream.
//! Draw preparation never consumes the City's random sequence.
use glam::{DMat4, DQuat, DVec2, DVec3};
use std::f64::consts::{PI, TAU};

pub const MOST: usize = 120;
// Even a one-bird arrival consumes a slot. Allow vector growth, transfers,
// boxed slices and allocation headers independently of the 3+3 birth policy.
pub const CPU_BYTES: usize = size_of::<Birds>() + MOST * (4 * (size_of::<Group>() + size_of::<Flock>()) + 2 * size_of::<Bird>() + 64);
pub const CLOSE: usize = 24;
pub const CAR: f64 = 7.;
pub const SHY: f64 = 3.2;
const BEYOND: f64 = 70.;
const ACROSS: f64 = 2.4;

pub trait Habitat {
    fn ground(&self, at: DVec2) -> f64;
    fn water(&self, at: DVec2) -> bool;
    fn open(&self, at: DVec2) -> bool;
    fn threat(&self, at: DVec2) -> Option<DVec2>;
}
#[derive(Clone, Copy)]
pub struct View {
    pub at: DVec2,
    pub radius: f64,
    pub height: f64,
    pub dark: f64,
    pub rain: f64,
    pub snow: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Pigeon,
    Gull,
}

struct Kind {
    count: [f64; 2],
    speed: f64,
    height: [f64; 2],
    ring: [f64; 2],
    stay: [f64; 2],
    spread: f64,
    beat: f64,
    glide: f64,
    span: f64,
    long: f64,
    lands: f64,
    colours: &'static [u32],
}
impl Species {
    fn kind(self) -> &'static Kind {
        match self {
            Self::Pigeon => &Kind {
                count: [10., 24.],
                speed: 12.,
                height: [32., 46.],
                ring: [45., 90.],
                stay: [35., 80.],
                spread: 11.,
                beat: 6.5,
                glide: 0.15,
                span: 1.,
                long: 1.,
                lands: 0.6,
                colours: &[
                    0x7d858f, 0x6a717b, 0x8b9199, 0x5b6068, 0x70777f, 0xc9cbcc, 0x6f6258, 0x4a4e55,
                ],
            },
            Self::Gull => &Kind {
                count: [3., 8.],
                speed: 8.5,
                height: [26., 40.],
                ring: [60., 130.],
                stay: [50., 110.],
                spread: 26.,
                beat: 3.,
                glide: 0.65,
                span: 1.75,
                long: 1.25,
                lands: 0.,
                colours: &[0xf1f1ee, 0xe7e8e6, 0xf6f5f0, 0xdcdedc],
            },
        }
    }
}
struct Seed(u64);
impl Seed {
    fn draw(&mut self) -> f64 {
        self.0 = self.0 * 16807 % 2147483647;
        self.0 as f64 / 2147483647.
    }
    fn between(&mut self, [a, b]: [f64; 2]) -> f64 {
        a + (b - a) * self.draw()
    }
    fn bird(&mut self, k: &Kind) -> Bird {
        let d = k.spread * 0.5 * self.draw().sqrt();
        let b = self.draw() * TAU;
        let g = ACROSS * self.draw().sqrt();
        let pos = direction(self.draw() * TAU) * g;
        Bird {
            along: b.cos() * d * 1.4,
            across: b.sin() * d,
            up: (self.draw() - 0.5) * k.spread * 0.3,
            phase: self.draw() * TAU,
            drift: 0.25 + self.draw() * 0.35,
            beat: k.beat * (0.9 + self.draw() * 0.2),
            size: 0.9 + self.draw() * 0.2,
            colour: k.colours[(self.draw() * k.colours.len() as f64) as usize],
            pos,
            ground: None,
            heading: self.draw() * TAU,
            target: pos,
            wait: self.draw() * 3.,
        }
    }
    fn brood(&mut self, n: usize, k: &Kind) -> Box<[Bird]> {
        (0..n).map(|_| self.bird(k)).collect()
    }
}
fn direction(a: f64) -> DVec2 {
    DVec2::new(a.cos(), a.sin())
}
fn smooth(x: f64, a: f64, b: f64) -> f64 {
    let v = ((x - a) / (b - a)).clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    (1. - t) * a + t * b
}
struct Bird {
    along: f64,
    across: f64,
    up: f64,
    phase: f64,
    drift: f64,
    beat: f64,
    size: f64,
    colour: u32,
    pos: DVec2,
    ground: Option<f64>,
    heading: f64,
    target: DVec2,
    wait: f64,
}
struct Group {
    at: DVec2,
    birds: Box<[Bird]>,
}
struct Flock {
    species: Species,
    at: DVec2,
    h: f64,
    alt: f64,
    home: DVec2,
    ring: f64,
    turn: f64,
    stay: f64,
    birds: Box<[Bird]>,
    bank: f64,
    t: f64,
    risen: Option<f64>,
    from: f64,
    leaving: bool,
    land: Option<(DVec2, f64)>,
}

pub struct Birds {
    flocks: Vec<Flock>,
    groups: Vec<Group>,
    seed: Seed,
    wait: f64,
    look: f64,
    time: f64,
}
impl Default for Birds {
    fn default() -> Self {
        Self {
            flocks: Vec::new(),
            groups: Vec::new(),
            seed: Seed(20231),
            wait: 2.,
            look: 1.,
            time: 0.,
        }
    }
}
impl Birds {
    // Flock/group counts of three gate arrivals, not transfers. A whole
    // group can scatter while three flocks are already circling.
    pub fn count(&self) -> usize {
        self.flocks
            .iter()
            .map(|f| f.birds.len())
            .chain(self.groups.iter().map(|g| g.birds.len()))
            .sum()
    }
    pub fn counts(&self) -> [usize; 3] {
        [self.flocks.len(), self.groups.len(), self.count()]
    }
    pub fn seed(&self) -> u64 {
        self.seed.0
    }
    pub fn clear(&mut self) {
        self.flocks.clear();
        self.groups.clear();
    }
    fn add(&mut self, species: Species, home: DVec2, from: f64, world: &impl Habitat) {
        let k = species.kind();
        let n = (self.seed.between(k.count).round() as usize).min(MOST - self.count());
        if n == 0 {
            return;
        }
        let r = &mut self.seed;
        let a = r.draw() * TAU;
        self.flocks.push(Flock {
            species,
            at: home + direction(a) * from,
            h: a + PI,
            alt: world.ground(home) + r.between(k.height),
            home,
            ring: r.between(k.ring),
            turn: if r.draw() < 0.5 { 1. } else { -1. },
            stay: r.between(k.stay),
            birds: r.brood(n, k),
            bank: 0.,
            t: r.draw() * 100.,
            risen: None,
            from: 0.,
            leaving: false,
            land: None,
        });
    }
    fn settle(&mut self, at: DVec2, existing: Option<Box<[Bird]>>) {
        // Source consumes this draw even when the arriving flock keeps its birds.
        let n = ((6. + self.seed.draw() * 9.).round() as usize).min(MOST - self.count());
        if existing.is_none() && n == 0 {
            return;
        }
        let mut birds = existing.unwrap_or_else(|| self.seed.brood(n, Species::Pigeon.kind()));
        for b in &mut birds {
            b.ground = None;
        }
        self.groups.push(Group { at, birds });
    }
    fn scatter(&mut self, mut group: Group, from: DVec2, world: &impl Habitat) {
        let r = &mut self.seed;
        let d = group.at - from;
        let away = d.y.atan2(d.x) + (r.draw() - 0.5) * 0.8;
        let far = 50. + r.draw() * 40.;
        for b in &mut group.birds {
            b.target = b.pos;
        }
        self.flocks.push(Flock {
            species: Species::Pigeon,
            at: group.at,
            h: away,
            alt: world.ground(group.at) + r.between(Species::Pigeon.kind().height),
            home: group.at + direction(away) * far,
            ring: 35. + r.draw() * 25.,
            turn: if r.draw() < 0.5 { 1. } else { -1. },
            stay: 14. + r.draw() * 22.,
            birds: group.birds,
            bank: 0.,
            t: r.draw() * 100.,
            risen: Some(0.),
            from: world.ground(group.at),
            leaving: false,
            land: None,
        });
    }
    fn spot(
        &mut self,
        at: DVec2,
        reach: f64,
        v: View,
        world: &impl Habitat,
        tries: usize,
    ) -> Option<(DVec2, f64)> {
        for _ in 0..tries {
            let p = at + direction(self.seed.draw() * TAU) * (reach * self.seed.draw().sqrt());
            if p.distance(v.at) > v.radius + BEYOND
                || self.groups.iter().any(|g| g.at.distance(p) < 12.)
            {
                continue;
            }
            if [DVec2::ZERO, DVec2::X, -DVec2::X, DVec2::Y, -DVec2::Y]
                .into_iter()
                .all(|u| world.open(p + u * 2.6))
                && world.threat(p).is_none()
            {
                return Some((p, world.ground(p)));
            }
        }
        None
    }
    pub fn update(&mut self, dt: f64, v: View, world: &impl Habitat) {
        self.time += dt;
        let flying = v.dark < 0.5 && v.rain < 0.3 && v.snow < 0.3;
        if flying && self.flocks.len() < 3 {
            self.wait -= dt;
            if self.wait <= 0. {
                let a = self.seed.draw() * TAU;
                let d = v.radius * 0.55 * self.seed.draw().sqrt();
                let home = v.at + direction(a) * d;
                let kind = if world.water(home) {
                    Species::Gull
                } else {
                    Species::Pigeon
                };
                self.add(kind, home, v.radius + d + BEYOND, world);
                self.wait = 6. + self.seed.draw() * 14.;
            }
        }
        if dt > 0. && v.dark < 0.5 && self.groups.len() < 3 {
            self.look -= dt;
            if self.look <= 0. {
                self.look = 0.7;
                let a = self.seed.draw() * TAU;
                let d = v.radius + 8. + self.seed.draw() * 40.;
                if let Some((p, _)) = self.spot(v.at + direction(a) * d, 0., v, world, 1) {
                    self.settle(p, None);
                }
            }
        }
        let out = v.radius + BEYOND + 40.;
        let mut i = 0;
        while i < self.flocks.len() {
            let f = &mut self.flocks[i];
            f.t += dt;
            f.stay -= if flying { dt } else { 4. * dt };
            f.risen = f.risen.map(|t| t + dt).filter(|t| *t <= 6.);
            if f.stay <= 0. && !f.leaving && f.risen.is_none() {
                f.leaving = true;
                if self.seed.draw() < f.species.kind().lands && self.groups.len() < 3 {
                    let home = f.home;
                    self.flocks[i].land = self.spot(home, 45., v, world, 8);
                }
            }
            let f = &mut self.flocks[i];
            let delta = f.land.map_or(f.home, |l| l.0) - f.at;
            let d = delta.x.hypot(delta.y);
            let d = if d == 0. { 1. } else { d };
            let mut want = f.h;
            let mut speed = f.species.kind().speed;
            if let Some((at, _)) = f.land {
                want = delta.y.atan2(delta.x);
                speed *= (d / 30.).clamp(0.25, 1.);
                if d < 1.5 {
                    let mut landed = self.flocks.remove(i);
                    for b in &mut landed.birds {
                        b.pos = b.target;
                        b.heading = landed.h + (self.seed.draw() - 0.5) * 2.;
                        b.wait = self.seed.draw() * 2.;
                    }
                    self.settle(at, Some(landed.birds));
                    continue;
                }
            } else if !f.leaving {
                let off = ((d - f.ring) / f.ring).clamp(-1., 1.);
                want = delta.y.atan2(delta.x) - f.turn * (PI / 2.) * (1. - off);
            }
            if let Some(t) = f.risen {
                speed *= smooth(t, -0.5, 1.5);
            }
            let angle = want - f.h;
            let turn = angle.sin().atan2(angle.cos()).clamp(-1., 1.)
                * if f.land.is_some() { 1.2 } else { 0.55 };
            f.h += turn * dt;
            f.bank += (turn * 0.9 - f.bank) * (dt * 2.).min(1.);
            f.at += direction(f.h) * speed * dt;
            if f.at.distance(v.at) > out && (f.leaving || f.home.distance(v.at) > out + f.ring) {
                self.flocks.remove(i);
            } else {
                i += 1;
            }
        }
        // Landed groups participate immediately. Take-offs do not advance
        // until the next air pass, including the first rise timer tick.
        let mut i = 0;
        while i < self.groups.len() {
            let at = self.groups[i].at;
            let far = at.distance(v.at);
            if far > out {
                self.groups.remove(i);
                continue;
            }
            if dt > 0.
                && far < v.radius + 10.
                && let Some(from) = world.threat(at)
            {
                let g = self.groups.remove(i);
                self.scatter(g, from, world);
                continue;
            }
            for b in &mut self.groups[i].birds {
                let delta = b.target - b.pos;
                let d = delta.x.hypot(delta.y);
                if d > 0.05 {
                    b.pos += delta / d * d.min(0.45 * dt);
                    b.heading = delta.y.atan2(delta.x);
                    b.ground = None;
                } else {
                    b.wait -= dt;
                    if b.wait < 0. {
                        b.target =
                            direction(self.seed.draw() * TAU) * (ACROSS * self.seed.draw().sqrt());
                        b.wait = 0.5 + self.seed.draw() * 4.;
                    } else {
                        b.heading += (b.wait * 9. + b.phase).sin() * dt * 1.5;
                    }
                }
            }
            i += 1;
        }
        debug_assert!(self.count() <= MOST);
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Motion {
    Flying { angle: f64 },
    Perched { phase: f64, walking: bool },
}
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub species: Species,
    pub motion: Motion,
    pub position: DVec3,
    pub orientation: DQuat,
    pub size: f64,
    pub colour: u32,
    pub silhouette: DMat4,
}
impl Birds {
    pub fn poses(&mut self, v: View, world: &impl Habitat, mut emit: impl FnMut(Pose)) {
        if self.flocks.is_empty() && self.groups.is_empty() {
            return;
        }
        let ceiling = world.ground(v.at) + v.height - 32.;
        let near = smooth(v.height - 32., 16., 24.);
        for f in &self.flocks {
            let k = f.species.kind();
            let (sin, cos) = f.h.sin_cos();
            let mut up = f.risen.map_or(1., |t| smooth(t, 0., 5.));
            let mut base = f.from;
            if let Some((goal, z)) = f.land {
                base = z;
                up = up.min(smooth(goal.distance(f.at), 1., 40.));
            }
            let high = lerp(base + 0.3, f.alt, up);
            let alt = high.min(if up < 1. {
                ceiling.max(base + 6.)
            } else {
                ceiling
            });
            let size = 1.3
                * if up < 1. {
                    near.max(1. - smooth(high - base, 5., 12.))
                } else {
                    near
                };
            let q = DQuat::from_rotation_y(f.h) * DQuat::from_rotation_x(-f.bank);
            for b in &f.birds {
                let w = f.t * b.drift + b.phase;
                let along = lerp(
                    cos * b.target.x + sin * b.target.y,
                    b.along + w.sin() * k.spread * 0.18,
                    up,
                );
                let across = lerp(
                    -sin * b.target.x + cos * b.target.y,
                    b.across + (w * 1.3 + 1.).sin() * k.spread * 0.16,
                    up,
                );
                let beating = if up < 1. {
                    1.
                } else {
                    smooth(
                        (f.t * 0.45 + b.phase * 3.).sin() * 0.5 + 0.5,
                        k.glide - 0.1,
                        k.glide + 0.1,
                    )
                };
                let beat = (f.t * b.beat * TAU + b.phase).sin();
                let flap = 1. - beating * 0.5 * (0.5 + 0.5 * beat);
                let pos = DVec3::new(
                    f.at.x + cos * along - sin * across,
                    alt + (b.up + (w * 0.7).sin() * 1.5) * up,
                    -(f.at.y + sin * along + cos * across),
                );
                let s = size * b.size;
                emit(Pose {
                    species: f.species,
                    motion: Motion::Flying {
                        angle: 0.08 + beating * (0.15 + 0.95 * beat),
                    },
                    position: pos,
                    orientation: q,
                    size: b.size,
                    colour: b.colour,
                    silhouette: DMat4::from_scale_rotation_translation(
                        DVec3::new(s * k.long, s, s * k.span * flap),
                        q,
                        pos,
                    ),
                });
            }
        }
        for g in &mut self.groups {
            for b in &mut g.birds {
                let p = g.at + b.pos;
                let z = *b.ground.get_or_insert_with(|| world.ground(p));
                let s = 1.3 * b.size;
                let q = DQuat::from_rotation_y(b.heading);
                emit(Pose {
                    species: Species::Pigeon,
                    motion: Motion::Perched {
                        phase: self.time + b.phase,
                        walking: b.target.distance_squared(b.pos) > 0.05 * 0.05,
                    },
                    position: DVec3::new(p.x, z + 0.012, -p.y),
                    orientation: q,
                    size: b.size,
                    colour: b.colour,
                    silhouette: DMat4::from_scale_rotation_translation(
                        DVec3::new(s, s, s * 0.3),
                        q,
                        DVec3::new(p.x, z + 0.07, -p.y),
                    ),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct TestWorld {
        water: bool,
        near: bool,
    }
    impl Habitat for TestWorld {
        fn ground(&self, p: DVec2) -> f64 {
            4. + 0.01 * p.x - 0.005 * p.y
        }
        fn open(&self, _: DVec2) -> bool {
            !self.water
        }
        fn water(&self, _: DVec2) -> bool {
            self.water
        }
        fn threat(&self, _: DVec2) -> Option<DVec2> {
            self.near.then_some(-DVec2::X)
        }
    }
    // Captured directly from src/birds.ts with THREE.InstancedMesh (1/60 s).
    #[test]
    fn source_flocks_ground_scatter_rain_and_darkness() {
        let cases = [
            (
                true,
                false,
                [
                    (
                        121,
                        1512804366,
                        [1, 0, 6],
                        [-58.808651, 32.941986, -156.396484],
                    ),
                    (
                        3600,
                        2056600982,
                        [3, 0, 16],
                        [-16.523739, 32.785851, 127.906937],
                    ),
                    (7200, 1754891949, [0, 0, 0], [0.; 3]),
                ],
            ),
            (
                false,
                false,
                [
                    (
                        121,
                        1928134796,
                        [1, 2, 37],
                        [170.286224, 34.397549, 88.073578],
                    ),
                    (
                        3600,
                        467186178,
                        [3, 3, 79],
                        [130.361435, 34.606735, 138.180115],
                    ),
                    (
                        7200,
                        1043279243,
                        [0, 3, 33],
                        [63.726295, 4.227843, -95.883965],
                    ),
                ],
            ),
            (
                false,
                true,
                [
                    (35, 1758548886, [1, 0, 7], [-2.006666, 4.3, -1.204162]),
                    (
                        3600,
                        1078318899,
                        [3, 3, 92],
                        [-10.967857, 42.112244, 139.706116],
                    ),
                    (
                        7200,
                        555380323,
                        [0, 3, 33],
                        [130.929672, 5.144873, -46.88475],
                    ),
                ],
            ),
        ];
        for (water, scatter, checks) in cases {
            let mut b = Birds::default();
            if scatter {
                b.settle(DVec2::ZERO, None);
            }
            for i in 1..=7200 {
                let world = TestWorld {
                    water,
                    near: scatter && i == 35,
                };
                let v = View {
                    at: DVec2::ZERO,
                    radius: 100.,
                    height: 100.,
                    dark: if i > 5400 { 0.6 } else { 0. },
                    rain: if i > 3600 { 0.4 } else { 0. },
                    snow: 0.,
                };
                b.update(1. / 60., v, &world);
                let mut first = None;
                let mut n = 0;
                b.poses(v, &world, |p| {
                    assert!(p.silhouette.is_finite());
                    first.get_or_insert(p.silhouette.w_axis.truncate());
                    n += 1;
                });
                assert_eq!(b.count(), n);
                if let Some((_, seed, counts, pos)) = checks.iter().find(|c| c.0 == i) {
                    assert_eq!(b.seed(), *seed, "tick {i} water {water} scatter {scatter}");
                    assert_eq!(b.counts(), *counts);
                    assert!(
                        first
                            .unwrap_or_default()
                            .as_vec3()
                            .abs_diff_eq(glam::Vec3::from_array(*pos), 0.000002)
                    );
                }
            }
            let seed = b.seed();
            b.clear();
            assert_eq!(b.seed(), seed);
            assert_eq!(b.count(), 0);
        }
    }
}
