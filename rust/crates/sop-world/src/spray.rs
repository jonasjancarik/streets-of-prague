//! src/spray.ts: one finite ballistic picture ring, never a body or gameplay RNG.
use anyhow::{Result, ensure};
pub const DROPS: usize = 4096;
pub const LIFE: f64 = 0.7;
pub const DROP_BYTES: usize = 28;
const _: () = assert!(std::mem::size_of::<Drop>() == DROP_BYTES);
#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Drop {
    pub from: [f32; 3],
    pub born: f32,
    pub velocity: [f32; 3],
}
#[derive(Clone, Copy)]
pub struct Emitter<K> {
    pub key: K,
    pub point: [f64; 2],
    pub heading: f64,
    pub ground: f64,
    pub velocity: [f64; 2],
    pub dimensions: [f64; 2],
    pub two: bool,
    pub bike: bool,
}
pub struct State<K> {
    pub drops: Vec<Drop>,
    owed: Vec<(K, f64)>,
    capacity: usize,
    rng: u32,
    pub time: f64,
    pub last: f64,
    pub next: usize,
    pub emitted: u64,
    pub sequence: u64,
}
impl<K: Copy + Eq> State<K> {
    pub fn new(capacity: usize, seed: u32) -> Result<Self> {
        ensure!(
            capacity > 0 && capacity <= 2048,
            "Source spray actual car envelope"
        );
        let mut drops = Vec::new();
        drops.try_reserve_exact(DROPS)?;
        drops.resize(
            DROPS,
            Drop {
                from: [0.; 3],
                born: -1e9,
                velocity: [0.; 3],
            },
        );
        let mut owed = Vec::new();
        owed.try_reserve_exact(capacity)?;
        ensure!(
            drops.capacity() == DROPS && owed.capacity() == capacity,
            "Source spray exact capacities"
        );
        Ok(Self {
            drops,
            owed,
            capacity,
            rng: seed.max(1),
            time: 0.,
            last: -1e9,
            next: 0,
            emitted: 0,
            sequence: 0,
        })
    }
    pub fn reset(&mut self, time: f64) {
        self.drops.fill(Drop {
            from: [0.; 3],
            born: -1e9,
            velocity: [0.; 3],
        });
        self.owed.clear();
        self.time = time;
        self.last = -1e9;
        self.next = 0;
        self.emitted = 0;
        self.sequence = self.sequence.wrapping_add(1);
    }
    pub fn retain(&mut self, mut alive: impl FnMut(K) -> bool) {
        self.owed.retain(|(k, _)| alive(*k));
    }
    fn random(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        f64::from(x) / 4294967296.
    }
    pub fn live(&self) -> usize {
        self.drops
            .iter()
            .filter(|d| {
                let t = f64::from(self.time as f32 - d.born);
                (0. ..LIFE).contains(&t)
            })
            .count()
    }
    pub fn owners(&self) -> usize {
        self.owed.len()
    }
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.drops.capacity() * DROP_BYTES
            + self.owed.capacity() * std::mem::size_of::<(K, f64)>()
    }
    pub fn hash(&self) -> u64 {
        bytemuck::cast_slice::<Drop, u8>(&self.drops)
            .iter()
            .fold(0xcbf29ce484222325, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
            })
    }
    pub fn update(&mut self, now: f64, wet: f64, rain: f64, cars: &[Emitter<K>]) -> Result<()> {
        ensure!(
            now.is_finite()
                && now >= self.time
                && now as f32 != f32::INFINITY
                && (0. ..=1.).contains(&wet)
                && (0. ..=1.).contains(&rain)
                && cars.len() <= self.capacity,
            "Source spray time/wet/car envelope"
        );
        // Validate the WHOLE candidate before changing the retained ring or RNG.
        for (i, c) in cars.iter().enumerate() {
            ensure!(
                cars[..i].iter().all(|a| a.key != c.key)
                    && c.point
                        .into_iter()
                        .chain(c.velocity)
                        .chain(c.dimensions)
                        .chain([c.heading, c.ground])
                        .all(|n| n.is_finite() && (n as f32).is_finite())
                    && c.dimensions[0] > 0.
                    && c.dimensions[1] > 0.,
                "Source spray real unique emitter"
            );
        }
        let new = cars
            .iter()
            .filter(|c| {
                !self.owed.iter().any(|(k, _)| *k == c.key)
                    && !c.bike
                    && c.velocity[0].hypot(c.velocity[1]) >= 4.
            })
            .count();
        ensure!(
            self.owed.len() + new <= self.capacity,
            "Source spray retained live-car room"
        );
        let dt = now - self.time;
        self.time = now;
        let wet = wet * (0.5 + 0.5 * rain);
        if dt <= 0. || wet <= 0.05 {
            return Ok(());
        }
        let mut thrown = 0usize;
        for c in cars {
            let speed = c.velocity[0].hypot(c.velocity[1]);
            if speed < 4. || c.bike {
                continue;
            }
            let ix = if let Some(i) = self.owed.iter().position(|(k, _)| *k == c.key) {
                i
            } else {
                self.owed.push((c.key, 0.));
                self.owed.len() - 1
            };
            let mut owe = self.owed[ix].1 + speed * dt * 5. * wet * (speed / 12.).min(1.);
            let fx = c.heading.cos();
            let fy = c.heading.sin();
            let sgn = if c.velocity[0] * fx + c.velocity[1] * fy >= 0. {
                1.
            } else {
                -1.
            };
            let length = c.dimensions[0] * 0.5 - 0.6;
            let width = if c.two {
                0.
            } else {
                c.dimensions[1] * 0.5 - 0.25
            };
            while owe >= 1. && thrown < DROPS {
                owe -= 1.;
                let side = if self.random() < 0.5 { 1. } else { -1. };
                let from = [
                    c.point[0] - fx * length * sgn - fy * side * width,
                    c.ground + 0.25,
                    -(c.point[1] - fy * length * sgn + fx * side * width),
                ];
                let born = now - self.random() * dt;
                let out = side * (0.5 + self.random() * 1.5);
                let back = 0.35 + self.random() * 0.25;
                self.drops[self.next] = Drop {
                    from: from.map(|v| v as f32),
                    born: born as f32,
                    velocity: [
                        (c.velocity[0] * back - fy * out) as f32,
                        (1. + self.random() * 2.) as f32,
                        -(c.velocity[1] * back + fx * out) as f32,
                    ],
                };
                self.next = (self.next + 1) % DROPS;
                thrown += 1;
            }
            self.owed[ix].1 = if owe < 1. { owe } else { 1. };
        }
        if thrown > 0 {
            self.last = now;
            self.emitted = self
                .emitted
                .checked_add(thrown as u64)
                .ok_or_else(|| anyhow::anyhow!("Source spray emitted counter"))?;
            self.sequence = self
                .sequence
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("Source spray sequence"))?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn car(key: u64) -> Emitter<u64> {
        Emitter {
            key,
            point: [10., 20.],
            heading: 0.,
            ground: 3.,
            velocity: [12., 0.],
            dimensions: [4., 2.],
            two: false,
            bike: false,
        }
    }
    #[test]
    fn authentic_wet_threshold_reverse_bike_moto_ring_and_pause() {
        let mut s = State::new(4, 7).unwrap();
        s.update(0.1, 0.05, 1., &[car(1)]).unwrap();
        assert_eq!(s.emitted, 0);
        let mut bike = car(2);
        bike.bike = true;
        let mut moto = car(3);
        moto.two = true;
        let mut reverse = car(4);
        reverse.velocity = [-12., 0.];
        s.update(0.2, 1., 1., &[car(1), bike, moto, reverse])
            .unwrap();
        assert_eq!(s.emitted, 18);
        assert_eq!(s.owners(), 3);
        assert_eq!(s.drops[12].from[0], 11.4);
        assert_eq!(s.drops[6].from[2], -20.);
        let h = s.hash();
        s.update(0.2, 1., 1., &[car(1)]).unwrap();
        assert_eq!(s.hash(), h);
        s.update(100., 1., 1., &[car(1)]).unwrap();
        assert_eq!(s.emitted, 18 + 4096);
        assert_eq!(s.next, 18);
        s.update(101., 0., 0., &[]).unwrap();
        assert_eq!(s.live(), 0);
        s.retain(|k| k == 1);
        assert_eq!(s.owners(), 1);
    }
    #[test]
    fn duplicate_or_nonfinite_refuses_before_mutation() {
        let mut s = State::new(2, 1).unwrap();
        let h = s.hash();
        assert!(s.update(1., 1., 1., &[car(1), car(1)]).is_err());
        assert_eq!(s.time, 0.);
        assert_eq!(s.hash(), h);
    }
}
