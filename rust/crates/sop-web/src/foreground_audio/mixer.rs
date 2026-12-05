//! The native audio thread's bounded command slots, compiled unchanged: the
//! shared Source WeatherSound (`audio/weather.rs`) pushes its snapshots here
//! and its retained DSP pops them while the browser synth renders a block.
//! The device-bound mixer graph itself is not compiled in the browser.
#[path = "../../../sop-native/src/audio/mixer/queue.rs"]
mod queue;
pub(crate) use queue::Queue;
