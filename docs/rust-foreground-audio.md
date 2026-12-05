# Source foreground direct bus audio

This replaces the former native recorded engine/roll/squeal approximation with
the source procedural engine voices and tyre squeal graph. Application wiring is a
separate integration step. Full Stage 8 sound and device
lifecycle acceptance remain open. Physical is the only gameplay handling mode.

## Source behavior

`src/audio.ts` `Sound.update` constructs a procedural `Engine`, not
`RecordedEngine`. The KONA recordings are used by the source sound test page;
substituting them for the gameplay engine changed its sound and gear behavior.
The old native recording bed is removed. Source `TYRE.level` and `TYRE.rumble`
are exactly zero, so native rolling hiss/rumble are silent too. The audible tyre
branch is shared noise at rate 1.3 through 1900 Hz bandpasses (linear Q 12 and 6),
with gain derived from absolute lateral velocity, surface and two-wheel status.
`skid_back`, damage, speed alone and impact snapshots are not its producers.

The admitted PETROL engine preserves source idle/redline/cylinders/gears,
smoothed load and shift point, hard-brake clutch behavior, downshift blips,
pull-away clutch rise, periodic harmonics, pitch wobble, softClip curve, tone and
level targets. The extension includes every actual ENGINES voice, intake branches,
the V8 sub-octave and electric AVAS; see [engine voice evidence](rust-engine-voices.md).
Entering a new actual car constructs a fresh drivetrain, including
constructor `update(0,0)` before the frame update. Exiting starts the source
0.08-second gain target and stops the graph after 0.6 audio seconds; a new
engine may overlap that tail.

`engine_kind(type, variant)` follows the exact source variant-before-type
selection. Unrecognized keys use the actual PETROL fallback. Known diesel,
three-cylinder, van, flat6, V8, electric/AVAS and motorcycle voices now pass
direct-bus source qualification. Bike engine silence is source behavior; testing
its tyre factor does not qualify a native bike producer. Neither SPORTY nor
RecordedEngine is independently admitted as gameplay behavior.

## Integration input and gates

Use `Sound::set_state` for the actual context clock; `Sound::update(&Game,
Controls)` records snapshot telemetry only. Submit one
`Sound::foreground(ForegroundFrame)` per actual source render update:

```rust,ignore
ForegroundFrame {
    source_dt, // source render dt, 0..=0.05, BEFORE gameplay/ride time scale
    actor: Some(ForegroundCar {
        key, // opaque actual-car lifetime identity; not model/position
        kind: audio::engine_kind(car_type, variant_id),
        vmax, // source car.spec.vmax; stock admitted Physical profiles agree
        forward_speed, // vx*cos(h) + vy*sin(h)
        speed, // hypot(vx,vy)
        lateral_slip, // abs(vx*sin(h) - vy*cos(h))
        two_wheels,
    }),
    throttle, // source -1..1 driving input, including braking/reverse
    surface, // actual surface query; None explicitly gates tyre squeal
    wet, // optional actual source weather, never invented
}
```

`actor: None` means the source has no occupied foreground car, and releases the
current engine. A parked car remaining in `Game` is insufficient to select it.
The source render dt is independent of fixed physics steps. Duplicate calls
advance the drivetrain twice, so the integration owner must submit once per
source update. Source surface queries run at 0.2-second intervals over nearby
drive edges, using `surfaceOf` on streets and pavement off streets; this module
does not invent that world query. `Surface::from_tag(None)` is the source
untagged-street asphalt mapping, not proof that an unknown location is asphalt.

Submission reports `Queued { tyres_ready }`, `Held` or a typed error. A missing
surface admits the real engine but suppresses squeal and reports
`tyres_ready: false`. Missing wetness does not affect an audible branch while
the source hiss and rumble constants remain zero. Malformed numeric inputs
invalidate the prior graph and report the failure;
they cannot leave an unrelated old car sounding indefinitely. Queue/voice
overflow is counted and invalidates the audio context for a fresh retry. These
resource failures are explicit limits, not source gameplay behavior.

