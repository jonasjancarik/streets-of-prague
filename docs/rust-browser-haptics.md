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

These are adapter checks. Shared Wasm compilation, ordinary real browser impact and
settings checks, Android/iOS, physical controller/headset feedback and wider browser
gameplay/physics parity remain separate required qualifications. The existing XR
receipt with synthetic tracking does not qualify physical haptics or full B1.
