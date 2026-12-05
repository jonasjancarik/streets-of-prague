// Fixed CPU-owner records shared only for exact R2 reservation accounting.
// No allocator, actor constructor, scene step or admission lives here.
use sop_core::{
    city_identity::{ActorCapacity, CityActorId},
    driving::cycle::RiderLook,
};
use std::sync::Weak;
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request {
    pub id: CityActorId,
    pub rider: RiderLook,
    pub region: [[f64; 2]; 2],
    pub bag: bool,
}
pub(crate) struct Token {
    pub(super) owner: Weak<()>,
    pub(super) stamp: (u64, u64),
}
pub(crate) struct Reservation {
    pub(super) stamp: (u64, u64),
    pub(super) capacity: ActorCapacity,
}
impl Reservation {
    pub(crate) fn remaining(&self) -> usize {
        self.capacity.remaining()
    }
}
#[allow(
    dead_code,
    reason = "Also included beside NativeCrowd; Scene accounts the identical fixed layouts independently"
)]
pub(crate) fn retained_capacity_bytes() -> usize {
    std::mem::size_of::<Option<Reservation>>()
        + std::mem::size_of::<Option<(Token, (u64, u64))>>()
        + std::mem::size_of::<bool>()
        + std::mem::size_of::<usize>()
        + std::mem::size_of::<Option<sop_core::network::NetworkError>>()
        + 1024 * std::mem::size_of::<Option<Request>>()
        + 8 * (std::mem::size_of::<Option<sop_core::crowd::Look>>()
            + std::mem::size_of::<Option<(u64, u64)>>())
}
