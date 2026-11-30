# Source retained rotor audio checkpoint

The later [Sound/Voice facade checkpoint](rust-rotor-facade-audio.md) extends
this initial controller/DSP boundary into the real native callback.

This ports `RotorVoice`, the rotor selection block of `Sound.update`, and
`ROTORS`/`rotorFalloff` from the existing TypeScript source. It is initially
compiled under audio.rs's test-only rotor declaration. It has no Sound/Voice
facade, native helicopter/police producer, main wiring or device admission.

## Actual inputs and ordering

`Control::new(Arc<[f32]>)` takes the actual shared two-second mono 44.1kHz source
noise (88,200 finite samples). It creates two long-lived voices, with no new
random draws or recordings. Source rotor construction has no explicit
currentTime reads or RNG calls; the noise offsets are `i*.41` seconds and rates
`.9+i*.13`. Construction prepares normalized six-harmonic pulse and sine tables,
filter coefficients, equal-power pan tables and fixed smoothing coefficients.

The caller supplies a complete ordered `Frame`: listener x/y/z, actual optional
`s.car` velocity, optional cached EarRight, and all rotor actor lifetime keys,
x/y/z, vx/vy, spin and mine state. Native IDs are opaque lifetimes, with zero
valid; they are never inferred from model, position or list slot. The actual
source main producer puts non-wrecked spinning choppers first, then non-gone
police helicopters. The listener height is the actual helicopter/flight/ground
height; a flying listener does not manufacture an occupied Car velocity.
Unavailable producer data means no call. A known-empty list releases voices.

Input admission requires finite fields and source-proven spin 0..1. The source
helicopter update smooths toward 0/1 without overshoot; police supplies 1.
No value is silently clamped to create a rotor. Source selection first checks
spin strictly greater than .01, gives mine distance zero, otherwise computes
three-component Math.hypot, then uses strict distance less than 450m and stable
source order to choose two. Doppler separately uses horizontal Math.hypot,
actual occupied-Car velocity, the mine bypass and the source +/-60m/s limit.
Source 3D and horizontal distances are not interchangeable.

Release runs in existing slot order; selected actors retain their slot or use
the first free one. Each release and each update reads the actual clock once,
in source order, through an injected clock closure. Source fresh frequency
parameters use setValueAtTime; retained frequencies use their actual .15/.3
targets. All gains/pan use source targets, including the fresh .5 output fade.
There is no cancellation, restart or randomization on ordinary slot reuse.

Submission requires running and on, independent of Playing. Hold freezes
clocks, filters and phases. Mute keeps them advancing underneath the shared
master mute. Epoch is a no-op: the source Sound retains its rotor nodes,
identities, queued controls and tails. Final context destruction is a separate
lifecycle operation from the zero-allocation/deallocation callback evidence.

## Retained graph and bounded admission

The source pulsed-noise blade graph, low rumble and sine turbine preserve their
actual order, levels, filter Q, Doppler, distance dulling and stereo pan. Output
is `[[EngineL,EngineR],[TrafficL,TrafficR]]`: both receive the same retained slot
signal through independent source mine/other gains. A future Voice hook must
ADD these samples to existing engine and passing-traffic producers. Traffic
environment/aloft and ANC are actual shared bus controls; no private rotor
scalar substitutes for them. Environment and rotor submissions have distinct
results and no cross-queue atomicity guarantee.

Native admission has explicit bounds, additional to source nearest-two audio
selection. A frame permits 1,024 complete actors. A 2,048-entry fixed identity
table and 16,384 total probes detect duplicates/resource exhaustion rather than
silently cutting actors. The table consumes 32KiB stack on native x64. Two
permanent DSP slots are the actual source voice count, not a gameplay actor cap.

The safe numeric SPSC queue holds four complete batches, each at most two
release and two update operations. The callback retains at most one additional
batch for ordered future timestamps. It pops at most four new batches per
128-frame quantum: at most 16 new operations, plus up to four old retained
operations. Other frames apply at most four retained operations. A full queue
rejects before clock reads or model commit. Invalid/backwards clocks and an
unwinding injected clock leave the model and queue unchanged. Invalid fields,
duplicate keys, actor/probe limits and queue fullness have separate typed
errors; they are observable native admission outcomes, not source suppression.
There is no hidden retry or partial successful snapshot.

Retained payload is 352,800 bytes of shared noise, plus 129,008 table bytes:
two 4,096-entry wave tables, 2,201 lowpass coefficient records (50..600Hz in
.25Hz steps), 1,025 equal-power pan pairs. There is one immutable table owner;
PCM is borrowed during callbacks. Current native x64 fixed sizes: queue 1,584
bytes, model 32, batch/plan 368, DSP 1,184. Arc headers, allocator overhead and
other Sound producers are additional. The temporary pulse construction vector
adds 32,768 bytes before preparation completes; existing caller-owned noise is
not copied. No callback allocates tables, evaluates trigonometry/exponentials,
clones/drops PCM ownership or performs an unbounded actor search. These are
storage/work bounds, not device performance measurements.

## Source evidence

`rust-source-rotor-audio.mjs` extracts the actual source class, selection, guard,
constants and helpers, alongside the existing actual shared mixer extraction.
`rust-reference-rotor-audio.mjs` uses a blank GPU-disabled Chrome158
OfflineAudioContext with aborted network routes, identical seeded source noise
and explicit recorded actor query outcomes. It exports 15 control frames and
17 full PCM graphs: eight raw four-channel bus outputs and nine real shared
stereo mixer outputs. Control traces cover spin/range boundaries, 3D selection,
stable ties after a nearer insertion, own/other routing, velocity/pan and every
clock/parameter write. Another 519 actual Chrome Math.hypot triples verify the
3D arithmetic, including tiny/large values and the 450m boundary.

PCM graphs cover full spin and winding down, both noise offsets wrapping,
Doppler/routing/pan handoff, released/reused phases, hold/mute/epochs, separate
update/release clock timestamps, and shared settings/ANC/aloft/duck/quiet/master/
compressor. Raw four-channel loudness is a bus-sum diagnostic; shared stereo is
the actual audible graph. Full PCM remains ignored under
`.codex-attachments/audio-rotor`. `SOP_ROTOR_PROBE_DIR` exports native PCM;
`node scripts/rust-rotor-audio-levels.mjs` compares it with unchanged .3 LU,
.995 correlation, .03 normalized and .03 max-sample agreement gates.

Tests also cover four whole batches across wraparound, 4,000 cross-thread
batches, full-queue/invalid-clock/unwind rollback, duplicate/probe/resource
errors, and 1,024 submit/callback/mute/hold/epoch cycles with zero heap
allocation/deallocation and unchanged shared-noise reference counts. No
recorded actor fixture is a replacement helicopter simulation or live producer.
No gain adjustment, device playback, GPU scene or performance claim is made.

Validation: all 91 selected audio tests and strict all-target native Clippy
pass with the pinned offline dependencies. All 17 full PCM graphs pass the
existing agreement gates; worst normalized error is .01311, max sample error
.0002859 and absolute loudness delta .001169 LU. Residual waveform differences
remain within those measured bounds; bit-identical source PCM is not claimed.
