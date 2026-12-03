//! Local playable envelope, not the global shared1024 city-lease pool.
//! Owned city bodies are removed from peers; Original has no city lease.
pub const ROAD_PEERS: usize = 32;
pub const POLICE_CARS: usize = 16;
pub const CROWD_PEOPLE: usize = 8;
pub const OFFICERS: usize = 8;
pub const INSPECTORS: usize = 1;
pub const CARS: usize = ROAD_PEERS + POLICE_CARS;
pub const PEOPLE: usize = CROWD_PEOPLE + OFFICERS + INSPECTORS;
pub const ACTORS: usize = CARS + PEOPLE + 1; // Walker
/// Three authentic car bodies and the hotel's separate pitched underframe.
/// Kinematic-only slots do not enlarge road admission or controller tables.
pub const FUNICULAR_PARTS: usize = 4;
pub const PROXY_ACTORS: usize = ACTORS + FUNICULAR_PARTS;
/// Only actual car/car receipts enter NativeMotion. People, Walker and rail
/// keep their separate consumers; Original and owned are additional real cars.
pub const HOST_CAR_BODIES: usize = CARS + 2;
pub const HOST_CAR_PAIRS: usize = HOST_CAR_BODIES * (HOST_CAR_BODIES - 1) / 2;
/// At most48 city cars + Original + owned can be dynamic. People/Walker/rail
/// remain kinematic, so they cannot generate kinematic/kinematic solver hits.
pub const SOLVED_DYNAMIC_BODIES: usize = CARS + 2;
pub const SOLVED_KINEMATIC_BODIES: usize = PEOPLE + 1 + FUNICULAR_PARTS;
pub const SOLVER_PAIRS: usize = SOLVED_DYNAMIC_BODIES * (SOLVED_DYNAMIC_BODIES - 1) / 2
    + SOLVED_DYNAMIC_BODIES * SOLVED_KINEMATIC_BODIES;
/// Each retained and transactional host table is fully charged. NativeMotion
/// asserts this ceiling against its actual production Option<CarContact>.
pub const HOST_CONTACT_RECORD_BYTES: usize = 128;
pub const FOOTPRINTS: usize = 32 + 5 + ACTORS + FUNICULAR_PARTS;
pub fn status() -> serde_json::Value {
    serde_json::json!({"scope":"local_road_police_inspector","road_peers":ROAD_PEERS,"chase_peers":POLICE_CARS,"people":PEOPLE,"actors":ACTORS,"car_bodies":HOST_CAR_BODIES,"pair_records":HOST_CAR_PAIRS,"host_record_bytes":HOST_CONTACT_RECORD_BYTES,"footprint_inputs":FOOTPRINTS,"global_city_union":"required_open"})
}

// Actual production Source police phase records, also covered by its existing
// Graph reservation. Charge them conservatively in the R2 owner invoice too.
pub type PoliceMoverStamp =
    Option<(u64, u64, [Option<sop_core::city_identity::CityActorId>; POLICE_CARS])>;
pub type PoliceControls = Option<sop_core::driving::Controls>;
pub const fn police_phase_bytes() -> usize {
    std::mem::size_of::<PoliceMoverStamp>() + POLICE_CARS * std::mem::size_of::<PoliceControls>()
}
