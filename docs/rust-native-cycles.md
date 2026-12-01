# Native cycle adapter checkpoints

## Controlled player integration, 30 November

The native `--cycles` path now connects source Bike/Moto controls, ordinary E
quick seating/exit, same-lease loose ownership, actual SELF rendering and
source-compatible cycle saves. The original hatch remains a real parked body.
Scene loads prepare the complete candidate before exact-document auto writes,
then install Game, player ownership, Motion/Bridge, Traffic and picture inputs
together. Physical remains the only handling mode. Courier-carry player admission
is still refused until the carried-box consumer is connected.

Device qualification is running with `scripts/rust-cycle-mount-smoke.mjs`.
The first receipt `1796078745428-31916`, binary
`e726911666c29c6dfd8fd8a91239e9b87d2cf89989736c214a8deaa0f36afa7b`,
stopped at startup with `city presentation owners disagree`: the prepared Motion
existed before Traffic was created. Traffic is now prepared before the auto write
and installed in the same scene transaction. This failed receipt remains intact;
it provides no mounted movement, appearance or performance acceptance.

The connected receipt `1796078958138-35552`, binary
`515e42116eba4fde84a36b691f19e6532346c488b4fbf9321944e283ac9e6664`,
passes both genuine non-courier Bike/Moto save seeds, ordinary E dismount/remount
under the same live CityId, source SELF without an NPC seed, short throttle/steer/
braking, pause, timestamped manual save, two-press menu load with exact raw auto
publication, fresh-process load and actual GPU destruction/recreation. All four
owned processes exit cleanly. The original seed and saved manual documents remain
unchanged. Sixteen captures include both kinds in TPV, true pedestrian Eye after
dismount, and normal overhead; the integration owner reviewed those views. The
very close Eye inspections naturally crop parts of each vehicle. This does not
qualify a mounted first-person cabin, natural on-foot discovery, player courier
bags, all night/weather conditions or full population/world inputs.

The silent fixed-step commands complete1,640 steps /21.33 simulated seconds in
0.872 wall seconds, with zero readiness retry. Cold starts, capture and device
rebuilding add wall time. This is correctness-test throughput, not FPS or live
audio acceptance. The preceding receipt `1796078861626-46864` remains failed:
Bike completed its lifecycle, but the original Moto throttle/braking sequence
travelled9.84m and exceeded the unchanged8m corridor bound. Lower ordinary Moto
throttle keeps the successful route within that same bound; physics was unchanged.

The ownership-preparation notes below describe their earlier checkpoints;
remaining device and broader gameplay gates stay open.

NativeTraffic now has additive initialize_vehicles and step_with_vehicles entry points. VehicleAdmission carries actual Wardrobe and spare ejection capacity supplied by the owning Crowd. Resource callback receives the genuine VehicleNeed, including courier colour. Old initialize/step/people/external overloads keep their four-wheel constructor gates and default behavior.

This explicit preview reserves at most7 future ejected people alongside ambient1/capacity8, below the source simple rider pool64. Before constructor RNG, admission counts every mounted traffic/external loose rider, preserves the future shared CityIds and refuses a cycle if the actual remaining person reserve is insufficient. It retains the exact selected candidate. No person lease is consumed until actual source throwRider. This is a bounded integration preview, not full source-population/performance qualification.

CyclePose is a separate genuine tagged packet, with real Kind/courier/paint, sameCityId, common transform, velocities, braking, retained source Ride and RiderLook. poses() stays four-wheel only; cycle_poses() is the separate cycle bank. Source pre-controller honks likewise expose cycle_honk_origins with true Bike/Moto kind; ordinary origins stay unchanged. Fixed7-slot cycle sidecars preserve the old <2MiB scratch bound rather than allocating another1024 large pose packets. No actor is silently dropped when a cap is reached.

