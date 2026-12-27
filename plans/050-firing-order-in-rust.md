# 050 · Firing Order in Rust

<!-- read_when: changing player engine synthesis, the foreground audio graph or vehicle sound presets -->

**In progress · All 27 presets verified offline · Native integration next**

## Goal

Test [Firing Order RS](https://github.com/jonasjancarik/firing-order-rs)
as the player's engine voice in native Rust. Start with the Schade Avanta 1.9 D.
Can we hear the diesel settle at idle, the turbo spool as we pull away and the
engine unload on a shift, without drowning out a tram or missing an audio deadline?

Keep the current synthesizer as the default until the comparison passes. Limit
live simulation to the player's combustion engine. Leave passing traffic, electric
motors, horns, tyres, road surfaces and the TypeScript game unchanged.

## 1. Reference and Rust port — complete

The standalone `firing-order` crate lives in
[jonasjancarik/firing-order-rs](https://github.com/jonasjancarik/firing-order-rs/commit/c86a01f920b5f0dea3e1315914e0fe0ec3c0f7b6).
Its first commit is a direct child of [Meenic's v1.3.0 release](https://github.com/Meenic/firing-order/commit/1ac83c18551f7cf099feefebb1ff24f5e97ce1d9).
The fork tracks the verified base in `rust/UPSTREAM_REV`. For updates, compare
upstream against that revision, refresh presets and repeat verification in
the fork before changing the game's dependency pin.

- All 27 presets run in pure Rust. The host supplies RPM, throttle and cut.
  The C++ harness is only used for reference tests.
- On Windows x64, all 27 five-second exterior stereo renders matched C++
  exactly at 48 kHz PCM16 across 12,960,000 channel samples. The separate
  11-second TDI drive also matched. See the [comparison report](https://github.com/jonasjancarik/firing-order-rs/blob/c86a01f920b5f0dea3e1315914e0fe0ec3c0f7b6/rust/COMPARISON.md).
- The 96 kHz simulation feeds 48 kHz `Engine` output. `MixerEngine` converts
  it to 44.1 kHz. Rust tests cover filter response, clock ratio, reset and
  uneven buffer sizes. Both voices include exterior reflections, automatic
  gain and limiting. Cabin sound and starter sequences remain outside the port.

## 2. Capture the game baseline — open

The reference runs used synthetic controls. Capture a real Avanta drive
with warm idle, launch, partial and full load at the same RPM, upshift,
cruise, lift-off, downshift and braking to rest. Save control timing, seed,
warm-up and microphone settings. Replay the trace through the current Rust
diesel voice and the new TDI, then measure loudness, CPU time and memory on
the same machine. Keep listening renders local.

## 3. Connect the native player voice — next

Add an optional dependency to [sop-native](../rust/crates/sop-native/Cargo.toml)
and update the workspace lockfile. Include [Meenic's MIT notice](https://github.com/jonasjancarik/firing-order-rs/blob/c86a01f920b5f0dea3e1315914e0fe0ec3c0f7b6/rust/LICENSE)
in the game's distributed licences when shipping the crate.

```toml
firing-order = { git = "https://github.com/jonasjancarik/firing-order-rs.git", rev = "c86a01f920b5f0dea3e1315914e0fe0ec3c0f7b6", optional = true }
```

The [foreground graph](../rust/crates/sop-native/src/audio/foreground.rs)
already computes RPM and pull. Extend its targets and queued command format
to carry those values explicitly. Smooth changes on the audio clock and map
pull to the simulated pedal. Preserve shift dips and blips. Only request spark
cut when the drivetrain explicitly calls for it.

- Add an opt-in backend selector for comparisons. The foreground input knows
  the engine kind, so pass an explicit preset from vehicle selection to isolate
  the Avanta test from other diesels. Fall back for unsupported presets.
- Resolve `Preset::by_name("1.9 TDI")` and construct
  `MixerEngine::with_preset` off the audio thread. First use calibrates the
  preset and reset rebuilds state. Keep both outside the callback.
- Call `hold(rpm, gas, cut)` on control changes and `render` into preallocated
  stereo blocks. Check levels after downmixing and listen for interaction
  between the crate's automatic gain and the game's compressor. Feed the
  existing mono engine bus in the
  [native mixer](../rust/crates/sop-native/src/audio.rs). Preserve volume,
  noise cancellation, ducking and compression. Avoid a second tyre signal.
- Fade between voices on vehicle changes. Test rapid entry and exit, pause,
  mute, resume and reset for clicks, old engine tails and stale commands.
  Verify no allocation, locks or file access during rendering.

## 4. Decide whether to enable it

| Check | Evidence needed |
| --- | --- |
| Correctness | Repeatable reference comparisons, finite samples throughout the operating range, stable pitch across block sizes and no timing drift. |
| Listening | Match integrated loudness within 1 LU for the same drive. Compare both isolated and in city traffic. Listen for throttle response, shift timing, repetitive noise, fatigue and masking of bells or horns. |
| Native performance | Measure release-build median, p95, p99 and worst full-mix render times against each block's duration. Run a busy ten-minute drive on the slowest supported test machine. Require spare time at p99 and no audio underruns. Record memory and frame-time changes. |
| Regression | Run existing foreground and mixer tests on the original backend. Add equivalent control, lifecycle and bus tests for the new voice. Keep the original backend selectable. |

If the sound improvement is unclear or the mixer misses deadlines, keep the
current default. Profile before simplifying the model. If the pilot passes,
map ordinary petrol, V8, flat-six and motorcycle variants to presets, with
the same listening and timing checks. Evaluate cabin filtering separately.

## 5. Qualify browser Rust independently

The [browser host](../rust/crates/sop-web/src/foreground_audio.rs) compiles
the same foreground graph. Keep it building throughout the native pilot.
Include all retained buffers in its prepaid memory bound. Measure Wasm size,
block delivery, memory and underruns under gameplay load on desktop and
mobile. Enable the new voice only on targets that pass. Keep the lightweight
path available without loading the simulator where it is disabled.
