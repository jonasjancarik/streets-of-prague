# Courier mission integration

The next ordinary family is `JOBS.courier` (`src/jobs.ts:81–119`). This document
records its integration contracts, not live mission admission.

## Shared carried and ground bags

`sop_core::driving::cycle::bags` owns the bounded source ground list plus the
source `Bags.carried` / private parcel overlay (`src/bags.ts`). `Carried::default`
has neither. `carry` changes the carried colour; `carry_parcel` changes only the
overlay. `back()` selects orange while the overlay is on, otherwise the carried
colour. They share the original one list, insertion order, monotonically allocated
bag IDs and graph-budget allocation. Neither is an actor or a collider.

`BagColour::Courier(CourierColour)` retains the three original courier colours;
`BagColour::Parcel` is exactly `#f2a51a`. String serde and `as_str` preserve those
source values. `Car::courier` / `CourierColour` remain the genuine three vehicle
box colours: an orange mission bag does not authorize an unsupported orange
cycle model.

`Bags::near(point, radius)` uses strict distance and first-insertion ties.
`take(id, &mut Carried)` removes the actual same ground object before carrying
its colour. `put_down(&mut Carried, point, heading, height)` performs the genuine
ground drop before clearing carried state. Its lower-level `Carried::put_down`
requires a fallible real drop consumer; refusal keeps the carried object. A
parcel overlay remains visible when an underlying carried bag is put down,
matching source `showBack`. No independent mission bag list or timer is added.

Actual native admission still requires all four Ground and Foot meshes, the real
walker-body attachment, and source ordinary E take/put-down priority. Missing
presentation/drop consumers cannot be replaced by success or an invented ID.
The shared list's existing 128-object bound/lifetime/height rules remain in force.

## Planned classic job boundary

The classic source path chooses pickup 120–500 m away and delivery 350–1200 m
from it using the complete ordered Places/Picker/shared RNG. Its two `goTo`
steps require distance at most 12 m and, if occupied, actual car speed at most
1.2 m/s. Pickup carries orange and delivery clears it; stop/failure performs
the source begun-step cleanup through the same shared owner. Payment is the
source rounded-ten base90 +220/km over distance×1.3, a rounded-ten half-pay bonus,
and the existing timed-spare completion rule. Wallet precedes progress and
Standing (couriers+4, rival taxis−2). These contracts do not authorize a second
mission scheduler, movement owner, boarding rule or reward producer.

Startup pedestrian Eye has a different genuine source branch:
`footCourier.courierWalk` and `handParcel` with real sender/recipient people and
ordinary E exchange. That branch must report unavailable until its actual
route/access/contact inputs and consumers exist. It must not be silently
substituted with classic destinations. Classic acceptance also remains closed
until the real carry/ground/interaction consumers are installed.

## Shared scheduler capability

The existing Core scheduler retains its public legacy Taxi constructor and
fixtures. `enable_classic_courier_after_stop(actual_done)` adds the manual
classic family to that **same** stopped owner; `Plan::family()` identifies the
real recipe. `courier_done()` is distinct from existing `Progress.done` (Taxi),
while failed/earned remain the source shared totals. A genuine completion emits
`CourierDone {paid,courier_rep:4}` after the same synchronous Wallet boundary;
Taxi still emits its original event and retains repeat4 behavior. Courier has
no `again` offer. Its host supplies actual classic-mode proof, Standing, carry
tick and begun-step cleanup; missing consumers are typed Unready.

Ordinary J uses the Source no-needs definition order. Unported Tour/Fetch/Wreck/
Getaway are never skipped to generate another Courier plan: a request selecting
one of them refuses before executing that request. This is an explicit native
admission boundary, not a claim that those source definitions are absent. The
unprompted free-time branch remains separate until its genuine police stars and
complete source done-counter inputs exist; enabling manual Courier does not
fabricate zero stars or reset the existing Taxi auto/repeat clocks.

## Native application handoff

Construct `NativeMissionRuntime::new_with_courier(epoch, seed.progress(),
seed.courier_done()?, lang)` and `native_mission_progress::State::new_with_courier`
for the same private Scope. Legacy constructors remain Taxi-only. Optional
`Seed::courier_done()` failure does not invalidate legacy `Seed::read`, Taxi or
the raw document. A later stopped import uses
`replace_progress_with_courier_after_stop(old, next, progress, Option<f64>)`:
`None` explicitly disables the unowned Courier capability without inventing
zero or replacing the Source scheduler. Bind the legacy projection for None.

All actual actions use `native_mission_host::run_with_courier`, the existing
Frame/Wallet arguments and `CourierResources {carried, ready, mode}`. This
borrows the one application Carried owner. The host reads actual pub Standing
from its projection. `CarryReady::preflight(BagColour::Parcel)` must prove the
real Foot/Ground pictures and ordinary interaction consumers before accepting;
existing accepted jobs do not recheck GPU readiness merely to advance their
retained CPU state. `CourierMode::SourceFootEye` refuses new plan creation
before RNG. A private classic Plan remains that same recipe after later
view/vehicle changes. Derive mode from the genuine source initial-view and
on-foot eligibility rule, not a generic missing-path fallback.

The runtime synchronously changes Carried at actual goTo/end callbacks and emits
bounded `RuntimeEvent::Carry {carried, parcel, back}` observations. **Do not replay
these as mutations.** Completion records carry cleanup, then the real Earn,
then Core completion. Existing sealed receipt sequencing/acknowledgement and
reset rebind cover both counters. Capture patches only the genuinely owned
`jobs.done.courier`, shared failed/earned and actual faction fields; opaque job
data and unsupported raw Courier values remain intact. Courier stop/give-up
clears the begun pickup's carried state exactly as source, without a failure or
a second payout. It does not impose a new still-holding-the-parcel completion
condition absent from `goTo`.

