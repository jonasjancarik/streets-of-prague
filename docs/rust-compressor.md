# Source compressor kernel qualification

The isolated native compressor implements the source `Sound.start` preset:
threshold -14 dB, ratio 4, and the actual browser defaults (knee 30 dB,
attack 0.003 s, release 0.25 s). The shared native bus graph now connects it
exactly once after master gain; see [mixer routing/evidence](rust-shared-audio-mixer.md).
`Sound::foreground_qualification().global_compressor` reports that DSP capability.

The algorithm follows Chromium/Blink's
[DynamicsCompressor](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/platform/audio/dynamics_compressor.cc),
including its source soft knee, adaptive release, detector, stereo linking,
automatic make-up gain and 6 ms look-ahead. At the native 44.1 kHz internal rate,
the source float-to-integer delay is 264 frames. The [Web Audio processing
specification](https://www.w3.org/TR/webaudio-1.0/#DynamicsCompressorNode) permits
implementation differences; this qualification targets the recorded Chrome
reference, rather than claiming identical DSP across every browser.

The adapted module retains the complete upstream BSD notice. Native binary
distributions must include [rust-audio-notices.txt](rust-audio-notices.txt).
The source references were inspected on 30 November 2026. The actual reference
Chrome version and game `audio.ts` hash are stored with the fixture. Standard
Rust scalar math replaces Chromium's fdlibm calls; measured differences are
reported rather than hidden with gain adjustment.

The kernel uses a fixed 1024-frame stereo delay array and 32-frame detector
divisions. It allocates nothing, changes no buffer ownership and takes no lock
while processing/resetting. The exact source release coefficients remain written
at their original precision for review. Callback cost is bounded, but no runtime
performance result is claimed. Audio-device resampling, interruption and latency
acceptance remain separate.

## Actual source evidence

```powershell
node scripts/rust-reference-compressor.mjs .codex-attachments/audio-compressor
$env:SOP_COMPRESSOR_PROBE_DIR = Join-Path $PWD '.codex-attachments/audio-compressor'
./scripts/rust.ps1 test -p sop-native audio::compressor --locked --offline
node scripts/rust-compressor-levels.mjs .codex-attachments/audio-compressor
```

The exporter extracts the actual compressor creation/threshold/ratio statements
from `Sound.start`, then renders actual Chrome `OfflineAudioContext` output.
The browser has GPU disabled, routes blocked and no game, server, playback or
audio device. Ten controlled stereo signals cover silence, impulse, five sine
levels (including the ratio region), attack/release steps, unequal channels and
alternating sides. These are DSP test signals, not game sound producers.

The committed `compressor.json` contains actual node defaults, sample inputs and
outputs across transients and look-ahead, plus reduction values. The repository
CPU test regenerates complete inputs and verifies the sampled outputs and final
meter, so it does not depend on local PCM files. An offline context renders its
complete final 128-frame quantum while truncating the returned buffer; the meter
comparison accounts for those remaining zero-input frames.

Full local PCM comparisons give minimum correlation 0.999999999999997,
maximum normalized error 2.46e-8, maximum sample error 4.77e-7 and maximum
loudness difference below 1.6e-8 LU. Silence, impulse and alternating signals
match exactly. The gate permits 0.01 LU, correlation >=0.99999, normalized error
<=0.0001 and maximum sample error <=0.00002. No coefficient/gain tuning was used.
The K-weighted report sums stereo power and uses 400 ms maximum windows with
50 ms hop; the short silence/impulse cases explicitly use their full 200 ms
window. Results are sample peaks, not true peaks or a certified R128 meter.

Three focused compressor CPU tests pass: source defaults/output/meter, real-file
PCM generation and fixed look-ahead/stereo linking/reset/zero allocations and
frees. The file probe is optional; the committed source fixture test always runs.
Native all-target Clippy with warnings denied and rustfmt pass. Existing engine
and door tests remain separate. Production bus routing, ANC/duck and whole-mix
device/source acceptance are still open; this kernel alone changes no sound.
