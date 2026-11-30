# Native body contact and loose-car ownership

This checkpoint connects ordinary cars to the existing Native/MVP ground and
map collision profile. It does not qualify the complete TypeScript collision
world, population, or any Stage 6 release gate. Physical is the only selectable
player handling. Traffic kinematics and null-control loose coast are internal
source actor states, not alternate handling options.

## Core contract

`driving::body_contact` ports `src/car.ts::collideBodies`, ordinary `jolted` and
`upset`. The host freezes `collision_circles()` once for A's outer active pass,
and reads B's circles from its current Car for each candidate. All actual circle
pairs are visited in source order; strict deepest penetration preserves ties.
The source main caller uses a strict 7m **axis-aligned box**, height separation
only when both support heights exist and differ by more than 3m, and a 3.5m/s
center-closing threshold after circle-touch confirmation. A traffic car remains
invMass=0 for the low-closing nudge. A high-closing hit moves the same
CityVehicle out of Traffic before the two-mass resolver runs.

The resolver changes Car x/y/vx/vy/w and actual source spin/rollover state. It
does not inject a second Physics impulse: the retained solver's existing
`absorb()` consumes the public state change once on the next solver advance.
The host records the crash notification before `smash` applies A's and B's
ordered dents, then (except the traffic nudge branch) source >8m/s scalar damage.
There is no actor identity allocation or source RNG in any contact operation.

`Car.spin` is serde-default and omitted when zero, preserving old compact
snapshots. Physical success clears it as source `physicalStep` does.

`play::native_car::advance(car,support,ground,controls,dt)` owns the single
existing Native map integrator. `Some(controls)` selects the player's Physical
step. `None` selects source null-control coast: new detached cars do not create
Physics; previously driven Physics remains until source `planted`, then clears.
The pure coast and rollover phases use the actual source math and source
corner-damage helpers. Existing map restitution/outline pushes remain the
documented Native/MVP approximation; this is not `LiveMotionWorld` admission.
Unknown space blocks map probes; bounded tile-local footprint preflight holds
the whole Game step before elapsed time changes. A host must preflight loose
actors too before advancing its shared frame.

## Qualification

`node scripts/rust-reference-body-contact.mjs` executes the actual Car source,
original asset geometry, real `collideBodies`, `jolted`, `upset`, `knock`,
`takeImpactDamage`, null-control `arcadeVelocity`, and retained Physical solver.
Its baseline profile fixture explicitly resets constructor-selected variant
and mass together; it does not confuse the constructor's randomly selected
mass with the requested source baseline spec.

The focused fixture contains 31 body pairs across nine ordinary classes,
including low/high closing, side/rear, tied/coincident circles, separating
overlap and misses; 18 source coast traces/810 steps; and two retained Physical
impulses followed by four solver steps each. Numeric tolerance is 1e-7, matching
existing Physical fixtures. The original Physical golden is unchanged.
Additional CPU tests exercise old spin defaults, unknown-tile atomic hold,
planted Physics clearing, body identity/lease handoff, bounded owner saturation,
next-step movement, pair de-duplication, pause and CPU lifetime retention.

## Native integration ABI

`NativeMotion` lives in its own `sop-native/src/native_motion.rs` child. Main is
owned by the integration lane; path-import tests compile the child separately.
The owner retains non-Clone CityVehicle values and their original ActorLease,
paint, profile, support and body identity. Root should keep this CPU owner
through GPU recreation and pause. Dropping the scene owner retires its leases.

The strict source-comparison API retains `NativeMotion::ready(ground,dt)` and
`advance_loose`. Live **NativeKnownActors** instead uses the per-loose guarded
policy below: only the foreground's own Game/streaming admission gates Game and
Clock. After the player's Game tick, call
`advance_loose_guarded(ground,dt,paused)`; then construct the ordinary frozen traffic
snapshot including borrowed loose bodies, run Traffic, and call
`collide(game,traffic_adapter,ground)`. Newly detached cars move in the next
source mover phase. Root must refresh traffic/loose render extraction after the
body pass so each actual ID appears exactly once.

