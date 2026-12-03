//! The actual responder fixed-step bridge, independent of graphical readiness.
//! Capacity arguments are supplied only by the agreed local envelope; declaring
//! these layouts does not admit cars/people or grow the live Scene roster.
use sop_core::{city_identity::CityActorId, driving::Controls};
#[allow(
    clippy::duplicate_mod,
    dead_code,
    reason = "Exact sealed witness type is also owned by actual crowd/police modules"
)]
#[path = "native_crowd/rigid_contacts.rs"]
mod witness;
pub(crate) struct Phase<const CARS: usize, const PEOPLE: usize> {
    /// Real Source intent order/full IDs for the next Scene step.
    pub controls: [Option<(CityActorId, Controls)>; CARS],
    /// One actual Scene owner/sequence and same-identity mover set.
    pub movers: Option<(u64, u64, [Option<CityActorId>; CARS])>,
    /// Retirements/once-only delivery borrow this owner, never copy a table.
    pub people: witness::Frame<PEOPLE>,
}
impl<const CARS: usize, const PEOPLE: usize> Default for Phase<CARS, PEOPLE> {
    fn default() -> Self {
        Self {
            controls: [None; CARS],
            movers: None,
            people: Default::default(),
        }
    }
}
