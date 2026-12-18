//! One Main-owned continuation of an already-consumed Game/Scene prefix.
//! Each Source consumer retains its own opaque choice/contact cursor.
/// A Source arrest/recovery prefix already consumed for this fixed step.
/// Streaming retains the same controls and authenticated CPU/body demand.
#[cfg(feature="rapier-physics")]
#[derive(Clone,Copy)]
pub(crate) struct Prefix{
    pub epoch:u32,
    pub dt:f64,
    pub controls:sop_core::driving::Controls,
    pub support:Option<crate::native_physics::driver::AdmissionSupport>,
    pub person_floor: Option<(sop_core::city_identity::CityActorId, [f64; 2])>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    DriverImpact,
    PlayerAir,
    Police,
    Brigade,
    Medical,
    Refuse,
    Cannon,
    TramDoors,
    Tours,
    Contacts,
    Fires,
    Population,
}
impl Phase {
    /// Population is strictly after completed Fires and physical acknowledgement.
    /// Its retained retry owns only the still-pending life/scatter/refill tail.
    pub(crate) fn runs_fires(self)->bool{self!=Self::Population}
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct CityContinuation {
    pub epoch: u32,
    pub dt: f64,
    pub phase: Phase,
}
#[derive(Clone, Copy)]
pub(crate) struct ContactFrame {
    pub epoch: u32,
    pub dt: f64,
    pub scope: (u64, u64),
    pub at: [f64; 2],
    pub camera: sop_core::Camera,
    pub centre: [f64;2],
    pub radius: f64,
    pub receipt: crate::native_traffic::Receipt,
    pub initialized: bool,
}
/// The same linear life/refill token waits behind the actual contact cursor.
/// It is never cloned, discarded on a readiness hold or reconstructed later.
/// Requested late Fires retains its actual non-Clone Motion frame beside it.
pub(crate) struct ContactPrefix {
    pub frame: ContactFrame,
    pub population: Option<crate::native_traffic::Population>,
    pub source_frame: Option<crate::native_motion::SourceFrame>,
}

pub(crate) fn contact_record_bytes() -> usize {
    std::mem::size_of::<Option<ContactPrefix>>()
        // The real pre-solve owner/pose support proof and held controls share
        // this retained GraphMemory before admission; no unmetered side bank.
        + {#[cfg(feature="rapier-physics")]{std::mem::size_of::<Option<Prefix>>()}#[cfg(not(feature="rapier-physics"))]{0}}
        + std::mem::size_of::<Option<sop_core::network::GraphMemory>>()
        + crate::native_motion::NativeMotion::continuation_bytes()
        + crate::native_motion_bridge::NativeMotionBridge::continuation_bytes()
}
