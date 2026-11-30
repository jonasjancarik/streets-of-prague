# Source audio hold, mute and retained tails

`Sound::set_state(Gate, quiet)` is the authoritative actual-context-clock API.
`Gate.running` alone advances native retained DSP; `on` and `playing` admit new
actor/event calls. `Sound::update(&Game, Controls)` keeps its signature but only
records gameplay pause telemetry. It does not override an explicit audio resume.
The host must now map actual context requests into `Gate.running`, including
native pause/visibility policy. There is no hidden second gameplay pause clock.

Source `Sound.hold(true)` suspends its context, freezing existing and pending
voices, LP/delay history, automation, oscillator phases and compressor lookahead.
The native callback emits silence while holding those same states; it does not
pop pending one-shots or clear their histories. On resume, the global command
poll boundary refreshes before its first sample, without advancing DSP time.

Source `Sound.toggle` changes the master target; muting does not inherently
suspend a running context. Native existing/admitted one-shots, shared returns
and compressor now keep advancing under that fade. An event admitted before
mute is retained even if the callback has not consumed its packet yet. Source
event calls made while held or muted reject before RNG and do not change the
footfall picker. Already admitted duck automation is also retained. Queue/voice
resource limits and event deduplication remain unchanged.

Only an explicit application epoch retires old queued/active one-shots and
reflection history. It is distinct from context hold/mute. The global mixer is
continuous across epochs as previously documented; this is application policy,
not a claim that the TypeScript game recreates a whole AudioContext on restore.

Host policy remains a separate boundary. Actual source `hold(false)` resumes
only when sound is on and the document is visible. Toggle-on calls `resume()`
unconditionally, and `start()` can retry on later user input. A derived
`!Game.paused` boolean cannot express all these cases. The integration owner is
has integrated that source request mapper and checked actual native callback
time; see [context clock](rust-audio-context-clock.md). These DSP tests do not
claim settings or device-interruption acceptance.

`rust-reference-audio-lifecycle.mjs` uses actual source footfall/toggle/master
statements and the shared City graph in Chrome OfflineAudioContext. Real offline
suspend/resume points test graph retention; a context-state proxy admits normal
source calls and rejects held calls. Native-only odd-length silence gaps model
device callback output while context time is stopped, without inserting fake
samples into the source DSP. Source RNG counts and picker state are retained.
The controlled mono bank isolates DSP from recording-decoder differences.

Five traces cover pending-before-hold, pending-before-mute, hold during a voice,
hold during the delayed tail, and mute/unmute during the tail. Full stereo PCM
comparison has maximum sample error 0.000000182, normalized error 0.00000468
and maximum loudness delta 0.000003 LU. The unchanged qualification gates are
0.01 LU, correlation 0.99999, normalized error 0.0001 and sample error 0.00002.
The same K-weighted maximum 400 ms/50 ms-hop meter is used:

```powershell
node scripts/rust-reference-audio-lifecycle.mjs
$env:SOP_AUDIO_LIFECYCLE_PROBE_DIR=Join-Path $PWD '.codex-attachments/audio-lifecycle'
# Run sop-native audio tests offline with the worktree's target directory.
node scripts/rust-reflection-levels.mjs .codex-attachments/audio-lifecycle
```

The actual interleaved native callback is checked for zero allocations and frees
through all trigger/hold/mute/resume operations. Clocks remain fixed during held
callback gaps; playing=false rejects new events while retained audio advances.
All 25 audio CPU tests, all-target native Clippy with warnings denied and rustfmt
pass. No game, live device, GPU or performance measurement was run. Sheltered
stereo-bank channel collapse remains explicitly unqualified.
