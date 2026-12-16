//! The native host borrows immutable providers for this whole admission.
//! Keep their exact order and skip already-selected owners as a group.
//! Arbitrary providers (including observers with side effects) still have
//! the original streaming API. Large populations use that same full scan.
use super::{
    CAPACITY, Car, CityActorId, CityVehicle, ContactCandidate, Intent, Plan, contact_radius,
    membership::Membership, swept_contact,
};

const ROWS: usize = 512;
const WORDS: usize = ROWS / 64;
const CELLS: usize = 16;
type Mask = [u64; WORDS];

// A point lives in one stripe on each axis. Two ordinary radii sum to at
// most 30 m, strictly less than a stripe. Periodic aliases add tests only.
// Oversized or exceptional bodies are paired with every pending owner.
struct Stripes {
    x: [Mask; CELLS],
    y: [Mask; CELLS],
    always: Mask,
}

impl Stripes {
    const EMPTY: Self = Self {
        x: [[0; WORDS]; CELLS],
        y: [[0; WORDS]; CELLS],
        always: [0; WORDS],
    };
    fn cell(car: &Car, r: f64) -> Option<[usize; 2]> {
        if !(0. ..=15.).contains(&r) || !(car.x.abs() <= 1e7 && car.y.abs() <= 1e7) {
            return None;
        }
        Some([car.x, car.y].map(|v| ((v / 32.).floor() as i32 as usize) & (CELLS - 1)))
    }
    fn insert(&mut self, i: usize, car: &Car, r: f64) {
        let word = i / 64;
        let bit = 1u64 << (i % 64);
        if let Some([x, y]) = Self::cell(car, r) {
            self.x[x][word] |= bit;
            self.y[y][word] |= bit;
        } else {
            self.always[word] |= bit;
        }
    }
    fn candidates(&self, car: &Car, r: f64) -> Mask {
        let Some([x, y]) = Self::cell(car, r) else {
            return [u64::MAX; WORDS];
        };
        std::array::from_fn(|w| {
            let near = |axis: &[Mask; CELLS], i: usize| {
                axis[(i + CELLS - 1) % CELLS][w] | axis[i][w] | axis[(i + 1) % CELLS][w]
            };
            self.always[w] | (near(&self.x, x) & near(&self.y, y))
        })
    }
}
struct Snapshot<'a, T = super::MotionIntent> {
    // The pair scan needs only owners and radii. Keep bulky controls
    // out of that scan and recover the original candidate on a hit.
    vehicles: [Option<&'a CityVehicle>; ROWS],
    intents: [Option<Intent<T>>; ROWS],
    loose: [bool; ROWS],
    pending: Mask,
    stripes: Stripes,
    first: [u16; ROWS],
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
    ) {
        membership.rebuild(plan);
        self.pending.fill(0);
        self.first.fill(0);
        for (i, c) in self.vehicles[..n].iter().flatten().enumerate() {
            let id = c.id();
            if let Some(slot) = membership.slot(plan, id) {
                if slot < ROWS && self.first[slot] == 0 {
                    self.first[slot] = (i + 1) as u16;
                }
            } else if Some(id) != owned {
                self.pending[i / 64] |= 1u64 << (i % 64);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn stripes_preserve_seams_exceptions_and_full_width_sweeps() {
    let mut grid = Stripes::EMPTY;
    let mut c = Car::new(0., 0., 0.);
    let xs = [
        -1024., -32.00001, -0.00001, 0., 31.99999, 32., 1024., 1e7, -1e7,
    ];
    for i in 0..ROWS {
        c.x = xs[i % xs.len()];
        c.y = xs[(i / 9) % xs.len()];
        grid.insert(i, &c, 15.);
    }
    for i in 0..ROWS {
        for offset in [-30., 0., 30.] {
            c.x = xs[i % xs.len()] + offset;
            c.y = xs[(i / 9) % xs.len()] - offset;
            assert_ne!(grid.candidates(&c, 15.)[i / 64] & (1u64 << (i % 64)), 0);
        }
    }
    let mut grid = Stripes::EMPTY;
    c.x = 132.;
    c.y = -162.;
    grid.insert(63, &c, 2.);
    grid.insert(127, &c, 15.01);
    c.x = f64::NAN;
    grid.insert(256, &c, 1.);
    assert_eq!(grid.candidates(&c, 2.), [u64::MAX; WORDS]);
    c.x = 0.;
    c.y = 0.;
    let mask = grid.candidates(&c, 3.);
    assert_eq!(mask[0], 0);
    assert_eq!(mask[1], 1 << 63);
    assert_eq!(mask[4], 1);
    assert_eq!(grid.candidates(&c, 16.), [u64::MAX; WORDS]);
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
            pending: [0; WORDS],
            stripes: Stripes::EMPTY,
            first: [0; ROWS],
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
            roster.stripes.insert(n, &c.vehicle.car, roster.radii[n]);
            roster.vehicles[n] = Some(c.vehicle);
            roster.intents[n] = c.intent;
            roster.loose[n] = c.loose;
            n += 1;
        }
        let primary_sweeps = primaries.map(|p| p.map(|(car, h)| (car, h, contact_radius(car))));
        let mut membership = Membership::ZERO;
        roster.refresh(self, &mut membership, owned, n);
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
                // A callback may duplicate a plan ID. Only its first slot
                // has a direct row, so preserve the original first-match fallback.
                let row = if let Some(i) = roster.first.get(pass - 1).and_then(|row| row.checked_sub(1)) {
                    usize::from(i)
                } else {
                    roster.vehicles[..n]
                        .iter()
                        .position(|c| c.is_some_and(|c| c.id() == id))
                        .ok_or("actual_finite_closure_owner")?
                };
                Some((roster.vehicles[row].unwrap(), roster.radii[row]))
            };
            let mask = finite.map_or([u64::MAX; WORDS], |(v, r)| {
                roster.stripes.candidates(&v.car, r)
            });
            for (word, &near) in mask[..n.div_ceil(64)].iter().enumerate() {
                let mut remaining = near;
                // Re-read pending after every callback, including those
                // which removed a later owner. Never revisit an earlier row.
                while remaining & roster.pending[word] != 0 {
                    let bit = (remaining & roster.pending[word]).trailing_zeros();
                    remaining &= (u64::MAX - 1) << bit;
                    let i = word * 64 + bit as usize;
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
                        roster.refresh(self, &mut membership, owned, n);
                        planned = self.len();
                    }
                }
            }
        }
        Ok(())
    }
}
