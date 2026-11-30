# Source siren snapshots and retained voices

`Sound::sirens(SirenFrame)` accepts a complete, actual source snapshot. Root
owns responder/traffic producers and their identities; this slice creates no
actors, routes, dispatch or arrest behavior. An unavailable/incomplete snapshot
means no call. A genuinely complete empty list releases old voices. Rendering
visibility is not a filter on this simulation snapshot.

```rust,ignore
SirenFrame {
    sources: actual_sirens, // &[SirenInput { key, kind, x, y, vx, vy }]
    listener: SirenListener {
        x, y, // actual source listener actor px/py, not the displaced camera eye
        car_velocity, // Some only for the actual source occupied-car reference
        right, // actual view EarRight{x,z}, or None for overhead
        aloft, // actual source-normalized [0,1], not an invented flight producer
    },
}
```

Keys are caller-owned real object lifetimes, including generation where needed;
zero is valid. Kinds are Police, Fire and Ambulance. Other sound kinds do not
admit additional vehicle/handling modes. Physical remains the only handling.
`SirenSubmission` reports Queued{heard}, Held or Rejected(SirenError);
`siren_stats()` exposes resource/validation/retirement/incomplete-batch counts.
The finite native DTO is an admitted-input contract, not universal malformed-JS
acceptance. Sources are bounded to 1024, validated before ordinary RNG work;
derived invalid targets, bad random values and backward clocks are explicit errors.

The source selection is retained: strictly less than 450 m, nearest three,
stable input ties, reuse a key's voice or take the first free slot, release keys
absent from the heard list first. Source duplicate-key behavior is preserved.
The existing qualified `sop_core::interaction::distance` arithmetic is reused,
including its scaling at strict distance boundaries. The bounded insertion also
preserves original order when an older equal-distance candidate is displaced.

Slow siren phase, last audio time and random assignment are control-owned.
The three unused constructor phase draws and each fresh-key draw match source.
On a same-key kind change, the new kind's rate applies to elapsed time as in
the source. `Sound::sirens` reads the integration-owned `clock_frames()` once,
using the actual unscaled 44100 Hz software-context time. Game dt, fixed-step
counts, ride speed and in-game clock jumps do not drive the siren clock. Held
or muted source update calls do not advance this model or take new random draws;
mute still advances existing oscillator/parameter DSP beneath the master, so
unmute updates include the elapsed context time.

Each callback-owned voice preserves saw/square oscillator phases and parameter
envelopes across key reassignment/release. Source fire/ambulance two-tone and
police sweep, Doppler (343 m/s with toward speed clamped to ±40), distance/aloft
gain and lowpass, view pan and 0.1 s release are retained. They join raw Horns
before the one shared master/compressor; Horns bypass ANC/duck. Epoch/fault
retirement is explicit native application/resource policy, separate from hold,
mute and normal source key release.

The queue stages three fixed slot packets and a commit. No partial snapshot can
change a voice, including a full queue after the third staged slot. New/failing
generations retire stale pending data; no callback locks or heap allocation/free
calls occur. Three fixed voices process prepared Fourier/pan/filter tables.
Retained siren table data is 568316 bytes (about 555 KiB), excluding small control
and fixed queue state. Horns share the procedural wave-bank implementation and
their 13 graph regressions still pass. No recordings or dependencies were added.

The [Chromium oscillator processing reference](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/oscillator_handler.cc)
informed float phase increments and interpolation; native waveform agreement is
measured rather than claimed bit exact across browsers. The source
[AudioParam target convergence](https://raw.githubusercontent.com/chromium/chromium/main/third_party/blink/renderer/modules/webaudio/audio_param_handler.cc)
also matters for pitch: at render quanta, a target event converges after ten
time constants or its source exp(-10) threshold. Matching that source behavior
closed the mute-gap waveform failure without widening a gate or retuning gain.

`rust-reference-siren.mjs` executes the actual Sound.update nearest-three
statements and SirenVoice constructors/update/release with stable object keys.
Seventeen control frames match identities, constructor/fresh RNG counts, phase,
targets, strict range, ties, duplicate keys, Doppler bounds, listener motion,
aloft, kind changes and held/muted gaps. Eight real-source Chrome
OfflineAudioContext graphs cover all kinds, crossings/reassignment, kind/aloft
changes, mute/hold and Horns-bus bypass. They run CPU-only with GPU disabled,
requests blocked and no game/server/device/playback. Input traces are fixtures,
not invented native responders.

The actual interleaved native callback passes the same traces with maximum
K-weighted max-400 ms/50 ms-hop loudness delta 0.000519 LU, normalized waveform
error 0.00376 and sample error 0.000562. Gates remain the existing foreground
0.3 LU / 0.995 correlation / 0.03 normalized and sample-error limits. Source
sparse samples are always tested; optional full PCM uses `SOP_SIREN_PROBE_DIR`
and `rust-siren-levels.mjs`. Partial batches, overflow, finite-input/readiness
errors, clock reversal, hold/mute, epochs and zero callback allocations/frees
have CPU tests. All 31 audio tests, all-target native Clippy with warnings
denied, rustfmt and whitespace checks pass.

Actual responder producers/keys, native input/session wiring, device latency and
interruptions, heard-versus-visual moving scenes and performance remain integration
and release gates. The offline DSP capability does not establish those behaviors.
