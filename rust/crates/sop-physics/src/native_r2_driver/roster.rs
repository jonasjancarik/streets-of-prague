//! The native host borrows immutable providers for this whole admission.
//! Keep their exact order and skip already-selected owners as a group.
//! Arbitrary providers (including observers with side effects) still have
//! the original streaming API. Large populations use that same full scan.
use super::{
    CAPACITY, Car, CityActorId, ContactCandidate, Plan, contact_reachable, membership::Membership,
};

const ROWS: usize = 512;
struct Snapshot<'a> {
    rows: [Option<ContactCandidate<'a>>; ROWS],
    pending: [u16; ROWS],
}

// Include stack construction overlap. The original membership charge also
// covers the streaming fallback, which never overlaps another membership.
pub(super) const SCRATCH: usize = 2 * std::mem::size_of::<Snapshot<'static>>();
const _: () = assert!(SCRATCH <= 96 * 1024 && ROWS < u16::MAX as usize);

impl Snapshot<'_> {
    fn refresh(
        &mut self,
        plan: &Plan,
        membership: &mut Membership,
        owned: Option<CityActorId>,
        n: usize,
    ) -> usize {
        membership.rebuild(plan);
        let mut count = 0;
        for (i, c) in self.rows[..n].iter().flatten().enumerate() {
            let id = c.vehicle.id();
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
        I: Iterator<Item = ContactCandidate<'a>>,
        E: From<&'static str>,
    >(
        &mut self,
        sources: impl Fn() -> I,
        owned: Option<CityActorId>,
        primaries: [Option<(&Car, f64)>; 2],
        mut select: impl FnMut(&mut Self, ContactCandidate<'a>) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut roster = Snapshot {
            rows: [None; ROWS],
            pending: [0; ROWS],
        };
        let mut n = 0;
        for c in sources() {
            if n == ROWS {
                return self.admit_contacts(sources, owned, primaries, select);
            }
            roster.rows[n] = Some(c);
            n += 1;
        }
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
                Some(
                    roster.rows[..n]
                        .iter()
                        .flatten()
                        .find(|c| c.vehicle.id() == id)
                        .ok_or("actual_finite_closure_owner")?
                        .vehicle,
                )
            };
            let mut cursor = 0;
            while cursor < pending {
                let row = roster.pending[cursor];
                let candidate = roster.rows[usize::from(row)].unwrap();
                let v = candidate.vehicle;
                let reachable = match finite {
                    None => primaries.into_iter().flatten().any(|(car, height)| {
                        contact_reachable(car, Some(height), &v.car, v.support.height)
                    }),
                    Some(f) => {
                        contact_reachable(&f.car, f.support.height, &v.car, v.support.height)
                    }
                };
                if reachable {
                    select(self, candidate)?;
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
