//! Fixed actor contract shared by the same-Scene solver and native effect owner.
pub const ACTORS: usize = 41;
pub const DYNAMIC_BODIES: usize = ACTORS + 2;
pub const PAIRS: usize = DYNAMIC_BODIES * (DYNAMIC_BODIES - 1) / 2;
