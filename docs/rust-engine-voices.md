# Source procedural engine voices

The native direct foreground graph now covers the actual source `PETROL` and
`ENGINES` entries: diesel, three-cylinder, van, flat6, V8, electric and motorcycle.
Bike engine silence is explicit. The existing `ForegroundFrame`, `ForegroundCar`
and `Sound` host facade remain compatible; no native host/main/world wiring is
changed by this slice. Physical remains the only gameplay handling mode.

`engine_kind(type,variant)` retains actual variant-before-type selection and the
source fallback. An engine latches its selected spec/voice for the actual car
lifetime, while reading live `car.spec.vmax`. Changing the same car's variant
does not silently recreate a source engine; exiting/entering or a genuinely new
car key does. Constructor `update(0,0)` still precedes the actual frame update.
Audio readiness does not admit an unsupported vehicle body or movement system.
SPORTY and recorded KONA remain test-page voices, with no invented gameplay mode
or fallback to recordings.

All variants use their exact source idle/redline/cylinder count, gears, roughness,
harmonics, distortion curve, tone/intake levels, shift thresholds, clutch and
blip constants. The intake is shared noise through a source bandpass (linear
Q 1.2), added **after** the harmonic/sub waveshaper and before the engine tone.
The V8 triangle sub-octave enters the shaper with its source gain. Pitch wobble
modulates the main and sub oscillator frequencies by the same absolute amount.
The native triangle approximation and lookup/resampling details are assessed
against browser output; no claim of exact PCM identity is made.

Electric AVAS retains all six detuned notes and their gains, the lowpass, pulse
oscillator, swell/depth envelopes, source pitch rise, 20–30 km/h fade and reverse
behavior. It bypasses the main engine output gain but shares the engine bus.
It begins from actual source node defaults and follows source smoothing; there
is no artificial startup mute or retuned gain. Both engine and hum gain release
with the source 0.08-second target and stop after 0.6 audio seconds.

Preparation retains about 2.18 MiB across all eight shared voice tables, curves,
noise and filter tables, independent of live car count. The existing 16 fixed
engine/tail slots bound the graph, including at most 96 AVAS note oscillators.
The control packet remains a fixed atomic-word SPSC handoff (64 packets).
Per-frame code uses no allocations, frees, locks or table preparation; the
callback uses no per-sample trigonometry. Tables stay owned through device sink
shutdown. Existing queue/voice overflow and epoch/drop behavior remain explicit.

`foreground_qualification().other_engines` is now true for these source direct
voices. ANC, duck and the global compressor remain false, and requesting those
unimplemented foreground effects still rejects explicitly. This does not qualify
the complete source mixer or soundscape. Shared-bus mixer work is a separate
slice; an approximate limiter is not compressor parity.

The actual-source exporter/PCM reproduction commands are in
[rust-foreground-audio.md](rust-foreground-audio.md). The updated fixture contains
1657 actual source drivetrain/target steps, including every variant's gears,
braking/downshifts, live vmax, same-car voice latching, all AVAS targets and a
source bike/no-engine case. Every recorded target and drivetrain field matches
bit-for-bit. The 80 source tyre cases remain unchanged.

The CPU-only Chrome `OfflineAudioContext` suite renders 44 direct graphs with
the same injected noise. It covers idle, throttle, reverse, high revs for every
voice, the prior PETROL/squeal baseline, AVAS values immediately around 20 and
30 km/h, and transitions between actual lifetimes. No page/game/server, network,
GPU, playback or sound device is used. Source and native mono bus outputs are
measured before master/ANC/duck/compressor with the existing sound-skill method.

| Voice | Source idle max LUFS-M | Source throttle max LUFS-M | Largest absolute native difference in those cases |
| --- | ---: | ---: | ---: |
| PETROL | -46.653 | -38.575 | 0.011 LU |
| Diesel | -44.749 | -37.718 | 0.009 LU |
| Three-cylinder | -47.613 | -39.455 | 0.014 LU |
| Van | -47.121 | -39.265 | 0.012 LU |
| Flat6 | -44.396 | -37.231 | 0.003 LU |
| V8 | -42.874 | -36.859 | 0.002 LU |
| Electric | -45.229 | -43.515 | 0.011 LU |
| Motorcycle | -47.877 | -37.751 | 0.015 LU |

Across all 44 renders the largest loudness difference is 0.01463 LU, minimum
waveform correlation 0.999704 and maximum normalized RMS error 0.024334. These
pass the pre-existing 0.3 LU / 0.995 correlation / 0.03 normalized-error gates,
with no gain tuning. Local `levels.json` retains browser/source/PCM hashes and
full per-case results. Native internal rendering and the offline comparison use
44.1 kHz; actual device resampling/latency remain an integration acceptance gate.

All 13 native audio CPU tests pass. The callback allocation/free audit now cycles
through every procedural voice, including AVAS. Muting still preserves engine
phase and drivetrain, holding freezes the audio clock, and existing bounded
overflow/drop tests pass. All-target native Clippy with warnings denied and
rustfmt pass. No live device/game or performance measurement ran.
