# Source radio speaker/static DSP checkpoint

This qualifies the actual source Radio graph at an explicitly controlled decoded
PCM boundary. The new native modules are private and included only by CPU tests.
There is no Sound/Voice hook, native caller, station request, decoder, media
worker, audio device or readiness claim. Existing native radio intent and its
RadioUnavailable outcome remain unchanged. The preceding shared contract is in
[rust-radio-control-audio.md](rust-radio-control-audio.md).

## Graph and source effects

The source speaker chain is highpass 190 Hz/Q .7 -> peaking 1400 Hz/Q .9/+3 dB ->
lowpass 5200 Hz/Q .7 -> output gain. Source station gains start at zero; sync
preserves cancelScheduledValues followed by setTargetAtTime with tau .25/3.
Output targets are .14 or zero and are emitted only at the actual source
output-level changes. Low/highpass Q uses Web Audio's dB interpretation; peak
and bandpass Q use the linear interpretation. Coefficients/target constants are
prepared once, outside the callback.

Loading static loops the actual context's shared 88,200-frame mono noise at
rate one/offset zero, through bandpass 2600 Hz/Q .5 and its own gain, directly
into output. It bypasses the speaker filters. Stop preserves the source fresh
clock read, cancel, actual current gain read, value event, .25-second linear
fade and source stop at .3 seconds. Physical static slots retire at source stop,
separately from the fade's zero crossing. Retained tails sum in creation order,
including when a retired physical slot is reused.

Source channel negotiation is observable: after a stereo stream closes while a
mono stream remains, Chromium resets the shared speaker filters. Keeping a
forced stereo chain differed from the actual source graph by a maximum sample
.004133345 in the isolation probe. The retained implementation resets the three
speaker filters on the same effective channel-layout transition. Mono is then
upmixed to stereo; existing stereo stations retain both distinct channels.

The shared Radio bus is tested through the existing real mixer. ANC does not
reduce Radio; source duck, bus-volume, master mute and quiet automation still
apply. This checkpoint adds no mixer command or alternative gain adjustment.

## Observed static gain across threads

The source start schedules .15 at currentTime but a same-time stop before the
first rendered quantum reads `gain.value === 1`, the AudioParam intrinsic
default. After its quantum has rendered, the read is .15000000596046448. A
constant .15 approximation fails the source graph. The source oracle also
covers future starts exactly at and inside a quantum, rather than treating
packet scheduling as proof that the voice rendered.

Each of eight physical static slots has Free/Reserved/Live state, a source
generation and an AtomicU32 observed f32 gain. One context ID is bound once to
the actual source Controller; source tokens and MediaKey fields cannot be
fabricated through this API. The producer is not Send/Sync; the retained DSP is
Send. The producer claims Free with Acquire before resetting the observed value
to one and publishing the new generation. At each completed 128-frame quantum
the callback publishes that generation's evaluated gain with Release. Future
start events retain the intrinsic one until their quantum actually evaluates
the .15 event. StaticStop reads generation/value/generation with Acquire at the
source gain-read position, after the fresh source clock read. Context and
generation must match. There is no claim that independent clock and gain reads
form a simultaneous global snapshot.

Retirement clears the callback-local voice before publishing Free with Release;
no old-generation observation is written after that release. The next producer
reservation clears its old token mapping before reusing the slot. Ordinary
scene epochs do nothing to this context-owned graph, pending controls or tails.
Tests check old contexts, slot reuse, future scheduling, 127/128-frame boundaries
and a separately running callback thread. That test's driver channels are
outside the callback; the DSP itself never waits or locks.

## Admission, ordering and bounds

The adapter implements the shared source Effects contract. A source action
preflights one complete numeric batch and its worst-case automation/static
capacity, then reserves the host's complete external effects, before RNG,
clocks, car writes, persistence or listeners. Commit preserves the actual
source effect order. External storage/listener writes are not rolled back if
an admitted provider later panics or violates its contract. Unwinding releases
native reservations and never publishes a partial numeric batch. An unused
prepared action releases its reservations without any effects.

The bounds are two simultaneous source stream generations, eight physical
static voices including tails, four queued/reserved action batches, 48 numeric
operations per batch, and 96 retained future automation targets. Every action
conservatively reserves three targets (one output plus two station gains);
unused counts release on commit/drop. Full queues, static slots or automation
return an explicit ResourceError before source writes. A completed batch is
published with Release and consumed with Acquire; no owning PCM is carried in
it. Counter wrapping and 4,000 cross-thread whole-batch transfers are tested.

