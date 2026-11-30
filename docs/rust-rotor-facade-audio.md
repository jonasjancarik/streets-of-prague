# Retained rotor Sound facade checkpoint

This extends the [rotor controller/DSP checkpoint](rust-rotor-audio.md) into the
actual native `Sound` and `Voice` graph. Native helicopter/police actors and
their complete ordered snapshots remain integration-owned. There is no main
hook, live actor admission, fabricated empty list or implicit Sound.update call.

## Public integration boundary

`RotorInput`, `RotorListener`, `RotorFrame`, `RotorError`, `RotorSubmission` and
`RotorStats` expose the existing bounded source contract. `Sound::rotors(frame)`
passes a fresh `mix.clock_frames()` closure for every ordered source release
and update read. No single cached timestamp replaces those operations. Its
submission outcome is observable without a hidden retry. Actual unavailable
producer state means no call; known empty is a real snapshot that releases the
source slots. Engine/Traffic environment, ANC and global update order remain
the caller's existing shared-mixer responsibilities.

Rotor construction follows Passing control construction, reusing the same
immutable foreground noise. It consumes no RNG, loads no asset and introduces
no default actor/weather input. `rotor_shared_noise_bytes` reports the existing
352,800-byte noise ownership, not additional PCM;
`rotor_retained_table_bytes` reports the rotor's 129,008-byte table payload.
`rotor_stats` reports explicit resource outcomes. Whole-context noise/radio
constructor stream parity is a separate unfinished qualification gate.

Producer-state and epoch calls propagate to the rotor controller. Source
running/on admission stays independent of Playing; ordinary scene epochs
preserve slots, phases, fades and queued targets. The existing global Voice
hold path freezes all DSP clocks before any per-source callback. Master mute
keeps the retained graph advancing. `_sink` remains Sound's first field, so
immutable sample/table ownership remains alive through sink shutdown. Final
context destruction is separate from steady callback allocation evidence.

Private optional `Voice::with_rotors` preserves all existing constructors.
Voice samples the rotor DSP once per stereo pair, then ADDS its own stereo
route to the existing Engine signal and its other stereo route to the existing
passing-traffic signal. It does not replace either producer, touch other buses,
or advance again when returning the cached right sample.

## Actual callback evidence

All nine original shared-source graphs now run through the real Voice iterator.
A tenth source graph combines actual Engine, Tyres, PassingVoice and RotorVoice
through the real shared mixer with ANC, settings and duck automation. The oracle
extracts actual Car.speed/forwardSpeed getters rather than inventing velocity
interpretations. Its simultaneous occupied-car and own-rotor state is explicitly
an audio graph composition probe, not a new gameplay producer or a claim that
the player can occupy both vehicles. The graph makes both existing bus signals
nonzero so overwriting either during rotor integration fails the comparison.

The unit test compares every sample bit of all ten actual Voice outputs with
the separately composed native foreground/passing/rotor/shared-mixer outputs.
Source sparse fixtures and the existing full PCM/loudness gates remain in use.
The source oracle now exports 18 graphs total: eight raw four-channel bus
graphs and ten shared stereo graphs. The real Voice test also checks one frame
per stereo pair, held clocks, and retained epoch behavior. A separate 1,024-cycle
Voice submission/mute/hold/epoch test allocates/deallocates nothing and keeps
shared-noise reference counts unchanged.

The blank GPU-disabled Chrome158 OfflineAudioContext oracle uses aborted
network routes and the same seeded source noise. Export kernel PCM with
`SOP_ROTOR_PROBE_DIR` and Voice PCM separately with
`SOP_ROTOR_VOICE_PROBE_DIR`, then compare:

```powershell
node scripts/rust-rotor-audio-levels.mjs
node scripts/rust-rotor-audio-levels.mjs .codex-attachments/audio-rotor .codex-attachments/audio-rotor-voice --voice
```

All 18 kernel and ten Voice graphs pass the unchanged .3 LU, .995 correlation,
.03 normalized error and .03 max-sample agreement limits. The new simultaneous
graph has .002015 LU absolute delta, .0007815 normalized error and .00002440
max sample error. There is no gain tuning, hardware playback, GPU scene or
native performance claim. No Sound/device constructor runs in these tests.

Validation: all 93 selected `audio::` tests pass, including the existing host
audio tests selected by that filter. Strict all-target native Clippy passes
with warnings denied, using the pinned offline dependencies. All ten actual
Voice outputs are also byte-identical to their composed native reference PCM.
