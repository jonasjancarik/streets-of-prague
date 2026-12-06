//! Source RotorVoice backend only. Complete actual actor snapshots are caller-owned.
#[path="rotor/controller.rs"]
mod controller;
#[path="rotor/dsp.rs"]
pub(super) mod dsp;
#[path="rotor/transport.rs"]
mod transport;
pub use controller::{Error, Frame, Input, Listener};
pub use transport::{Control, Stats, Submit};
const RATE: f64 = 44_100.;
const VOICES: usize = 2;
const OPS: usize = 4;
#[derive(Clone, Copy, Debug, Default)]
struct Op {
    slot: usize,
    at: u64,
    release: bool,
    fresh: bool,
    // mod Hz, thud Hz, whine Hz, whine gain, output, pan, own, others.
    values: [f64; 8],
}
#[derive(Clone, Copy, Default)]
struct Plan {
    ops: [Op; OPS],
    count: usize,
    heard: u8,
}
#[cfg(test)]
#[path="rotor/tests.rs"]
mod tests;
