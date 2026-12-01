# Native empty city-cabin ownership

The first admitted cabin family is actual Sedan/Default source profiles whose
variant ID is `sedan`, preserving the complete exact variant name and Physical
fields. Diesel/electric/emergency bodies, passengers and occupied theft remain
unavailable. A null variant is an explicit NativeProfile save/restore case;
natural source constructors refit to named variants and are never rewritten.

`CityVehicle::from_restored_four_wheel` validates the complete fresh body,
profile/doors, support and bounded #RRGGBB paint before charging the existing
body budget or allocating an ID. Saved scalar damage and validated dents/lamp
state stay on the actual Car. Runtime suspension/rollover/bridge/fatal state,
velocity and visual clocks are not admitted as save state.

Cabin vacancy is private provenance. Only the genuine restored-player producer
currently creates it; Traffic spawn and detach keep unknown occupancy even when
the body is loose or has no cycle rider Look. Splitting/joining a CityVehicle
preserves the original lease, paint, budget and provenance without allocation.
The provenance is retained privately while SELF owns the cabin, and follows the
same body back to loose ownership after a real player exit. No public vacancy
setter, driver deletion or fake Crowd evacuation exists. Actual tile parked-car
production remains a separate missing integration input.

`Game::take_seat()` is the common source transition used by existing timed seated
and internal quick paths. Hosts may use it only after admitting the real body,
owner, support and SELF resources. `interaction_plan_for_car` borrows a candidate
before ownership transfer and runs the same existing reach/door/level algorithm;
it never clones a Game, selects a different body or certifies resources.

The cold native adoption helper now uses the SAME real take_control/return-slot
primitive and Game::take_seat, setting phase Seated and retaining the qualified
SELF Look separately from NPC rider state. It requires the genuine original
Hatch cached pose, validates real target support/Physical readiness, and returns
the entire transfer unchanged on refusal. Four-wheel render refresh does not run
cycle lean/ride clocks, and four-wheel impacts cannot invoke cycle SELF ejection.

Timed native entry/exit now calls the same Game.interact/Boarding implementation.
Admission still requires actual presentation/save/Main integration. The planned
ordinary scenario starts from a genuine source-compatible named Sedan save,
quick cold seat, timed E exit, walking around it, timed E remount, a short Physical
drive, save/menu restore and GPU recovery. Default-launch parked Sedan admission
requires its actual parked producer. Existing source GetIn/interaction fixtures
remain the transition oracle; unknown occupancy, lease/budget and cancellation
checks protect this new host boundary.


Host transition ABI:

- `try_interact_loose_with_cabins(game,motion,traffic,world,bags,SELF,ready)`
  extends the existing shared E selector. Its separate CabinAction leaves legacy
  MountAction matches unchanged. The actual chosen body is tested; unknown
  occupancy or missing resources never causes a skip/reroll to another vehicle.
- `interact_owned_cabin(game,motion,world)` uses ordinary timed E, including
  source walking-only cancellation and real immediate leave/fallOut when the
  GetIn exit cannot run. ImmediateExit returns the existing owned PlayerOutcome;
  the host applies Hurt then consumes after_hurt as with ordinary source exits.
- Call `prepare_boarding_step(game,motion)` after real ready-step admission and
  before the existing Game tick. Call `reconcile_boarding(game,motion)` directly
  after E/tick, after draining that actual body's impact/audio notification and
  before the loose/traffic phase. These hooks do not advance simulation clocks.

Entering owns the real body but is not driving/player-car role. OutOpen/Rise
keeps the same body and driving role until Core emits left. No fake driving=true
is used to release a completed/cancelled transition. Original Hatch body/support
and retained pose stay in its actual parked slot throughout. Physical is the
only selectable handling; source loose coast remains an internal actor state.

A temporarily hosted entry body retains its original loose index. The active
pair pass merges it there, and the traffic bridge inserts its real frozen body
there rather than appending a duplicate host object. Cancellation reinserts at
that original index; a genuine completed exit appends, as source loose.push.
One existing reserved return destination protects both outcomes. This remains
bounded by the existing 1024 city / 1025 external-body limits; no per-step heap
allocation or new actor is introduced by this ordering seam. The current native
Motion owner removes loose bodies only through the single reserved player
transfer; other shunts append, so the retained index cannot silently shift.

