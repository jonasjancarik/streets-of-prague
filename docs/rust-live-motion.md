# Shared ordinary Physical world integration

`Car::update_player_in_world` and `move_body_in_world` use the same private
controller, movement and grid-collision algorithm as the legacy APIs. Their
required `LiveMotionWorld` contract admits ordinary four-wheel profiles only.
TwoWheel keeps its existing source controller/partial path; it cannot acquire
fake ordinary bridge/Physics state. Physical remains the sole selectable mode.
Game and native entry points are unchanged and do not yet select this full path.

The old `MotionWorld` API remains deliberately partial. Its active-overboard
Unready gate and old source fixtures are preserved. `LiveMotionWorld` extends its
real collision/notification producers with required live actor queries and an
owned prepared height handle; no fake or empty production adapter is supplied.

## Ownership and exact order

Full preparation must lease every tile and producer throughout the complete
potential solver, movement, collision-push and egress footprint. That includes
real height, current actor Support, rim/roof/facade steps, water and dynamic
collision registries. Missing generated or landmark roofs, facade stepAt, trunks
or other required evidence must refuse admission, not return Clear/None. Known
absent optional source callbacks are distinct from missing data. Required
has_height/has_rim/has_water metadata describes source function presence, not
tile availability; present-but-None query results are errors. Present dry water
is Some(NaN). Actual TileWorld.view supplies all three functions.

Before slope/velocity, `track_live(car, overboard_copy)` copies the current owned
Car bridge state into external Support and then runs actual Support.track.
`height_live`, `at_without_rim_live`, `rim_live`, `water_live` and `surface_live`
read current Car and current host Support. The world returns raw grid occupancy
with actual source tree exemptions, before the core's rim open test. Source
TreeEscape.hit happens through `outline_hit_live` only after an occupied outline
sample survives raw/tree/open tests, before the gradient probes. A missing real
tree/seeker producer cannot be replaced by an empty registry.

Core Physical bend/advance precedes landing damage/dent and ordered knock/crash
notifications. A tipped/still handoff creates ordinary Rollover and clears both
Physics and overboard before the same Car.move. Every movement substep skips
furniture/glass/posts/fences while overboard, but retains grid collision. Core
grid open short-circuits after real raw/tree occupancy and uses current Physics,
Air/Wall, actual overboard and lowAt; the world does not duplicate this filtering.
The same actual Car.overSide runs after movement if Physics remains. Splash
returns movement impact alone; otherwise its actual fall speed joins max impact.
`Step.bridge` contains that real helper result.

On splash, `restore_shore_live` applies the exact historical level/gz/_tx/_ty
without querying a replacement height, and copies Car's cleared overboard to
Support. `Support::restore_surface(x,y,level,gz)` validates finite inputs and
writes only those four source fields. It preserves hints, route fields,
grounded, edge and overboard; the caller separately synchronizes overboard.
The source host outcome consumer uses `take_bridge_outcomes()` once. Neither the
core adapter nor extraction silently consumes outcomes a second time.

## Solver height and failure boundaries

Associated `Height: Ground` is an owned prepared handle returned independently
of the mutable world borrow. Source proof is TileWorld.view.height: it closes
over who.level, and Physical does not mutate that level inside its constructor
or solver phase. The handle exists only for that phase, then is dropped before
handoff/movement/overSide. It is not a cached immutable view of an entire frame.
An implementation should retain a source lease/Arc handle, not clone world data
or scan the entire map per actor. None means certified source callback absence,
whose actual Physical fallback is flat 0; it is never a missing-data fallback.

Additive `LiveRimInput` passes current Car at every actual solver query. As in
TileWorld.view.rim, producers read only live overboard and tracked level/gz.
Rust temporarily takes the owned Physics during advance; callbacks must not
infer source state from that transient Car.physical slot. Physics is reinserted
before core grid open/lowAt, where its state is authoritative again. Existing
two-argument RimInput is a compatibility wrapper over the same solver.

Input, substep, outline, rollover and Physical rim budgets reject before world
admission. `Limits.rim_queries` bounds solver callbacks; world admission separately
bounds the complete collision/egress producer work. After successful preparation,
an unexpected producer error or invalid solver height fatally poisons the owned
Car. Nonfinite coordinates/heights stop further underlying height calls; later
rim callbacks also refuse that invalid phase. The partially advanced body is
never retried or recovered by recreating Physics. The fatal gate survives Car
restore, Physics clearing/replacement and all motion entry points until explicit
valid owner replacement/reset. Native hosts must never publish that body.

## Source evidence and remaining admission

`node scripts/rust-reference-live-motion.mjs` executes actual Car.update and
unchanged TypeScript-AST-extracted TileWorld.view/track/support methods. Analytic
deck/ramp/rim fields and certified empty dynamic registries are explicit fixture
inputs, not streamed producer qualification. The 55 traces cover all nine
ordinary classes at 30/60/120 Hz, 18,643 actual steps, 12,754,498 ordered query
tags/counts/moments, 108,887 source coordinate/value/live actor probes, 27 splashes,
nine dry-fall returns and a real-Physics seeded dt=0 rollover handoff. Each fall
also runs the following real host outcome-consumption step. Every frame checks
body, Physics axes/origin, rollover, dents, support and ordered observers at 1e-7;
observer state proves overboard clears before the same handoff move. Maximum
compared numeric error is 7.913669719528116e-12. The full
fixture is ~6.22 MB gzip, with a 64 MiB inflation cap.

Failure tests cover clean admission/resource holds, unexpected rim/grid/height
errors, missing phase height versus known absence, no later provider calls after
fatal, Physics replacement, ordinary-only admission and falling furniture bypass.
Support restore tests prove unchanged other fields, finite-input rejection before
mutation and exact historical height retention at restored previous coordinates.
The original dry Hatch and previous source controller fixtures remain unchanged.

The separately recorded exact-edge analytic discrepancy in rust-physical-rims.md
remains an open numerical boundary with no epsilon or cell widening. Actual
streamed rimAt/cache, complete generated/landmark roof/facade/trunk providers,
full footprint leases, source save adapters, native presentation/health/splash
consumers and application scheduling remain release gates. This does not flip
Game/native, admit another vehicle family, complete Stage 5 or qualify performance.
