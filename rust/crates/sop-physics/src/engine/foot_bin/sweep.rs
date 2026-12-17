//! Source looseFurniture.sweep on foot. Only the common Rapier pipeline
//! moves a piece. The walker consumes the solved contact response once.
use super::super::{
    Backend, Body, DT, Error, NATIVE_R2_PROP_CAPACITY, Prop, PropSource, Scene,
    prop_impacts::{Motion, solved},
};
use rapier3d_f64::math::Vector;
use sop_world::models::furniture_solids::Family;

#[derive(Clone, Copy)]
pub enum Material {
    Furniture(Option<Family>),
    Post,
    Board,
}
#[derive(Clone, Copy)]
pub struct Strike {
    pub material: Material,
    pub point: [f64; 2],
    pub speed: f64,
}
impl Strike {
    pub(in super::super) fn piece(b: &Backend, p: &Prop, closing: f64) -> Self {
        let centre = b.world.bodies[p.body.body].translation();
        Self {
            material: match p.source {
                PropSource::Bin(_) | PropSource::Bench(..) => {
                    Material::Furniture(p.furniture_family())
                }
                PropSource::Board(_) => Material::Board,
                _ => Material::Post,
            },
            point: [centre.x, -centre.z],
            speed: closing * (p.mass() / 300.).sqrt().clamp(0.3, 1.),
        }
    }
}
pub(in super::super) struct Sweep {
    recoil: [f64; 2],
    hits: Box<[Option<Strike>]>,
    count: usize,
    stamp: Option<u64>,
}
impl Default for Sweep {
    fn default() -> Self {
        Self {
            recoil: [0.; 2],
            hits: vec![None; NATIVE_R2_PROP_CAPACITY].into_boxed_slice(),
            count: 0,
            stamp: None,
        }
    }
}
impl Sweep {
    pub(in super::super) const fn heap_bytes() -> usize {
        NATIVE_R2_PROP_CAPACITY * size_of::<Option<Strike>>()
    }
    pub(in super::super) fn read(
        &mut self,
        b: &Backend,
        start: Option<(Body, Motion, Vector)>,
        props: &mut [Prop],
        motions: &[Motion],
        loose: &mut super::super::loose_effects::Effects,
        sequence: u64,
    ) -> Result<(), Error> {
        self.recoil = [0.; 2];
        self.count = 0;
        self.stamp = Some(sequence);
        let Some((walker, motion, from)) = start else {
            return Ok(());
        };
        if props.len() > self.hits.len() || motions.len() < props.len() {
            return Err(Error::Limit);
        }
        let mut impulse = Vector::ZERO;
        for i in loose.receivers(b, walker, props, sequence)? {
            let p = &mut props[i];
            let pm = motions[i];
            if !p.detached || b.sleeping(p.body) && b.sleeping(walker) {
                continue;
            }
            let Some(hit) = solved(b, walker, p.body, motion, pm)? else {
                continue;
            };
            impulse += hit.impulse;
            if hit.closing <= 2.
                || p.heard_step
                    .is_some_and(|s| (sequence - s) as f64 * DT <= 0.3)
            {
                continue;
            }
            p.heard_step = Some(sequence);
            self.hits[self.count] = Some(Strike::piece(b, p, hit.closing));
            self.count += 1;
        }
        if impulse.length_squared() > 0. {
            let rb = &b.world.bodies[walker.body];
            // Use the physical displacement relative to unimpeded walking.
            // If also hit by a car, that separate knock has its own consumer.
            // Attribute only the furniture impulse to the walking step.
            let mixed = b
                .world
                .narrow_phase
                .contact_pairs_with(walker.collider)
                .any(|pair| {
                    let other = if pair.collider1 == walker.collider {
                        pair.collider2
                    } else {
                        pair.collider1
                    };
                    b.world.colliders[other].parent().is_some_and(|h| {
                        !super::super::bridge_opening::released(&b.world.bodies[h])
                    }) && pair.total_impulse_magnitude() > 0.
                });
            let delta = if mixed {
                -impulse * (DT / rb.mass())
            } else {
                rb.translation() - from - motion.components().0 * DT
            };
            if !delta.is_finite() {
                return Err(Error::Backend);
            }
            self.recoil = [delta.x, -delta.z];
        }
        Ok(())
    }
    fn drain(&mut self, step: u64, mut emit: impl FnMut(Strike)) -> Result<[f64; 2], Error> {
        if self.stamp != Some(step) {
            return Err(Error::ForeignSource);
        }
        self.stamp = None;
        for hit in self.hits[..self.count].iter().flatten() {
            emit(*hit);
        }
        Ok(self.recoil)
    }
}
impl Scene {
    pub fn take_foot_sweep(
        &mut self,
        epoch: u64,
        emit: impl FnMut(Strike),
    ) -> Result<[f64; 2], Error> {
        self.check_epoch(epoch)?;
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if !r.pending_sequence(self.steps) {
            return Err(Error::ForeignSource);
        }
        r.sweep.drain(self.steps, emit)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::actors::{Inputs, Key, Primitive, Proxies, Snapshot};
    use super::*;
    use sop_world::streaming::TileId;
    fn run(
        family: Family,
        speed: f64,
        loose: bool,
        walking: bool,
        height: f64,
        heard: Option<u64>,
    ) -> (f64, f64, Vec<Strike>) {
        let mut b = Backend::new();
        b.world.gravity = Vector::ZERO;
        let pb = b.insert_prop(
            [0.3, 0.5, 0.3],
            [0.59, 0.5, 0.],
            [0., 0., 0., 1.],
            family.policy().0,
        );
        if loose {
            b.detach(pb);
        }
        let mut p = Prop {
            row: None,
            home: TileId(0, 0),
            digest: [0; 32],
            body: pb,
            detached: loose,
            heard_step: heard,
            spills: 0, spill_level: None,
            pending_fixing: None,
            pending_fixing_by: None,
            source: PropSource::Bench(std::sync::Weak::new(), family),
        };
        let mut proxies = Proxies::default();
        let mut input = Inputs::default();
        let snapshot = Snapshot {
            key: Key::Walker,
            primitive: Primitive::Capsule {
                radius: 0.3,
                half_segment: 0.5,
                offset: 0.8,
            },
            matrix: glam::DMat4::from_translation(glam::DVec3::Y * height).to_cols_array_2d(),
            velocity: [speed, 0., 0.],
            angular_velocity: [0.; 3],
            mass: 0.,
        };
        input.push_walking(snapshot).unwrap();
        proxies.prepare(&mut b, &input).unwrap();
        if !walking {
            input.clear();
            input.push(snapshot).unwrap();
            proxies.prepare(&mut b, &input).unwrap();
        }
        proxies.before(&mut b, &input).unwrap();
        let wb = proxies.budget_slots().next().unwrap().1;
        assert!(!super::super::super::raycast_vehicle::support_collider(
            wb.collider,
            &b.world.colliders[wb.collider]
        ));
        let start = proxies.walking_body().map(|body| {
            (
                body,
                Motion::sample(&b, body).unwrap(),
                b.world.bodies[body.body].translation(),
            )
        });
        let motions = [Motion::sample(&b, pb).unwrap()];
        let mut loose = super::super::super::loose_effects::Effects::default();
        loose.begin(&b, std::slice::from_ref(&p), 60).unwrap();
        b.step();
        let mut sweep = Sweep::default();
        sweep
            .read(&b, start, std::slice::from_mut(&mut p), &motions, &mut loose, 60)
            .unwrap();
        let velocity = b.velocity(pb);
        proxies.restore_frozen_sources(&mut b).unwrap();
        let mut sounds = Vec::new();
        assert!(sweep.drain(59, |_| panic!()).is_err());
        let delta = sweep.drain(60, |hit| sounds.push(hit)).unwrap();
        assert!(sweep.drain(60, |_| panic!()).is_err());
        assert_eq!(b.velocity(pb), velocity);
        (velocity[0], delta[0], sounds)
    }
    #[test]
    fn loose_piece_mass_changes_the_solved_shove_and_walking_response() {
        let light = run(Family::BikeStand, 4., true, true, 0., None);
        let heavy = run(Family::Planter, 4., true, true, 0., None);
        assert!(light.0 > heavy.0 && heavy.0 > 0.);
        assert!(heavy.1 < light.1 && light.1 < 0.);
        assert_eq!((light.2.len(), heavy.2.len()), (1, 1));
        assert!(matches!(
            light.2[0].material,
            Material::Furniture(Some(Family::BikeStand))
        ));
        assert!((light.2[0].speed - 1.2).abs() < 1e-6);
        assert!((heavy.2[0].speed - 4.).abs() < 1e-6);
    }
    #[test]
    fn only_a_walking_contact_on_the_same_deck_sweeps_detached_props() {
        for (loose, walking, h) in [(false, true, 0.), (true, false, 0.), (true, true, 4.)] {
            let (vx, x, heard) = run(Family::Paper, 4., loose, walking, h, None);
            assert_eq!((vx, x, heard.len()), (0., 0., 0));
        }
    }
    #[test]
    fn audibility_does_not_gate_physical_response() {
        for (v, heard, n) in [(1.8, None, 0), (4., Some(42), 0), (4., Some(41), 1)] {
            let (vx, x, hits) = run(Family::Paper, v, true, true, 0., heard);
            assert!(vx > 0. && x < 0.);
            assert_eq!(hits.len(), n);
        }
    }
}
