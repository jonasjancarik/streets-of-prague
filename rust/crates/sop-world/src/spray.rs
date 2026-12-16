//! src/spray.ts: one finite ballistic picture ring, never a body or gameplay RNG.
use anyhow::{Result, ensure};
pub const DROPS: usize = 4096;
pub const LIFE: f64 = 0.7;
/// Logical car work bound, independent of the fixed particle ring. Native
/// prepays its actual parking census; browser keeps its existing2048 owner.
pub const LOGICAL_WORK_LIMIT:usize=16384;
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
/// Accepted tyre-effect steps since the last published vehicle picture. Keep the
/// supplied durations: subtracting absolute clocks can shift a fractional drop
/// across the emission threshold. Held pictures neither consume nor reset this.
#[derive(Default)]
pub struct PictureSteps {
    start: f64,
    end: f64,
    elapsed: f64,
}

impl PictureSteps {
    pub fn reset(&mut self, now: f64) {
        *self = Self { start: now, end: now, elapsed: 0. };
    }

    pub fn time(&self) -> f64 {
        self.end
    }

    /// main.ts skids and spray use dt * scale. The simulation also applies
    /// CrashCam and fixed-step scheduling, neither belongs in particle ages.
    pub fn advance(&mut self, real: f64, scale: f64) -> Result<()> {
        ensure!((0. ..=0.05).contains(&real) && (1. ..=12.).contains(&scale),
            "Source spray ride clock");
        let dt = real * scale;
        let now = self.end + dt;
        ensure!(now.is_finite() && (self.elapsed + dt).is_finite(), "Source spray clock overflow");
        self.end = now;
        self.elapsed += dt;
        Ok(())
    }

    pub fn record(&mut self, now: f64, dt: f64) -> Result<()> {
        ensure!(
            now.is_finite() && (0. ..=0.05).contains(&dt) && self.end + dt == now,
            "Source spray weather step discontinuity"
        );
        self.advance(dt, 1.)
    }
}

// A reset can refill past the previous write cursor before presentation.
// Distinguish that case even when the map and scene epoch have not changed.
fn fresh_ring() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
pub struct State<K> {
    ring: u64,
    pub drops: Vec<Drop>,
    keys: Vec<K>,
    owed: Vec<(K, f64)>,
    capacity: usize,
    rng: u32,
    pub time: f64,
    pub last: f64,
    pub next: usize,
    pub emitted: u64,
    pub sequence: u64,
}
impl<K: Copy + Ord> State<K> {
    pub const OWNER_BYTES: usize = std::mem::size_of::<(K, f64)>() + std::mem::size_of::<K>();

    fn key_buffer(capacity: usize) -> Result<Vec<K>> {
        let mut keys = Vec::new();
        keys.try_reserve_exact(capacity)?;
        ensure!(keys.capacity() == capacity, "Source spray exact validation capacity");
        Ok(keys)
    }