advance_cycle_presentation(dt) is an actual render-refresh hook, never a physics-step hook. It advances source lean and eligible rider clocks on the same owned cars, without creating Physics or a temporary actor list. The readiness reserve bounds this preview below source fallback capacity. Genuine close-rider claim order remains an explicit host hook, never GPU state mutation or CityId-derived appearance.

The first native traffic test resumes the actual retained source Bike/Moto candidate through missing resource/person readiness and checks genuine data, pre-controller family/origin, same-lease detach/retirement and original four-wheel behavior. All11 native traffic tests pass. These initial CPU prerequisites are now connected by the opt-in native host and the live receipt below; they do not establish full cycle/player coverage.

## Connected native ownership/effects ABI

NativeCrowd::new_with_capacity(graph,ids,ambient,capacity) keeps actual ambient target separate from capacity (default intended host1/8; old new keeps capacity=ambient). spare_ejections reserves any still-unadmitted ambient person and reports0 while another actual candidate is pending. Native ejection runs against that same Core Crowd and shared IDs. Pose now exposes actual then/hurt/grave/rider_seed in addition to the prior appearance, animation, support and Transform. Ejected people remain group1/person=their real Crowd serial; a present inherited rider_seed chooses the same source model, never a fake rider-group person.

NativeMotion CycleEffects receives the actual Key and owned Car. Both active and standing passes preflight before same-lease detach, call throwRider before collideBodies, then use source role-aware smash. Old no-effects wrappers refuse a required rider effect before detaching, and remain compatible for ordinary cars. Loosely coasting cycles keep source internal coast and never receive newly invented Physical solvers. Held actors keep their real support/pose/lease and kinematic collision policy.

native_motion_bridge::cycles (child file native_cycle_contacts.rs) owns NativeCycleContacts, the genuine Bags and ThrowRider state. Inputs borrows NativeCrowd, WalkGraph, Wardrobe, gameplay RNG and actual person readiness. This is a source-effect adapter, not an always-Unready placeholder. Bridge.collide_with_cycles starts its strictly stamped begin_step after Crowd update, ages existing bags immediately before the body passes, executes actual ejections and latches failures. New bags stay age0. Event{car,person,bag} maps actual cycle ID to its new person lease for the host's once-only visual handoff. No audio, health, crime or police event is fabricated. bag_poses returns actual local bag_id/colour/model and source age/position; ground height is sampled only through the real NativeKnown world.

### Mission boundary inside a cycle step

Source `main.ts:2742–2745` orders Crowd, Bags, missions, then shooting and the
body collision section. `collide_owned_with_cycles_after_bags` supplies the
missing installed mission boundary without a second Bags clock:

```rust,ignore
bridge.collide_owned_with_cycles_after_bags(
    motion, traffic, host, ground, cycle_contacts, cycle_inputs,
    |inputs, host, traffic, motion| {
        // Same real Crowd/RNG; these body owners are read-only for cargo lookup.
        // Observe/acknowledge a runtime receipt even if the host call fails.
        mission_host.update(inputs, host, traffic, motion)
            .map_err(|original_error| { /* retain/log original error */
                native_motion_bridge::Error::BeforeContacts
            })
    },
)?;
```

Only an updated matching Traffic receipt calls this hook: successful Bags update
first, callback once, active body pass, standing body pass. The callback borrows
the original `Inputs` Crowd/RNG and receives shared HostBodies/Traffic/Motion
references, so this seam does not authorize a body handoff or create a lease.
All existing collision overloads delegate the same algorithm with a no-op hook.
The static generic callback/reborrow adds no allocation, actor scan or RNG draw.

Initialization/Held receipts neither age Bags nor call the hook. If the player's
clock still advances on an optional traffic hold, Main runs the mission host
once outside this function for `!cycles || !receipt.updated`, and inside the
hook only for `cycles && receipt.updated`. A paused Game does not get a mission
clock merely because this API exists. Root owns these application conditions.

A callback error latches the Bridge and skips **both** body passes. Bags or a
mission prefix may already have changed; the same step cannot be resumed or
replayed, and its original typed mission error/receipt remains with the caller.
Later calls return the latched error before Bags/callback execution. Whole-scene
recovery retains the established explicit owner teardown contract.