`Sound::set_state(Gate, quiet)` separates source context running/hold from mute.
Hold/pause freezes the audio sample clock. Mute leaves graph phase/envelopes
advancing, fades the master with the source 0.05-second target and suppresses
control/drivetrain updates until enabled again. It does not reset the drivetrain.
The metro `quiet` target uses 0.2 seconds. `Sound::begin_epoch` resets both
foreground commands and one-shot events on explicit application restore/reset;
ordinary enter/exit transitions use actual actor identity and the source fade.

`Sound::set_foreground_mix(engine, tyres, anc, duck)` admits bus volumes 0..2
and real shared ANC. The legacy scalar duck argument must remain one; explicit
admitted source crash dips use the separate stamped `Sound::duck` event API.
The source ANC low shelf, bus gains, shared duck and global compressor are now
[routed exactly once](rust-shared-audio-mixer.md). The old final ±0.95 limiter is
removed. Qualification flags report DSP capability rather than admission of
future traffic/crash producers. Direct-bus offline measurements below bypass
master, ANC, duck and compressor on both targets.

The browser host compiles this same file unchanged through `#[path]` and renders it into PCM blocks; `Frame::from_game` is the one Game mapping both hosts use. See [browser foreground audio](rust-browser-host.md#browser-foreground-audio-5-december).

## Bounded implementation

The control thread owns drivetrain state and produces compact numeric target
commands. A safe SPSC atomic-word queue contains at most 64 commands, consumed
at most 64 per 128 callback frames. A single non-Clone producer requires mutable
submission access; the callback owns its consumer. It never spins, locks or
allocates. The callback owns the monotonic sample clock, envelopes, 16 fixed
engine/tail slots and persistent tyre filters/noise phase. Targets take effect
at the next control quantum; offline direct graph qualification does not prove
device callback scheduling or latency. Overflow is reported in foreground stats
and requests a bounded fresh retry rather than permanently losing the new car.

Setup builds a two-second shared noise buffer with independent audio randomness,
eight 16384-entry peak-normalized harmonic tables, their actual 1024-float source
softClip curves, a sine table, and 16385-entry tone/intake coefficient tables.
Retained preparation is approximately 2.18 MiB, independent of actor count. Source waveform normalization
and shaper interpolation follow [Web Audio](https://www.w3.org/TR/webaudio-1.0/#PeriodicWave).
Per-sample work uses table interpolation, fixed filter/envelope arithmetic and
bounded voice iteration. There is no trigonometry or allocation per sample.
Envelope coefficients are computed when a target command is applied. Lowpass Q
uses decibels; bandpass Q uses the linear source value. Linear native noise
resampling and coefficient/wave tables differ slightly from browser DSP; their
error is quantified below instead of claiming PCM identity.

## Reproducible offline evidence

```powershell
node scripts/rust-reference-foreground.mjs --pcm-dir .codex-attachments/audio-foreground
$env:SOP_FOREGROUND_PROBE_DIR = Join-Path $PWD '.codex-attachments/audio-foreground'
./scripts/rust.ps1 test -p sop-native audio:: --locked --offline
node scripts/rust-foreground-levels.mjs .codex-attachments/audio-foreground
```

The exporter extracts actual `Drivetrain`, `Engine`, `Tyres`, `noiseBuffer` and
their constants/helpers from source ASTs. Recording nodes produce 1657 exact
control steps and 80 surface/wet/light-tyre cases, including acceleration,
reverse, braking, gears, blips and enter/exit transitions. Native numeric targets
and drivetrain fields match bit-for-bit. Source hiss and rumble stay zero in
every tyre case. Fixtures store the source hash and do not modify TS product code.

For waveform evidence the same source classes run in headless installed Chrome
`OfflineAudioContext` with GPU disabled, all page routes blocked, and no server,
game, device or playback. Injected seed 7 produces the same source noise in both
implementations at 44.1 kHz. The graph's clock proxy schedules the actual source
start, target and stop calls on its offline timeline. No approximate gain is
introduced to match the reference.

| Direct graph | Source max LUFS-M | Native max LUFS-M | Difference LU |
| --- | ---: | ---: | ---: |
| Idle | -46.653 | -46.643 | +0.011 |
| Throttle | -38.575 | -38.575 | <0.001 |
| Coast | -40.872 | -40.872 | <0.001 |
| Asphalt squeal | -36.484 | -36.485 | -0.001 |
| Setts squeal | -39.816 | -39.816 | <0.001 |
| Actor transitions | -37.915 | -37.913 | +0.002 |

The expanded suite has 44 direct graph renders, including every voice at idle,
throttle/reverse and high revs, AVAS boundaries and same-car voice/vmax changes.
The largest difference is 0.01463 LU; minimum waveform correlation is 0.999704
and maximum normalized RMS error is 0.024334. The diagnostic gate requires differences <=0.3 LU,
correlation >=0.995 and normalized error <=0.03. This tolerance admits DSP
implementation error, not gameplay/gain retuning. The repository sound skill's
K-weighted maximum 400 ms / 50 ms-hop method measures linearly resampled 48 kHz
mono PCM. Reports include browser version, source/PCM hashes, method and sample
peaks. These are not oversampled true peaks or a certified R128 meter.

All 13 native audio CPU tests pass, including the earlier recorded-door tests.
Additional tests cover exact source targets, voice selection/readiness, malformed
inputs, mute/hold/epoch distinctions, queue wraparound/two-thread integrity,
bounded overflow and recovery, pending-packet drop safety, and zero allocations
**and frees** while submitting/draining/mixing/resetting. Native all-target
Clippy with warnings denied and rustfmt pass. No sound device, game scene or
performance measurement was run. Live root input/world wiring, actual device
interruption checks, shelter reflections, traffic and complete Stage 8
acceptance remain open.

Native host wiring now submits foreground control once per admitted scripted
step or ordinary frame, using the actual car lifetime, variant, speed, forward
speed, slip, maximum speed and throttle. Diagnostic reads do not advance the
drivetrain. Unknown world surface/wet inputs remain explicit; petrol can play
while tyre readiness stays false. Host hold/mute state and real scene retirement
reach both the recorded-event and procedural domains. The CPU packet checks and
muted native boarding/resume scenes pass. Hardware playback and world-material
integration remain open; these checks add no performance qualification.

The subsequent native navigation integration now supplies source-ordered road
material when the full 20-metre graph candidate set is ready. It preserves the
source 0.2-second refresh deadline and invalidates readiness on graph retirement.
The muted native fault/reload scene checks actual material against source
projection. Wetness, device playback and the remaining world/audio effects are
still separate gates. See [native navigation](rust-native-navigation.md).

The [source weather owner](rust-weather-state.md) now supplies actual wetness for
the admitted native fixed-clear profile. Other-weather rendering/services and
device audio remain separate acceptance gates.

The Source `surfaceT` latch now lives in `sop_world::sound_surface::TyreLatch`.
Native `Events` delegates to it with the same refresh deadline, revision reset
and status fields. The browser uses the same latch with
`tyre_surface_streets`. That function applies the Source `surfaceUnder` rule
over the 20 m `around` tiles' own street receipts and needs no graph. It
admits each tile exactly as `DriveGraph::add_batch` does, using
`sop_core::network::admit_batch`, which is the graph's own validation, now
public. It builds lane paths point by point with `offset_point`, which
`offset_line` now calls bit-identically. A repeated id resolves to its first
copy. Focused CPU evidence with no device or browser:

- On Root's real centrum tiles in every load order, 1,142,270 grid queries
  equal the graph built in that order. No answer depends on load order.
- The existing Source captures (105 asphalt, 690 pavement, 31 setts) are equal
  on the tile receipts, in Source and in the graph.
- Missing receipts, refused batches and work limits never produce a surface.
- 671 queries make zero allocations or frees.
- On an actual handbrake slide, tyre-bus energy relative to asphalt matches
  Source gain² for every material: setts 0.16, pavers 0.5329, pavement 0.4096.
  With no material it is exactly zero.