    pub fn new(capacity: usize, seed: u32) -> Result<Self> {
        ensure!(
            capacity > 0 && capacity <= LOGICAL_WORK_LIMIT,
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
            ring: fresh_ring(),
            drops,
            keys: Self::key_buffer(capacity)?,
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
    pub fn ring_id(&self) -> u64 { self.ring }
    pub fn capacity(&self)->usize{self.capacity}
    /// Caller pays complete new/old owed buffers before entering. No ring,
    /// emitter clock, remainder or RNG is changed by a logical census growth.
    pub fn grow_capacity(&mut self,capacity:usize)->Result<()>{
        ensure!(capacity>=self.capacity&&capacity<=LOGICAL_WORK_LIMIT,"Source spray census work bound");
        if capacity==self.capacity{return Ok(());}
        let mut owed=Vec::new();owed.try_reserve_exact(capacity)?;ensure!(owed.capacity()==capacity,"Source spray exact grown owners");owed.extend_from_slice(&self.owed);self.keys=Self::key_buffer(capacity)?;self.owed=owed;self.capacity=capacity;Ok(())
    }
    pub fn reset(&mut self, time: f64) {
        self.ring = fresh_ring();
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
                let t = self.time as f32 - d.born;
                (0. ..LIFE as f32).contains(&t)
            })
            .count()
    }
    pub fn owners(&self) -> usize {
        self.owed.len()
    }
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.drops.capacity() * DROP_BYTES
            + self.owed.capacity() * Self::OWNER_BYTES
    }
    pub fn hash(&self) -> u64 {
        bytemuck::cast_slice::<Drop, u8>(&self.drops)
            .iter()
            .fold(0xcbf29ce484222325, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
            })
    }
    pub fn update(&mut self, now: f64, wet: f64, rain: f64, cars: &[Emitter<K>]) -> Result<()> {
        self.update_picture(now, now - self.time, wet, rain, cars)
    }

    pub fn update_steps(
        &mut self,
        steps: &mut PictureSteps,
        now: f64,
        wet: f64,
        rain: f64,
        cars: &[Emitter<K>],
    ) -> Result<()> {
        ensure!(steps.start == self.time && steps.end == now, "Source spray picture clock mismatch");
        self.update_picture(now, steps.elapsed, wet, rain, cars)?;
        steps.reset(now);
        Ok(())
    }

    fn update_picture(&mut self, now: f64, dt: f64, wet: f64, rain: f64, cars: &[Emitter<K>]) -> Result<()> {
        ensure!(
            dt.is_finite() && dt >= 0. && now.is_finite()
                && now >= self.time
                && now as f32 != f32::INFINITY
                && (0. ..=1.).contains(&wet)
                && (0. ..=1.).contains(&rain)
                && cars.len() <= self.capacity,
            "Source spray time/wet/car envelope"
        );
        // Validate the WHOLE candidate before changing the retained ring or RNG.
        self.keys.clear();
        self.keys.extend(cars.iter().map(|c| c.key));
        self.keys.sort_unstable();
        ensure!(self.keys.windows(2).all(|p| p[0] != p[1]), "Source spray real unique emitter");
        for c in cars {
            ensure!(
                c.point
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
                !c.bike
                    && c.velocity[0].hypot(c.velocity[1]) >= 4.
                    && self.owed.binary_search_by_key(&c.key, |p| p.0).is_err()
            })
            .count();
        ensure!(
            self.owed.len() + new <= self.capacity,
            "Source spray retained live-car room"
        );
        self.time = now;
        let wet = wet * (0.5 + 0.5 * rain);
        if dt <= 0. || wet <= 0.05 {
            return Ok(());
        }
        // Each key occurs once. Only the pre-picture prefix can contain it.
        let retained = self.owed.len();
        let mut thrown = 0usize;
        for c in cars {
            let speed = c.velocity[0].hypot(c.velocity[1]);
            if speed < 4. || c.bike {
                continue;
            }
            let ix = if let Ok(i) = self.owed[..retained].binary_search_by_key(&c.key, |p| p.0) {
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
        if new > 0 {
            self.owed.sort_unstable_by_key(|p| p.0);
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

    #[test]
    fn fast_wait_uses_the_unquantized_ride_clock_once() {
        let mut steps = PictureSteps::default();
        let dt = 1. / 60.;
        steps.advance(dt, 12.).unwrap();
        steps.advance(0., 12.).unwrap();
        assert!(steps.advance(dt, 12.01).is_err());
        let now = steps.time();
        assert_eq!(now, dt * 12.);
        let mut ring = State::new(1, 7).unwrap();
        let mut reference = State::new(1, 7).unwrap();
        reference.update(dt * 12., 1., 1., &[car(1)]).unwrap();
        ring.update_steps(&mut steps, now, 1., 1., &[car(1)]).unwrap();
        assert!(ring.emitted > 0);
        assert_eq!((ring.emitted,ring.hash(),ring.rng),(reference.emitted,reference.hash(),reference.rng));
        steps.record(now + dt, dt).unwrap();
        assert_eq!(steps.time(), now + dt);
    }

    #[test]
    fn held_steps_are_spent_once_and_survive_rejected_publication() {
        let mut ring = State::new(2, 7).unwrap();
        let mut steps = PictureSteps::default();
        let dt = 1. / 60.;
        let mut now = 0.;
        for _ in 0..6 {
            now += dt;
            steps.record(now, dt).unwrap();
        }
        assert!(steps.record(now, dt).is_err());
        assert!(ring.update_steps(&mut steps, now + dt, 1., 0., &[car(1)]).is_err());
        assert!(ring.update_steps(&mut steps, now, 1., 0., &[car(1), car(1)]).is_err());
        assert_eq!((ring.emitted, ring.time), (0, 0.));
        ring.update_steps(&mut steps, now, 1., 0., &[car(1)]).unwrap();
        let first = (ring.emitted, ring.sequence, ring.hash(), ring.rng);
        assert!(ring.emitted > 0);
        steps.record(now, 0.).unwrap();
        ring.update_steps(&mut steps, now, 1., 0., &[car(1)]).unwrap();
        assert_eq!((ring.emitted, ring.sequence, ring.hash(), ring.rng), first);
        steps.record(now + dt, dt).unwrap();
        ring.reset(0.);
        assert!(ring.update_steps(&mut steps, now + dt, 1., 0., &[car(1)]).is_err());
        steps.reset(0.);
        ring.update_steps(&mut steps, 0., 1., 0., &[car(1)]).unwrap();
        assert_eq!((ring.live(), ring.emitted), (0, 0));
    }

    #[test]
    fn exact_shader_lifetime_is_expired_in_capture_counts() {
        let mut ring = State::<u64>::new(1, 7).unwrap();
        ring.drops[0].born = 0.;
        ring.update(LIFE - 0.001, 0., 0., &[]).unwrap();
        assert_eq!(ring.live(), 1);
        ring.update(LIFE, 0., 0., &[]).unwrap();
        assert_eq!(ring.live(), 0);
    }

    #[test]
    fn interleaved_keys_preserve_draw_order_and_reject_duplicates_atomically() {
        let mut ring = State::new(4, 7).unwrap();
        let mut reference = State::new(4, 7).unwrap();
        for (now, ids) in [(0.01, [3, 1]), (0.03, [2, 1]), (0.05, [3, 2])] {
            let cars = ids.map(|id| {
                let mut c = car(id);
                c.point[0] += id as f64 * 20.;
                c
            });
            ring.update(now, 1., 1., &cars).unwrap();
            let renamed = cars.map(|mut c| {c.key = 4 - c.key; c});
            reference.update(now, 1., 1., &renamed).unwrap();
            assert_eq!(ring.hash(), reference.hash());
            assert!(ring.owed.windows(2).all(|p| p[0].0 < p[1].0));
        }
        let before = (ring.time, ring.hash(), ring.rng, ring.owed.clone());
        assert!(ring.update(0.06, 1., 1., &[car(4), car(2), car(4)]).is_err());
        assert_eq!(before, (ring.time, ring.hash(), ring.rng, ring.owed));
    }

    #[test]
    fn logical_census_growth_preserves_actual_ring_remainders_clock_and_rng() {
        let mut baseline=State::new(2048,7).unwrap();let mut grown=State::new(2048,7).unwrap();
        baseline.update(0.1,1.,1.,&[car(1)]).unwrap();grown.update(0.1,1.,1.,&[car(1)]).unwrap();
        let owed=grown.owed.clone();let before=(grown.hash(),grown.time,grown.next,grown.sequence,grown.emitted,grown.rng);
        grown.grow_capacity(4096).unwrap();
        assert_eq!(grown.owed,owed);
        assert_eq!((grown.hash(),grown.time,grown.next,grown.sequence,grown.emitted,grown.rng),before);
        baseline.update(0.2,1.,1.,&[car(1)]).unwrap();grown.update(0.2,1.,1.,&[car(1)]).unwrap();
        assert_eq!((grown.hash(),grown.emitted,grown.rng),(baseline.hash(),baseline.emitted,baseline.rng));
        let inputs:Vec<_>=(1..=2049).map(car).collect();
        grown.update(0.201,1.,1.,&inputs).unwrap();
        assert_eq!(grown.owners(),2049);assert_eq!(grown.drops.len(),DROPS);
        let before=(grown.hash(),grown.time,grown.rng);
        assert!(grown.grow_capacity(LOGICAL_WORK_LIMIT+1).is_err());
        assert_eq!((grown.hash(),grown.time,grown.rng),before);
    }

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
