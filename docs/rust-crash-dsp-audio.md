# Retained source crash DSP and Sound facade

The backend now implements both recorded crashes and the source procedural
fallback, using the existing shared noise and Bangs/duck/master/compressor graph.
It is qualified by CPU OfflineAudioContext comparisons. No native collision
producer, game launch, playback, device run or performance measurement is added.
The source event/listener contract and current mono AAC profile are documented in
[the crash control/recording notes](rust-crash-audio.md).

## Integration boundary

`Sound::crash(CrashInput, CrashListener) -> CrashSubmission` accepts copied actual
source event and listener-time state. `Queued` exposes selected recording name,
whether it was ready, and part count. `Suppressed` exposes the source gate reason;
`Rejected` exposes native resource/control failure. It reads the actual software
context clock once after the source running/on/distance guards. Playing is not a
crash guard. There is no transport stamp deduplication or scene-epoch rejection.
Native exact sample-frame inputs are bounded to <=2^53 and a monotonic clock;
invalid clocks reject before recipe random draws or publication.

`CrashClip` enumerates the existing 13 recordings. The off-thread
`prepare_crash_recording(source, name)` returns `PreparedCrashRecording`, admitted
through `Sound::attach_crash_recording`. Each name publishes once independently.
An empty/partial bank still uses the exact source selection followed by procedural
fallback if that selected clip is missing; readiness never substitutes another
clip. `crash_stats()` and `crash_retained_pcm_bytes()` expose resource outcomes
and actual retained decoded bytes. No asset reader runs on the callback.

One crash control/context is constructed from `foreground.noise()` and the shared
mixer. This initialization reads no clock and consumes no RNG. `set_state` keeps
the actual context running/on inputs; ordinary `begin_epoch` retains crash tails,
cooldowns and already admitted automation. `_sink` remains the first Sound field,
so actual sink shutdown precedes owner destruction. Native main/core remain
unchanged. `last_impact`, damage totals and end-of-tick actor positions are not
qualified substitutes for the real source producer.

## Atomic resource admission and ordering

The crash producer uses the existing mixer command queue, so its activation and
required duck automation occupy one command in the same order as volume/ANC
changes. There is no second independently accepted duck publication. The original
transport-stamped `mixer::Control::duck` remains available for its existing users;
the source crash command ignores its Playing/epoch/dedup policy.

Source six-voice suppression still commits both-key cooldown writes and end-list
pruning before returning, with no recipe RNG. Otherwise the producer reserves one
of 16 physical slots, one of four pending crash publications and a mixer queue
position **before recipe RNG**. Full admission rolls back without drawing or
changing source control state. The reservation closure always publishes a numeric
command; an invalid injected RNG result or unwind publishes an inert command,
returns a typed failure and releases native reservations. Injected random state
itself is not rewound. Source's actual Math.random does not have those failure
modes.

Prepared part/filter/envelope values are copied into fixed atomic numeric slots.
The mixer queue's release/acquire publication makes the complete slot visible.
The callback activates that slot and its source duck together, then mixes raw
stereo crash output into Bangs before bus gains/compression. The slot is exclusive
until the callback returns it to Free. All mutable filter/phase/envelope history
is callback-owned; all PCM/noise owners are retained for the context lifetime.
No callback path clones/drops PCM or changes Arc ownership.

The original source end-list timestamps govern six-voice admission. Physical DSP
slots have a **separate** retirement bound: grain filter tails use the primary
[Blink complex-pole TailFrame bound](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/platform/audio/biquad.cc),
including its 1/32768 threshold and 30-second maximum; quantum margins, the complete
resampler finite response and the final air-filter tail are retained conservatively.
This is not a claim about the browser garbage collector's exact node disposal
instant. Tail retention can therefore produce an explicit native `SlotsFull`
after the source end list has expired. Tests demonstrate that distinction and
reuse every slot after retirement; tails are not truncated at source `end`.

## DSP and clock details

Grains retain their own LP/HP/BP state and source Q interpretation; low/highpass Q
is in dB, bandpass Q is linear. Noise offsets preserve fractional frames for
nonintegral playback rates. Recorded rates and AudioParam values retain source
Float32 rounding. Tones use the source oscillator table-frame phase increments.
Linear attacks and exponential gains/pitches retain event times and endpoint
rounding; exponential multipliers are prepared on the producer. Continuous steady
samples use multiplication, not per-sample exp/log. Activation/late-clamp work is
bounded by the fixed part capacity.

