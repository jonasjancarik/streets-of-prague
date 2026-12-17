//! Source Radio DSP at an explicit decoded-PCM boundary. No station transport.
#![allow(
    dead_code,
    reason = "Private CPU qualification checkpoint; no facade/live producer"
)]
#[path = "radio/dsp.rs"]
mod dsp;
#[path = "radio/facade.rs"]
pub(super) mod facade;
pub(super) use facade::Callback;
pub(super) use transport::Link;
#[cfg(test)]
#[path = "radio/facade_tests.rs"]
mod facade_tests;
#[path = "radio/http.rs"]
mod http;
#[path = "radio/live.rs"]
pub(super) mod live;
#[path = "radio/live_workers.rs"]
mod live_workers;
#[path = "radio/media.rs"]
mod media;
#[path = "radio/mp3.rs"]
mod mp3;
#[cfg(test)]
#[path = "radio/tests.rs"]
mod tests;
#[path = "radio/transport.rs"]
mod transport;
#[cfg(windows)]
#[path = "radio/windows_dns.rs"]
pub(super) mod host_dns;
#[cfg(any(not(windows), test))]
#[path = "radio/unix_dns.rs"]
pub(super) mod unix_dns;
#[cfg(not(windows))]
pub(super) use unix_dns as host_dns;
use sop_app::sound::radio as source;
const RATE: f64 = 44100.;
const STATIC_SLOTS: usize = 8;
const AUTOMATION: usize = 96;
const MAX_OPS: usize = 48;
const MAX_PCM_MAGNITUDE: f32 = 16.;
const WIDTH: usize = 8;
type Packet = [u64; WIDTH];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MediaKey {
    context: usize,
    generation: u64,
    index: usize,
}
impl From<source::StreamToken> for MediaKey {
    fn from(s: source::StreamToken) -> Self {
        Self {
            context: s.context(),
            generation: s.generation(),
            index: s.index(),
        }
    }
}
impl MediaKey {
    pub fn context(self) -> usize {
        self.context
    }
    pub fn generation(self) -> u64 {
        self.generation
    }
    pub fn index(self) -> usize {
        self.index
    }
}
#[derive(Clone, Copy)]
struct Plan {
    count: usize,
    ops: [Packet; MAX_OPS],
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            count: 0,
            ops: [[0; WIDTH]; MAX_OPS],
        }
    }
}
/// PCM is not a Playing event. Missing/invalid data never consumes a decoder
/// block or freezes the retained context; the provider must not allocate.
/// This checkpoint admits 44.1 kHz mono/stereo finite samples of magnitude <=16;
/// it rejects other profiles rather than clipping or silently resampling them.
#[derive(Clone, Copy, Debug)]
pub enum DecodedFrame {
    Pcm {
        stream: MediaKey,
        sample_rate: u32,
        channels: u8,
        samples: [f32; 2],
    },
    Unavailable {
        stream: MediaKey,
        sample_rate: u32,
        channels: u8,
    },
}
pub trait DecodedMedia {
    /// Connection/observation handoff only, including while context time is held.
    /// No PCM consumption, allocation, blocking or DSP-time advancement.
    fn poll(&mut self) {}
    fn peek(&mut self, stream: MediaKey) -> DecodedFrame;
    fn consume(&mut self, stream: MediaKey);
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputStatus {
    pub unavailable: u8,
    pub invalid: u8,
}
