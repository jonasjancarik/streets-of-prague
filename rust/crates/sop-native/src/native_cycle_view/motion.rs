//! Display-only history for nearby pedestrians and mounted traffic. The
//! coordinator's existing rows remain the actual endpoints on every redraw.
use super::{CyclePose, Input, PersonPose};
use glam::{DMat3, DQuat, DVec2, DVec3};
use sop_core::{city_identity::CityActorId, crowd::PoseRevision, presentation::Transform};
use std::mem::size_of;

// Keep spare room beyond the detailed, middle and mounted draw limits.
// Overflow draws the unmodified current pose, never culls an actor.
const PEOPLE: usize = 512;
const RIDERS: usize = 128;

#[derive(Clone, Copy)]
struct Stamp {
    epoch: u32,
    tick: u64,
    alpha: f64,
    generation: u64,
}

struct Walker {
    row: usize,
    id: CityActorId,
    revision: PoseRevision,
    person: usize,
    origin: [f64; 3],
    forward: [f64; 2],
}

pub(super) struct Motion {
    stamp: Option<Stamp>,
    published: bool,
    eye: [f64; 2],
    reach_squared: f64,
    walkers: Vec<Walker>,
    riders: Vec<(usize, CyclePose)>,
}

impl Motion {
    pub(super) const fn bytes(people: usize) -> usize {
        let n = if people < PEOPLE { people } else { PEOPLE };
        n * size_of::<Walker>() + RIDERS * size_of::<(usize, CyclePose)>()
    }

    pub(super) fn retained_bytes(&self) -> usize {
        self.walkers.capacity() * size_of::<Walker>()
            + self.riders.capacity() * size_of::<(usize, CyclePose)>()
    }

    pub(super) fn new(people: usize) -> Self {
        Self {
            stamp: None,
            published: false,
            eye: [0.; 2],
            reach_squared: 0.,
            walkers: Vec::with_capacity(people.min(PEOPLE)),
            riders: Vec::with_capacity(RIDERS),
        }
    }

    pub(super) fn clear(&mut self) {
        self.stamp = None;
        self.published = false;
        self.walkers.clear();
        self.riders.clear();
    }

    pub(super) fn published(&mut self) {
        self.published = self.stamp.is_some();
    }

    /// Take the predecessor before plan_claims replaces the current arrays.
    /// No history rotation, clock advance or roster scan on a repeated tick.
    pub(super) fn begin(
        &mut self,
        sample: Option<(u32, u64, f64, u64)>,
        input: Option<Input>,
        people: &[PersonPose],
        cycles: &[CyclePose],
    ) {
        let Some((epoch, tick, alpha, generation)) = sample.filter(|s| (0. ..=1.).contains(&s.2)) else {
            self.clear();
            return;
        };
        let last = self.stamp.replace(Stamp { epoch, tick, alpha, generation });
        let previous = last.filter(|p| self.published && p.epoch == epoch && p.generation == generation);
        self.published = false;
        if previous.is_some_and(|p| p.tick == tick && alpha >= p.alpha) {
            return;
        }
        self.walkers.clear();
        self.riders.clear();
        let Some(input) = input.filter(|_| previous.is_some_and(|p| p.tick.checked_add(1) == Some(tick))) else {
            return;
        };
        // Planar distance, including overhead views. Leave a margin outside
        // the detailed tier so crossing a model boundary keeps the same root.
        self.eye = [input.camera.eye[0], -input.camera.eye[2]];
        self.reach_squared = (input.avatar_reach.max(input.car_reach).max(60.) + 6.).powi(2);
        for (row, p) in people.iter().enumerate() {
            if self.walkers.len() == self.walkers.capacity() { break; }
            if p.held || !self.near(p.transform.origin) { continue; }
            let [x, y, _] = p.transform.axes[0];
            self.walkers.push(Walker {
                row, id: p.id, revision: p.revision, person: p.appearance.person,
                origin: p.transform.origin, forward: [x, y],
            });
        }
        for (row, p) in cycles.iter().enumerate() {
            if self.riders.len() == RIDERS { break; }
            if p.rider.is_some() && self.near(p.transform.origin) {
                self.riders.push((row, *p));
            }
        }
    }

    #[inline]
    fn near(&self, [x, y, _]: [f64; 3]) -> bool {
        (x - self.eye[0]).powi(2) + (y - self.eye[1]).powi(2) <= self.reach_squared
    }

