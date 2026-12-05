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

`Sound::toot` implements source `audio.ts`'s traffic horns: two sawtooth
oscillators415/523Hz (car),262/330Hz (heavy),620/780Hz (motorcycle), with
independent `.97+random*.06` pitches; LP2600Hz/Q.7;
gain `.16*25/(25+d)`, attack tau.012, release tau.04 at .32/.9seconds, oscillator
stop .4seconds later; actual `sourcePan` with45m overhead width and street right.
The shared Horns bus supplies volume, master and compressor. It adds to the
foreground horn and sirens. Source running/on and strict `d>120` guard apply;
playing is independent. Bicycles use the source2350/3130Hz sine bell with
an exponential4ms attack and900ms decay, holding its final level until the
one-second stop. Their attenuation is `25/(25+d)`, without the horn filter or
pitch RNG draws. Long is ignored for the bell, as in the source.

Each context retains16 tails and a64-slot numeric queue. Both are reserved
before the fresh context-clock read and, for horns, two pitch RNG draws. Full is an
observable native resource refusal, never a source suppression or dropped
success. Invalid injected providers publish inert packets and release the
tail; a panicking provider also publishes inert before resuming unwind.
There are no callback allocations, ownership transfers, trig calls or locks.
The Fourier/filter kernels are shared with the existing source backend.
Tables are prepared once: two banks of seven4096float waves with601/2281
seven-float weights,44100 bell samples,40001 attack and19001 release doubles.
Complete retained requested storage
(tables, queues, controls,16voices, two Arc headers) is below1MiB/context;
allocator overhead and context construction scratch are separate. No recordings
or decoder scratch are needed. Per frame work is bounded by16 tails; command
polls process at most64 packets at128frame boundaries.

Hold freezes pending voices/filter time. Master mute advances existing tails
and rejects new toots. Ordinary scene epochs preserve context-owned tails.
Late commands clamp oscillator start to the actual callback without simulating
missed oscillator history; envelope/stop times retain the requested context
timeline. Physical slot retirement includes1024 extra zero-input filter frames
after horn oscillator stop; bells retire at their one-second stop. This is
distinct from source oscillator scheduling.
Control/source recipe and actual shared-Voice loudness/ownership/lifecycle
tests qualify this runnable slice; exact PCM remains diagnostic.

`scripts/rust-reference-toot.mjs` extracts the actual `Sound.toot` recipe through
the shared source graph helper using recording nodes, with no browser or sound
device. Six cases check source guard order, clock reads, pitch RNG order,
range equality, pan and gain automation. Native tests check audible output,
Horns gain, hold/mute/epoch, late callback, queue/tail saturation, provider
unwind and zero allocation/PCM-owner destruction on update/render/retirement.
`scripts/rust-reference-cycle-toot.mjs` adds five focused actual-source family
recipes without replacing the frozen car fixtures. Actual shared-Voice tests
check each added family, spatial output, held time, smoothed mute and retirement.

`NativeTraffic::honk_origins()` preserves owned ID/XY/class immediately before
the actual controller update, through later movement and retirement. After each
successful `Receipt.updated`, the host calls `State::consume_honks` with those
origins and ordered events, actual `PassingListener`, and an `EventStamp` made
from scene epoch and `NativeTraffic::step_sequence()`. The stamp is native
transport deduplication, separate from source Sound behavior. No-device, held,
full and invalid events are consumed once, never played later. The child retains
a 1,024-row origin index keyed by full `CityActorId` (slot and generation), not
by raw slot: Primary and Parked pools share one issuer, and a natural parked
departure adopted into Traffic keeps its Parked-pool id, whose slot is past
1,024. Rows are sorted in place by (slot, generation) each step and found by
slot, then accepted only on whole-id equality, so a stale generation is a
missing origin; two rows sharing a slot refuse the step. Packed `encoded()`
bits are never compared, and the id carries no issuer: the origins and events
come from one `NativeTraffic` step, whose leases its City issuer owns. Row order
never reaches the callback; toots follow event order. It accepts at most 2,048
events per step and reports refusals/missing origins/unsupported classes separately. Per-event
toot admission is independent; no batch atomicity is claimed. Existing tails
survive epoch changes. Rendering a post-step pose is not an event origin.
This transport policy (kinds, origin index, caps, stamp dedupe and receipts)
lives in `audio/honk.rs`. `State::consume_vehicle_honks` calls it with
`Sound::toot` as a narrow callback. The browser compiles the same file through
`#[path]`, so neither host keeps its own copy. Native behaviour and receipts
are unchanged. The Web Audio lowpass that toot, horn, boom, gun and
reflections share now lives in `audio/oneshot/filter.rs`, moved verbatim and
re-exported from `oneshot.rs`. `toot::Control::retained_bytes_bound()` is the
static heap invoice. It covers both Arc blocks as std's ArcInner, both saw
banks (`WaveBank::heap_bytes_bound`) and the bell, attack and release tables,
and a native test checks it against the actual `retained_bytes()`.
Actual native scene/device observation
is integration-owned; no complete city population, globally identical RNG,
collision-transfer, or full audio parity is claimed here.

## Native body contacts

`native_contact_audio::State::consume_contacts` receives the actual ordered
`NativeMotion::events()` after a successful body-contact pass, after traffic
toots and before pose extraction. It consumes only the actual `crash` flag,
maps Foreground to the supplied real foreground lifetime and City to the full
encoded city ID, and sends the recorded contact point, closing hit speed and
heavier-body mass to existing `Sound::crash`. These admitted pairs are cars;
there is no wall/tram/person inference or aggregate `Game.last_impact` producer.
The actual per-step PassingListener supplies occupied identity and cached right.
Per-pair moving-listener capture remains a separate precision boundary.

The shared source crash controller retains its own cooldown, source voice cap,
recording readiness/procedural fallback, duck, buses and clock. Receipts distinguish
queued/recorded/procedural, source suppression, rejection, missing context and
invalid input. Each native step is consumed once, including missing/muted/full
outcomes, without replay or motion retry. The4096-event limit is an explicit
native resource refusal, separate from source suppression. There is no added
queue, asset load, clock, RNG or event allocation in this child. CPU tests use
the actual native mover, real Traffic-owned CityVehicle/lease and source contact
solver, then the actual shared Sound/Voice callback. They verify mapping,
audibility, low-closing source silence, hold/no-device/cooldown and zero heap work.
