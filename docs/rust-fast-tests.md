# Accelerated native practical checks

Use the silent fast mode for routine gameplay, collision, streaming, menu and
save checks. It preserves each 1/60-second simulation step and the controls for
that step. Adaptive driving still reads the actual state before each steering
decision. It does not multiply physics dt or move actors directly.

```powershell
node scripts/rust-traffic-smoke.mjs --fast --crowd --menu-check --seconds=30 --facade-cache=.codex-attachments/cache/facade-directed-route
node scripts/rust-route-smoke.mjs --fast --device-loss --facade-cache=.codex-attachments/cache/facade-directed-route
```

The native opt-in `--test-render-hz 5 --scripted --mute` reduces preview
presentation, allowing API steps to proceed without waiting on each FIFO frame.
Loading continues with normal redraws while required coarse jobs are pending;
captures draw the actual complete requested frame. This option is prohibited
without silent scripted mode and is not a game performance configuration.

`step` accepts an optional count of 1–120. Constant-input periods batch those
same steps into one reply; each still runs normal simulation, camera,
presentation, audio-producer state and autosave scheduling. A 25 ms work budget
yields between steps, and unavailable support returns a typed hold with its
completed prefix. The helper retries only the unperformed steps after real
worker/event turns. Paused inputs count as attempted steps but report zero
simulation time. Event-sensitive encounters and adaptive controls keep their
per-step observations. Neither mode skips a failed contact or retries a latched
simulation error.

Audio output/timing and native performance checks retain normal speed. Fast
results explicitly record that audio output was not checked, and cannot qualify
real-time animation/audio cadence, frame times or loading hitches. Existing
ordinary audio/lifecycle and failed diagnostic evidence stays unchanged.

## Observed checks, 30 November

Binary SHA-256:
`59135ea5d438b7e43ba6605b0e4e9e80c3416d0b91203cf1f4d62b54660e258a`.

- `docs/evidence/rust-traffic-smoke/1796065153741-28056`: the 30-second
  traffic loop completed in 0.112 wall seconds. The complete process, captures,
  civilian, GPU recovery and foot/car save/load/delete flow took about 8 seconds.
  It performed 2,996 requested steps with no readiness skips; 44.43 seconds
  actually advanced while paused/menu inputs remained frozen.
- `docs/evidence/rust-playable-route/1796065250380-38592`: 208.17 simulated
  seconds through 12,520 requested steps completed in about 17 wall seconds
  including cold launch, captures, real GPU destruction/recovery and fresh-process
  save resume. The connected road loop crossed tiles 2_1 and 2_2, finished with
  no unintended collision, and retained settings and save invariants. Steering
  still used actual feedback each step. Command round trips took 9.91 seconds;
  cold preparation/captures/IO are additional costs.

These are observed harness durations and simulation-to-wall ratios, not renderer
FPS gains or controlled hardware benchmarks. Startup and external IO will not
necessarily accelerate with simulation.