`TrafficAccess` supplies frozen candidate membership/order via bounded
`Candidates::push(Key::{Foreground,City(id)})`, plus live `vehicle`,
`vehicle_mut`, and `take_for_shunt`. The latter must delegate to actual
`Traffic::detach`, returning the same vehicle without allocation or replacement.
Candidate circles may contain duplicate IDs; the retained owner scratch
de-duplicates them without changing first-seen order. Foreground is typed and
distinct from city IDs. Source's later traffic-against-standing-cars pass is a
separate currently unconnected dependency; this checkpoint's active pass must
not be described as complete all-actor contact coverage.

Default bounds are 1,024 loose actors/identity slots, 1,025 candidate keys per
query, 16,384 candidate pairs and 4,096 contact events per frame. Storage is
reserved fallibly at owner construction and reused. No per-contact circle
arrays, actor lists or event buffers allocate. Events/loose slots are checked
before detach. An unexpected provider or capacity failure after frame work
starts latches a fatal cause; no retry may replay partial impulses or retire
an already transferred lease. Caller replacement is an explicit lifecycle
decision, not a hidden Physics reset.

## Remaining presentation and gameplay gates

Native dent/wheel-bend deformation and broken-lamp paint are separate renderer
consumers. Scalar damage and source owned dent records are real even while
those visual consumers remain incomplete. Crime/fire attribution, rider ejection,
trams, responders, parked city population and full source fence/rim/prop worlds
are not fabricated. The native adapters must retain their honest KnownActors
and Native/MVP names. A live player hit/loose transfer, pause and GPU recovery
scene remains the integration owner's serialized GPU check.

## Render transform after Physics clears

`presentation::car_transform(car,support,world)` is the shared foreground/loose
body placement. While Physics is retained, its actual origin/axes remain the
body transform. Without Physics, it samples the actual Support view in source
front/back/left/right order, averages their height, applies the source plain-car
YZX bank/yaw/pitch with `lean()`, and adds source rollover lift minus sunk dents.
This preserves ground slopes and current heading instead of using historical
solver axes. The helper does not mutate Car/Support or create Physics.

`try_extract` refuses an unready or nonfinite frame so the native refresh owner
can retain its previous coherent frame. Existing `extract` preserves the old
signature with an explicit validated-ready precondition. Native refresh must
use `try_extract`, and use this same car helper for loose instances. Detailed
axle-fit and suspension presentation are still separate from this plain-car
branch. Four focused actual `CarPool.render` matrices (including nonzero lean)
and their exact height-call order qualify its map/Y-up/model basis conversion;
the existing retained-Physical extraction test remains in place.

## Per-loose NativeKnownActors streaming hold

The installed map is bounded; one offscreen loose car reaching its edge must
not freeze foreground play. `advance_loose_guarded` advances each ready loose
actor through the same shared coast/map implementation, and holds unavailable
actors individually. Their actual public vx/vy/w become zero and braking true;
their Car identity, lease, x/y/h, support, Physics, spin/roll clocks and retained
genuine transform remain owned and unchanged. No source controller or ground
query runs for a held body. This is a NativeKnownActors streaming boundary
policy, not a TypeScript handling/math change or complete-world qualification.

`LooseVehicle::{held,hold_reason,retained_transform}` supplies status and the
last actual `presentation::car_transform`. Native extraction must use that
retained transform while held without querying missing height or manufacturing
Physics. The transform is captured on actual ready motion/contacts. Counters
include current held and newly resumed counts. Resume starts from the actual
zero velocities and continues the retained internal state; pause/GPU rebuild
does not mint replacement leases or move these CPU owners.

The held body remains in actual spatial membership with its real dimensions,
circle offsets and last finite support height. A ready car colliding with it
uses source `collideBodies` with the held body's inverse mass zero. Events mark
`kinematic_a`/`kinematic_b` explicitly. A held traffic car likewise stays in
Traffic rather than being detached into unavailable coast. Source all-ready
two-mass and low-closing branches are unchanged. No static proxy wall, unknown
floor, silent removal or replacement identity stands in for the body.

