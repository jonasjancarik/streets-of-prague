# Ambience asset and target checkpoint

This slice prepares the actual seven recordings and pure source gain/cutoff
targets. It does not start loops, add a Sound ambience consumer, create world
inputs, or admit native playback. The next loop slice must preserve source
constructor time, seven ordered random offsets, retained stereo filters and
hold/mute clocks before any host wiring.

`audio::ambience_bank(&AssetSource)` returns a complete `AmbienceBank` or an explicit
per-recording readiness error. The canonical order is crowd, crowd2, traffic, night,
blackbird, garden, morning, matching `Object.keys(AMBIENCE)` and the source
`Promise.all`. Any read, decode, metadata, format or resource failure yields no
partial bank; game readiness is separate. No RNG is consumed during decoding.
Recording frames are immutable interleaved stereo in one Arc allocation; no extra
mono copy is kept. The existing generic 30 s clip loader and dependencies are
unchanged. Existing recording provenance and CC BY/CC0 notices remain in
[public/audio/SOURCES.md](../public/audio/SOURCES.md); packaging must retain them.

The qualified current profile is 44100 Hz stereo with one positive, 1x-rate MP4
edit. Other layouts/rates/resampling remain explicit UnqualifiedFormat/Gapless
gates. Rodio/Symphonia's default gapless setting did not apply this bank's parsed
edit list: crowd produced 2206720 frames instead of Chromium's 2205000. Decode
therefore explicitly disables automatic gapless trimming, then applies the actual
validated edit once. No hardcoded 1024-sample trim or guessed tail duration is used.

The bounded metadata reader handles mvhd/mdhd/elst versions 0/1 and checked box
ranges, 32/64-bit lengths, timescales and integer rational conversion. It rejects
unsupported/ambiguous edits, nonpositive media time, non-1x rates, zero timescales,
multiple tracks/edits, fractional sample conversions, truncated headers/ranges,
overflow and excessive boxes. It is a narrow profile reader, not a general MP4
demuxer. Parsing follows fixed container levels with at most 4096 siblings per
scan, without recursion. The AAC decoder stays the existing library.

All current movie/media timescales are 44100 and actual media-time offsets are
1024; that is a measured property of these assets, not a decoder constant:

| Recording | Edited stereo frames | Raw decoded frames | Trimmed trailing frames |
| --- | ---: | ---: | ---: |
| crowd | 2205000 | 2206720 | 696 |
| crowd2 | 1764000 | 1765376 | 352 |
| traffic | 1984500 | 1985536 | 12 |
| night | 2205000 | 2206720 | 696 |
| blackbird | 2646000 | 2647040 | 16 |
| garden | 1124550 | 1126400 | 826 |
| morning | 1984500 | 1985536 | 12 |

Source exact durations are 50, 40, 45, 50, 60, 25.5 and 45 seconds. The current
13,913,550 stereo frames occupy 111,308,400 PCM bytes (about 106.15 MiB), plus small
owners/metadata. Limits are 4 MiB encoded per clip, 16 MiB encoded per bank, 90 s
decoded per clip and 128 MiB retained PCM per bank. The remaining PCM budget is
checked from edit metadata before allocating a candidate recording. The encoded
limit applies after the source-owned read; adapters retain their own read budgets.

Transient costs are separate: Vec-to-Arc conversion can temporarily keep one
extra clip's PCM, so a conservative current-corpus PCM bound is 132,476,400 bytes,
excluding codec/allocator state and source-owned encoded reads. The budget-level
bound is 128 MiB plus one 31,752,000-byte maximum clip during conversion. Keeping
two complete current banks would retain 222,616,800 PCM bytes; an overlapping
replacement also has that conversion/read cost. These are arithmetic bounds, not
measured RSS. This checkpoint adds no old/new loop ownership or hot-swap policy.

`audio::ambience_targets(SourceAmbienceFrame)` returns seven owned gain/cutoff
targets in canonical order. Required fields are actual busy, hour, rain, snow,
road, aloft, shelter and optional `BirdSeason{fresh,dry,cold}`. Normalized fields
must be finite in [0,1], hour finite with exact source span/modulo24 behavior, and
finite shelter is source-clamped. Actual native season must be supplied; `None`
is only the source's explicit legacy-summer compatibility behavior. No busy,
road, weather, season, clock or helicopter owner is invented here.

Targets retain source log-scale bird quietness, dawn/day/dusk/night spans, source
season factors and max(rain,snow), crowd power curve, side-street muffling,
aloft attenuation/cutoff and passage .68/2300 Hz behavior. They are unsmoothed
target values: eventual loops must apply source gain tau2 and filter tau1 on the
actual audio context clock, after Weather and before the existing shared City
mixer path. The pure helper allocates/frees nothing per call; live spatial input
preparation remains a separate readiness gate.

`scripts/rust-reference-ambience-audio.mjs` runs the actual Ambience constructor/
update and soundmix helpers, recording seven constructor draws/offsets and 516
target cases. Cases cover busy thresholds, negative/multiple-day hours, source
legacy None, spring/late-summer/winter curves, rain/snow, road, aloft and shelter.
It also uses real Chromium decodeAudioData for each original m4a file, preserving
true stereo, exact edited lengths, source/PCM hashes and sparse waveform samples.
The CPU-only browser has GPU disabled, blocked requests and no game/server/device
or playback. Source/native raw PCM and native edit metadata stay in ignored local
evidence; hashes and sparse/target fixtures are committed.

Native AAC agrees with every source frame count/layout. Full decoded-recording
comparisons show maximum K-weighted max400 ms/50 ms-hop loudness difference
0.000000756 LU, normalized waveform error .00000787 and sample error .000105.
This is decoder qualification, not yet an ambience loop/mix comparison. Optional
PCM export uses `SOP_AMBIENCE_PROBE_DIR`; the comparator is
`scripts/rust-ambience-audio-levels.mjs`. All 42 audio CPU tests, all-target native
Clippy with warnings denied, rustfmt and whitespace checks pass, including malformed
metadata, resource limits, all-or-none failure and allocation-free pure targets.

Retained loop DSP/start-offset scheduling, full shared-City mix agreement,
actual live inputs, native/device lifecycle, spatial moving scenes and performance
remain open integration/release gates. Physical remains the only handling mode.
