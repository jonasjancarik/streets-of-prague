//! The native host borrows immutable providers for this whole admission.
//! Keep their exact order and skip already-selected owners as a group.
//! Arbitrary providers (including observers with side effects) still have
//! the original streaming API. Large populations use that same full scan.
use super::{
    CAPACITY, Car, CityActorId, CityVehicle, ContactCandidate, Intent, Plan, contact_radius,
    membership::Membership, swept_contact,
};

const ROWS: usize = 512;
struct Snapshot<'a, T = super::MotionIntent> {
    // The pair scan needs only owners and radii. Keep bulky controls
    // out of that scan and recover the original candidate on a hit.
    vehicles: [Option<&'a CityVehicle>; ROWS],
    intents: [Option<Intent<T>>; ROWS],
    loose: [bool; ROWS],
    pending: [u16; ROWS],
    radii: [f64; ROWS],
}

// Include stack construction overlap. The original membership charge also
// covers the streaming fallback, which never overlaps another membership.
pub(super) const SCRATCH: usize = 2 * std::mem::size_of::<Snapshot<'static>>();
const _: () = assert!(SCRATCH <= 96 * 1024 && ROWS < u16::MAX as usize);

impl<T> Snapshot<'_, T> {
    fn refresh(
        &mut self,
        plan: &Plan,
        membership: &mut Membership,
        owned: Option<CityActorId>,
        n: usize,
    ) -> usize {
        membership.rebuild(plan);
        let mut count = 0;
        for (i, c) in self.vehicles[..n].iter().flatten().enumerate() {
            let id = c.id();
            if Some(id) != owned && !membership.contains(plan, id) {
                self.pending[count] = i as u16;
                count += 1;
            }
        }
        count
    }
}

impl Plan {
    /// For an immutable roster only. Selection may still change any slot in
    /// the plan, so rebuild membership and resume AFTER the triggering row.
    pub fn admit_resident_contacts<
        'a,
        T: Copy,
        I: Iterator<Item = ContactCandidate<'a, T>>,
        E: From<&'static str>,
    >(
        &mut self,
        sources: impl Fn() -> I,
        owned: Option<CityActorId>,
        primaries: [Option<(&Car, f64)>; 2],
        mut select: impl FnMut(&mut Self, ContactCandidate<'a, T>) -> Result<(), E>,
    ) -> Result<(), E> {
        // Deferred controls may shrink the snapshot, never exceed its charge.
        const { assert!(2 * std::mem::size_of::<Snapshot<'static, T>>() <= SCRATCH) };
        let mut roster = Snapshot {
            vehicles: [None; ROWS],
            intents: [None; ROWS],
            loose: [false; ROWS],
            pending: [0; ROWS],
            radii: [0.; ROWS],
        };
        let mut n = 0;
        for c in sources() {
            if n == ROWS {
                return self.admit_contacts(sources, owned, primaries, select);
            }
            // The immutable borrow lasts through every selection callback.
            // Recompute on the next admission, even for sleeping owners.
            roster.radii[n] = contact_radius(&c.vehicle.car);
            roster.vehicles[n] = Some(c.vehicle);
            roster.intents[n] = c.intent;
            roster.loose[n] = c.loose;
            n += 1;
        }
        let primary_sweeps = primaries.map(|p| p.map(|(car, h)| (car, h, contact_radius(car))));
        let mut membership = Membership::ZERO;
        let mut pending = roster.refresh(self, &mut membership, owned, n);
        let mut planned = self.len();
        // Primary pass first. Each subsequent pass uses the current plan
        // entry, with exactly the original missing-owner and hole errors.
        for pass in 0..=CAPACITY {
            let finite = if pass == 0 {
                None
            } else {
                if pass > planned {
                    break;
                }
                let id = self.values[pass - 1]
                    .ok_or("actual_finite_closure_order")?
                    .id;
                let row = roster.vehicles[..n]
                    .iter()
                    .position(|c| c.is_some_and(|c| c.id() == id))
                    .ok_or("actual_finite_closure_owner")?;
                Some((roster.vehicles[row].unwrap(), roster.radii[row]))
            };
            let mut cursor = 0;
            while cursor < pending {
                let row = roster.pending[cursor];
                let i = usize::from(row);
                let radius = roster.radii[i];
                let v = roster.vehicles[i].unwrap();
                let reachable = match finite {
                    None => primary_sweeps
                        .into_iter()
                        .flatten()
                        .any(|(car, height, r)| {
                            swept_contact(
                                car,
                                Some(height),
                                &v.car,
                                v.support.height,
                                r + radius,
                                None,
                            )
                        }),
                    Some((f, r)) => swept_contact(
                        &f.car,
                        f.support.height,
                        &v.car,
                        v.support.height,
                        r + radius,
                        None,
                    ),
                };
                if reachable {
                    select(
                        self,
                        ContactCandidate {
                            vehicle: v,
                            intent: roster.intents[i],
                            loose: roster.loose[i],
                        },
                    )?;
                    pending = roster.refresh(self, &mut membership, owned, n);
                    planned = self.len();
                    cursor = roster.pending[..pending].partition_point(|i| *i <= row);
                } else {
                    cursor += 1;
                }
            }
        }
        Ok(())
    }
}
