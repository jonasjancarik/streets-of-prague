//! Two different conservative rejections. Fixings use current unsolved poses.
//! Readback uses Rapier's actual pair graph (including sleeping and CCD pairs),
//! never a post-step spatial approximation.
use super::super::Error;
use super::{Backend, Body, ColliderHandle};

#[derive(Clone, Copy)]
pub(in super::super) struct Bounds([f64; 4]);
impl Bounds {
    #[inline]
    pub(in super::super) fn overlaps(self, other: Self) -> bool {
        let [x, z, u, v] = self.0;
        let [a, b, c, d] = other.0;
        !(x > c || z > d || a > u || b > v)
    }
}

/// A slot collision only requests an extra exact contact_pair lookup.
/// Never use the bit to identify an owner or as evidence of contact.
#[derive(Clone, Copy)]
pub(in super::super) struct Candidates(u64);
impl Candidates {
    #[inline]
    fn bit(handle: ColliderHandle) -> u64 {
        1u64 << (handle.into_raw_parts().0 & 63)
    }
    #[inline]
    pub(in super::super) fn may_contain(self, other: ColliderHandle) -> bool {
        self.0 & Self::bit(other) != 0
    }
}
impl Backend {
    pub(in super::super) fn fixing_bounds(&self, body: Body) -> Result<Bounds, Error> {
        let c = &self.world.colliders[body.collider];
        // As in fixing_contact, collider.position() may still be from the last tick.
        let at = *self.world.bodies[body.body].position()
            * *c.position_wrt_parent()
                .ok_or(Error::BackendAt("fixing bounds local transform"))?;
        let a = c.shape().compute_aabb(&at);
        // Every supported fixing uses at most the prediction distance.
        // Expand both boxes to keep grazing cases in the exact query.
        let pad = self.world.integration_parameters.prediction_distance() + 1e-8;
        Ok(Bounds([
            a.mins.x - pad,
            a.mins.z - pad,
            a.maxs.x + pad,
            a.maxs.z + pad,
        ]))
    }
    pub(in super::super) fn contact_candidates(&self, collider: ColliderHandle) -> Candidates {
        let mut bits = 0;
        for pair in self.world.narrow_phase.contact_pairs_with(collider) {
            let other = if pair.collider1 == collider {
                pair.collider2
            } else {
                pair.collider1
            };
            bits |= Candidates::bit(other);
        }
        for hit in self.early_contacts(collider) {
            bits |= Candidates::bit(hit.other);
        }
        Candidates(bits)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{DT, Vector};
    use super::*;
    // A stationary fixing, an offset chassis, a glancing hit, a solver
    // prediction and a miss all go through the real Parry witness.
    #[test]
    fn conservative_bounds_keep_local_offset_and_grazing_contacts() {
        use rapier3d_f64::prelude::*;
        let mut b = Backend::new();
        let pole = b.insert_bin([0.3, 1., 0.3], [0., 0., 0.], [0., 0., 0., 1.]);
        let gap = b.world.integration_parameters.prediction_distance() * 0.5;
        let mut outcomes = Vec::new();
        for (x, z, v) in [
            (-1.3, 0., 0.),
            (-1.2, 0.799, 2.),
            (-1.3 - gap, 0., 2. + gap / DT),
            (-1.3 - gap, 0., -1.),
            (-5., 0., 0.),
        ] {
            let (body, collider) = b.world.insert(
                RigidBodyBuilder::dynamic()
                    .translation(Vector::new(x - 2., 0., z))
                    .linvel(Vector::new(v, 0., 0.)),
                ColliderBuilder::cuboid(1., 0.5, 0.5).translation(Vector::new(2., 0., 0.)),
            );
            let car = Body { body, collider };
            let candidate = b
                .fixing_bounds(car)
                .unwrap()
                .overlaps(b.fixing_bounds(pole).unwrap());
            let exact = b.post_contact(car, pole).unwrap().is_some();
            assert!(!exact || candidate);
            outcomes.push((candidate, exact));
        }
        assert_eq!(
            outcomes,
            [
                (true, true),
                (true, true),
                (true, true),
                (true, false),
                (false, false)
            ]
        );
    }

    #[test]
    fn sparse_contacts_match_dense_queries_across_slot_aliases() {
        let mut b = Backend::new();
        let mut cars = Vec::new();
        let mut props = Vec::new();
        for i in 0..64 {
            let q = (i as f64 * 0.23).sin_cos();
            let car = b.insert_prop(
                [1., 0.6, 0.6],
                [i as f64 * 6., 1., 0.],
                [0., q.0, 0., q.1],
                1150.,
            );
            b.detach(car);
            b.world.bodies[car.body].set_linvel(Vector::new(0., 0., 3.), true);
            cars.push(car);
        }
        for i in 0..128 {
            props.push(b.insert_bin(
                [0.2, 0.5, 0.2],
                [
                    (i % 64) as f64 * 6.,
                    1.,
                    if i % 3 == 0 { 1. } else { 8. + i as f64 },
                ],
                [0., 0., 0., 1.],
            ));
        }
        let run = |b: &Backend, filtered: bool| {
            let mut exact = 0;
            let mut hits = Vec::new();
            let mut bounds = [Bounds([0.; 4]); 64];
            if filtered {
                for (dst, car) in bounds.iter_mut().zip(&cars) {
                    *dst = b.fixing_bounds(*car).unwrap();
                }
            }
            for (i, p) in props.iter().enumerate() {
                let area = b.fixing_bounds(*p).unwrap();
                for (j, car) in cars.iter().enumerate() {
                    if filtered && !bounds[j].overlaps(area) {
                        continue;
                    }
                    exact += 1;
                    if let Some(h) = b.post_contact(*car, *p).unwrap() {
                        hits.push((i, j, h.point, h.normal));
                    }
                }
            }
            (hits, exact)
        };
        let (all, n) = run(&b, false);
        let (kept, m) = run(&b, true);
        assert!(!all.is_empty());
        assert_eq!(all, kept);
        assert!(m < n);
        eprintln!("fixing exact calls {n} -> {m}, hits {}", all.len());
        for _ in 0..4 {
            b.step();
            let mut found = 0;
            let mut lookups = 0;
            for car in &cars {
                let filter = b.contact_candidates(car.collider);
                for p in cars.iter().chain(&props) {
                    if p.collider == car.collider {
                        continue;
                    }
                    let expected = b
                        .world
                        .narrow_phase
                        .contact_pair(car.collider, p.collider)
                        .is_some();
                    let candidate = filter.may_contain(p.collider);
                    assert!(!expected || candidate);
                    if !candidate {
                        assert!(b.surface_hits(car.collider, p.collider).next().is_none());
                    }
                    found += usize::from(expected);
                    lookups += usize::from(candidate);
                }
            }
            assert!(found > 0 && lookups >= found && lookups < 64 * 191);
            eprintln!(
                "solver exact lookups {} -> {lookups}, pairs {found}",
                64 * 191
            );
        }
    }
}
