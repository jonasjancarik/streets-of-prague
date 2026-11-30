# Source retained tram audio checkpoint

The later [Sound/Voice facade checkpoint](rust-tram-facade-audio.md) extends this
kernel evidence into the actual native callback; this document records the
original controller/DSP boundary.

This checkpoint adds the actual TramVoice controller and retained DSP to the
qualified nine-recording bank. It is CPU qualified under audio.rs's existing
cfg(test) tram declaration. Sound/Voice constructor/facade hooks and native actor
production remain separate review/integration steps. No main/core producer,
transport motion, scene/device/GPU run or live transit admission is claimed.

## Required inputs and ownership

`controller::Frame` is one **complete, ordered** source tram-list snapshot with
the actual `Sound.update` dt and active actor listener x/y/cached EarRight. An
Actor contains a nonrecycled lifetime key (zero valid), all three actual source
simulation parts/angles, speed/dwell/halt, actual `frontOf(v)` result, optional
actual next-halt `path.ahead(front,h.s)` result, optional ring counter, spotted,
forPlayer and blocker-presence fields. Missing halt is explicit. No kind/model,
camera-eye listener, straight-line stop estimate, obstacle or motion is inferred.
All source fleet kinds share this sound graph. Lifetime survives changes in tram
kind/route/occupancy/view; a genuinely different object needs a different key.

Frame is unavailable when any required actor/path/listener producer is unavailable:
the host makes **no call**. A checked empty source list is a real empty frame,
which releases assignments. The module must not receive invented empty lists to
clear unsupported actors. Source list order and closest-part ties are retained.
Native bounds are 1024 actors and a fixed 2048-entry key table with a bounded
16384-probe admission limit; excess, duplicate keys and invalid profile values
are explicit errors, never actor truncation.

The controller selects the nearest four trams strictly within 170m, using actual
source Math.hypot-compatible distance and sourcePan. It releases absent keys in
slot order, then reuses surviving/first-free slots in stable nearest order.
On a new identity it resets exactly the source scalar latches. It does **not**
restart loops/hum, change their phases, stop old one-shots or replace the slot's
output/pan nodes. Old arrival/departure/bell/clack tails keep following that same
reused slot's automation, as in the source graph's reference topology.

Only the source state transitions create sounds: leaving dwell, first braking
arrival after the halt latch resets, a changed rail joint, a changed ring counter,
and the source automatic obstruction bell. Ring/joint jumps create one source
update's sounds, without replaying skipped counts. Strict speed, bogie-delay and
timer boundaries are preserved. Bogie offsets are computed from the original
SECTION/STEP/HALF/BOGIE arithmetic, including its unrounded double values.

## Context, clock, randomness and resource admission

`transport::prepare_clack(random)` executes actual clackBuffer (6615 draws at
44.1kHz) and returns private-field `PreparedClack`. `Control::new` requires that
opaque input, preventing a silent placeholder from being considered source-ready.
This recipe belongs at actual Sound construction **before WeatherSound's RNG**;
neither decoder nor asynchronous bank attach generates it. No constructor hook
is installed by this checkpoint.

Control and Dsp must share one actual software audio-context lifetime from its
start, so Dsp clocks even before recordings arrive. `attach(Arc<Bank>,clock,random)`
publishes one immutable bank via OnceLock. It rejects repeat attachment before
reads/draws and has no running/on/target-queue guard. Each of four source voice
constructors reads the actual clock once, then draws roll/motor/squeal offsets:
four ordered reads and twelve draws. Hum starts at each constructor time. Late
consumer activation clamps starts to the current audio frame without history
catchup; offsets use source whole-buffer-frame rounding. Bank/PCM ownership stays
alive until actual sink shutdown. Ordinary scene epochs are no-ops.

`submit(Frame,clock,random)` requires actual running and on, independent of playing.
Release reads the clock once per removed slot. Each update reads it once. Every
Sound.play reads it again **after** pick/rate RNG to clamp requested time to now.
The caller supplies the actual shared context clock, never estimated game time.
Clock reads are monotonic (equal is allowed while held); invalid injected clock
or RNG produces an explicit error. Only actual frame dt advances source scalar
timers; the audio clock owns loop/one-shot/envelope progression.

A fixed numeric SPSC queue admits four complete batches, each at most 52 ops/
40 one-shots. The whole context has 256 reserved scheduled/active one-shots. These
are native resource bounds, distinct from source gameplay and from the unrelated
source crash six-voice cap. A dry source-controller pass computes demand. Queue
capacity and all shot reservations are checked **before external clock/RNG**.
The sole exclusive producer builds locally, commits source state and publishes
tail only after complete success. Failure/unwind releases reservations and leaves
queue/controller unchanged; no claimed-but-unpublished slot is left behind.
Full/Voices/Clock/Random are observable errors. There is no partial success,
silent dropped shot, hidden retry or request to retry world movement.