Status retains the compatible runtime profile and fields, adding actual
`id: courier|taxi|null` and `progress.courier_done` (null in legacy-only scope).
Projection status includes `courier_done`. Classic `target()`/`demand()` are the
real current plan point; no passenger/cargo/identity is manufactured. The same
metadata corridor and minimap consume that target. Runtime output remains the
existing reserved32 records; Core16 +Earn1 +at most2 carry callbacks fit its
preflight19 allowance. No second update clock, graph scan or per-step JSON parse
is introduced. Live ordinary-control verification remains the application lane.

## Connected application wiring

The application now uses the full shared-owner host in its three update/action
paths, including the before-contact hook and CPU fallback. Stop, interruption,
reset and load use that same owner; Carry observations are never replayed.
Fresh/imported known Courier counts construct the matching sealed projection.
An unsupported unowned counter narrows the stopped controller to legacy Taxi
without resetting Source offer clocks or changing the opaque save field.

Admission proves the installed eight-mesh bank and actual bag interactions.
The current city-life `--cycles` profile supplies those owners. The cached HUD
shows `J JOBS` / `J ZAKÁZKY` only for an available supported manual job. Successful
whole-save load clears manual carried state after the qualified candidate commits,
matching Source's new Bags owner; ordinary same-page reset does not add that clear.

Strict native/render all-target checks pass for the assembled application. This
records connected implementation; release-build and ordinary-control Courier
route, bag appearance and reload/GPU checks are still pending. Source pedestrian
Eye exchanges, unprompted Courier offers, other job definitions, portraits and
broader stage/release acceptance remain open.

## First live Source completion

Frozen `6f08869b` (source `eff23cb8`) completes the real Újezd → Anděl Courier
in `docs/evidence/rust-courier-smoke/1796131443006-42996`. Ordinary walking,
Hatch entry, briefing, pickup, orange put-down/pickup/remount, road driving and
the pedestrian delivery reach the unchanged Source 12 m condition. The actual
spare ratios 0.1847368421 / 0.3575107296 pay exactly 454 Kč: money 10,454,
Courier done 1, earned 454, failed 0, couriers +4, taxis −2 and pubs unchanged.
The parcel clears before payout. No passenger or imaginary recipient is created
for this genuine classic recipe.

Delivery TPV, real pedestrian Eye and normal overhead were reviewed. The real
walking graph offers a 206 m path; the mission reaches its own arrival radius
before traversing that whole route, so this is not a full-path walking claim.
The overall receipt remains failed on the subsequent return to the Hatch:
the static path to the opposite front door crosses the real parked body.
Source E can handle actual door selection/approach from its interaction region;
the observer's exact-door requirement is being removed. Manual save, menu/fresh
reload and GPU recovery remain pending for this completed job. The single owned
process exits cleanly; no full lifecycle, stage, audio or FPS acceptance follows.

Repeat `1796131901070-20184` completes delivery for 449 Kč and also returns to
the original Hatch through ordinary E. F5 writes a Source-valid save containing
money 10,449, Courier done 1, earned 449 and the exact faction changes. The
subsequent menu load restores those values at the saved clock and new scene
epoch. The observer then rejects `ready:false`: job admission also requires the
traffic owner to have received its first ordinary tick after load. Persistence
verification must check the actual owned runtime/projection independently of
that admission gate. This receipt remains failed; fresh launch and GPU recovery
are still pending. Its orange back TPV, full ground Eye and delivery pedestrian
Eye were reviewed. The one process exits with code zero.

## Qualified classic lifecycle, 1 December

Receipt `1796132395956-47852` passes the complete classic Courier lifecycle on
the unchanged frozen `6f08869b` executable. Actual remaining-time ratios
0.1843859649 / 0.3588698140 pay exactly 454 Kč; money is 10,454, Courier done 1,
earned 454, failed 0, couriers +4, taxis −2, with Taxi done and pubs unchanged.
Ordinary E returns to the original Hatch. Pause holds clock/body/progress; F5,
menu import, fresh-process resume and GPU recreation retain the exact values.
Both owned processes exit with code zero. All 14 captures were reviewed,
including the carried/ground parcel, completion, cockpit, TPV and normal overhead.
This run has coarse city facades; cockpit/material completeness remains separate.

The run executes 28,647 unchanged 1/60 s steps: 475.45 simulated seconds in
57.33 seconds of control-command time, with no readiness yields. This is roughly
8.3× command throughput, not a frame-time or audible-output measurement. Earlier
failed receipts remain failed. Pedestrian Eye sender/recipient exchanges,
unprompted offers and other job families remain open.

The same executable's Taxi regression `1796132488114-6728` reaches its exact
135 Kč payout, then exposes a real E interaction regression: a traffic-only
profile incorrectly requires the absent Bags owner when remounting. That profile
has no bag producer. The application repair requires a real owner for enabled
cycles, an existing bag owner or actual carried state, while allowing ordinary
car selection in an empty traffic-only profile. The new executable must repeat
the Taxi lifecycle before that regression is qualified.

Frozen `ec8f2c7c` (source `bfaf3df9`) now passes both profiles. Its classic
Courier repeat `1796133423972-18072` pays exactly449 Kč, retains the matching
money/counters/reputation and passes bag handling, Hatch return, pause,
F5/menu/fresh reload and GPU recreation. Both processes exit zero; eight
selected parcel, completion, cockpit, fresh/recreated TPV and overhead views
were reviewed. This run records278 pickup collisions and damage0.7077654;
delivery adds none. It proves the mission/ownership lifecycle, not clean
autonomous driving. Those contacts are preserved in the receipt. The same
candidate's complete traffic-only Taxi regression also passes independently.
