// Current City-car union plus explicitly local people/service/rail owners.
// Logical pedestrian slot growth never changes this car-count reservation.
// Owned city bodies are removed from peers; Original has no city lease.
/// Current shared City lease union, independent of later pedestrian slot space.
pub const CITY_CAR_BODIES: usize = 1024;
pub const ROAD_PEERS: usize = CITY_CAR_BODIES;
pub const POLICE_CARS: usize = 16;
// Eight ordinary/mission/ejection places, plus eight lifetime-tagged actual
// tram driver/alighter and32Fire-driver places. Local storage, never global density.
#[allow(dead_code, reason = "Each owner consumes its subset of the same pure capacity constants")]
mod civilian_capacity { include!("native_civilian_capacity.rs"); }
pub const CROWD_PEOPLE: usize = civilian_capacity::MAX_CIVILIANS;
pub const CROWD_QUERIES: usize = civilian_capacity::CONTACT_QUERIES;
/// Only idle city slots are available to dense contact queries. The usual
/// civilian guarantee, services, rail, air and Walker stay reserved.
pub const fn crowd_query_limit(occupied: usize) -> usize {
    let places = CROWD_PEOPLE + CITY_CAR_BODIES.saturating_sub(occupied);
    if places < CROWD_QUERIES { places } else { CROWD_QUERIES }
}
pub const OFFICERS: usize = 8;
pub const INSPECTORS: usize = 1;
// Joint reserved local responder envelope; actual medical/fire consumers own
// admission. Detached far logical crews remain Source-owned, not a global cap.
pub const MEDICAL_CARS:usize=4;
pub const FIRE_CARS:usize=4;
pub const MEDICAL_PEOPLE:usize=16;
pub const FIRE_PEOPLE:usize=24;
pub const CARS: usize = CITY_CAR_BODIES;
pub const PEOPLE: usize = CROWD_PEOPLE + OFFICERS + INSPECTORS+MEDICAL_PEOPLE+FIRE_PEOPLE;
pub const ACTORS: usize = CARS + PEOPLE + 1; // Walker
/// Three authentic car bodies and the hotel's separate pitched underframe.
/// Kinematic-only slots do not enlarge road admission or controller tables.
pub const FUNICULAR_PARTS: usize = 4;
///37 real routes can hold442 simultaneous scheduled vehicles. Reserve their
/// actual three logical bodies; runtime selects only the required whole union.
pub const TRAM_PARTS:usize=sop_core::trams::MAX_TRAMS*3;
/// Local query bodies, independent of the growable logical Source aircraft
/// list. The complete air/car product shares the existing sparse pair bank.
pub const PLAYER_AIR_QUERIES:usize=1024;
pub const PROXY_ACTORS: usize = ACTORS + FUNICULAR_PARTS+TRAM_PARTS+PLAYER_AIR_QUERIES;
/// Only actual car/car receipts enter NativeMotion. People, Walker and rail
/// keep their separate consumers; Original and owned are additional real cars.
pub const HOST_CAR_BODIES: usize = CARS + 2;
/// Sparse actual car-pair receipt budget; pre-solve admission proves coverage.
pub const HOST_CAR_PAIRS: usize = 1653;
/// The same current1024 city-car union + Original + owned can be dynamic. People/Walker/rail
/// remain kinematic, so they cannot generate kinematic/kinematic solver hits.
pub const SOLVED_DYNAMIC_BODIES: usize = CARS + 2;
pub const SOLVED_KINEMATIC_BODIES: usize = PEOPLE + 1 + FUNICULAR_PARTS+TRAM_PARTS;
/// Sparse actual solved-pair budget, independent of the Source population.
pub const SOLVER_PAIRS: usize = 32768;
/// Each retained and transactional host table is fully charged. NativeMotion
/// asserts this ceiling against its actual production Option<CarContact>.
pub const HOST_CONTACT_RECORD_BYTES: usize = 128;
pub const FOOTPRINTS: usize = 32 + 5 + PROXY_ACTORS;
// Actual production service Phase<4,16>600B +Phase<4,24>712B. This reservation
// remains explicit until their owners are integrated, alongside a conservative
//32KiB double charge for their otherwise Graph-owned wrappers.
// Shared actual spawn cursor and the measured private parked-readback stamp.
// The corresponding Native typed assertions remain the authority for these sums.
// Fire precredit also holds up to one render union of already-playable
// tiles. Include the inline signed pairs and length in the R2 invoice.
pub const SERVICE_WRAPPER_BYTES: usize =
    37_776 + std::mem::size_of::<([[i32; 2]; 49], usize)>();
// Actual Refuse Main/runtime/view and two shared authenticated skin-cache owners.
pub const REFUSE_WRAPPER_BYTES:usize=44_808;
pub const SERVICE_PHASE_BYTES:usize=1312+SERVICE_WRAPPER_BYTES+REFUSE_WRAPPER_BYTES;
pub fn status() -> serde_json::Value {
    serde_json::json!({"scope":"city_car_union_sparse_contacts_full_scheduled_rail_reserved_services","sparse_contacts":true,"solver_records":SOLVER_PAIRS,"road_peers":ROAD_PEERS,"chase_peers":POLICE_CARS,"reserved_medical":[MEDICAL_CARS,MEDICAL_PEOPLE],"reserved_fire":[FIRE_CARS,FIRE_PEOPLE],"people":PEOPLE,"civilian_people":CROWD_PEOPLE,"civilian_query_limit":CROWD_QUERIES,"ordinary_civilian_places":8,"tram_circulation_places":8,"fire_driver_places":32,"actors":ACTORS,"scheduled_tram_parts":TRAM_PARTS,"player_air_query_slots":PLAYER_AIR_QUERIES,"car_bodies":HOST_CAR_BODIES,"pair_records":HOST_CAR_PAIRS,"host_record_bytes":HOST_CONTACT_RECORD_BYTES,"footprint_inputs":FOOTPRINTS,"global_city_union":"required_open"})
}

// Actual production Source police phase records, also covered by its existing
// Graph reservation. Charge them conservatively in the R2 owner invoice too.
pub type PoliceMoverStamp =
    Option<(u64, u64, [Option<sop_core::city_identity::CityActorId>; POLICE_CARS])>;
pub type PoliceControls = Option<sop_core::driving::Controls>;
pub const fn police_phase_bytes() -> usize {
    std::mem::size_of::<PoliceMoverStamp>() + POLICE_CARS * std::mem::size_of::<PoliceControls>()
}
