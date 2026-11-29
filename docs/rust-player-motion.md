# First player-motion slice

Branch: `codex/rust-player-vehicles`, based on integration `6ad4c105`.
Physical remains the only vehicle handling mode.

The camera calculation and chase state moved out of `play.rs` without changing its
public `Game::camera` API. `play::{Chase,Spring}` remain reexports. Locomotion now
uses `player::Walker` and the actual source `people.ts Walker.update` equations:
tank movement, run/reverse, aim-facing, first-person strafing and diagonal speed
normalization. The body stencil is the source 0.3 m, replacing the MVP's 0.25 m.

`figures.ts Anim` state and gait blending are ported as owned Copy values. Idle,
walk, jog, run, jump, fall and get-up use source clip metadata quantized to 24 fps.
Jump height follows the captured clip's take-off/landing interval (7/24 to 16/24 s),
with a 1.1 m parabola during that interval; it is not a new ballistic jump. A jump
request is an edge consumed by one simulation step; repeatedly supplying it can
restart a completed clip, matching the source method. Knock-down motion decays
velocity and accelerates the get-up clip by 1.5, preserving source ordering.

New serde-default fields preserve old MVP commands/snapshots. `Controls` adds
`jump`, `strafe`, and `aim: Option<Aim {h,mag}>`. `Walker` adds `z`, `perch`,
`vx/vy`, `side`, `down`, and `animation: AnimationState`. Its `visual_offset()`
returns `perch+z`; `phase` remains an alias of source animation phase. The camera
uses full `perch+z` in eye view, `perch+0.35*z` in TPV, and ground height overhead.

`node scripts/rust-reference-player.mjs` runs the actual TypeScript
`Walker.update/blocked/knock/sync` and `Anim/jumpHeight`, with no renderer or game
constructor. Twelve traces record 2,139 transitions, including 30/60/120 fps,
view-dependent gait scale, aim, strafe, jump, wall collision and interrupted
knock/get-up. Source hashes and clip metadata are retained in the fixture. The
fixture worlds deliberately contain no fences and disable `leaveLedge`; they do
not qualify ledge flight or fence vaulting. Core tests compare all motion and
animation state fields plus actual source mesh height at 1e-9 tolerance.

Additional integration tests cover pause during an action, the captured jump's
planted interval before its animation finishes, camera lift and old serde inputs.
Existing Physical, support-selection and layered bridge tests still pass. Clippy
and shared-core Wasm compilation are checked separately. Native scenes and timing
are scheduled by the integration owner; no device/performance acceptance is claimed.

Native integration must consume Space as a non-repeated jump edge when walking,
include the new fields in keyboard control literals, use `visual_offset()` in actor
extraction and copy the source animation snapshot to the retained pose evaluator.
The player lane does not alter native application wiring or renderer ownership.

The following controller correction composes view behavior in `Game::tick`, as
the actual source host does. Both TPV and eye view strafe on A/D; looking turns the
body on simulation steps while the player is not down. A stick aim is converted
to screen-relative forward/sideways input before the Walker update, including the
source run threshold. Overhead retains tank/aim controls. Driving input is unchanged.
The source main-loop statements are extracted directly for 108 fixtures covering
all three views, aim thresholds and deferred look while down. Replay route drivers
must use look/orbit to turn an on-foot street-view player rather than applying
steer as a tank turn. Pure Walker fixtures above intentionally test its lower-level
controller; they do not substitute for this host-composition check.

[Ledge/flight](rust-player-flight.md) and [timed boarding](rust-boarding.md) now extend
this first slice with their own bounded source checks and explicit native gates.
Still required: live parachute presentation/capability and broader roof coverage,
health/damage outcomes, skeletal foot IK, stairs and perching producers, dynamic
fence semantics, full entry/exit/theft/passenger transitions, complete cameras and
vehicle classes. This slice does not complete Stage 5.
