# Source weather sound, with explicit live inputs

`Sound::weather(WeatherFrame { rain, snow, shelter, strikes })` accepts actual
source state and reads the unscaled software context `clock_frames()` once.
Rain and snow must be finite in [0,1]; finite shelter is source-clamped to [0,1].
Strikes are `Option<f64>` so omitted, decreased, negative and fractional source
counter values retain their actual comparison semantics. This finite native DTO
does not claim malformed-JavaScript equivalence. Missing live weather or shelter
readiness means no producer call; known clear weather is a real zero-valued frame.
This module creates no weather owner, flashes, strikes, world queries or renderer.

The source main frame supplies shelter only for FPV walking, without flight, from
the actual passage query; all other source views/actions supply zero. Shelter is
not inferred from rain, camera eye height, a roof guess or a vehicle interior.
The native host owns that readiness/policy and the existing weather owner.

Updates require running context and sound on. Gameplay `playing` is not another
audio clock. Existing phases, filters, envelopes and pending thunder freeze under
hold and continue beneath master mute. Muted/held update calls do not advance the
strike latch or consume event RNG. Its initial -1 count latches silently; any
increase after a nonnegative count schedules exactly one thunder, even for a jump
of several strikes. Omitted leaves it alone, decreases and negatives relatch.

Continuous targets precede the strike check. Thunder consumes delay, distance and
second-roll randomness in that order: start at context time + .6 + 3.5*r, source
near/far crack envelope and LP trajectory, second roll, release, stop nine seconds
after its scheduled start. The source's late crack ramp can follow the .3 s target
when far > .8; that unusual chronological automation order is preserved rather
than replaced with an invented near-thunder shape. The primary
[AudioParam target/ramp processing reference](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/audio_param_handler.cc)
and actual-source offline graphs qualify this behavior.

Three permanent layers retain the source graph and gains: shared two-second noise
at .9 through HP500/LP6000 for hiss; exact source-generated three-second patter
through BP2600 Q.5; the same noise at .23 through the snow wind LP (initial380 Q1.8).
Wind gust uses the context time of each submitted update, not game dt or calendar.
The .09/.5/.22 gains, passage .42/.20/.34 factors and .5/.8 s targets are unchanged.
Weather joins the raw Weather bus before the existing source ANC, duck and shared
compressor. No recorded replacement, arbitrary tuning or extra final limiter.

The foreground noise buffer is now an `Arc<[f32]>` shared without copying. Source
patter construction consumes its exact 799200 draws before source siren phase
draws. Native startup still uses the previously qualified independently seeded
foreground noise and other existing initialization paths; this does not establish
whole-application global startup-RNG parity. Fixtures inject the same actual source
noise/patter/event draws explicitly, separate from that boundary.

Sixteen retained pending/active thunder slots and a 64-packet queue bound resources.
The source can allocate unbounded nodes; this bounded native admission difference
is explicit. `WeatherSubmission` is Queued{thunder}, Held or Rejected(WeatherError).
Slot/queue exhaustion rejects the entire update before event RNG, loop target or
latch mutation. The queue reserves a slot before its infallible preparation closure;
an invalid injected draw publishes an inert packet, leaving authoritative control
state unchanged. Existing push delegates to the same queue algorithm. Stats expose
queue full, thunder full, invalid and retired counts. Epoch retirement is explicit
application policy, separate from ordinary source mute/hold.

Prepared patter and coefficient data is 703800 bytes (about 687 KiB), excluding
small retained voice/queue state and the already-shared noise buffer. Prepared
tables, fixed cursors and scheduled stages perform no callback allocation/free,
locks, decoding or ownership transfers. No native device or performance claim.

`scripts/rust-reference-weather-audio.mjs` extracts actual WeatherSound, patterBuffer,
Sound.update weather/shelter/strike statements and the existing source mixer.
Ten controls check target/order/latch/RNG behavior. Nine headless Chrome
OfflineAudioContext graphs cover rain, snow, shelter, loop wraps, near/far and
overlapping thunder, mute/held pending tails and Weather ANC/duck routing. GPU is
disabled, requests blocked and there is no game/server/device/playback. The real
interleaved native callback replays those traces with no allocations or frees.

Full PCM comparisons use the sound skill's K-weighted stereo max400 ms/50 ms-hop
measurement, with 44.1 kHz linearly resampled to 48 kHz. Maximum loudness delta is
.00300 LU, normalized waveform error .00296 and sample error .000746. Existing
gates remain .3 LU / .995 correlation / .03 normalized and sample error. Optional
native PCM export uses `SOP_WEATHER_PROBE_DIR`; `rust-weather-levels.mjs` compares
it with the source files in that evidence directory. Sparse source samples always
run in unit tests. Full queue/slot failure, invalid RNG, clock reversal, epochs,
hold/mute and constructor readiness have explicit CPU coverage. All 34 audio CPU
tests, all-target native Clippy with warnings denied, rustfmt and whitespace checks
pass.

Native streamed frames now submit the actual owned Progress Weather conditions
after foreground updates, with the qualified native passage/roof shelter result.
Missing shelter suppresses the snapshot and reports an input error; it is not an
invented open/dry frame. Read-only status does not replay submissions. A foreign
strike counter beyond exact JavaScript Number range is refused before conversion.
Native currently admits only its existing fixed-clear weather profile. Adding
this audio producer does not enable storms, snow or their missing visual effects.

All 39 selected integrated native audio tests and all-target Clippy pass. The
actual default-device `rust-audio-clock-smoke.mjs` run passes clear-weather frame
delivery, zero queue/voice/input errors, hold/mute/toggle/start transitions, six
footfalls and seven actual horn calls. These are callback/control checks, not
heard output or precipitation/thunder gameplay qualification. Non-clear weather,
source flash/thunder timing, device interruptions, heard-versus-visual timing and
performance remain integration/release gates. Physical remains the only handling
mode.

