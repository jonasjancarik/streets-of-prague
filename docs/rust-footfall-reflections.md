# Source footfall passage returns

Native recorded footfalls now have the exact source `Sound.footfall` send
topology: dry gain to City and, only for the trigger's shelter greater than
0.01, dry gain times that fixed shelter to one shared 3100 Hz lowpass, Q 0.7 dB.
Two nonfeedback returns follow: 31 ms at gain 0.21/pan -0.3 and 74 ms at gain
0.13/pan +0.3. Both return to raw City, before the one shared ANC/duck/master/
compressor graph. Later shelter changes do not change an active footfall send.
The shared LP and delay histories persist between admitted footfalls.

Readiness is per instance: `sound.footfall_reflections_ready()` checks the
actual decoded footfall bank is ready and mono. The caller still supplies
`FootfallInput.reflections_ready`; sheltered stereo banks explicitly reject
before RNG, even if the caller passes true. Source FPV-only gait, real footing,
the previous shelter latch, unknown roof coverage and other admission gates
remain the integration owner's responsibility. Shelter must be the finite
source-normalized [0,1] latch; malformed out-of-range values reject before RNG.
No geometry, TPV contact, crash or splash event is inferred by this backend.

The actual `public/audio/footfalls.wav` is mono, 24000 Hz, SHA-256
`3a496b76ebd1065ca0dae73b4c5757847bd0f4bbb8bcc39983405c3b3a9ad6cf`.
The exporter records that identity with each fixture. A hypothetical stereo
bank is not qualified: shared Web Audio nodes change channel behavior after
the last source ends, while the retained native graph has fixed channels.
The failed extension is preserved in `reflections-stereo-held.json`: normalized
error 0.0138854, sample error 0.00390355. This is not a widened passing gate.

The DSP allocates one retained 3266-frame stereo delay ring (26128 bytes) and
prepares LP/pan coefficients before the callback starts. Two fractional taps
use source float AudioParam values. Callback work is bounded by the existing
16 voices, two filter channels and two delay returns; there is no feedback,
heap allocation, deallocation or callback ownership turnover. The existing
bounded event packet gains one numeric trigger-send word. Source BufferSource
float coercion and physical-buffer-end extrapolation were also corrected,
using [Chromium's processing implementation](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/audio_buffer_source_handler.cc)
and actual browser output as the reference.

`rust-reference-reflections.mjs` executes the actual source footfall body,
PASSAGE_SOUND and shared City mixer in CPU Chrome OfflineAudioContext, with
GPU disabled, requests blocked and no game/server/device/playback. Eight
qualified mono cases cover threshold boundaries, changing shelter, overlaps,
step/land/material banks, old-bank fallback, 24 kHz input and ANC. The ninth
stereo case is source evidence plus a native rejection test. Controlled test
banks isolate DSP; these fixtures do not assert identical browser/native asset
decoding or hardware resampling. `rust-reflection-levels.mjs` compares full
stereo PCM with K-weighted maximum 400 ms loudness windows/50 ms hops.

Qualified cases have maximum loudness delta 0.000037 LU, sample error
0.000000474 and normalized waveform error 0.00000803. Gates stay 0.01 LU,
correlation 0.99999, normalized error 0.0001 and sample error 0.00002. The actual
interleaved Voice callback is audited for allocation and free calls throughout
trigger submission, overlaps, dry/return processing and the shared mixer.

This commit retains the earlier native generation-drop policy on pause/mute,
which clears voices and LP/delay history. That is a known source lifecycle
divergence, not tail/hold parity. Exact source hold/mute/tail correction is a
separate slice; epoch retirement remains explicit. Device interruptions,
source stereo channel collapse and full Stage 8 acceptance stay open.