Resource subcounts retain the full 48-effect reservation while tightening only
proven source paths: media events, Set(false) and SetStreaming(false) cannot
start static; Warm can open warm media but cannot start static. Update(want=false)
can still open a warm station. Saturating all eight static tails therefore
does not block admitted source stop/release operations. A separately exhausted
future-automation budget can refuse even those operations: this is an explicit
native resource difference, not a source cooldown or silent audio drop.

DecodedMedia is a caller-owned nonallocating peek/consume boundary. Each frame
must identify the exact source context/open generation/station, 44,100 Hz and
one or two channels. Used PCM samples must be finite with magnitude <=16,
an explicit bounded input profile rather than clipping or gain normalization.
Invalid/missing frames are reported separately and never consumed. A valid
known layout can remain while data is temporarily unavailable. One unavailable
station contributes no new input but does not freeze the other station,
speaker/tail state, envelopes or source clock. Neither receiving PCM nor
consuming it invents a media Playing event; actual media events remain the
controller owner's responsibility. Noise preparation requires the real source
88,200-frame finite [-1,1] profile and draws no RNG.

Hold freezes time, pending batch consumption, input consumption, filters and
tails. Master mute leaves the context advancing; source Sound's separate
streaming/want commands still determine station play/pause/static lifecycle.
Gameplay Playing is not an additional DSP guard. Scheduled target lateness
greater than 128 frames increments a visible diagnostic; arbitrary late-host
scheduling is not claimed qualified by these fixtures.

Callback work is bounded: at most four batches/192 operations per quantum,
two PCM peeks, two three-filter speaker channels, eight static filters per
frame, and 96 retained automation entries. Target cancellation/insertion uses
fixed bounded arrays. Integer exponentiation for an envelope anchor is bounded
by the admitted source clock's bit width; callback code contains no trig, heap
growth, locks, PCM copies, Arc ownership transfer or PCM destruction.

On x64, measured fixed sizes are Control 216 bytes, Shared 12,536 (including
12,336 queue bytes), and DSP 8,024: 20,776 total plus Arc allocation headers.
The source Controller is another 216 bytes. A prepared action's native Lease
is 3,128 bytes; a local Plan is 3,080 bytes. These are bounded control/stack
scratch, not PCM buffers. The context noise is a shared immutable 352,800-byte
owner, not duplicated by this graph. The test media boundary independently owns
705,600 bytes of controlled stereo PCM (88,200 frames x two f32 channels); no real
stream ring is implemented. The earlier text double-counted the stereo factor.
Construction/cold destruction may allocate/free these owners. A 1,024-action
submission/callback/epoch/hold allocator audit reports zero heap allocations
and deallocations and unchanged PCM/noise owner counts while the context lives.

## Actual source evidence

`scripts/rust-probe-radio-audio.mjs` records real AudioParam gain reads and
isolates shared stereo-to-mono negotiation. The main oracle,
`scripts/rust-reference-radio-dsp-audio.mjs`, extracts actual radio.ts and the
shared source mixer, with the same seeded actual noise and controlled
AudioBuffer PCM connected at the media-element node boundary. It issues no
station/network requests. Chrome 158.0.8127.89 runs a blank GPU-disabled
OfflineAudioContext with blocked routes and no playback. Source hashes,
observed parameter reads, scheduled/actual event frames and sparse samples are
committed in `rust/tests/fixtures/radio-dsp-audio.json`; full PCM remains local.

The 29 full stereo graph comparisons cover 14 raw and 15 shared graphs: same-time
and later static stop/retune, future starts, mono/stereo/channel collapse,
two-stream linger/warm/owner return, stale media, eight tails/reuse, hold/mute/
epochs and interleaved ANC/volume/duck/quiet. Native samples are exported by
SOP_RADIO_DSP_PROBE_DIR during tests, then compared by
`scripts/rust-radio-dsp-audio-levels.mjs`. Unchanged agreement gates are .3 LU,
.995 correlation, .03 normalized error and .03 maximum sample error.

All 29 pass. Worst absolute loudness delta is .000014389 LU, normalized error
.000029127, maximum sample error .00000349449, and minimum correlation
.9999999995788. These are controlled-boundary PCM/loudness comparisons, not
hearing, device-output, transport latency or performance claims. There is no
gain tuning. Source/runtime MP3/HTTP/redirect/ICY/HLS readiness, bounded live
decoder rings, actual car/warm queries, source global constructor RNG insertion
and facade/live integration remain separate gates.

Validation: ten focused DSP/resource/allocator tests, all 45 app tests, all 124
native CPU tests and strict all-target Clippy for both crates pass with locked
offline dependencies. The existing local HTTP test required loopback permission;
the complete native rerun passed with that permission. No product TS, Cargo
manifest/lockfile, audio.rs, Voice or native host file changed.
