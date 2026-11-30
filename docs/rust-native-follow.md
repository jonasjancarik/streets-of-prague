# Native TPV follow camera

`sop-native/src/native_follow.rs` connects the existing source follow-camera
controller to the current native MVP support and collision queries. It is a
playable integration adapter, not a claim that the native collision grid is the
final TypeScript `land.cells` pipeline.

The observable change is the retained shoulder spring, car slip/chase response,
entry/exit blend and source standing/moving orbit behaviour. A parked car retains
the player's chosen look. After it moves more than 2 m from the look anchor, the
camera recentres. The walking camera uses the boarding entry heading while
sitting down, and rises by the source fraction of the jump height.

Unknown probe tiles are blocked. A missing active actor tile, invalid input or
probe-limit error leaves the camera controller and Game look angles unchanged;
the host keeps its last safe camera. The native safety pass also checks the final
blended eye ray at 0.1 m spacing and retracts before an obstacle. This preserves
native wall integrity during entry/exit and tight corner turns. The same selected
support-level collision view used by the existing `Game::camera` supplies all
blocking tests. There is no fabricated facade/fence/covered registry or source
base-grid readiness flag.

The frame path allocates no memory and performs at most 256 collision probes,
within 20 m of the active actor. The accepted render delta is finite 0–1 s;
paused frames use zero. This is a resource bound, not a performance measurement.
The host supplies zero while occluded or suspended. The core source controller
and fixtures are unchanged.

## Host wiring

The integration owner adds `mod native_follow` and one retained `NativeFollow`
field, initialized with a nonzero host identity. Do not invoke `Game::camera`
first in follow views: that would run the old recenter logic as well.

In `App::refresh`, after `refresh_support` and the existing foreground Physical
initialization, retain the previous actual rendered `Camera`. For Third, or Eye
while driving, call:

```rust,ignore
let result = self.native_follow.frame(
    &mut self.game, &world, self.camera, camera_dt,
);
```

Publish the returned camera on success. On failure retain the previous camera
and report the typed error. Keep walking Eye on its current `EyeCamera` path;
keep Overhead on its current path. Call `rest()` when leaving the follow views.
The incoming camera is the actual eye/target used for rendering, not a guessed
previous player pose.

Call `looked()` at accepted Orbit commands, mouse orbit input and any equivalent
live look control. The adapter also detects changed angle values, but the hook
preserves a repeated look event whose angles happen to be unchanged. Call
`reset()` after Reset, Place/Travel teleports, hospital relocation, successful
save restoration or another foreground Game/car replacement. Reset assigns a
checked new car identity and clears interpolation; it does not modify the Game.
GPU device recreation alone does not replace the simulation car identity.

No Streaming mutation is required: borrow the existing `GroundView` for one
refresh. Streaming retirement and collision readiness therefore remain owned by
the current cache. Camera and collision queries never retain a tile reference
past that borrow.

## Verification

Focused CPU tests use real Game state and one fetched/built local Újezd tile,
plus small collision scenes for retraction, missing tiles, mode transitions,
boarding heading, jump lift, standing/moving recentring, pause, reset and atomic
error handling. They make no source-final-world or native performance claim.

After host wiring, the integration owner runs the updated plan's cold Prague
route: Third-person walk, timed E entry, Physical drive across a streamed tile
boundary and return, exit, pause/resume, save/reload. Orbit beside a wall before
entry, during driving and after exit; capture Third, walking Eye and Overhead.
Check finite cameras and a collision-clear final eye, missing-tile retraction,
parked orbit retention, moving recentring, entry/exit continuity and reset after
reload. Device/GPU execution remains serialized by the integration owner.

Full source final-cell production, close-up facade flights, crash camera
height-aware sight rays, fence breakage and source covered/deep policy remain
separate fidelity work. They do not prevent this explicitly Native/MVP adapter
from improving the currently running native game.
