//! Full application registration; standalone navigation fixtures use navigation.rs.
include!("navigation.rs");

// This ignored actual-owner case needs the real application service/view modules.
// Keep its original child scope and filter without importing those owners into
// every standalone minimap, route, satnav and mission fixture.
#[cfg(test)]
#[path = "native_fire_budget_tests.rs"]
mod fire_budget_tests;