The blow's asymmetric 1,025-entry source curve runs through the actual two-times
upsample/shape/downsample topology, using the primary
[Blink UpSampler](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/platform/audio/up_sampler.cc),
[DownSampler](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/platform/audio/down_sampler.cc)
and [WaveShaper](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/wave_shaper_handler.cc)
kernel behavior. The retained implementation uses scalar convolution instead of
Chromium's vector convolution. Both the source curve and source 2.2/.65 gains are
unchanged. The Google 2013 BSD notice is retained in the module and notice file;
binary packaging must include it alongside the existing compressor notice.

The actual-source oracle exposed a first-quantum
[OscillatorHandler](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/oscillator_handler.cc)
behavior: its a-rate frequency array begins at index zero even when output starts
partway into a quantum. The initial 440Hz value can therefore be used briefly.
Constant tones beginning exactly at a following quantum have a distinct fractional
start phase. These measured behaviors are preserved rather than correcting the
source pitch/phase.

Forced late activation starts each buffer at its original offset without history
catchup. Actual creation time clamps source start and AudioParam timestamps;
envelopes/pitch preserve their remaining source endpoints. Whole-frame floating
roundoff is snapped before scheduling. Already-past stops produce no new voice.
Duck recovery retains original source t+.25, clamped to actual activation time.
Hold freezes frames, sources, filters, resamplers, envelopes and compressor.
Mute keeps them advancing under the source master fade. Ordinary scene epochs
retire neither these voices nor their source crash automation.

## Bounds and CPU evidence

Numeric slot storage is 476,288 bytes; the 16 retained event states total 632,576
bytes on current x64. There are <=128 part records/event (the derived source
recipe branches have a conservative maximum 97), four pending publications and
16 physical events. The immutable shared prepared data adds one 4,096-sample
sine table, source curve and resampler kernels; existing 88,200-sample foreground
noise is shared. Recording PCM caps and decode peaks are separate in the recording
notes. Temporary new-event/packet reconstruction uses fixed stack data; no callback
heap is used. Final context/owner destruction occurs outside the frame audit.
These are per-context caps: overlapping old/new Sound owners add their respective
bank and retained DSP costs until shutdown. No implicit bank/context replacement
or global process-memory cap is claimed.

The unique scripts export actual source behavior without running a game or server:

```powershell
node scripts/rust-reference-crash-dsp-audio.mjs
node scripts/rust-reference-crash-callback-audio.mjs
$env:SOP_CRASH_DSP_PROBE_DIR = Join-Path $PWD '.codex-attachments/audio-crash-dsp'
$env:SOP_CRASH_CALLBACK_PROBE_DIR = Join-Path $PWD '.codex-attachments/audio-crash-callback'
./scripts/rust.ps1 test -p sop-native audio::crash --locked --offline
node scripts/rust-crash-dsp-audio-levels.mjs
node scripts/rust-crash-callback-audio-levels.mjs
```

Chrome 158 reference: two full 2x kernel probes and 62 raw crash graphs cover all 13
kinds, recorded/fallback paths, isolated branches and forced late/past creation.
Kernel full-PCM maximum error is <0.000000477. Eleven complete source
Sound.crash/main-listener/mixer graphs cover independently ready partial banks,
interleaved settings/duck, cooldowns/source cap, mute/hold/epoch and late activation.
One graph is compared through the real native `Voice` iterator. A controlled .04
Engine-bus noise bed makes duck/compressor behavior observable in the others;
it is test input, not a new engine or gameplay producer.

Complete-callback ordinary cases have maximum sample error 0.000122. The deliberately
forced approximately 50 ms late case remains visibly less exact: maximum error 0.01364,
normalized error 0.01127 and loudness delta 0.002511 LU. It passes the unchanged
agreement gates (.3LU, correlation>=.995, normalized/sample error<=.03); these
measurements do not imply bit-identical late audio. K-weighting/maximum 400 ms/50 ms hop
and sample-peak checks apply to offline PCM. No gains were tuned, and no hardware
loudness, interruption or native real-time performance claim is made.

Focused tests additionally cover cross-thread numeric publication, all resource
limits, invalid RNG/unwind inert packets, source cap writes despite native resource
pressure, callback activation, separate end-list/filter-tail retirement and 32
events with zero allocation **and zero frees** across callback/hold/mute/epoch work.
All 59 native audio tests, including existing engine/tyre/door/footfall/reflection/
horn/siren/weather/passing/ambience/compressor routes, pass together; strict
all-targets Clippy also passes. The later bounded native car-contact producer and
actual recorded impact/save/resume receipt are documented in
[recorded native impact](rust-crash-audio.md#recorded-native-impact-checkpoint-30-november);
complete actor coverage and hardware loudness remain separate.