Temporary world unavailability retains the actual owners and clocks; source
phase/invalid-reservation failures refuse before a clean transfer or latch a
fatal retained transfer after an impossible mid-commit failure. Root scene
replacement must continue replacing Game+player+Motion+bridge as one prepared
candidate. Dropping an old owner releases its actual lease and reservation;
restoring creates a fresh lease, never persists a runtime CityActorId.


The final timed Game tick may already advance the target before its left/cancel
hook returns it to Motion. The private return state carries a one-step consumed
receipt from prepare_boarding_step plus the actual changed Game.elapsed. Motion
then preserves that actual updated body/velocity, refreshes its genuine pose,
and skips only the duplicate coast in the same frame. The next real step coasts
normally. This is not a streaming hold or a new clock, and does not zero motion.
The focused regression keeps velocity nonzero through the actual timed exit,
checks the same-frame body is unchanged and the next step moves it normally.

## Native application connection

Main now connects the atomic saved-Sedan candidate, shared timed E controller,
real body/SELF packets and acknowledged retained visual history. Compilation
and strict native all-target Clippy pass; the bounded device receipt is below.
The bounded save path requires `--traffic` and an actual `--near-traffic-cache`,
without `--cycles`. It does not create parked cars or manufacture empty cabins.

Source preformed detailed Sedan geometry is the current picture scope. Nonempty
saved dent blows refuse before lease allocation or `auto` publication until real
deformation/seat fitting is prepared; saves continue preserving actual damage.
Closing loose-door clocks and actual returned wheel/hinge pictures are connected
to Main, including the actual positioned close events and same-ID picture refresh.
Strict native all-target Clippy passes. Broader device coverage, full vehicles and
Stage 5 completion remain open.

Returned four-wheel Pose packets retain optional WheelPicture copied from the
actual Car (steering, travel, four current door angles, actual suspension-present
flag). No clock or synthetic steering runs during snapshot extraction. Source
Car.swing is advanced separately once per render: current Game target, actual
parked original, then Motion loose insertion order. Each non-Game close delivers
DoorShut {key,x,y,count} immediately; Events::doors_at uses that actual point with
the unchanged current player listener, shared event sequence and backend.

After clocks, refresh_loose_wheel_pictures_owned(motion,host) updates only these
retained fields without world queries or transform work. It first validates all
IDs/classes. A stale loose packet for an actual same-ID host body is removed
rather than falsely faulting when E transfers ownership before the next physics
step. Missing/foreign peers remain errors. The strict legacy refresh is also
available when no host transfer is possible. Counts remain bounded by existing
owned city/pose capacities, and this adds no per-frame heap allocation.

## Connected device receipt, 1 December

`rust-sedan-smoke/1796086635586-43896` passes with binary
`59cb7f01f4f73bf5030f7316454cb3a9c8576505fc66eebaff2d11ded44d7a0a`:
source-valid named petrol Sedan quick restore, ordinary timed exit, walking,
entry/cancellation and same-ID remount, short Physical drive/steer/brake, pause,
timestamped manual saves, exact menu `auto`, fresh-process restore and real GPU
destruction/recreation. Both seated exit-open and already-on-foot exit-rise
saves follow actual `Game.driving`; pending entry also saves Walker/car:null.
The original Hatch remains its actual separate body. A known logical radio field
survives on-foot saves/remount without an audio device and never seeds that Hatch.

Eleven captures cover TPV, ordinary driving Eye (chase), true pedestrian Eye and
normal overhead. The pedestrian inspection uses ordinary walking and the actual
returned body transform, not its stale unoccupied Physics origin. Prepared
facades/windows, HUD and minimap are connected. Both owned processes cleanly
exit. This is muted accelerated correctness, not audible quality or performance.
The affected Bike/Moto/minimap receipt `1796086654446-45576` also passes on this
same binary after the shared host/renderer changes.

Failed receipts remain failed: `1796085833120-6776` panicked because the renderer
incorrectly required driving throughout exit. Core emits LEFT at Open→Rise, then
finishes the on-foot rise animation; the host now retains its actual body and
joins source loose order at LEFT. `1796086381831-43900` completed gameplay/menu
but failed GPU recovery because refresh latched temporary GPU absence as fatal.
Refresh now preserves CPU history and visual clocks until resources are ready.
Strict native all-target Clippy passes after both fixes.

This closes the bounded first named-Sedan scenario only. Natural parked-car
production, other vehicle profiles/theft/passengers, formed coachwork/dent
fitting, far occupants/hinges, full world coverage and Stage 5 remain open.
