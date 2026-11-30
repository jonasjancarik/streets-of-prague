# Native retained tram bank attachment

The streamed native profile now prepares all nine qualified tram assets on an
optional blocking worker using the runtime's I/O handle. Preparation cannot block
the event loop, create an audio context or consume source randomness. A terminal
receipt keeps one canonical immutable bank until application shutdown. Duplicate
receipts cannot replace a bank already used by the context. Forced `--mute`
disables this preparation path.

The bank attaches once when both its receipt and an actual `Sound` exist, in
either completion order. Attachment uses the facade's separate source clock reads
and random offsets. Scene reset/epoch, pause, mute and resume retain the same bank,
four permanent tram graphs and source-generated constructor clack. Missing or
invalid required assets leave the bank unattached with an explicit optional load
error; they do not prevent walking or foreground audio.

Read-only `tram_audio` status and profiler metadata report readiness, errors,
attachment count, queue/voice counters and PCM ownership. Canonical bank PCM is
8,008,564 bytes; an attached context includes that same Arc bank plus 26,460 clack
bytes, for 8,035,024 distinct PCM bytes. The context total overlaps the canonical
bank total and must not be added to it. These counters describe PCM, not all DSP,
table, queue or device memory.

The actual native harness passed three serialized, normally closed sessions:
successful attachment with hold/mute/reset, a deliberately missing tram-only
motor recording, and forced mute. The missing-asset session retains every legacy
clip and publishes no partial tram bank. Repeated status queries do not attach
again. The local evidence is
`docs/evidence/rust-stage8/tram-native/1796029190890-47392/`.
The first probe accidentally targeted a recording also used by the legacy bank;
its request-count assertion failed and was corrected without changing the loader.

The existing actual-device clock/ambience/footfall/horn regression also passed:
six footfalls, seven horn input/release calls, source hold/unpause/toggle behavior
and removed-start-listener checks. Its local record is
`docs/evidence/rust-stage8/audio-clock/1796029274095-42016/`.
Both native receipt tests, all 86 selected audio tests and strict all-target native
Clippy pass. CPU builds overlapped correctness runs; no performance claim follows.

There is still no invented tram snapshot or implicit environment submission.
`live_producer=false` remains explicit until actual transit actors, their complete
ordered state/path outcomes and global sound update order are available. Whole
noise/radio/rotor constructor randomness, audible listening/loopback and platform
release qualification remain separate gates. See [tram facade](rust-tram-facade-audio.md).

```powershell
node scripts/rust-tram-smoke.mjs
node scripts/rust-audio-clock-smoke.mjs
```