The focused CPU carriers use an actual existing cycle shunt to create the bag,
observe its next real height query before the callback and exactly one age
increment, then check genuine rider ejection after the first callback. They
also cover the standing-car pass, held-frame suppression, same leases, and
callback failure/no replay. They introduce no new source corpus or GPU claim.

Host order (no main edit in this lane):

1. Construct NativeCrowd ambient1/capacity8 and cycles::NativeCycleContacts from the actual shared graph budget; keep both across GPU recreation.
2. Initialize/step NativeTraffic with VehicleAdmission{wardrobe,spare_ejections:crowd.spare_ejections()} and the genuine full frame/rider/crank/bag/audio callback. Prepare the real pre-Crowd person snapshot.
3. Run Game, guarded loose advance, bridge.step_traffic_with_vehicles, real Honk transport and Crowd.update_before_contacts in the established source order.
4. bridge.collide_with_cycles(motion,traffic,game,world,state,Inputs), existing ordered body/person audio and NativePersonContacts; then crowd.refresh for final Down/support packets.
5. At actual render refresh, bridge.advance_cycle_presentation runs owned lean/ride clocks once. NativeTraffic/NativeMotion.visit_cycle_cars_mut expose the SAME cars for the host view's genuine source close-claim order. These hooks never assign an ordinal themselves. Respect CarPool's retained body-key group order when planning multiple claims.
6. bridge.refresh_poses_with_cycles publishes ordinary/cycle union plus actual bag packets once; merged_cycle_poses chains genuine traffic and loose cycles. Existing poses()/merged_poses stay ordinary-only. Root renderer and streaming demands consume the separate true packets; no FourWheel proxy exists.

Cycle resources stay gated until the actual consumers are installed; source-ground/fence fidelity, full population sizing/recycling and player cycle boarding remain incomplete. The fallback figure bank must support an ejected pre-claim rider's ordinary appearance choice as well as a genuinely claimed M013 seed. Do not silently hide an unsupported new person.

Validation: old Motion11, Bridge2, Crowd1 and PersonContacts2 tests pass; the new full native owner/controller test verifies same lease, real Down person and bag, source person-pass behavior, coast, pause/resource-only recreation, individual unknown-terrain hold/resume and exact ID retirement. All11 NativeTraffic tests also pass, with strict native binary/affected-target Clippy. This is CPU integration evidence; the parent owns the real Prague --fast ordinary-control cycle/courier impact and TPV/eye/overhead/GPU recovery check.

## Practical native cycle check

`node scripts/rust-traffic-smoke.mjs --cycles --noon --facade-cache=PATH` launches the actual native host with `--cycles --crowd --traffic --source-atmosphere`. Cycles correctness defaults to silent accelerated fixed steps; `--realtime` retains ordinary render cadence for diagnosis. The script keeps the existing eight-class checks for ordinary runs and counts traffic/loose cycle packets separately, with actual Crowd capacity8 and unique shared IDs.

The bounded helper enters the actual hatch early using ordinary walking and timed boarding, then uses modest Physical steering on the established Zborovska corridor toward a naturally opposing cycle. At the first close mounted rider (within25m of the actual camera), it pauses ordinary play for TPV, eye and overhead inspection, restores TPV and resumes genuine contact. Constant idle/handbrake waits use30-step batches only while every actual cycle is farther than40m; close/just-passed cycles and steering feedback stay per step so source transient contact events are observed. It records observed and captured kinds plus missing Bike/Moto visual coverage explicitly; one natural Moto/ejection slice does not qualify every kind or close Bike/crank presentation. Success requires the actual foreground contact to transfer the same car lease from Traffic to loose motion, create a real Down person with the inherited source rider seed, and retain a genuine dropped bag when the source event includes one. It then stops with ordinary brakes, uses timed exit, and looks at the actual ejected person/bag from pedestrian Eye height before timed reentry. The capture checks actual support under the eye (source standing eyeH1.75m, human-scale guard1.45..1.95m), the real person identity and the genuine M013 handoff/bag submission when applicable. The harness subsequently checks pause and GPU recreation against the retained car/person/bag owners. No actor, class, seed, pose, velocity, damage or effect is injected. A missing natural encounter fails with `failure.json`, last state, trace and available captures; it is not repaired by spawning a cycle or skipping a selected candidate.

