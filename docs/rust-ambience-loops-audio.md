# Retained source ambience context

The qualified [recording bank and pure targets](rust-ambience-audio.md) now have
retained stereo playback through the real shared City mixer. No native main or
world producer is wired. Missing actual busy, road, season, aloft, weather or
shelter readiness still means no submitted frame; no default city is invented.

`prepare_ambience(Arc<AmbienceBank>)` validates the complete current profile and
prepares a shared LP coefficient table on the owner/worker thread. It does not
attach, read audio time or consume RNG. `Sound::attach_ambience(PreparedAmbience)`
then performs one constructor per Sound context, returning Attached or explicit
AlreadyAttached/Incompatible/Random/ClockReversed rejection. Repeat/incompatible
attempts reject before any clock/RNG work. Construction has no running/on guard,
matching the source Promise.all continuation while muted or held.

Source constructor time is not one cached value. Each canonical recording evaluates
`ctx.currentTime` before its random offset draw, seven alternating reads/draws in
crowd/crowd2/traffic/night/blackbird/garden/morning order. The full owner and seven
numeric starts publish atomically in an exclusive `OnceLock<Attached>`. There is
no target-queue operation during attach, so a full target queue cannot consume
attach randomness then reject attachment. Invalid injected clock/RNG publishes
nothing. Callback `get()` does not initialize, wait, clone/drop Arc owners or copy
PCM. The immutable object cannot be taken/reset/replaced during that context.
Fixture randomness is injected; whole-game global Math.random equivalence remains
the existing separate boundary.

At the actual callback activation quantum, each loop starts at the later of its
requested frame and activation frame, with its original random offset. This models
the primary source [AudioBufferSource start rule](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/audio_buffer_source_handler.cc):
a past requested when is clamped to the actual context time when start executes.
The offset is retained rather than fast-forwarded by transport delay. Source
playbackRate1/zero detune rounds the offset to a whole sample frame; rounding to
the buffer end wraps to its beginning. No unbounded callback history catchup.
Native control-transport/device latency remains a separate qualification boundary.

`Sound::ambience(SourceAmbienceFrame)` reports Queued, Held, MissingBank, Invalid
or Full. It requires an attached bank and actual running/on state, reads the
context clock once and computes the source seven gain/cutoff targets. A bounded
64-packet queue stages seven rows plus a commit; incomplete/full batches change
none of the previous targets. Later complete sequences replace staging. Already
admitted targets persist through ordinary scene epochs. Attachment and target
submission are separate operations with separate outcomes. Stats report full,
invalid, incomplete and rejected-attach counts; `ambience_ready()` reports the
one-time backend attachment, not world-input readiness.

Seven retained loops process original stereo recordings through independent stereo
LP state (initial 20000 Hz Q.7), gain0, source filter tau 1 s and gain tau 2 s. Whole-frame
PCM cursors loop at their exact edited recording lengths. City output is added to
the existing City one-shot/footfall-return bus before shared ANC, duck, master and
compressor. It does not replace those inputs. There is no new limiter, recording
substitution or gain tuning. Ordinary `begin_epoch` is an explicit ambience no-op:
the source Sound keeps phases, filters, envelopes and queued targets across actor
or save transitions. Hold freezes all context DSP time; mute advances beneath the
master while rejecting new source updates. Gameplay `playing` is not another clock.

One shared LP table adds 772040 bytes (about 754 KiB) beyond the immutable bank,
plus small fixed cursor/filter/queue state. No additional PCM bank copy occurs at
attachment or in callbacks. Existing Sound drops its `_sink` first, so the control
owner remains alive through sink shutdown; callback and control share the immutable
publication throughout their lifetimes. Final context destruction frees this data
and is separate from zero-allocation/free frame, attachment and epoch checks. CPU
weak-owner tests retain the bank until both control and callback roles are gone;
actual hardware context destruction/device interruption is not run in this lane.

`scripts/rust-reference-ambience-loops-audio.mjs` extracts the actual Ambience
constructor/update, Sound.update guard/call and shared mixer, using the original
seven AAC recordings. Ten real Chrome OfflineAudioContext graphs cover city day,
dawn birds, weather/shelter/aloft changes, late roundtrip attachment, whole-offset
rounding/wraps, deliberately old requested start times, staggered future starts,
held/muted construction and hold gaps, epochs and City ANC/volume/duck. The clock shim is a
scheduling probe, not a fake native actor producer. Traces record all seven clock,
random and start calls and each source update's single clock read. GPU is disabled,
requests blocked, and no game/server/device/playback is opened.

Full real-callback comparisons have maximum K-weighted max400 ms/50 ms-hop
loudness difference .000358 LU, normalized waveform error .000305 and sample error
.0000278. Existing .3 LU / .995 correlation / .03 normalized and sample-error gates
are unchanged. Sparse source samples always run; full PCM uses
`SOP_AMBIENCE_LOOPS_PROBE_DIR` and `scripts/rust-ambience-loops-audio-levels.mjs`.
All 45 audio CPU tests, all-target native Clippy with warnings denied, rustfmt and
whitespace checks pass. Tests include allocation/free audits through actual callback
playback/attachment/hold/mute/epochs, partial commits, full queues, reject-before-RNG,
all-or-none publication and final owner release outside the frame audit.

Actual live input extraction, native admission, heard-versus-visible moving scenes,
device interruption/destruction and performance remain integration/release gates.
Physical remains the only gameplay handling mode.
