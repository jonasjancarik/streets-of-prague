# Shared source audio mixer

`sop-native/src/audio/mixer.rs` implements the graph constructed by
`Sound.start` in `src/audio.ts`: nine named stereo buses, noisy-bus ANC,
the shared duck gain, master, and one compressor. The native `Voice` callback
routes actual foreground engine/tyres and one-shot bangs/city raw outputs through
this graph exactly once. Other buses have no invented source producers.

The source bus order is engine, tyres, traffic, horns, trams, city, weather,
radio, bangs. Engine/tyres/traffic/trams/city/weather pass through a 500 Hz
low shelf and the shared duck. Radio passes through the duck without ANC;
horns and bangs bypass both. ANC targets half the saved noisy-bus volume
and -22 dB shelf gain with 0.4 s time constants. Volume edits use 0.05 s.
Shelf coefficients are prepared at 1025 gain points and interpolated, so
ANC automation is numerically qualified rather than claimed bit exact.

The master starts at 0.8. Toggle uses 0.05 s, while actual playing frame
quiet updates use 0.2 s. Duck requires an explicit admitted source crash
dip (`material.duck * loud`); no collision or last-impact producer is
inferred. The source guard, cancellation, 0.03 s dip, delayed 0.25 s
recovery and 0.4 s recovery constant are retained. A caller must apply
source range, cooldown and voice admission before submitting this effect.

All timing is 44100 Hz audio time. Hold freezes the clock and retains the
compressor's six millisecond delay, matching source suspension; mute lets
the clock and master fade continue. Epoch changes reject queued old duck
events without resetting the global continuous graph. Commands use 64
fixed atomic slots, with bounded producer retries and a nonwaiting single
callback consumer; there are no callback locks, allocation or ownership
retirements. `Sound::open_with_mix(clips, volumes, anc, on)` admits saved settings
as initial node values; `open` uses source fresh settings (all one, ANC off).
Later edits use `set_mix`, `set_volume` and `set_anc`.
Typed inputs require finite admitted settings rather than accepting
NaN into DSP. There are no source effects fabricated for absent buses.

`scripts/rust-reference-mixer.mjs` extracts the actual source graph and
methods, renders 17 cases in Chrome OfflineAudioContext with GPU disabled,
all requests blocked, no game, server, output device or playback. Real
offline suspend/resume times determine automation frames and AudioParam
duck guard readings. Each bus, initial saved ANC/mute, ANC changes, volume/ANC
order, duck guard and replacement, radio duck, bypass buses, toggle and quiet
are covered. A composed source Engine/Tyres/doorShut graph feeds the actual
native interleaved `Voice` callback. This uses source seed-7 noise and a controlled
synthetic door test buffer, not a replacement shipped recording. A context state
proxy admits the source playing gate; currentTime remains the real offline clock.
The committed sparse fixture is always tested; optional full native PCM
is written only when `SOP_MIXER_PROBE_DIR` is explicitly set.

The full three-second stereo comparisons (`rust-mixer-levels.mjs`) use
K-weighted maximum 400 ms loudness windows with 50 ms hops, not RMS. The
maximum loudness delta is 0.000145 LU, maximum sample error 0.000337 and
normalized waveform error 0.000303 for the 16 mixer-only cases. Gates are 0.05 LU, correlation
0.9999, normalized error 0.005 and sample error 0.002; no gains were tuned.
Queue wrap, four simultaneous producers, lifecycle and callback allocation
and deallocation tests run without an audio device. The composed foreground/door
case differs by 0.000585 LU, maximum sample error 0.003704 and normalized error
0.005177, within the pre-existing foreground 0.3 LU / 0.995 correlation / 0.03
error gates (plus 0.03 sample-error gate). No mixer-only gate was relaxed. These are numerical
and lifecycle checks, not device loudness, game performance or audible
qualification. Compressor implementation/license are documented in
`rust-compressor.md` and `rust-audio-notices.txt`.

Existing `set_foreground_mix(engine, tyres, anc, duck)` now routes real ANC;
its legacy scalar duck argument must remain one. `Sound::duck(stamp,dip)` is
the admitted-event API, with epochs, deduplication, bounded queue outcomes and
`mix_stats`. Existing `events.set_bus_volumes` forwards bangs/city and ANC to the
shared graph. Public foreground qualification flags indicate ANC/duck/compressor
DSP capability; a missing crash producer remains missing. The old final ±0.95
limiter is removed. Output is source-shaped float audio before actual sink/device
conversion, with no fake compressor or gain adjustment. FPV shelter reflections,
full traffic/tram/weather/radio producers, native settings UI and actual device
interruption/loudness acceptance remain separate gates. Root owns those consumers.

All 21 audio CPU tests, native all-target Clippy with warnings denied, rustfmt
and diff whitespace checks pass. A broader native test run had 23 passing tests
and one unrelated local HTTP asset test rejected by sandbox socket permission
10013; this does not count as full native-suite acceptance.
