# Native source audio event slice

This is a partial Stage 8 audio implementation, tested without an output device.
It supplies portable source recipes, an explicit native door event, and a bounded
recorded-sound mixer. Native application wiring belongs to the integration owner.
It does not qualify the complete game soundscape or its performance. The next
direct foreground slice is described in [rust-foreground-audio.md](rust-foreground-audio.md).

## Source contract and first admission

`sop_app::sound` ports the actual `src/audio.ts` recorded `doorShut` and dry
`footfall` parameter recipes, `src/soundmix.ts` `sourcePan`, and
`src/streetView.ts` `WalkingGait`. The fixture exporter executes those source
bodies with recording Web Audio nodes and injected audio randomness. The fixture
contains 161 recipe cases and 148 gait advances, with source hashes.

The first native event is `Sound::door_shut(EventStamp, DoorSpatial)`. The caller
must obtain a real closed-door count from `Car::swing_doors(render_dt)`, including
render-only refreshes; a repeated simulation snapshot is not an event. Source
distance and displacement use the active actor's horizontal position (`px/py`),
while the view supplies the camera-right basis. A TPV camera's displaced eye is
not the source distance origin. `DoorSpatial::from_positions` computes these
inputs without a world query. Overhead uses `right: None`.

`Sound::set_state(Gate { running, on, playing }, quiet)` admits sound only while
the device/application context is active. `quiet` is the source metro master
fade, rather than a pause. `Sound::update` retains its existing signature as
gameplay snapshot telemetry; `set_state` alone owns the actual context clock.
See the [source hold/mute qualification](rust-audio-lifecycle.md).
`Sound::begin_epoch(epoch)` clears old events on restore/reset and source
actor/view transitions. The caller supplies an increasing `sequence` within
each epoch, shared across event kinds. Duplicate, stale, inactive and unready
events are consumed once and reported by `Submit`; they are not deferred until
sound becomes ready. `Submit::Queued` includes the owned `Recipe` for recording
and later replay. Queue and voice drops are observable through `event_stats()`.
Audio randomness is independent of seeded gameplay randomness.

Footfalls remain **source FPV-only**. Advance `WalkingGait` using actual admitted
on-foot displacement, including while sound is off, and reset it when leaving
that context. Source landing sound requires more than 0.12 seconds airborne;
`PlayerOutcomes.landed` alone is insufficient. The caller must supply real world
footing and shelter. Missing inputs reject before taking random draws. Native
passage returns are now [qualified for loaded mono banks](rust-footfall-reflections.md).
Query `sound.footfall_reflections_ready()` and pass that per-instance capability;
unqualified stereo sheltered banks reject before RNG. The portable recipe remains
the direct component; the native callback owns the trigger's shared returns. TPV footfalls, guessed
snapshot crashes and invented splash calls are not added. Source splash has no
audio call to port here.

## Recordings, readiness and bounded callback

The loader retains seven stable slots: `engine-idle.wav`, `engine-mid.wav`,
`roll.wav`, `squeal.wav`, `footfalls.wav`, `crash-car-2.m4a`, and `bump-door.m4a`.
All already exist in `public/audio`; no new recordings or licenses are introduced.
The crash clip is retained for the old bank layout, without a fabricated event
producer. Each decode failure creates an unavailable silent slot and a warning;
it does not reject game readiness. `events.ready()` returns door/foot sample
readiness separately from application readiness. The foot bank also requires at
least the complete original 1.75-second hard-surface bank; older recordings use
the exact source fallback to that bank.

Loading accepts mono/stereo, 8–192 kHz, finite PCM only, at most 64 MiB encoded per
clip, 30 seconds or 16 MiB retained PCM per clip (whichever is smaller), and
64 MiB retained PCM per bank. Decoding and allocation happen before playback.
The decoder's temporary encoded/interleaved buffers are not part of the retained
PCM budget. There is no sample loading inside the callback.

The production handoff uses a safe, single-producer/single-consumer queue with
64 packets and atomic words. It has no locks or unsafe code. The producer is not
Clone, event submission requires exclusive access, and the callback owns the
consumer. Release/acquire indices publish and retire entire slots; wrapping
indices are tested. The callback checks up to 64 queued packets per 128 frames,
uses 16 fixed voices, and never changes clip ownership. Queue/voice overflow
drops rather than blocks. A generation invalidates active and queued sounds only
on explicit epochs. Hold preserves pending/active voices without advancing them;
mute advances already admitted voices under the shared master fade. New calls
while held/muted reject before RNG. Sound owns the output sink before its retained clip bank in
drop order. Pending queue packets contain only Copy numeric recipes.

