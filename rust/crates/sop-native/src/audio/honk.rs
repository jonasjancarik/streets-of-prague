//! Native traffic honk transport, moved unchanged out of
//! `native_traffic_audio::State::consume_vehicle_honks` and shared by native
//! and the browser (`sop-web` `foreground_audio::horns`, through #[path]).
//!
//! One successful controller step: its ordered `Controller(Honk)` events are
//! mapped to the exact pre-controller origins (`NativeTraffic::honk_origins`,
//! `cycle_honk_origins`: actual id, XY and class/kind before the route moved),
//! never a later render pose, and each is offered once to Source `Sound.toot`
//! through the host's narrow `toot` callback. Kinds: buses and minibuses are
//! Heavy, the eight ordinary classes Car, Bike/Moto from the actual cycle;
//! any other class is counted unsupported (no horn invented).
//!
//! The step stamp (scene epoch, `step_sequence`) is native transport dedupe
//! only: a repeated or older stamp is a duplicate with no toot, no clock read
//! and no pitch draw. Missing device, held/muted (Inactive), out-of-range,
//! full and invalid outcomes are consumed once and never played later.
//! A step names at most 1,024 origins and 2,048 events; beyond either, or a
//! doubled identity slot, the whole step is refused, never truncated.
//! Per-event toot admission is independent.
//!
//! Identity: origins are keyed by their FULL `CityActorId` (slot and
//! generation), never by the raw slot as an array position. Primary, Crowd
//! and Parked pools share one issuer, so a natural parked departure adopted
//! into Traffic keeps its Parked-pool id, whose slot lies past the primary
//! 1,024 (`city_identity::new_with_parked_pool`). The index is the step's own
//! origin rows, sorted in place by (slot, generation); a lookup finds the one
//! row with the event's slot and accepts it only on whole-id equality, so a
//! stale generation is a missing origin. Two rows sharing a slot (a repeated
//! id, or a stale generation beside its successor) can never both be live
//! in one issuer and refuse the step, as the old slot table did. `encoded()`
//! plays no part (no packed-bit comparison). The id carries no issuer: equal
//! bits from another `CityIds` are indistinguishable here, and none is
//! authenticated here. The host passes the events and origins of ONE
//! `NativeTraffic` step, whose agents' leases its City issuer owns
//! (`CityIds::owns` at admission/adoption); that is the authentication.
//! Sorting only answers lookups: toots follow `events` order, origin order
//! is never observed, and no RNG or callback depends on row order.
//!
//! Pure: no clock, RNG, context or assets; the only heap is `Index` (paid by
//! the host, allocated once; rebuilding pushes within its capacity and sorts
//! in place, so an accepted step allocates nothing). A host without its
//! device yet may consume without an index: the caps still apply and every
//! honk is NoDevice.
use super::{
    horn::Kind,
    toot::{Input, Submit},
};
use crate::native_traffic::{CycleHonkOrigin, Event, HonkOrigin};
use sop_app::sound::{EarRight, EventStamp};
use sop_core::{
    city_identity::CityActorId, interaction::distance, traffic::TrafficEvent,
    two_wheel::Kind as Cycle, vehicle::FourWheelClass,
};

/// Origins one step may name (the default `TrafficLimits::agents`). A row
/// count, not a slot bound: adopted Parked-pool ids keep slots past it.
pub const SOURCES: usize = 1024;
/// Events one step may carry.
pub const EVENTS: usize = 2048;

#[derive(Clone, Copy)]
struct Origin {
    id: CityActorId,
    x: f64,
    y: f64,
    kind: Option<Kind>,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Receipt {
    pub observed: u64,
    pub queued: u64,
    pub inactive: u64,
    pub out_of_range: u64,
    pub unsupported: u64,
    pub missing_origin: u64,
    pub full: u64,
    pub invalid: u64,
    pub no_device: u64,
    pub refused: bool,
    pub duplicate: bool,
}
/// The listener of the step: actual position and cached ear right (None
/// overhead). Occupied identity plays no part in a toot.
#[derive(Clone, Copy, Debug)]
pub struct Ear {
    pub x: f64,
    pub y: f64,
    pub right: Option<EarRight>,
}

/// The step's origin rows (at most 1,024), keyed by full `CityActorId` and
/// sorted by (slot, generation); rebuilt in place each step (no allocation
/// after `new`: pushes stay within the 1,024-row capacity, the sort is the
/// in-place unstable one).
pub struct Index(Vec<Origin>);
impl Default for Index {
    fn default() -> Self {
        Self::new()
    }
}
impl Index {
    pub fn new() -> Self {
        Self(Vec::with_capacity(SOURCES))
    }
    /// What `new` allocates, for hosts that prepay before construction.
    #[allow(
        dead_code,
        reason = "The browser prepays it; native allocates its index once at State::new"
    )]
    pub fn bytes_bound() -> usize {
        SOURCES * std::mem::size_of::<Origin>()
    }
    pub fn bytes(&self) -> usize {
        self.0.capacity() * std::mem::size_of::<Origin>()
    }
    /// Refill from one step's origins (already within `SOURCES`). False is a
    /// refused step: a row past the paid capacity (never grown) or two rows
    /// sharing a slot (repeated id, or stale generation beside its successor).
    fn rebuild(&mut self, origins: impl Iterator<Item = Origin>) -> bool {
        self.0.clear();
        for origin in origins {
            if self.0.len() == self.0.capacity() {
                return false;
            }
            self.0.push(origin);
        }
        self.0.sort_unstable_by_key(|o| (o.id.slot(), o.id.generation()));
        self.0.windows(2).all(|p| p[0].id.slot() != p[1].id.slot())
    }
    /// The step's origin with exactly this full id (slots are unique after a
    /// successful rebuild; a stale generation finds no origin).
    fn get(&self, actor: CityActorId) -> Option<Origin> {
        self.0
            .binary_search_by_key(&actor.slot(), |o| o.id.slot())
            .ok()
            .map(|i| self.0[i])
            .filter(|o| o.id == actor)
    }
}

