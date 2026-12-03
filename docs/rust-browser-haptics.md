# Browser impact feedback

The secondary Rust host consumes actual controlled-car collision/landing strength
from the shared fixed-step game. It coalesces at most eight steps into one consumed
maximum; there is no second collision simulation or audio-dependent event source.
Source's `haptics` preference,120ms scrape gap,14-strength thud threshold and phone
patterns are retained. The toolbar exposes the preference. Pause, hidden/session
visibility, graphics interruption, load and disposal cancel owned feedback.

Standard Gamepad dual-rumble and feature-detected legacy XR pulse actuators share
one bounded adapter:16 samples per source,6 distinct pads,8 actuators,200ms maximum
effect. Unsupported/rejected optional devices cannot stop gameplay. Pending modern
effects are reset on cancellation or eviction. Legacy pulses have no verified
reset API here and can run out for at most200ms; hardware acceptance remains open.
Safari uses the existing switch-tick fallback where the browser permits a user
gesture; automatic iOS crash vibration is not promised. Its extra ticks are bounded
and cancelled on pause/disable/disposal.

Claude Opus high contributed the standalone public-API adapter in an isolated
worktree without receiving application code or context. Integration added bounded
iterable sampling, eviction cancellation, actual Rust events, Source phone policy
and host wiring. Nine focused synthetic Node checks pass:

```powershell
node --test rust/browser/haptics.test.mjs
```

The current shared Wasm release builds in86.51s. Actual Chrome WebGPU receipt
`1796324696335-28440` and WebGL2 receipt`1796324882738-29268` pass a real shared
controlled-car collision through the live host:130ms dual rumble, Source phone
thud pattern, pause cancellation and persisted preference. Device endpoints are
synthetic; physical vibration is not qualified. The same coherent host checks
cover Source save/reload and paused device recovery (WebGPU), and standard input,
Web Audio activation/mute plus genuine context loss/restoration (WebGL2).

Failed WebGL2 receipts`1796324765355-11308` (synthetic controller lacked its
neutral post-resume frame) and`1796324852188-8456` (later touch door approach after
the deliberate crash) remain preserved. The post-resume device frame is corrected;
unchanged cold-start touch evidence is reused instead of declaring the obstructed
post-crash touch route passed. Android/iOS, physical controller/headset feedback,
legacy pulse cancellation and wider browser gameplay/physics parity remain required.
The existing XR synthetic-tracking receipt does not qualify hardware or full B1.