Recorded playback has stereo linear interpolation, source mono/stereo
StereoPanner laws, and the source lowpass with Q interpreted in decibels, as
specified by [Web Audio](https://www.w3.org/TR/webaudio/#filters-characteristics).
Filter/pan coefficients and smoothing factors are prepared outside the per-sample
arithmetic. Bangs/city gains and ANC use the source values; source gain changes
use a 0.05-second target and quiet uses 0.2 seconds. The legacy bed shares the
quiet envelope in the first event slice. The foreground follow-up removes that
bed and qualifies the source PETROL direct graph separately. Final stereo output
retains the existing ±0.95 limiter.
Different decoding/resampling, finite voice budgets and filter tails mean this
is not a claim of browser/native PCM identity.

## CPU and offline evidence

Run from the worktree with its isolated `CARGO_TARGET_DIR` and two build jobs:

```powershell
node scripts/rust-reference-sound.mjs
./scripts/rust.ps1 test -p sop-app --locked --offline
./scripts/rust.ps1 check -p sop-app --target wasm32-unknown-unknown --locked --offline
$env:SOP_AUDIO_PROBE_DIR = Join-Path $PWD '.codex-attachments/audio'
./scripts/rust.ps1 test -p sop-native audio:: --locked --offline
node scripts/rust-audio-levels.mjs .codex-attachments/audio
```

All 30 application tests and eight native audio CPU tests pass. Native tests
exercise real clip decoding and PCM generation without `Sound::open` or an audio
device. They cover once-only delivery, missing readiness, wraparound and
two-thread packet integrity, queue/voice bounds, lifecycle/drop behavior, pan and
Q laws, and zero allocations **and frees** while enqueueing/draining/mixing.
The allocator audit's System wrapper uses test-only unsafe code; production
queue/mixer code does not. Clippy with warnings denied passes for both crates
and all targets, along with rustfmt.

The real mono `bump-door.m4a` produces these offline measurements with random
draw 0.5, centered pan, bangs 1, master 0.8 and a 44.1 kHz output:

| Distance | Stereo max LUFS-M | Stereo sample peak dBFS | Derived mono pre-master max LUFS-M |
| --- | ---: | ---: | ---: |
| 0 m | -27.93 | -9.45 | -29.00 |
| 10 m | -33.95 | -15.52 | -35.02 |
| 40 m | -41.99 | -23.60 | -43.06 |
| 80 m | -47.24 | -28.55 | -48.31 |

The Node script uses the repository sound-level skill's K-weighting coefficients,
400 ms maximum windows and 50 ms hop, linearly resampling to 48 kHz for analysis.
Its stereo 0.1-amplitude 1 kHz sine calibration is -19.993 LUFS-M. It records PCM
hashes, calibration and method in local `levels.json`. The mono column derives
from the same PCM after undoing the master; it is not a separate browser render.
Its contact level agrees with the skill's approximately -29 LUFS-M door
reference. These are sample peaks, not oversampled true peaks or a certified
R128 meter. No output device, listening session, GPU scene or performance
measurement was run.

## Native producer integration

Native play now consumes the actual `advance_presentation` door-shut count once,
with a bounded 64-record diagnostic history. Events carry the host scene epoch
and monotonic sequence. Their listener position is the active player or occupied
car; camera orientation supplies panning. Status/capture reads do not replay
events. Real car replacement resets both audio domains; camera changes retain
the car lifetime. Pause, occlusion, suspension, pending restore and final-save
exit hold audio, while the separate on toggle retains source mute semantics.

The native boarding scene passes actual timed entry/exit, two ordered closures,
occupied-car and on-foot distances, pause and repeated read-only status checks.
Two host CPU tests cover count-versus-mask handling, bounded history, epoch
retirement and actual foreground motion inputs. Strict native Clippy and shared
Wasm checks pass. The scene uses `--mute`: it proves producer delivery and
identity, not device playback, interruptions or full PCM lifecycle parity.

Remaining gates include actual audio device checks,
real footing/shelter and passage echoes before FPV footfalls, remaining engine
voices and global mixer effects, crash-kind producers and mixes, horns/sirens, traffic/trams, weather,
city ambience/radio, complete settings buses, audio readiness telemetry and the
serialized native traversal measurements required by Stage 8. Recorded portable
event recipes do not create those producers.
