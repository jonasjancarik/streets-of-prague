# Independent source FollowCamera

The new `follow_camera` module ports the complete source FollowCamera rest,
recentre, foot, chase, begin and apply behavior. It does not alter Game.camera,
the native entry point or the current MVP branch. Physical remains the sole
selectable handling mode. Generic tram/heli/long-body options qualify camera
math only; no unsupported vehicle actor, handling or asset producer is admitted.

## Controller inputs and identity

Followed map coordinates/headings use the source east/north convention. Low-level
FootOptions and ChaseOptions yaw/pitch are radians. Camera outputs use the actual
Three axes (east/up/south), world up [0,1,0] and source FOV. Source main resets
camera.up after lookAt without recomputing its orientation; that property write
must not be treated as a second lookAt in a native renderer.

FollowKey is an opaque nonzero (host, object) identity. It must identify the real
followed object for its full lifetime and never reuse a retired pair. A render ID
alone is insufficient after actor replacement. Existing generational city IDs
can supply object tokens; foreground replacement needs an explicit new token or
rest/reset policy. Source tramFollowed is a retained proxy object, so its identity
belongs to that proxy, not to whichever tram currently supplies its coordinates.
This module creates no actors or identity registry.

Incoming contains the actual previously rendered position and world direction.
It is needed only when switching between active foot and chase modes. First
use, after rest, and same-mode frames accept None because source begin does not
read that pose. A mode switch without it returns Unready; a zero/nonfinite
direction is invalid. Do not fabricate the old direction from an obsolete target
when another renderer/camera effect changed the displayed view.

The controller preserves the source spring coefficients, short angle turns,
slip smoothstep and .85 clamp, parked-width .15 threshold and exact-zero settling,
long-body height, 3 m foot/5 m chase height jumps, shoulder spring and framing,
instant collision retraction, eased release and source query order. Chase starts
fresh on mode, object identity or strict moved >30 m. Foot starts fresh only on
mode: a foot teleport does not invent a shoulder/back reset. A mode transition
uses the real old view direction ×8, source .5 s smoothstep and strict squared
30 m cut. FOV is not blended. No extra final eye-ray collision is added.

## Readiness, main caller and ownership

Collision::Absent means the source callback is intentionally absent, not an
unknown tile or missing collision producer. A Prepared provider must preflight
the conservative Bounds and work cap, then return typed Unready/Invalid/Limit
on unexpected failure. Its queries are pure/idempotent geometry reads, with no
actor mutation or RNG. The full fixed camera state is copied locally; any error
discards the candidate and publishes no new camera. Input/pose/budget failures
also preserve state. This native readiness/error boundary intentionally differs
from an uncaught TypeScript callback exception, while valid source frames match.
No source geometry boundary is widened and no epsilon fixes a discontinuity.

The provider is **base world.grid.at**, as main.ts line 522 and its camera callers
use it: occupied base cells open where any positive deck mask covers them. It is
not the actor-view cellAt, core vehicle open/rim filtering, facades.stepAt or
world.sightBlocked. Chase disables this callback when deep/covered (and main's
helicopter caller disables it); foot disables it on a roof or in flight. Missing
roofs/fences/trunks/crash-camera data are not replaced by fake clear providers.
Covered and support/floor flags must themselves come from actual ready producers.

`host::Recentring` ports unchanged main caller semantics with Eyes in degrees:
looking again or changing object refreshes the anchor; strict >2 m displacement
starts recentering. Standing holds the view and advances still without running
the look springs. The exact headset/vehicle fallback and carried nonvehicle case
remain mathematical source branches, with no VR/transit actor admission.
Recentring and controller operations are individually atomic. A host composing
them into one publishable frame can stage their Copy state/Eyes together until
all readiness checks succeed. Call rest when source `followed` is false; the
separate main lookedFrom memory is not silently reset by rest.

`host::foot` reads the actual Walker, Support and optional Boarding::Play. It
uses full flight z or .35 captured-jump z, perch, 1.75 m, and only the actual
GetIn In/Sit h0−walker.h door yaw. No boarding phase, motion frame or IK is made
up. `host::car` reads the actual Car dimensions/velocity and Physical presence.
An overboard body with Physics uses its real published origin height; otherwise
the actual deep gz or ground is required. It runs after solver Physics has been
reinserted, never from a transient solver callback. A poisoned Car is not ready.
Deep missing gz preserves source ??0 only for a known absent field. Ground None
is Unready, never fabricated zero/terrain; unneeded ground is not queried.
Eye height/gait/near, interiors, crashCam and full sightBlocked are separate owners.

## CPU source evidence

`node scripts/rust-reference-follow-camera.mjs` executes actual FollowCamera,
actual Three camera lookAt/world-direction math, and unchanged TypeScript-AST
extracted main caller statements. Analytic blocked fields are explicit inputs,
not native world qualification. The complete bounded gzip contains:

- 80 controller traces / 16,986 frames / 201,617 ordered blocked queries across
  20/30/60/120 Hz, zero/variable dt, foot/car/generic chase options, shoulder and
  wall release, identity changes, actual external rendered-pose transitions,
  angle wrap, parked reset, foot teleport and strict 3/5/30 m boundaries.
- Full position/target/FOV and every spring/mode/blend/anchor field at each step,
  with maximum compared controller numeric error 1.4210854715202004e-14. Exact
  query values/counts and exact wide-zero tags match; no return replay or epsilon.
- 16 actual main recenter traces / 2,880 frames, 234 real source-Car composition
  cases and 108 foot composition cases. Sit h0/poses and flight records come
  from the already qualified actual source boarding/flight oracles, not invented
  transition frames. Helper tests preserve exact source floor/blocked selection.

The ~6.8 MB fixture inflates through a 64 MiB cap and records source hashes.
Failure tests cover preflight/budget rejection, callback errors, absent versus
unready data, required versus unused prior pose and invalid input rollback.
A thread-local allocation counter measures the prepared controller and main
helpers for 1,000 foot/chase pairs and 45,000 ready queries: zero heap allocations
and 2,000 preparations. Source file/data loading, JSON tests, native providers,
renderer work and GPU execution are outside that scope. This is allocation/work
evidence, not a frame-time or native performance claim.

Game/native extraction, actual base-grid/covered preparation, rendered incoming
pose ownership, visual checks in overhead/TPV/eye view, SourceScene admission and
remaining world/actor/presentation gates stay with the integration owner. The
old source Physical/MVP camera fixtures remain unchanged. This does not complete
Stage 5 or qualify native TPV performance.
