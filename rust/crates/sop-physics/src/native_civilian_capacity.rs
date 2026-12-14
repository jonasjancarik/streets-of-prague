// Shared local civilian storage contract; no runtime, assets or host ownership.
// Included by simulation, presentation and contact owners, including standalone fixtures.
// A contact query only needs an ID and a pose witness. It need not own
// one of the local AI, driver or rendering slots. Two 512-entry witness
// frames fit the existing native record budget, including construction.
pub const CONTACT_QUERIES: usize = 512;
pub const BASE_PEOPLE: usize = 8;
pub const TRAM_PEOPLE: usize = 8;
pub const FIRE_DRIVER_PEOPLE: usize = 32;
pub const MAX_CIVILIANS: usize = BASE_PEOPLE + TRAM_PEOPLE + FIRE_DRIVER_PEOPLE;
