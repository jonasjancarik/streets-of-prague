//! Secondary looseFurniture.sweep and .apart effects. No movement or extra
//! wake is issued here. Only actual solved Rapier contacts are audible.
use super::{
    Backend, Body, DT, Error, NATIVE_R2_PROP_CAPACITY as CAP, Prop, Scene,
    actors::{Key, Proxies},
    foot_bin::Strike,
    prop_impacts::{Motion, solved},
};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Rail,
    Piece(u64),
    Car(Option<sop_core::city_identity::CityActorId>),
}
const _: () = assert!(size_of::<Target>() <= size_of::<Option<u64>>());
#[derive(Clone, Copy)]
pub struct Cue {
    pub origin: u64,
    pub target: Target,
    pub mass: f64,
    pub hit: Strike,
}
pub(super) struct Effects {
    order: Vec<usize>,
    contacts: Vec<usize>,
    awake: [bool; CAP],
    events: Vec<Cue>,
    sequence: Option<u64>,
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            order: Vec::with_capacity(CAP),
            contacts: Vec::with_capacity(CAP),
            awake: [false; CAP],
            events: Vec::with_capacity(CAP),
            sequence: None,
        }
    }
}
/// Source looseFurniture.step scales the actual impact by the falling mass.
pub(super) fn heard(speed: f64, mass: f64) -> f64 {
    speed * (mass / 300.).sqrt().clamp(0.3, 1.)
}
fn serial(b: &Backend, p: &Prop) -> u64 {
    b.world.bodies[p.body.body].user_data as u64
}
impl Effects {
    pub(super) const fn heap_bytes() -> usize {
        CAP * (size_of::<Cue>() + 2 * size_of::<usize>())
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
    /// Backend::detach assigns increasing serials. A midpoint release follows
    /// every earlier one, without resampling which loose bodies began awake.
    pub(super) fn append_release(
        &mut self, b: &Backend, i: usize, p: &Prop, step: u64,
    ) -> Result<(), Error> {
        if self.sequence != Some(step) || !p.detached || serial(b, p) == 0 {
            return Err(Error::ForeignSource);
        }
        if i >= CAP || self.order.len() >= CAP {
            return Err(Error::Limit);
        }
        debug_assert!(!self.order.contains(&i));
        self.awake[i] = !b.sleeping(p.body);
        self.order.push(i);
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
            target: if tram { Target::Rail } else { Target::Piece(serial(b, target)) },
            mass: by.3,
            hit: Strike::piece(b, target, hit.closing),
        });
        Ok(())
    }
    /// A released post is a loose body. Its impact cannot replace the
    /// strongest wall hit or debit structural damage a second time.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn released_contact(
        &mut self,
        b: &Backend,
        prop: &mut Prop,
        by: Option<sop_core::city_identity::CityActorId>,
        car: &mut sop_core::driving::Car,
        chassis: Body,
        am: Motion,
        pm: Motion,
    ) -> Result<bool, Error> {
        if !prop.detached || prop.pending_fixing.is_some()
            || matches!(prop.source, super::PropSource::Bin(_) | super::PropSource::Bench(..)) {
            return Ok(false);
        }
        let step = self.sequence.ok_or(Error::ForeignSource)?;
        let Some(hit) = solved(b, chassis, prop.body, am, pm)? else { return Ok(true) };
        let strike = Strike::piece(b, prop, hit.closing);
        let mass = prop.mass();
        if hit.closing > 3. {
            car.knock_dent(
                strike.point[0], strike.point[1],
                hit.closing * (mass / 150.).sqrt().clamp(0.3, 1.),
                Some([-hit.normal.x, hit.normal.z]),
            ).map_err(|_| Error::Invalid)?;
        }
        if hit.closing > 1.5 && prop.heard_step.is_none_or(|t| (step - t) as f64 * DT > 0.25) {
            let origin = serial(b, prop);
            if origin == 0 { return Err(Error::ForeignSource); }
            if self.events.len() == CAP { return Err(Error::Limit); }
            prop.heard_step = Some(step);
            self.events.push(Cue { origin, target: Target::Car(by), mass, hit: strike });
        }
        Ok(true)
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
        // Chassis walks are grouped by vehicle. Restore Source release
        // order for against(), with earlier rail sweeps drained first.
        self.events.sort_unstable_by_key(|cue| cue.origin);
        let cars = self.events.len();
        for (s, body) in actors.budget_slots() {
            let Key::Tram(key) = s.key else { continue };
            self.find_contacts(b, body, props)?;
            if self.contacts.is_empty() {
                continue;
            }
            // Frozen Source rail velocity is restored before effects dispatch.
            let by = (key.id().0, body, Motion::sample(b, body)?, 30000.);
            for slot in 0..self.contacts.len() {
                let i = self.order[self.contacts[slot]];
                self.pair(b, by, &mut props[i], pm[i], true, step)?;
            }
        }
        self.events.rotate_left(cars);
        Ok(())
    }
    // The solver can enumerate a sparse pile in any order. Map each actual
    // counterpart back to its release rank, then restore looseFurniture.each
    // order before consuming cooldowns or accumulating walking impulses.
    fn find_contacts(&mut self, b: &Backend, body: Body, props: &[Prop]) -> Result<(), Error> {
        self.contacts.clear();
        let current = b.live_contacts(body.collider).map(|(pair, collider)| {
            let other = if pair.collider1 == body.collider { pair.collider2 } else { pair.collider1 };
            (other, collider)
        });
        let mut previous = None;
        let early = b.early_contacts(body.collider).filter_map(|hit| {
            if previous == Some(hit.other) { return None; }
            previous = Some(hit.other);
            if b.world.narrow_phase.contact_pair(body.collider, hit.other).is_some() { return None; }
            Some((hit.other, b.world.colliders.get(hit.other)?))
        });
        for (other, collider) in current.chain(early) {
            let Some(parent) = collider.parent() else {
                continue;
            };
            let rb = &b.world.bodies[parent];
            if !super::bridge_opening::released(rb) {
                continue;
            }
            let Ok(rank) = self
                .order
                .binary_search_by_key(&(rb.user_data as u64), |&i| serial(b, &props[i]))
            else {
                continue;
            };
            // Only the exact collider queried by solved() is authoritative.
            if props[self.order[rank]].body.collider != other {
                continue;
            }
            if self.contacts.len() == CAP {
                return Err(Error::Limit);
            }
            self.contacts.push(rank);
        }
        self.contacts.sort_unstable();
        self.contacts.dedup();
        Ok(())
    }
    pub(super) fn receivers<'a>(
        &'a mut self,
        b: &Backend,
        body: Body,
        props: &[Prop],
        step: u64,
    ) -> Result<impl Iterator<Item = usize> + use<'a>, Error> {
        if self.sequence != Some(step) {
            return Err(Error::ForeignSource);
        }
        self.find_contacts(b, body, props)?;
        Ok(self.contacts.iter().map(|&rank| self.order[rank]))
    }
    pub(super) fn release_order(&self) -> impl Iterator<Item = usize> + '_ {
        self.order.iter().copied()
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
            if !self.awake[i] {
                continue;
            }
            let by = (serial(b, a), a.body, pm[i], a.mass());
            self.find_contacts(b, a.body, props)?;
            for slot in 0..self.contacts.len() {
                let k = self.contacts[slot];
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
            r.loose.events.partition_point(|c| c.target == Target::Rail)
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
    #[test]
    fn landing_sound_limits_light_and_heavy_masses() {
        assert_eq!(super::heard(10., 3.), 3.);
        assert_eq!(super::heard(10., 75.), 5.);
        assert_eq!(super::heard(10., 600.), 10.);
    }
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
            spills: 0,
            spill_level: None,
            pending_fixing: None,
            pending_fixing_by: None,
            source: PropSource::Bench(std::sync::Weak::new(), f),
        }
    }
    #[test]
    fn receivers_follow_detachment_across_roster_reordering_and_ignore_distant_bodies() {
        let mut b = Backend::new();
        b.world.gravity = Vector::ZERO;
        let first = piece(&mut b, 0.59, Family::Paper);
        let remote = piece(&mut b, 30., Family::Glass);
        let second = piece(&mut b, -0.59, Family::Cabinet);
        let centre = piece(&mut b, 0., Family::Bench);
        let roster = [second, centre, remote, first];
        let mut cues = Effects::default();
        cues.begin(&b, &roster, 1).unwrap();
        b.step();
        assert!(cues.receivers(&b, roster[1].body, &roster, 2).is_err());
        let contacts = cues
            .receivers(&b, roster[1].body, &roster, 1)
            .unwrap()
            .collect::<Vec<_>>();
        assert_eq!(contacts, [3, 0]);
        assert_eq!(
            cues.receivers(&b, roster[2].body, &roster, 1)
                .unwrap()
                .count(),
            0
        );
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
                    (serial(&b, &roster[1]), Target::Piece(serial(&b, &roster[0])), 90.)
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
                assert_eq!((c.origin, c.target, c.mass), (id.0, Target::Rail, 30000.));
                assert!(velocity[0] > 0.);
            }
        }
    }
}
