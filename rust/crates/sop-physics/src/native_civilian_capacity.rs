// Shared local civilian storage contract; no runtime, assets or host ownership.
// Included by simulation, presentation and contact owners, including standalone fixtures.
pub const BASE_PEOPLE: usize = 8;
pub const TRAM_PEOPLE: usize = 8;
pub const FIRE_DRIVER_PEOPLE: usize = 32;
pub const MAX_CIVILIANS: usize = BASE_PEOPLE + TRAM_PEOPLE + FIRE_DRIVER_PEOPLE;
