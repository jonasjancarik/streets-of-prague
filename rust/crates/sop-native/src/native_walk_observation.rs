//! Ground calls made by the two explicit walking queries in a silent replay.
//! Keep the ordered prefix, including unsuccessful probes. This records the
//! actual search and never repeats a search or changes live guidance.
use sop_core::{network::NetworkError, play::Ground};
use std::cell::RefCell;

const LIMIT: usize = 1024;

#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Probe {
    Level(f64, f64, i32, f64),
    Terrain(f64, f64, f64),
    Cell(f64, f64, i32, f64, u8, bool),
    Fence(f64, f64, f64, Option<f64>, Option<bool>),
    Unready(f64, f64),
    Unloaded(f64, f64, bool),
}

#[derive(Default, serde::Serialize)]
struct Record {
    probes: Vec<Probe>,
    omitted: usize,
}

pub(super) struct Observation<'a, G> {
    world: &'a G,
    record: RefCell<Record>,
}

impl<'a, G> Observation<'a, G> {
    pub fn new(world: &'a G) -> Self {
        Self { world, record: RefCell::default() }
    }

    fn push(&self, probe: Probe) {
        let mut r = self.record.borrow_mut();
        if r.probes.len() < LIMIT {
            r.probes.push(probe);
        } else {
            r.omitted += 1;
        }
    }

    pub fn finish(self) -> serde_json::Value {
        serde_json::json!(self.record.into_inner())
    }
}

impl<G: Ground> Ground for Observation<'_, G> {
    fn height(&self, x: f64, y: f64) -> f64 { self.world.height(x, y) }
    fn solid(&self, x: f64, y: f64) -> bool { self.world.solid(x, y) }
    fn ready(&self, x: f64, y: f64) -> bool {
        let ready = self.world.ready(x, y);
        if !ready { self.push(Probe::Unready(x, y)); }
        ready
    }
    fn unloaded_tile(&self, x: f64, y: f64) -> bool {
        let unloaded = self.world.unloaded_tile(x, y);
        self.push(Probe::Unloaded(x, y, unloaded));
        unloaded
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        let z = self.world.terrain_height(x, y);
        self.push(Probe::Terrain(x, y, z));
        z
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        let z = self.world.level_height(x, y, level);
        self.push(Probe::Level(x, y, level, z));
        z
    }
    fn walker_cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        let cell = self.world.walker_cell_at(x, y, level, z);
        let blocked_doorstep = cell != 0 && self.world.doorstep_at(x, y);
        self.push(Probe::Cell(x, y, level, z, cell, blocked_doorstep));
        cell
    }
    fn walker_fence(&self, x: f64, y: f64, up: f64, z: Option<f64>) -> Result<bool, NetworkError> {
        let result = self.world.walker_fence(x, y, up, z);
        self.push(Probe::Fence(x, y, up, z, result.as_ref().ok().copied()));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Street;
    impl Ground for Street {
        fn height(&self, _: f64, _: f64) -> f64 { 4. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn level_height(&self, _: f64, _: f64, level: i32) -> f64 { 4. + f64::from(level) }
        fn walker_cell_at(&self, _: f64, y: f64, _: i32, _: f64) -> u8 {
            if y > 0. { 255 } else { 0 }
        }
        fn doorstep_at(&self, _: f64, y: f64) -> bool { y > 0. }
        fn walker_fence(&self, _: f64, _: f64, _: f64, _: Option<f64>) -> Result<bool, NetworkError> {
            Err(NetworkError::Invalid("fence"))
        }
    }

    #[test]
    fn query_observations_preserve_cells_errors_and_overflow() {
        let world = Observation::new(&Street);
        assert_eq!(world.level_height(0., 0., 1), 5.);
        assert_eq!(world.walker_cell_at(0., 0., 1, 5.), 0);
        assert_eq!(world.walker_cell_at(0., 0.25, 1, 5.), 255);
        assert!(world.walker_fence(0., 0., 0., Some(5.)).is_err());
        for _ in 0..LIMIT { assert_eq!(world.terrain_height(0., 0.), 4.); }
        let trace = world.finish();
        assert_eq!(trace["probes"][2]["cell"][5], true);
        assert!(trace["probes"][3]["fence"][4].is_null());
        assert_eq!(trace["omitted"], 4);
    }
}