Hold freezes existing/pending sources, automation and delay time. On=false under
a running context advances retained DSP under the shared master mute; it stops
new source controller updates. Playing and quiet do not add another clock gate.
The host's existing source context lifecycle owns actual state observations.
Callback work uses fixed cursors and immutable borrowed samples, with no heap,
PCM transfer or ownership drop during frames/holds/epochs. Final context
destruction is a separate lifecycle operation, not a zero-deallocation claim.

## Source DSP and shared mixing

Twelve continuously running recording loops, four 100Hz hums and fixed one-shots
preserve source pitch/gain automation, recorded-clip bed reduction, mono pan and
slot output fades. Buffer playbackRate is latched at source 128-frame control
quanta. Fixed prepared sine/pan tables avoid callback trigonometric construction.
The actual AudioBufferSource end behavior is preserved: nonlooping fractional
terminal interpolation extrapolates from the final two actual samples; looping
interpolation wraps. A separate real Web Audio sentinel-buffer probe covers both
paths at rates .9/.95/1.1. This corrected clack-end error without gain adjustment.

Shared mixer `Control::tram_environment(aloft)` queues opcode 12. At application
it reads actual retained Trams volume and ANC, then retargets that bus by
`(1-.9*aloft)`, source tau .5. It is a separate submission from the snapshot queue.
The host orders it before Traffic environment/thunder/other voice selection as
in actual Sound.update. Interleaved settings and Full outcomes remain explicit;
there is no cross-queue atomicity claim or per-voice ANC/aloft scalar substitute.
Full callback fixtures use the actual Trams bus, ANC shelf, duck, master and
source compressor. Source quiet/mute and bus settings are tested independently
of actor state; no collision/duck producer is fabricated. These fixtures compose
TramDsp with MixerProcessor directly. The real Voice iterator/facade is the next
checkpoint and is not claimed by these kernel tests.

## CPU evidence

`rust-source-tram-audio.mjs` extracts actual TramVoice, Sound.pick/play, nearest
tram block, place, bogie constants, clackBuffer and shared mixer/environment.
`rust-reference-tram-audio.mjs` produces six source traces/31 frames, including
every clock/RNG read, scalar latch and parameter/play operation. Path/actor data
are explicit analytic recorded query outcomes, not a replacement transit engine.

`rust-reference-tram-dsp-audio.mjs` runs a blank GPU-disabled Chrome158
OfflineAudioContext with all nine actual recordings and aborted network routes.
Fourteen raw/shared graphs cover standing/moving/curves, simultaneous departure/
arrival/joints/bells, range/reassignment and old tails, hold/mute/epochs, late bank
attachment, four constructor clock reads and shared settings/ANC/aloft/duck/quiet/
master/compressor. Full PCM stays in ignored .codex-attachments/audio-tram-dsp.
`SOP_TRAM_DSP_PROBE_DIR` exports native PCM; `rust-tram-dsp-audio-levels.mjs` compares
it with unchanged .3LU/.995 correlation/.03 normalized/.03 max-sample gates.
No gain or native performance improvement is claimed.

Tests also cover Full before reads/draws, 256-slot exhaustion before RNG, complete
retirement/reuse, invalid clock/RNG and unwind rollback, held/off attachment,
repeat rejection, key/number bounds, a wrapping four-slot queue and 4000 batches
across threads. 1024 submit/queue/callback/hold/epoch cycles allocate/deallocate
nothing and retain bank reference counts. Source producer absence remains an
explicit integration gate despite these backend checks.

Validation: all 93 selected audio/lifecycle tests and strict all-target native
Clippy pass. All 14 full PCM/loudness graphs pass; worst normalized error .002328,
max sample error .0006232 and absolute loudness delta .002481 LU. The combined
recording/clack graph's max sample error is .00002289 after matching the actual
terminal interpolation behavior. All existing agreement gates remain unchanged.

Current retained sample ownership is 8,035,024 bytes (qualified bank plus source
clack), with 24,584 bytes of prepared sine/pan tables. On this native x64 target,
fixed queue size is 16,720 bytes, model 288, local plan 4,184 and Dsp 14,168 bytes;
Arc/OnceLock/allocator and other existing Sound sources add their own costs.
The per-submit fixed key table uses 32 KiB stack storage. These are bounded
storage figures, not a device performance or complete process-RSS measurement.