Contact requiring absent/nonfinite true retained support/placement refuses
with `MissingBody` before detach, position correction, impulse or damage. The
existing fatal owner boundary prevents replay of a partially completed frame.
The focused CPU test has two real source-created leases: one held edge actor,
one moving ready neighbor and a ready moving foreground. It verifies unchanged
held pose/support/clock, zero motion, real invMass=0 contact with no held-floor
queries, resume, pause, and final lease retirement. A separate missing-support
case verifies refusal before either actual Car mutates. The source numerical
fixtures and selectable Physical-only policy remain unchanged.

## Live traffic bridge

`native_motion_bridge::NativeMotionBridge` connects the installed NativeTraffic
controller to the loose owner without a second vehicle implementation. Main
declares the child modules; the bridge itself owns no Game, renderer or GPU.
Initialization is `traffic.initialize` followed by `bridge.refresh_poses` only.
For each subsequently admitted foreground step:

1. Advance the existing Game/Clock and call `motion.advance_loose_guarded`.
2. Call `bridge.step_traffic(graph,world,&mut traffic,&motion,&mut frame,random,ready)`.
3. Call `bridge.collide(&mut motion,&mut traffic,&mut game,world)` **even if that
   receipt has `updated=false`**.
4. Call `bridge.refresh_poses(&motion,&mut traffic,world)` on a ready render
   frame, then consume ordered real controller honks and actual contact events
   once. Keep both CPU owners when recreating GPU resources.

The matching controller receipt/sequence is retained. A Held receipt closes an
already advanced loose phase through `finish_frame_without_contacts`, with no
additional movement or stale-hash query; an absent phase is harmless on pause.
A controller error latches the bridge and cannot replay a partial update.
There is no all-loose ready gate. An unavailable foreground is still governed
by its own existing readiness before Game/Clock advancement.

`step_with_external` retains compact Copy fields derived by
`ExternalBody::from_vehicle` from actual owned loose cars. Its obstacle hash
contains live agents, real moving loose bodies and foreground; source resting
loose bodies are queried after the moving hash. One bounded circle allocation
stores both groups, preserving cell-i/cell-j and insertion order. Actual typed
generation-aware IDs are de-duplicated at first appearance using retained query
stamps. World/route lists are never scanned for a contact query. Live candidate
Car lookups and `Traffic::detach` preserve the original owned body/lease.

An ID actually retired/recycled by the current NativeKnownActors controller
step is excluded from its retained contact membership. A shunted car is not
retired and remains queryable from its new loose owner. This filtering is an
explicit native lifecycle boundary: complete source semantics for a retired
JavaScript Car reference surviving in the old hash are not claimed. No retired
generation may alias a newly spawned one. All external/agent city actors share
the host's 1,024-slot bound; duplicate traffic/loose ownership is refused rather
than hidden. The shared 8,192-circle cap covers both hash groups without cuts.

Traffic poses stay agents-only. `Pose.transform` is the common actual body
transform; unavailable traffic uses its previously qualified transform. New
constructor admission now checks the existing 8m footprint before consuming
constructor RNG, so it cannot mint an actor without an initial real pose.
`step_with_external` defers pose extraction; the bridge refresh builds traffic
and loose poses after contacts once per ID. Legacy `step` retains its original
standalone extraction behavior. `bridge.loose_poses()` is separate and
`bridge.merged_poses(&traffic)` chains both lists. Paint caches compare full ID
generations. `bridge.status(&motion)` exposes bounded diagnostic poses/events,
actual held counts, faults and conservative retained scratch bytes, not Car
history.

The source `Honk` event records only ID and duration. The bounded
`HonkOrigin{id,x,y,class}` sidecar captures genuine pre-controller positions and
survives same-step retirement; `honk_origins()` and the existing controller
`step_sequence()` let audio deduplicate transport without adding producer RNG
or a clock. Emit source Toot events before contact crash events.

The focused CPU bridge test uses the actual NativeTraffic constructor and
controller over the existing source fixture. It drives the shared Physical
foreground into that real car through the actual frozen hash, observes the
same ID/paint move from traffic to loose, advances coast, verifies one merged
render input, preserves pause/CPU recovery ownership, and exercises a declined
controller frame followed by successful resume. Existing nine traffic and
seven motion/readiness tests remain unchanged in behavior. No GPU scene,
performance result or full population qualification is implied.
