# Source tram recording bank

This is the worker-only asset checkpoint before retained tram DSP and actor
integration. It uses the actual nine `LOOPS`/`ONCE` recordings in audio.ts. No
Sound constructor, context attachment, RNG, mixer route, main/core producer,
fake tram, device or native scene is added. The module is currently declared
under cfg(test) in audio.rs so its CPU preparation tests compile independently.

`audio::tram::recordings::bank(&impl AssetSource)` returns an all-nine `Bank` or
an explicit per-clip `Error`. `decode(Name, Vec<u8>)` prepares one recording for
tests/worker composition; an individual Recording is not full-bank readiness.
Bank owns one immutable mono Arc per recording, with borrowed sample access and
native edit/format metadata. Source Sound creates four voices only after all
nine fetch/decode promises succeed. Native preparation is sequential to bound
working memory; it does not claim source concurrent-download completion order.
Pending is an unfinished preparation task, distinct from terminal Read errors
and unsupported/malformed formats/edits. No bank is attached here.

## Actual current profile

| Name | Encoded bytes | Original rate | Frames prepared at 44.1 kHz |
| --- | ---: | ---: | ---: |
| roll.wav | 352878 | 22050 | 352800 |
| motor.wav | 160078 | 32000 | 110250 |
| squeal.wav | 96078 | 32000 | 66150 |
| bell-1.m4a | 27063 | 44100 | 77175 |
| bell-2.m4a | 13613 | 44100 | 46305 |
| bell-3.m4a | 15424 | 44100 | 52921 |
| depart-1.m4a | 172193 | 44100 | 617400 |
| depart-2.m4a | 84398 | 44100 | 304290 |
| arrive.m4a | 104541 | 44100 | 374850 |

All recordings are mono. The WAV files use bounded RIFF PCM16 with actual frame
counts 176400/80000/48000. Unknown chunks are bounded and skipped; ambiguous
fmt/data chunks, truncation, changed channels/rate/size, non-PCM16 profiles and
excessive chunk counts reject. Chrome's actual PCM16 conversion uses an f32
positive reciprocal32767 and negative reciprocal32768, rather than uniformly
dividing by32768. Original-rate full source PCM provides the independent check.

AAC uses the existing narrow shared MP4 reader: one audio track and positive 1x
edit, actual movie/media timescales 44100, priming 1024 and exact named edit frames.
Rodio/Symphonia decodes with gapless=false; the validated edit is applied once.
No empty/multiple/fractional/changed edit or stereo fallback is guessed.

## Resampling provenance and proof

The oracle observes Chrome 158.0.8127.89, actual CDP revision
`1de57fa19722fa6d6841d4f596c394d015580656`. That exact revision's
[AudioBus conversion](https://chromium.googlesource.com/chromium/src/+/1de57fa19722fa6d6841d4f596c394d015580656/third_party/blink/renderer/platform/audio/audio_bus.cc)
selects `media::SincResampler` with request_frames 64 for its backwards-compatible
32-tap kernel. The worker conversion adapts the exact revision's
[SincResampler](https://chromium.googlesource.com/chromium/src/+/1de57fa19722fa6d6841d4f596c394d015580656/media/base/sinc_resampler.cc):
33 Blackman-windowed sinc phases, f32 coefficients, zero-padding and virtual
source-index arithmetic. The first block has 48 usable input frames; later blocks
have 64. Immutable indexing replaces overlap copies without changing that phase
arithmetic. Safe scalar summation can differ from Chrome SIMD by float rounding.
Only bounded mono 22050/32000->44100 conversion is admitted. This is neither a
generic resampler nor audio-callback work; it adds no dependency or unsafe code.

The implementation and observed browser revision match. Current Chromium main
`0443b53575085767e453150590e8d77395210c5d` was read first, then the actual158
revision was separately verified; main alone was not treated as browser proof.
Copyright 2012 The Chromium Authors and the exact root BSD license (Copyright 2015)
are retained in sinc.rs and docs/rust-audio-notices.txt. The existing Google2011
and2013 compressor/2x notices cover different adaptations. The integration owner
maintains public README/package credit wording and copies the complete notices.
Existing recording licences/credits stay in public/audio/SOURCES.md and README.

`scripts/rust-reference-tram-bank-audio.mjs` extracts the actual source bank
names/order and decodes all nine files in a blank GPU-disabled headless Chrome
OfflineAudioContext. All network routes abort; no playback/game/device occurs.
It records encoded and PCM hashes, source revision, durations, original WAV-rate
PCM and sparse checks in rust/tests/fixtures/tram-bank-audio.json. Full PCM stays
in the lane's ignored .codex-attachments/audio-tram-bank directory.

`SOP_TRAM_BANK_PROBE_DIR` exports fresh native PCM. Full comparison uses
`scripts/rust-tram-bank-audio-levels.mjs`: same repository K-weighting convention,
mono max 400ms/50ms hop and sample peaks; no true-peak/device or gain adjustment.
All 9 recordings pass. WAV max sample error is 1.1921e-7 and normalized error is
1.05–1.14e-7. Across AAC, worst max sample error is2.090e-5 and normalized error
6.518e-6. Largest loudness difference is 1.088e-6 LU. WAV full max error gate 1e-6;
AAC max error 2e-4 (the existing qualified decoder sparse tolerance), normalized
error 2e-4, correlation>=.999999 and |delta|<=.001 LU. By comparison, naive linear
SRC gives the squeal normalized error .07270/max .03758 and remains unqualified.

## Bounds and ownership

Admission caps: 512KiB encoded/clip, 2MiB encoded/bank, 16s decoded/clip, 16MiB retained
PCM/bank. All source frame counts must match the named current profile. Actual
corpus: 1,026,266 encoded bytes; 8,008,564 retained PCM bytes. Kernel scratch is 4224
stack bytes. Current owned PCM peak during sequential preparation is 9,507,964
bytes, including Vec-to-Arc conversion while earlier recordings remain owned.
The WAV original-rate/input/output conversion and each AAC decoder also have
worker transients. Codec/allocator workspace is additional and not mislabeled
as retained PCM. AssetSource.read owns a preexisting transport allocation: native
Assets bounds it at 64MiB before this 512KiB admission check. A caller needing a
tighter transport peak must supply its own bounded reader; this module does not
silently change the shared asset-source contract. Old/new bank overlap adds the
old 8,008,564 bytes to the preparation peak; another context has its own costs.

Tests cover actual-source sparse/full PCM, original WAV conversion, source names
and metadata, all-nine success, actual terminal failure without partial Bank,
aggregate encoded exhaustion before later decode/read, per-clip/PCM caps,
truncated/ambiguous WAVs, wrong recording/edit/priming, and unsupported resampler
rates/nonfinite/oversized inputs. This asset slice claims no tram-loop/event DSP,
source clack generation, native transport producer, live attachment or Stage 8
completion. The approved next checkpoint retains four voices and scheduled tails
and will separately qualify their source clock/RNG/order through the shared mixer.

Validation: all 82 selected native audio/lifecycle tests (including six new tram
bank/resource tests), strict all-target native Clippy and all nine full PCM
comparisons pass. Original-rate WAV conversion is byte-identical to Chrome PCM
across all 304400 samples. No gain, device or native performance claim is made.
