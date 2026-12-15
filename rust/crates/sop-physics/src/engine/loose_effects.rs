//! Secondary looseFurniture.sweep and .apart effects. No movement or extra
//! wake is issued here. Only actual solved Rapier contacts are audible.
use super::{
    Backend, Body, DT, Error, NATIVE_R2_PROP_CAPACITY as CAP, Prop, Scene,
    actors::{Key, Proxies},
    foot_bin::Strike,
    prop_impacts::{Motion, solved},
};
#[derive(Clone, Copy)]
pub struct Cue {
    pub origin: u64,
    pub target: Option<u64>,
    pub mass: f64,
    pub hit: Strike,
}
pub(super) struct Effects {
    order: Vec<usize>,
    awake: [bool; CAP],
    events: Vec<Cue>,
    sequence: Option<u64>,
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            order: Vec::with_capacity(CAP),
            awake: [false; CAP],
            events: Vec::with_capacity(CAP),
            sequence: None,
        }
    }
}
fn serial(b: &Backend, p: &Prop) -> u64 {
    b.world.bodies[p.body.body].user_data as u64
}
impl Effects {
    pub(super) const fn heap_bytes() -> usize {
        CAP * (size_of::<Cue>() + size_of::<usize>())
    }
    pub(super) fn begin(&mut self, b: &Backend, props: &[Prop], step: u64) -> Result<(), Error> {
        if props.len() > CAP || !self.events.is_empty() {
            return Err(Error::Limit);
        }
        self.order.clear();
        self.sequence = Some(step);
        for (i, p) in props.iter().enumerate().filter(|(_, p)| p.detached) {
            if serial(b, p) == 0 {
                return Err(Error::ForeignSource);
            }
            self.awake[i] = !b.sleeping(p.body);
            self.order.push(i);
        }
        self.order.sort_unstable_by_key(|&i| serial(b, &props[i]));
        Ok(())
    }
    // A given receiver can be heard only once this tick, across all trams,
    // vehicles, the walker, its landing and other pieces. Bound by the roster.
    #[allow(clippy::too_many_arguments)]
    fn pair(
        &mut self,
        b: &Backend,
        by: (u64, Body, Motion, f64),
        target: &mut Prop,
        pm: Motion,
        tram: bool,
        step: u64,
    ) -> Result<(), Error> {
        if target
            .heard_step
            .is_some_and(|s| (step - s) as f64 * DT <= if tram { 0.3 } else { 0.25 })
        {
            return Ok(());
        }
        let Some(hit) = solved(b, by.1, target.body, by.2, pm)? else {
            return Ok(());
        };
        if hit.closing <= 2. {
            return Ok(());
        }
        if self.events.len() == CAP {
            return Err(Error::Limit);
        }
        target.heard_step = Some(step);
        self.events.push(Cue {
            origin: by.0,
            target: (!tram).then(|| serial(b, target)),
            mass: by.3,
            hit: Strike::piece(b, target, hit.closing),
        });
        Ok(())
    }
    pub(super) fn rails(
        &mut self,
        b: &Backend,
        actors: &Proxies,
        props: &mut [Prop],
        pm: &[Motion],
    ) -> Result<(), Error> {
        if self.order.is_empty() {
            return Ok(());
        }
        let step = self.sequence.ok_or(Error::ForeignSource)?;
        for (s, body) in actors.budget_slots() {
            let Key::Tram(key) = s.key else { continue };
            if !self.touching_piece(b, body) {
                continue;
            }
            // Frozen Source rail velocity is restored before effects dispatch.
            let by = (key.id().0, body, Motion::sample(b, body)?, 30000.);
            for k in 0..self.order.len() {
                let i = self.order[k];
                self.pair(b, by, &mut props[i], pm[i], true, step)?;
            }
        }
        Ok(())
    }
    fn touching_piece(&self, b: &Backend, body: Body) -> bool {
        b.world
            .narrow_phase
            .contact_pairs_with(body.collider)
            .any(|p| {
                let h = if p.collider1 == body.collider {
                    p.collider2
                } else {
                    p.collider1
                };
                b.world.colliders[h]
                    .parent()
                    .is_some_and(|rb| super::bridge_opening::released(&b.world.bodies[rb]))
            })
    }
    pub(super) fn apart(
        &mut self,
        b: &Backend,
        props: &mut [Prop],
        pm: &[Motion],
    ) -> Result<(), Error> {
        if self.order.len() < 2 {
            return Ok(());
        }
        let step = self.sequence.ok_or(Error::ForeignSource)?;
        for n in 0..self.order.len() {
            let i = self.order[n];
            let a = &props[i];
            if !self.awake[i] || !self.touching_piece(b, a.body) {
                continue;
            }
            let by = (serial(b, a), a.body, pm[i], a.mass());
            for k in 0..self.order.len() {
                let j = self.order[k];
                if j == i || (k < n && self.awake[j]) {
                    continue;
                }
                self.pair(b, by, &mut props[j], pm[j], false, step)?;
            }
        }
        Ok(())
    }
}
impl Scene {
    pub fn take_loose_cues(
        &mut self,
        epoch: u64,
        rails_only: bool,
        mut emit: impl FnMut(Cue),
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if r.loose.sequence != Some(self.steps) {
            return Err(Error::ForeignSource);
        }
        let end = if rails_only {
            r.loose.events.partition_point(|c| c.target.is_none())
        } else {
            r.loose.events.len()
        };
        for event in r.loose.events.drain(..end) {
            emit(event);
        }
        if !rails_only {
            r.loose.sequence = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        PropSource,
        actors::{Inputs, Primitive, Snapshot, TramKey},
    };
    use super::*;
    use rapier3d_f64::math::Vector;
    use sop_world::{models::furniture_solids::Family, streaming::TileId};
    fn piece(b: &mut Backend, x: f64, f: Family) -> Prop {
        let body = b.insert_prop(
            [0.3, 0.5, 0.3],
            [x, 0.5, 0.],
            [0., 0., 0., 1.],
            f.policy().0,
        );
        b.detach(body);
        Prop {
            row: None,
            home: TileId(0, 0),
            digest: [0; 32],
            body,
            detached: true,
            heard_step: None,
            spills: 0, spill_level: None,
            pending_fixing: None,
            pending_fixing_by: None,
            source: PropSource::Bench(std::sync::Weak::new(), f),
        }
    }
    #[test]
    fn apart_keeps_release_order_and_receiver_cooldown_without_reapplying_impulse() {
        for (last, n) in [(None, 1), (Some(5), 0), (Some(4), 1)] {
            let mut b = Backend::new();
            b.world.gravity = Vector::ZERO;
            let a = piece(&mut b, 0., Family::Cabinet);
            let mut other = piece(&mut b, 0.59, Family::Glass);
            other.heard_step = last;
            b.world.bodies[a.body.body].set_linvel(Vector::X * 5., true);
            let mut roster = [other, a];
            let pm = roster
                .each_ref()
                .map(|p| Motion::sample(&b, p.body).unwrap());
            let mut cues = Effects::default();
            cues.begin(&b, &roster, 20).unwrap();
            b.step();
            let velocity = b.velocity(roster[0].body);
            assert!(velocity[0] > 0.);
            cues.apart(&b, &mut roster, &pm).unwrap();
            assert_eq!(b.velocity(roster[0].body), velocity);
            assert_eq!(cues.events.len(), n);
            if let Some(c) = cues.events.first() {
                assert_eq!(
                    (c.origin, c.target, c.mass),
                    (serial(&b, &roster[1]), Some(serial(&b, &roster[0])), 90.)
                );
                assert!((c.hit.speed - 5. * (250_f64 / 300.).sqrt()).abs() < 1e-6);
            }
        }
    }
    #[test]
    fn rail_contact_uses_the_real_solve_and_full_tram_identity() {
        for (speed, count) in [(0., 0), (8., 1)] {
            let mut b = Backend::new();
            b.world.gravity = Vector::ZERO;
            let mut roster = [piece(&mut b, 1.29, Family::Paper)];
            let id = sop_core::trams::TramId((1 << 63) + 42);
            let mut input = Inputs::default();
            input
                .push_tram_group(std::array::from_fn(|i| Snapshot {
                    key: Key::Tram(TramKey::for_prepared_actor(1, id, i).unwrap()),
                    primitive: Primitive::Box {
                        half: [1., 1., 1.25],
                        offset: [0., 1., 0.],
                    },
                    matrix: glam::DMat4::from_translation(glam::DVec3::X * ((i as f64 - 2.) * 3.))
                        .to_cols_array_2d(),
                    velocity: [speed, 0., 0.],
                    angular_velocity: [0.; 3],
                    mass: 0.,
                }))
                .unwrap();
            let mut actors = Proxies::default();
            actors.prepare(&mut b, &input).unwrap();
            actors.before(&mut b, &input).unwrap();
            let pm = [Motion::sample(&b, roster[0].body).unwrap()];
            let mut cues = Effects::default();
            cues.begin(&b, &roster, 20).unwrap();
            b.step();
            actors.restore_frozen_sources(&mut b).unwrap();
            let velocity = b.velocity(roster[0].body);
            cues.rails(&b, &actors, &mut roster, &pm).unwrap();
            assert_eq!(b.velocity(roster[0].body), velocity);
            assert_eq!(cues.events.len(), count);
            if let Some(c) = cues.events.first() {
                assert_eq!((c.origin, c.target, c.mass), (id.0, None, 30000.));
                assert!(velocity[0] > 0.);
            }
        }
    }
}
