# Source foreground horn and bicycle bell

`Sound::horn(held, HornKind)` accepts actual source input calls, with Car, Heavy,
Moto and Bike kinds. It does not inspect Game snapshots or add a keyboard handler.
Root owns main.ts's actor/kind selection: bike before moto, then spec.heavy,
otherwise car. Source tram driving rings its transit bell separately and a
helicopter does not select this car horn. Supporting a sound kind does not admit
an unsupported vehicle body or handling mode. Physical remains the only handling.

Native streamed play now maps Q press/release and the opt-in horn command through
the same source honk input boundary. Actual on-foot presses release instead of
becoming an occupied-car horn. Leaving the car, focus loss, occlusion and suspend
release held input. M maps the source sound toggle; it does not fabricate a horn
release just because the master is muted. Status reads do not repeat input calls.
The earlier bounded viewer retains its diagnostic Q camera shortcut. All currently
admitted four-wheel bodies are ordinary source cars; Heavy sound capability does
not invent a heavy gameplay chassis. Trams, traffic toots, scare-ahead responses,
helicopters and genuine live bikes remain their own integration gates.

The real default-output callback scene passes six FPV footfalls and seven horn
input/release calls, including normal timed entry/exit, repeated press, held-context
release and zero queue/bell overflow. The new controls caption is inspected in
normal overhead and eye-height captures. All 31 selected audio/native-producer
CPU tests, strict native Clippy and shared Wasm checks pass. These are correctness
checks, not hardware loopback/loudness, full device interruption or FPS evidence.

The source lazy Horn singleton has two saw notes (car 415/523 Hz, heavy 262/330,
moto 620/780), a 2600 Hz lowpass with Q 0.7 dB, and 95 Hz sine amplitude modulation
with base 0.85/depth 0.15. Frequency targets use 0.005 s; horn gain 0.16 rises
with 0.012 s and releases with 0.05 s. Off/held-context calls release an existing
singleton and can update its kind; they do not create an absent singleton.
An active false call does create the source silent singleton. Duplicate calls
preserve phase and do not reschedule targets.

The bike path rings only on a rising press. It preserves the actual source
early-return quirks: kind/continuous-note/gain fields do not change in that path,
so switching a held car horn straight to held bike neither rings nor releases
the car tone. A bike release follows the normal branch. These are source
fixture outcomes, not an invented gameplay transition. Each ding has sine
notes 2350/3130 Hz, an exponential 0.0001-to-0.22 attack at 4 ms, decay to
0.0005 at 0.9 s, and oscillator stop at 1 s. Bell tails survive key release.

Both outputs route into raw Horns, then the single shared master/compressor.
Horns bypass noisy-bus ANC and duck as in the source. Actual context hold
freezes them; mute advances them beneath the master. Muting alone does not
invent a horn release input. A real horn call while muted takes the source
inactive release branch. Source epoch retirement remains the explicit native
application policy, separate from ordinary hold/mute.

Preparation retains 544828 bytes (about 532 KiB) of sine, Fourier saw bands,
pitch weights and procedural bell tables. There are no recordings or new assets.
Wave preparation uses the source-compatible band layout/normalization compared
with [Chromium's periodic-wave implementation](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/periodic_wave_handler.cc).
Interpolation is numerically qualified, not claimed identical across browsers.
The source [oscillator scheduling path](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/oscillator_handler.cc)
also has a positive fractional-frame start boundary when context seconds
round-trip infinitesimally above an integer frame. Prepared delayed bell phase
and lazy singleton start handling preserve that measured reference behavior;
gain automation keeps advancing on its audio clock. No gains were retuned.

One retained singleton and 16 fixed bell cursors feed a bounded 64-packet safe
numeric queue. The callback uses prepared wave/filter data with no per-sample
trigonometry, logs, powers, allocation, free calls or ownership retirement. Queue
full is `HornSubmission::Full` and explicitly retires the failed generation so a
lost release cannot leave a stuck horn. Bell capacity drops a new tail and
increments `bell_full`; resource overflow is not source gameplay behavior.
`horn_stats()` exposes queue/bell/retirement counts. Source calls return Queued,
Unchanged, Inactive or Full. Device/host input wiring remains root-owned.

`rust-reference-horn.mjs` executes actual Sound.horn/Horn/ding source methods.
Recording nodes supply 27 exact control outcomes, including lazy/inactive and
bike branches. Thirteen actual-source CPU Chrome OfflineAudioContext graphs
cover all kinds, overlaps, kind switching, late starts/fractional boundaries,
ANC/duck bypass, mute/release and hold/pending release. The real native
interleaved Voice callback renders those same cases. It is audited for zero
allocation/deallocation through event submission, mixed playback and odd held
silence gaps; queue overflow, bell capacity and epochs have separate CPU tests.

Full stereo K-weighted max-400 ms/50 ms-hop comparisons have maximum loudness
delta 0.000487 LU, normalized waveform error 0.00755 and sample error 0.003073.
They pass the established foreground 0.3 LU / 0.995 correlation / 0.03 normalized
error gates plus 0.03 sample error. The shared wave-bank regression now measures
maximum sample error 0.003075 with the same other gates. Sparse source samples are always tested; full
native PCM is opt-in with `SOP_HORN_PROBE_DIR`, compared by `rust-horn-levels.mjs`.
All 28 audio CPU tests, all-target native Clippy with warnings denied and rustfmt
pass. There was no game, live sound device, playback or performance measurement.
Other-driver toots, sirens, transit bells and the rest of Stage 8 remain separate
event/producer/DSP acceptance slices.