/// The admitted eight ordinary Source classes. Heavy/two-wheel flags are never
/// inferred from mass, Physics presence, model or paint.
pub fn ordinary(class: FourWheelClass) -> bool {
    matches!(
        class,
        FourWheelClass::Hatch
            | FourWheelClass::Sedan
            | FourWheelClass::Suv
            | FourWheelClass::Van
            | FourWheelClass::Coupe
            | FourWheelClass::Estate
            | FourWheelClass::Taxi
            | FourWheelClass::Pickup
    )
}
/// Horn family of an actual four-wheel origin; None is unsupported.
pub fn four_wheel(class: FourWheelClass) -> Option<Kind> {
    if matches!(class, FourWheelClass::Bus | FourWheelClass::Minibus) {
        Some(Kind::Heavy)
    } else {
        ordinary(class).then_some(Kind::Car)
    }
}
/// Horn family of an actual cycle origin (a bicycle rings its bell).
pub fn cycle(kind: Cycle) -> Kind {
    match kind {
        Cycle::Bike => Kind::Bike,
        Cycle::Moto => Kind::Moto,
    }
}

/// Step dedupe and receipts (no heap).
#[derive(Default)]
pub struct Honks {
    step: Option<EventStamp>,
    total: Receipt,
    last: Option<Receipt>,
    duplicate_steps: u64,
    refused_steps: u64,
}
impl Honks {
    pub fn total(&self) -> Receipt {
        self.total
    }
    pub fn last(&self) -> Option<Receipt> {
        self.last
    }
    pub fn duplicate_steps(&self) -> u64 {
        self.duplicate_steps
    }
    pub fn refused_steps(&self) -> u64 {
        self.refused_steps
    }
    /// Consume one successful controller step once. `toot` is the host's
    /// Source `Sound.toot` (its own clock and audio random stream); None is no
    /// device. `index` None is a host whose paid index does not exist yet.
    #[allow(
        clippy::too_many_arguments,
        reason = "One step's actual events, both origin lists, listener, paid index and device"
    )]
    pub fn consume<F: FnMut(Input) -> Submit>(
        &mut self,
        step: EventStamp,
        events: &[Event],
        origins: &[HonkOrigin],
        cycles: &[CycleHonkOrigin],
        ear: Ear,
        mut index: Option<&mut Index>,
        mut toot: Option<F>,
    ) -> Receipt {
        let mut receipt = Receipt::default();
        if self.step.is_some_and(|old| {
            step.epoch < old.epoch || (step.epoch == old.epoch && step.sequence <= old.sequence)
        }) {
            receipt.duplicate = true;
            self.duplicate_steps = self.duplicate_steps.saturating_add(1);
            self.last = Some(receipt);
            return receipt;
        }
        self.step = Some(step);
        let mut refused =
            origins.len().saturating_add(cycles.len()) > SOURCES || events.len() > EVENTS;
        if let Some(index) = index.as_deref_mut() {
            index.0.clear();
            if !refused {
                let four = origins.iter().map(|o| Origin {
                    id: o.id,
                    x: o.x,
                    y: o.y,
                    kind: four_wheel(o.class),
                });
                let two = cycles.iter().map(|o| Origin {
                    id: o.id,
                    x: o.x,
                    y: o.y,
                    kind: Some(cycle(o.kind)),
                });
                refused = !index.rebuild(four.chain(two));
            }
        }
        if refused {
            receipt.refused = true;
            self.refused_steps = self.refused_steps.saturating_add(1);
            self.last = Some(receipt);
            return receipt;
        }
        let listener_valid = [ear.x, ear.y].into_iter().all(f64::is_finite)
            && !ear.right.is_some_and(|r| !r.x.is_finite() || !r.z.is_finite());
        for event in events {
            let Event::Controller(TrafficEvent::Honk { actor, long }) = event else {
                continue;
            };
            receipt.observed += 1;
            let Some(index) = index.as_deref() else {
                receipt.no_device += 1;
                continue;
            };
            let Some(origin) = index.get(*actor) else {
                receipt.missing_origin += 1;
                continue;
            };
            let Some(kind) = origin.kind else {
                receipt.unsupported += 1;
                continue;
            };
            let east = origin.x - ear.x;
            let north = origin.y - ear.y;
            let distance = distance(east, north);
            if !listener_valid
                || ![origin.x, origin.y, distance]
                    .into_iter()
                    .all(f64::is_finite)
            {
                receipt.invalid += 1;
                continue;
            }
            let Some(toot) = toot.as_mut() else {
                receipt.no_device += 1;
                continue;
            };
            match toot(Input {
                distance,
                east,
                north,
                right: ear.right,
                kind,
                long: *long,
            }) {
                Submit::Queued => receipt.queued += 1,
                Submit::Inactive => receipt.inactive += 1,
                Submit::OutOfRange => receipt.out_of_range += 1,
                Submit::UnsupportedKind => receipt.unsupported += 1,
                Submit::Invalid => receipt.invalid += 1,
                Submit::Full => receipt.full += 1,
            }
        }
        macro_rules! sum {($($field:ident),*)=>{$(self.total.$field=self.total.$field.saturating_add(receipt.$field);)*}}
        sum!(
            observed,
            queued,
            inactive,
            out_of_range,
            unsupported,
            missing_origin,
            full,
            invalid,
            no_device
        );
        self.last = Some(receipt);
        receipt
    }
}
