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
//! Origins are bounded by the 1,024-slot generation-checked City identity
//! index, a step by 2,048 events; beyond either, or a doubled slot, the whole
//! step is refused, never truncated. Per-event toot admission is independent.
//!
//! Pure: no clock, RNG, context or assets; the only heap is `Index` (paid by
//! the host, allocated once). A host without its device yet may consume
//! without an index: the caps still apply and every honk is NoDevice.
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

/// Origins one step may name (the City's primary identity capacity).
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

/// The 1,024-slot origin index, rebuilt in place each step (no allocation
/// after `new`).
pub struct Index(Vec<Option<Origin>>);
impl Default for Index {
    fn default() -> Self {
        Self::new()
    }
}
impl Index {
    pub fn new() -> Self {
        Self(vec![None; SOURCES])
    }
    /// What `new` allocates, for hosts that prepay before construction.
    #[allow(
        dead_code,
        reason = "The browser prepays it; native allocates its index once at State::new"
    )]
    pub fn bytes_bound() -> usize {
        SOURCES * std::mem::size_of::<Option<Origin>>()
    }
    pub fn bytes(&self) -> usize {
        self.0.capacity() * std::mem::size_of::<Option<Origin>>()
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
            index.0.fill(None);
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
                for origin in four.chain(two) {
                    let Some(slot) = index.0.get_mut(origin.id.slot() as usize) else {
                        refused = true;
                        break;
                    };
                    if slot.is_some() {
                        refused = true;
                        break;
                    }
                    *slot = Some(origin);
                }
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
            let origin = index
                .0
                .get(actor.slot() as usize)
                .copied()
                .flatten()
                .filter(|o| o.id == *actor);
            let Some(origin) = origin else {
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