The feature-lane script was syntax checked before the real parent runs below. It does not qualify full density, source-complete world collision, runtime population coverage, audio timing or performance.

## Connected native Moto/ejection receipt, 30 November

The native application installs `--cycles --crowd --traffic --source-atmosphere`:
actual frame/crank/simple-person/bag banks, shared M013 capacity2, source view/claim
coordination, real Crowd capacity8 and actual cycle/contact ownership. Ordinary
traffic retains its previous constructor path. Physical remains the only handling
selection; player mounting/driving a cycle is still a separate incomplete feature.

`node scripts/rust-traffic-smoke.mjs --cycles --noon
--facade-cache=.codex-attachments/cache/facade-directed-route` now passes at
`docs/evidence/rust-traffic-smoke/1796071307065-18068`, binary SHA-256
`d8661044c3c4ab8b3c28321851193e109f997c2bcb0cb0bbab6f1e2a5d6a27fa`.
The real noon cohort contains39 vehicles and both Bike/Moto data. Ordinary walk,
timed hatch entry and Physical steering meet an actual opposing Moto. Its camera
distance selects a genuine fitted frame and first M013 rider, seed104729. The
actual foreground contact records hit4.8554m/s, moves that same cycle18/gen1 into
loose ownership and creates Down person40/gen1 with that seed and actual Look,
plus green courier bag1. The M013 controller hands off to that actual new person.

Normal brakes, timed exit and reentry pass. The pedestrian Eye capture is1.74949m
over actual support and visibly shows the real detailed person, tipped motorcycle
and bag; TPV and normal overhead were also reviewed. Pause freezes those owners.
Real GPU destruction/recreation preserves car/person/bag IDs and immutable source
owners. The added GPU buffers total3,342,104B; prepared source resources2,762,128B
and view staging/controller802,996B are reported separately, with the existing
M013 asset and FigureKit textures shared rather than copied.

The silent fixed-step check completed2,941 steps with no readiness retry. Its
constant-input30s observation loop took0.520s (57.7× simulation/wall throughput);
steering and every step near a cycle remain individually observed. Cold starts,
captures and GPU rebuilding are additional wall time. This is correctness-test
throughput, not FPS or performance acceptance, and does not qualify live cycle audio.

Close Bike/crank visual coverage is explicitly missing from this natural encounter;
the result records `missing_visual_kinds:["bike"]` and does not claim all-kind
qualification. Other detailed rider catalogue choices, full population/world
inputs, player cycle boarding/saves, all courier colours and night device views
remain open. The source lamp-bit correction has focused CPU coverage.

Failed receipts remain unchanged: `1796069964980-45308` required both kinds near
the stationary spawn and left the view overhead; `1796070462576-42132` did produce
the real ejection/bag but its idle batch missed the transient event; and
`1796070709129-36816` passed that event then exposed the genuine GPU recovery
support fault. The script now observes every step near any cycle and uses actual
camera distance. The typed recovery guard below fixes unavailable support without
changing gameplay holds or accepting invalid transforms. An earlier complete
ownership/recovery pass is retained at `1796071209767-33852`; the final receipt adds
the required pedestrian Eye inspection.

## Presentation recovery guard

Before advancing cycle visual clocks or close-rider claims, the host calls `bridge.presentation_readiness(motion, traffic, &world)` using the same immutable Ground view as the subsequent pose extractions. `PresentationReadiness::SupportUnavailable` means only actual `car_transform` support is temporarily unavailable; return without changing the existing traffic, loose, person, bag or view packets. It does not mark a gameplay actor held or change any lease, source clock, claim or simulation state. GPU rebuild can reupload the retained CPU presentation while streaming support becomes available again.

