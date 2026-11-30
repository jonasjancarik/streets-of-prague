# Native traffic audio

`native_traffic_audio::State` supplies the already-qualified Passing backend
from actual `Traffic.agents`, preserving their order, current car velocity,
eight ordinary body profiles and city ID generation. Detached loose cars do
not belong to source `SoundState.traffic`. The host supplies actual actor XY,
occupied-car identity/velocity, cached street camera right (None overhead), and
aloft. Missing snapshots remain unavailable; a genuine empty snapshot releases
the passing slots. Bus retarget and passing commands have separate visible
receipts; neither is retried secretly. This adds no clock, RNG, context, assets,
or update cadence. `Game.paused` is not a second audio clock gate.

`Sound::toot` implements source `audio.ts`'s ordinary car horn: two sawtooth
oscillators415/523Hz with independent `.97+random*.06` pitches; LP2600Hz/Q.7;
gain `.16*25/(25+d)`, attack tau.012, release tau.04 at .32/.9seconds, oscillator
stop .4seconds later; actual `sourcePan` with45m overhead width and street right.
The shared Horns bus supplies volume, master and compressor. It adds to the
foreground horn and sirens. Source running/on and strict `d>120` guard apply;
playing is independent. Heavy/moto/bike return UnsupportedKind in this slice.

Each context retains16 tails and a64-slot numeric queue. Both are reserved
before the fresh context-clock read and two pitch RNG draws. Full is an
observable native resource refusal, never a source suppression or dropped
success. Invalid injected providers publish inert packets and release the
tail; a panicking provider also publishes inert before resuming unwind.
There are no callback allocations, ownership transfers, trig calls or locks.
The Fourier/filter kernels are shared with the existing source backend.
Tables are prepared once: seven4096float waves,601 seven-float weights,
40001 attack and19001 release doubles. Complete retained requested storage
(tables, queues, controls,16voices, two Arc headers) is below640KiB/context;
allocator overhead and context construction scratch are separate. No recordings
or decoder scratch are needed. Per frame work is bounded by16 tails; command
polls process at most64 packets at128frame boundaries.

Hold freezes pending voices/filter time. Master mute advances existing tails
and rejects new toots. Ordinary scene epochs preserve context-owned tails.
Late commands clamp oscillator start to the actual callback without simulating
missed oscillator history; envelope/stop times retain the requested context
timeline. Physical slot retirement includes1024 extra zero-input filter frames
after oscillator stop; this is distinct from source oscillator scheduling.
Control/source recipe and actual shared-Voice loudness/ownership/lifecycle
tests qualify this runnable slice; exact PCM remains diagnostic.

`scripts/rust-reference-toot.mjs` extracts the actual `Sound.toot` recipe through
the shared source graph helper using recording nodes, with no browser or sound
device. Six cases check source guard order, clock reads, pitch RNG order,
range equality, pan and gain automation. Native tests check audible output,
Horns gain, hold/mute/epoch, late callback, queue/tail saturation, provider
unwind and zero allocation/PCM-owner destruction on update/render/retirement.

`NativeTraffic::honk_origins()` preserves owned ID/XY/class immediately before
the actual controller update, through later movement and retirement. After each
successful `Receipt.updated`, the host calls `State::consume_honks` with those
origins and ordered events, actual `PassingListener`, and an `EventStamp` made
from scene epoch and `NativeTraffic::step_sequence()`. The stamp is native
transport deduplication, separate from source Sound behavior. No-device, held,
full and invalid events are consumed once, never played later. The child retains
a1024-slot generation-checked origin index, accepts at most2048 events per step,
and reports refusals/missing origins/unsupported classes separately. Per-event
toot admission is independent; no batch atomicity is claimed. Existing tails
survive epoch changes. Rendering a post-step pose is not an event origin.
Actual native scene/device observation
is integration-owned; no complete city population, globally identical RNG,
collision-transfer, or full audio parity is claimed here.