    /// A shifted row, a new full ID/revision, a held floor or a scatter jump
    /// starts fresh. No mutation of the actual character or controller.
    #[inline]
    pub(super) fn walker(&self, row: usize, p: &PersonPose) -> Option<Transform> {
        if self.walkers.is_empty() || p.held || !self.near(p.transform.origin) {
            return None;
        }
        let alpha = self.stamp?.alpha;
        if alpha == 1. { return None; }
        let i = self.walkers.binary_search_by_key(&row, |w| w.row).ok()?;
        let w = &self.walkers[i];
        if w.id != p.id || w.revision != p.revision || w.person != p.appearance.person {
            return None;
        }
        let origin = DVec3::from_array(w.origin);
        let target = DVec3::from_array(p.transform.origin);
        let [x, y, _] = p.transform.axes[0];
        let f = DVec2::from_array(w.forward);
        let to = DVec2::new(x, y);
        if origin == target && f == to { return None; }
        if !(origin.distance_squared(target) <= 0.75 * 0.75 && f.dot(to) > 0.) { return None; }
        let [x, y] = f.lerp(to, alpha).normalize().to_array();
        Some(Transform {
            origin: origin.lerp(target, alpha).to_array(),
            axes: [[x, y, 0.], [-y, x, 0.], [0., 0., 1.]],
        })
    }

    pub(super) fn cycle(&self, row: usize, p: &CyclePose) -> Option<CyclePose> {
        if self.riders.is_empty() || p.rider.is_none() || !self.near(p.transform.origin) {
            return None;
        }
        let alpha = self.stamp?.alpha;
        if alpha == 1. { return None; }
        let i = self.riders.binary_search_by_key(&row, |(row, _)| *row).ok()?;
        blend_cycle(&self.riders[i].1, p, alpha)
    }

    // The parking census can dwarf the mounted roster. Only search the
    // small known mounted set when matching a light to its accepted body.
    pub(super) fn cycle_picture(&self, id: CityActorId, poses: &[CyclePose]) -> Option<Transform> {
        let (row, _) = self.riders.iter().find(|(_, p)| p.id == id)?;
        self.cycle(*row, poses.get(*row)?).map(|p| p.transform)
    }
}

