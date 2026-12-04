//! One Main-owned continuation of an already-consumed Game/Scene prefix.
//! Each Source consumer retains its own opaque choice/contact cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    PlayerAir,
    PoliceAir,
    Brigade,
    Medical,
    Refuse,
    Cannon,
    TramDoors,
    Contacts,
    Fires,
    Population,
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
        + std::mem::size_of::<Option<sop_core::network::GraphMemory>>()
        + crate::native_motion::NativeMotion::continuation_bytes()
        + crate::native_motion_bridge::NativeMotionBridge::continuation_bytes()
}