The bounded guard uses the existing common car transform, including its exact support queries, and scans all owners without allocating. It validates retained support/transform presence for already held actors. Only `ExtractError::Unready` is temporary: nonfinite heights from a provider claiming ready, malformed body/support data and duplicate ownership remain latched faults. This first correctness guard repeats transform queries before the two existing claim extractions; reducing that measured work can follow independently. The focused cycle owner test checks unavailable traffic and loose presentation, unchanged person/bag/ID state, readiness resumption, and a genuinely invalid ready-height provider.

## Player ownership preparation (not live mount admission)

`CityVehicle::into_parts` moves the actual Car and Support out alongside a non-Clone `CityVehicleOwner`. That private envelope retains the original city lease, source paint/kind and budget charge; `join` returns one CityVehicle without allocating or minting an ID. The native `NativePlayerVehicle` holds this envelope while the sole controlled mutable body resides in Game.car. It reserves one real parked-hatch slot and uses mem::replace with the real incoming city body/support. A clean refusal returns the entire incoming CityVehicle unchanged.

Body identity and player role are separate: Key::Foreground always identifies the original hatch, even when it is parked; the mounted body keeps Key::City(id). `controlled_key`, `controls(game,key)` and `body(game,key)` expose those contracts without inferring role from the reserved key. The parked hatch can continue changing through its actual coast/contact owner, and release restores its current body rather than a stale clone. A host must reserve the real Motion return destination before release, and must reset the owner together with its Game on scene replacement. Interaction/return-slot reservation, source TwoWheel controls, quick seating/fall handling, SELF rendering and real Bike/Moto save/restore remain required before the host may enable mounting. No always-ready placeholder or new selectable handling mode is introduced by this checkpoint.

Controlled NativeKnown movement now calls the same extracted `driving::cycle_velocity` phase as source Car.update through `native_car::advance_on`; ordinary four-wheel Physical remains unchanged. Game PlayOptions carries explicit RoadConditions and cycle tuning with dry/default compatibility. The old `advance` overload retains its earlier cycle loose-only control gate. No new Physics or position integrator is created. Existing actual source plane traces (20 Bike/Moto cases), original cycle contacts/loose gates and the Physical hatch golden verify this connection; full source fences/rims/tree providers and live ownership/interaction/render/save installation are separate prerequisites.

Production player ownership now requires `NativeMotion::reserve_control_return(vehicle)` for a fresh restore or `take_for_control(id)` for an existing loose body. Both return a non-Clone ControlTransfer holding the actual body/lease plus an opaque return-slot permit from that specific Motion owner. NativePlayerVehicle::take_control(game, transfer, motion) validates the real destination before swapping either body. release_control(game, motion) returns the same transfer for return_controlled; foreign owners refuse without losing it. No caller-provided capacity boolean or numeric key can authorize this. The reserved slot also counts against actual shunt capacity. Dropping a cold candidate cancels its reservation; a refused live mount returns the whole transfer so its existing actor can be reinserted, without reroll or retirement. Source splice ordering is preserved when a loose actor leaves, and source push order when it returns.

`PlayOptions::actor_local_parked_car` is an explicit NativeKnown opt-in after dismount: Game::step_ready_with_options requires the actual local pedestrian footprint, while an unavailable unoccupied original hatch retains its genuine body/support/pose and gets car_held with zero current velocity. Its solver/coast clock is not advanced or sampled in unavailable data. Driving or active boarding still requires actual car support through requires_car_support(options). The default step_ready/tick wrappers preserve the earlier all-car gate and paused short-circuit query order. Invalid body/support/resource states are not classified as temporary actor holds. Host streaming/demand and body-contact kinematic policy must use these same actual-role predicates and the retained-pose provider.