fn blend_cycle(old: &CyclePose, now: &CyclePose, alpha: f64) -> Option<CyclePose> {
    if now.rider.is_none() || old.id != now.id || old.kind != now.kind || old.loose != now.loose
        || old.rider != now.rider || old.level != now.level || old.courier != now.courier
        || old.wheels.is_some() != now.wheels.is_some()
    {
        return None;
    }
    let from = DVec3::from_array(old.transform.origin);
    let to = DVec3::from_array(now.transform.origin);
    if !from.is_finite() || !to.is_finite()
        || from.distance_squared(to) > 1.5 * 1.5 || (from.z - to.z).abs() > 0.75 { return None; }
    let mut out = *now;
    out.transform.origin = from.lerp(to, alpha).to_array();
    if old.transform.axes != now.transform.axes {
        let rotation = |p: &CyclePose| {
            let axes = DMat3::from_cols_array_2d(&p.transform.axes);
            DQuat::from_mat3(&axes).normalize()
        };
        let (a, b) = (rotation(old), rotation(now));
        if !a.is_finite() || !b.is_finite() || a.dot(b).abs() < std::f64::consts::FRAC_1_SQRT_2 {
            return None;
        }
        out.transform.axes = DMat3::from_quat(a.slerp(b, alpha)).to_cols_array_2d();
    }
    let mix = |a: f64, b: f64| a + (b - a) * alpha;
    if let (Some(a), Some(b)) = (old.ride, out.ride.as_mut()) {
        // Ride.time is unwrapped. Keep the mounted sample and both cranks on
        // one phase. The live controller still consumes the original foot_down.
        if a.kind == b.kind && (0. ..=0.25).contains(&(b.time - a.time)) {
            b.time = mix(a.time, b.time);
            b.foot_down = mix(a.foot_down, b.foot_down);
        }
    }
    if let (Some(a), Some(b)) = (old.wheels, out.wheels.as_mut()) {
        for k in 0..2 {
            let d = b.rotation[k] - a.rotation[k];
            b.rotation[k] = a.rotation[k] + alpha * d.sin().atan2(d.cos());
            b.steering[k] = mix(a.steering[k], b.steering[k]);
            b.travel[k] = mix(a.travel[k], b.travel[k]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        Camera, city_identity::CityIds, crowd::{Appearance, Look},
        driving::{CycleWheels, cycle::{Ride, RiderLook}}, network::GraphBudget, two_wheel::Kind,
    };

    fn input() -> Input {
        Input {
            camera: Camera { eye: [0., 2., 0.], target: [5., 1., 0.], up: [0., 1., 0.],
                fov: 60., near: 0.1 },
            street: true, bag_life_size: false, car_reach: 30., avatar_reach: 36.,
            avatar_budget: 24, night: false,
        }
    }

    fn root(x: f64, yaw: f64) -> Transform {
        let (s, c) = yaw.sin_cos();
        Transform { origin: [x, 0., 1.], axes: [[c,s,0.], [-s,c,0.], [0.,0.,1.]] }
    }

    fn person(id: CityActorId) -> PersonPose {
        PersonPose {
            id, revision: Default::default(), held: false, rider_seed: None, texting: None,
            animation: Default::default(), transform: root(1., 3.1),
            appearance: Appearance { group: 1, person: 4, choice: 9, look: Look::SOURCE_SELF },
        }
    }

    #[test]
    fn repeated_draws_keep_both_actual_endpoints_and_reset_on_discontinuities() {
        let ids = CityIds::new(&GraphBudget::new(Default::default()), 1).unwrap();
        let owner = ids.allocate().unwrap();
        let old = person(owner.id());
        let now = PersonPose { transform: root(1.5, -3.1), ..old };
        let mut m = Motion::new(1);
        assert_eq!(m.retained_bytes(), Motion::bytes(1));
        m.begin(Some((2, 4, 0.5, 1)), None, &[], &[]);
        assert!(m.walker(0, &old).is_none());
        m.published();
        for alpha in [0.25, 0.5, 0.75] {
            let previous = if alpha == 0.25 { old } else { now };
            m.begin(Some((2, 5, alpha, 1)), Some(input()), &[previous], &[]);
            let pose = m.walker(0, &now).unwrap();
            assert_eq!(pose.origin[0], 1. + 0.5 * alpha);
            assert!(pose.axes[0][0] < -0.99, "turn takes the shortest arc");
            assert_eq!(now.transform.origin[0], 1.5);
            assert!(m.walker(0, &PersonPose { held: true, ..now }).is_none());
            assert!(m.walker(0, &PersonPose { transform: root(200., 3.1), ..now }).is_none());
            m.published();
        }
        drop(owner);
        let replacement = ids.allocate().unwrap();
        assert_eq!(replacement.id().slot(), now.id.slot());
        assert_ne!(replacement.id(), now.id);
        assert!(m.walker(0, &PersonPose { id: replacement.id(), ..now }).is_none());
        for sample in [Some((2, 7, 0.2, 1)), Some((2, 8, 0.3, 2)), Some((3, 9, 0.4, 2)), None] {
            m.begin(sample, Some(input()), &[old], &[]);
            assert!(m.walker(0, &now).is_none());
            m.published();
        }
    }

    #[test]
    fn cyclist_body_wheels_cranks_and_lights_share_one_rigid_sample() {
        let ids = CityIds::new(&GraphBudget::new(Default::default()), 1).unwrap();
        let owner = ids.allocate().unwrap();
        let old = CyclePose {
            stand: None, share_system: None, id: owner.id(), kind: Kind::Bike,
            wheels: Some(CycleWheels { rotation: [3.1;2], steering: [0.;2], travel: [0.;2] }),
            rider: Some(RiderLook { seed: Some(23), look: Look::SOURCE_SELF }),
            ride: Some(Ride { kind: Kind::Bike, time: 0.99, foot_down: 0. }),
            courier: None, paint: [1.;4], x: 1., y: 0., h: 3.1, height: 1., level: Some(0),
            vx: 4., vy: 0., angular_velocity: 0., loose: false, braking: false,
            transform: root(1., 3.1),
        };
        let mut now = CyclePose { x: 1.25, h: -3.1, transform: root(1.25, -3.1), ..old };
        now.ride.as_mut().unwrap().time = 1.01;
        now.wheels.as_mut().unwrap().rotation = [-3.1; 2];
        let mut m = Motion::new(1);
        m.begin(Some((1, 1, 0., 2)), None, &[], &[]);
        m.published();
        m.begin(Some((1, 2, 0.5, 2)), Some(input()), &[], &[old]);
        let picture = m.cycle(0, &now).unwrap();
        assert_eq!(picture.transform.origin, [1.125, 0., 1.]);
        assert_eq!(m.cycle_picture(now.id, &[now]).unwrap().origin, picture.transform.origin);
        assert!(picture.transform.axes[0][0] < -0.999);
        assert!((DMat3::from_cols_array_2d(&picture.transform.axes).determinant() - 1.).abs() < 1e-10);
        assert_eq!(picture.ride.unwrap().crank_phase(), 1.);
        assert!((picture.wheels.unwrap().rotation[0] - std::f64::consts::PI).abs() < 1e-10);
        assert_eq!(now.ride.unwrap().time, 1.01);
        assert_eq!(now.transform.origin[0], 1.25);
        assert!(m.cycle(0, &CyclePose { rider: None, ..now }).is_none());
        assert!(m.cycle(0, &CyclePose { loose: true, ..now }).is_none());
        assert!(m.cycle(0, &CyclePose { level: Some(1), ..now }).is_none());
    }
}
