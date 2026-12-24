# 047 · Windows simulation dependency inventory

Companion to the [architecture proposal](047-windows-simulation-readiness.md).
This is a **static control-flow audit** of the full-city Windows R2 path at
R129, including paths not taken on the recorded walk. No engine changes in
this audit. It covers the host decisions that can suppress, defer or strand
a fixed step, the producers behind those decisions and the difference
between a delayed frame and a blocked simulation. It is not a dynamic proof
that every combination of options can make progress.

## How to read the inventory

- **P** marks a necessary physical fact. Missing exact support must never
  permit an invalid solve, even for an offscreen body.
- **G** marks a gameplay or ownership invariant. An actor, choice, effect,
  passenger, mission, balance or transaction must remain valid. Usually
  the action can wait locally. Some effects must be resolved this tick.
- **V** marks a visual, sound or presentation dependency. Keep the output
  complete. Move its wait to the consumer of the output.
- **I** marks an implementation dependency. A budget, retained state,
  immutable owner check or ordering constraint may be indispensable today.
  Change its owner, scope or timing before removing its ability to block.
- **L** marks an intentional mode or lifecycle boundary. Count it separately.

The letters describe *why the input is needed*. The last column says *what
may wait*. Mixed rows require splitting the query. A render model can supply
a physical hull. A graphical fence can protect real memory. An invented
height or a false line of sight can corrupt play.

Source references are relative to [sop-native/src](../.codex-attachments/r2-live/rust/crates/sop-native/src/)
unless marked [core](../.codex-attachments/r2-live/rust/crates/sop-core/src/),
[world](../.codex-attachments/r2-live/rust/crates/sop-world/src/) or
[physics](../.codex-attachments/r2-live/rust/crates/sop-physics/src/).
The local handover preserves the exact source. Names such as
`actual_parked_vehicle_support` are searchable in Rust or the trace. Nested
reasons, aliases and fast paths are listed separately from root decisions.

## A. Who can deny a normal tick?

In the packaged game `--rapier-r1` runs the fixed clock and static world.
`--rapier-r2` adds moving bodies and contact handling on that same step.
The normal route is redraw → `advance_r1_frame` → `tick_game` →
`tick_tram_frame` → `tick_world_step` → R2 solve →
`update_city_traffic_mode` → `finish_world_city_tail` → completed world
counter. Transit wraps the ordinary walking and driving path whenever
those services are enabled. It is not confined to passengers.

| Location | Current dependency | Class | Correct scope |
| --- | --- | --- | --- |
| `main.rs:14013–14461,14942–15104` | Redraw delivery, visibility, minimized window, event work, memory sampling, installing jobs, manual quality pause, device loss, renderer/queue polling, presentation pacing | L V I | No redraw means no real-time tick attempt. Bound main-thread work and measure inter-redraw and GPU waits. Do not label every slow frame a physics wait |
| `native_physics_host.rs:138–189`, `native_startup_stock_main.rs:76–99` | Paused, suspended, occluded, loading, cold startup, pending restore or starting candidate, missing game model, exit after a retained frame | L G | Keep these boundaries, preserve old scene until new scene and required initial picture can commit. Focus alone is not the pause predicate |
| `native_physics_host.rs:163–208`, `main.rs:4086–4147,4175–4185` | Photo weather, map mode, metro/train ride and exit waiting on arrival use different clocks. A retained world, contact, transit or R2 prefix resumes before the ordinary readiness path | L G I | Keep the explicit modes, exact inputs and one-time actions. Remove global continuation ownership as the consumers migrate |
| `native_physics_host.rs:199–216`, `native_physics_main/clock.rs:46–100` | Missing stream (`stream_preparing`), physics not ready, view/actor gate, planned step denied. The clock drops held wall time, clears its fraction and skips the first unheld interval. A failed batch drops remaining planned steps | I | One admission site. Distinguish normal sub-1/60 s redraws, true waits, paused time and recovery. No second discard on successful resume |
| `streaming.rs:2859–2874,3197–3212` | `view_coarse_image`, `actor_coarse_image`. Camera region plus four ±8 m corner samples for the required car and/or foot/air actor | V I | Retain checks for delivering a complete picture. Require an actual CPU footprint and collision coverage for movement independently |
| `streaming/view_distance.rs:24–26,405–422`, `streaming/r1_upgrade/enabled/render_fallback.rs:41–54` | Current view must have an in-cone tile and a valid coarse/fine page or authenticated previous image for the selected tiles. In steady live view the distance test already narrows to half a tile. Initial and changing views can require more | V | Keep safe fallback generations, first picture and device recovery. A camera turn must not deny physics |
| `streaming.rs:2867,3700–3707,3776–3780,3820–3823` | `built_up_navigation` requires the current built-up data revision. CPU ground and placement checks separately use resident world, map coverage, landmark bases and overlays | G I / P | Use a coherent graph revision for dependent policy. For physical queries require actual data on the correct level. Never infer readiness from a render bit or the default height returned by an unguarded query |
| `native_physics_main/enabled.rs:704–716,2058–2060` | Global ready bit plus pole, lamp, sign, support pose and bench readiness. The first matching inferred reason can hide another | P I | See C. Authorize the precise affected support, report each unmet prerequisite independently |

### Other entry points and lookalikes

`main.rs:12143–12268` checks scripted lifecycle, validity, frame/step
budgets, audio mode, ground and preparation. It calls `tick_game` directly
after `can_tick_with_options`. The real-time clock and redraw are different.
Replay targets, worker-wave boundaries and presentation throttles in
`native_replay_pump.rs`, `native_scripted_batch.rs` and
`main.rs:14013–14027,15036–15096` are test controls. The non-Rapier branch
at `main.rs:14449–14460` uses the image gate too. R1-only driven-car
initialization at `native_physics_host.rs:319–346` is separate. A failed
command, `Err`, `ensure!` or fatal device loss is a failure, never a successful
short run or an ordinary retry. `Ok(false)` in a UI handler may mean
“not handled” and is not by itself a simulation wait.

## B. Transit, player and service admission

| Location | Current dependency | Class | Correct scope |
| --- | --- | --- | --- |
| `native_tram_main.rs:494–510` | `actual_tram_driver_preparing`, `renderer_preparing`. Checks car, boat, ferry, funicular, tram and bus owners and pictures before any ordinary world step | G V I | Protect a real takeover and CPU model data. Admit renderer resources at startup, device changes or service publication |
| `native_tram_main.rs:511–546` | `surface_landing_preparing`, `aircraft_seat_preparing`, `boat_exit_support_preparing`, `shore_exit_support_preparing`. Missing MVP/stream, `city_preparing` for traffic signals or nearby road graph, unnamed player readiness | P G I | Preserve seat and safe landing during transfer. Preload destination, require authoritative signal and graph data only where used. See also `native_surface_exit.rs:83`, `native_player_air_main.rs:539`, `native_boats.rs:526`, `native_interaction.rs:265` |
| `native_tram_main.rs:547–610` | `tram_door_continuation_credit` for navigation and record memory, `waiting_road_metadata` for bus search, `taxi_spawn_support`, `taxi_landing_support` | G I P | Reserve the contact record once. Let search and unseen pickup wait locally. Keep a rider attached and a fare valid until safe exit |
| `native_tram_main.rs:612–747` | Transit step scaling, `bus_landing_preparing`, `boat_support_preparing`, `ferry_support_preparing`, `funicular_support_preparing`, `ride_support_preparing` for next tram seat. `world_preparing` wraps a nested failure | P G I | Preserve actual water, deck, route, schedule, platform and rider support for each substep. Keep its original controls. Increment world steps once after successful completion |
| `native_metro_trip_main.rs:269–379`, `native_onfoot_arrival.rs:60–113,160–176,332–439` | Travel and arrival replace normal stepping. Pavement, graph, district density, relocated crowd, vehicle and chosen civilian support, old services and inspector transfer | L P G I | Stage a valid destination and release the old owners once. Preserve passengers, tickets and the required arrival population. Separate ambient refill from the landing contract |
| `main.rs:4150–4174`, `native_police_interact.rs:11–54`, `native_cycle_take_main.rs:140–223` | `actual_full_source_police_cold_owner`, `actual_full_source_police_metadata`, police and cycle takeovers, paused continuation, retained epoch and dt | G I P | Move cold prerequisites to scene publication. Pending takeover protects identity, command, mounting, rider and driver state. Revalidate or cancel if the target changes |
| `main.rs:4191–4216`, `native_refuse_main.rs:396–419` | Initial traffic/bike stock, `actual_refuse_source_precredit` includes track identity, service, bins and both worker pictures. `actual_source_semantic_retention_precredit` preserves referenced vehicle records | V G I | Keep referenced vehicle data independent of pictures, reserve room before any destructive transfer. A missing future model should delay publication of that model |
| `native_medical_main.rs:341–411`, `native_fire_main.rs:138–148,450–528` | `actual_medical_source_precredit`, `actual_fire_source_precredit`. Runtime owner, assets, camera/window, renderer, body/role pictures, every active rig policy, crew footprint and navigation | P G V I | Split CPU support under live actors and protected patients from future route searches, images and bookkeeping. Keep the existing CPU-only ground helper and first-missing query. The two paths are partly separated already |
| `native_police_main.rs:475–522`, `streaming/service_support.rs:103–137` | `actual_police_sight_support` for strict sight, separate armed shot check covering ±65 m via playable pages, arrest target. The armed branch can return false without a label | P G V I | Preserve valid rays and cover, correct gameplay range and authoritative target. Keep the shot pending until it can be evaluated safely. No sight through unknown walls |
| `main.rs:4240–4296`, `native_bus_driving.rs:133–219`, `native_traffic_take_main.rs:249` | Cancellation of ordinary or service driver transfer, direct driver, bus eviction, driver exit support, model/crew, recovery and `actual_arrest_arrival` | G P V I | Preserve actor and seat ownership, legal exit, crime and recovery events. UI appearance and subsequent actor picture belong at presentation |
| `main.rs:4252–4259,4340–4349`, `native_r2_host.rs:994`, core `play.rs:568–601` | Repeated `step_ready_with_options` checks. Valid car presence, controls, boarding, player air, finite body, car footprint and five-point foot support. Some false exits have no named reason | P G I | Share checks only for the same valid inputs, ground and revision. Recheck changed ownership or geometry. Preserve the final pre-mutation guard |

## C. Static support and moving bodies

These are the prerequisites underneath `physics.ready()`, anchor
synchronization and `prepare_r2_candidate`. The latter contains 47
literal and ten forwarded `hold!` calls. Repeated sites can report the
same reason. In this section the short names in the R2 rows omit the
common `actual_` prefix.

| Location | Current dependency | Class | Correct scope |
| --- | --- | --- | --- |
| `native_physics_host.rs:222–318`, `native_physics_main/enabled.rs:1460–1504,1543–1640` | `r1_support_pose`, `r1_source_or_bin`, `r1_pending_cook`. Original, alternate car, walker or air anchor, home tile, 8 m neighborhood, scene and doorway pins, lamps, stairs, boards, landmarks, aircraft, police, bins and adjacent support, matching installed recipe | P I | Live body, contact, authored surface and correct revision are mandatory. Verify the need for permanent home pins and each conservative neighborhood separately. The host already projects pure physics demand to CPU-only in `streaming.rs:2022–2026` |
| `native_physics_main/{wire_poles,lamp_posts,sign_posts}.rs`, `main.rs:8794`, `native_close_facades.rs:930` | `r1_wire_pole`, `r1_lamp`, `r1_sign`, `r1_bench`. Actor bank, source and shape capacity, post/bench revision, frontage sidecar, pinned steps and publication | P V I | Preserve collidable and detached props, stair and boarding support, damage, knocked state and valid transform. Do not bind contact to new paint, shade, illumination or distant visual detail |
| `native_r2_host.rs:187–260` | `bridge_roof_support`, `bailout_source_or_static_cast`, `bailout_canopy_picture`, `source_tile_parking` | P G V I | Keep the appropriate support level, descent sweep and real collision. Handle the canopy picture and unrelated parking independently |
| `native_parking_main.rs:254–341`, `native_r2_host.rs:1055–1243`, `native_parking_registry.rs` | Old home retirement, contact acknowledgement, held vehicle, motion sequence, existing picture census, `parked_handback_credit`, `parked_vehicle_{support,capacity,credit}`, `parked_picture_capacity` | P G V I | Preserve ownership, sleeping contacts, dynamic prop sweeps, moving vehicles and fire relevance. A genuine distant interaction counts. Additional parking already runs locally at lines 334–341. Keep ticket and occupancy rechecks |
| `native_r2_host.rs:271–410` | `navigation_contact_prefix_capacity`, `contact_prefix_record_credit`, `refuse_first_physical_support`, `police_patrol_first_physical_support`, `police_first_physical_support`, `owned_handback_{support,capacity}`, `second_owned_vehicle_unsupported`, `owned_vehicle_support`, `actor_support`, `walker_support`, `cycle_effect_frame_unavailable` | P G I | Reserve bounded records before admitting actors. Keep first-step geometry, sole ownership, transfer and cycle effects exact. Unsupported combinations need explicit rejection or a recovery path |
| `native_ridden_host.rs:171–221,291–362`, physics `native_r2_driver/roster.rs:190–200` | `ridden_vehicle_support`, `duplicate_finite_owner`, `ridden_profile_physics_unavailable`, `police_primary_namespace`, `local_road_police_capacity`, `ridden_physics_capacity`, `ridden_owner_disappeared`, `finite_closure_{order,owner}` | P G I | Compute the set of all actors that can interact, including chains. Keep real shapes, old owners until handback and sorted identity. Invalid ownership cannot be repaired by unrelated tile work |
| `native_r2_host.rs:471–655`, physics `engine/actors.rs:240–274` | `legacy_actor_support`, `legacy_consumer_{support,motion_bound,swept_support}`, `cycle_rider_effects_unavailable`, `walker_unsupported_primitive`, `person_support`, `local_crowd_query_capacity` | P G I | Require transforms and bounded motion for all relevant cars, people and throws. Reserve space for callbacks. Distinguish missing ground from invalid primitives or motion bounds |
| `native_r2_police.rs`, `native_{medical,fire,refuse}_r2.rs` | `police_model_picture_owner`, `chase_support`, `officer_support`, `inspector_support`, `local_{medical,fire}_people_envelope`, `{medical,fire,refuse}_person_support` | P V I | Keep hull, actor and foot support plus authentic representation of a contact. Split visual model ownership out of collision admission |
| `native_r2_host.rs:670–745`, `native_{funicular,tram}_physics.rs` | `funicular_{model_owner,swept_support,schedule_discontinuity,standing_volume,picture_owner}`, `tram_{runtime_owner,whole_group_capacity,bogie_support,bogie_height,picture_owner}`, `owned_vehicle_picture`, `initial_owned_pair_consumer`, `car_consumer`, `car_graph`, `ridden_wheel_picture`, `trunk_model_picture_owner` | P G V I | Preserve whole rail groups, sweeps, valid schedule, traffic signals and collision recipients. Validate shared physical model data once. Vehicle, wheel, tram and tree GPU pictures gate drawing |
| `native_r2_host.rs:747–852` | `player_air_{body_source,shared_effect_owners,shared_effects,source_owner,source_or_static_cast,static_owner_refined}`, `rider_{graph,picture,people_owner,effect_owner,capacity,support_or_source_preparation}`, `sparse_car_consumer_capacity` | P G V I | Revalidate a cast if geometry changes. Guarantee rider, crash, fire and ejection outcomes, separate visual effects and reserve contact storage before the solve |
| `native_physics_main/enabled.rs:557–618,849–890`, physics `engine/trunks.rs:1707–1981` | Complete swept pins, bins, `r2_standing_source`, `unsupported_source_tree_kind`, `required_trunk_capacity`, `scene_trunk_shape_capacity`, `canonical_wood_cook_work_capacity`, `actual_sparse_contact_capacity`, `actual_actor_support_retains_sidecar`, `actual_scene_shape_credit` | P I | Prepare real wood, prop and static shapes at risk. Cooking work can make bounded progress. A permanent unsupported shape or exhausted maximum needs a distinct failure. Keep the existing paid-hit pre-solve retry until superseded |

## D. After the solve

All 12 variants of `native_city_continuation.rs:15–30` can retain a partial
step. The switch is authenticated in `main.rs:4762–4813`. These rows give
the outer reporter and the underlying work. A resumed phase may already
have consumed input, an ID, random draws, a solved contact or a fare. It
is unsafe simply to return success, clear the token or solve a second time.

| Phase and main.rs location | Current dependency | Class | Correct scope |
| --- | --- | --- | --- |
| DriverImpact 5107–5110 | `driver_landing_exit_support`, landing and driver exit credit | P G | Reserve safe landing support. Keep the real occupant and apply the impact once |
| PlayerAir 5118–5119 | `actual_player_air_source_effect_support`, air contact and effects | P G V | Keep hull, ordered damage and physical effects. Publish audiovisual output separately |
| Police 5277–5282 | `native_police.rs:1777–1794` reports `actual_police_` plus patrol, wanted, enlist, send, spawn, trim, car, car_shot, officer, officer_shot, response or air. Includes ground, sight, road and air queries, capacity and models | P G V I | Current pursuit, shot or arrest needs correct support and effects. Future patrols, dispatch searches, new units and presentation can pend independently |
| Brigade 5309–5325 | `actual_fire_source_prefix`. `native_fire_tick.rs:49–366` checks body, role and equipment, dispatch graph credit and candidate, route/policy, signals, departure endpoint, crew exit or target, motion and foot support | P G V I | Protect burning targets, active engines, crews and scheduled actions. Keep a pending dispatch alive without globally waiting on each route sample |
| Medical 5340–5350 | `actual_medical_source_prefix`. `native_medical.rs:445–715` checks body and role renderer, graph credit, dispatch/model, policy, signals, endpoint, patient, crew, car and feet | P G V I | Protect patient identity and treatment, loading, ride and return even outside camera range. Defer route choice or image locally |
| Refuse 5353–5384 | `actual_refuse_source_prefix`. `native_refuse_main.rs:467–628`, `native_refuse.rs:236–337,439–597` check send, road, reserved crew, model, selected birth ground, solved collision region, transform, house and walking crew support | P G V I | Separate a proposed vehicle from an active one. Recheck current placement and drop only an unpublished rejected choice. Existing crew and truck contacts remain authoritative |
| Cannon 5402–5403 | `actual_cannon_source_support`. `native_fire_cannon.rs` checks directed hit and effect support | P G | Preserve direction, hit ordering and target, exactly once |
| TramDoors 5565–5582 | `actual_tram_alighter_source_birth`. Passenger exit, actor capacity, support at the platform | P G I | Keep passenger and door transaction until a safe exit exists. Never lose a passenger or charge again |
| Tours 5617–5632 | `actual_guided_tours_metadata_credit`, `actual_guided_tours_source_support` in `native_crowd/tours.rs` | G I P | Keep group membership and real pedestrian support. Wait locally for future route data. R127 lets a trail with an unknown road mask follow the line |
| Contacts 5871–5890 | `actual_contact_source_readiness`, rider, person, vehicle, tram, parked and cycle effect callbacks, continuation scope and graph retention | P G I | Keep an ordered receipt until all consequences are committed. Highest-risk split. Prove worst-case ejection and contact coverage first |
| Fires 6153–6158 | `actual_fire_late_source_birth`. `native_fires.rs:390–456` checks body support, ignition driver and blast callbacks | P G I | Preserve blast, ignition, driver and damage semantics. Never skip a consequential actor as ambient work |
| Population 6203–6297 | `actual_source_loose_original_retirement` or `actual_source_crowd_place`. Includes original retirement, built-up data, scatter, cycle creation, vehicle models, bus refill, pavement departures, traffic maintenance and actor capacity | G I V P | Keep existing references and mandatory retirement exact. Make new placement a bounded local retry. The ordinary picture refresh already retries separately after this tail |

`native_traffic_population.rs:362–472` and `native_parking_departures.rs:188–420`
explain why the last umbrella reason can hide a route, chassis, clearance,
vehicle, actor or route-credit wait. `native_buses.rs:270–772` adds caption
and CPU budget, spawn world, road metadata, bounded search, vehicle readiness
and protected-person capacity. These can be nested or local, not necessarily
separate global stops. Mission availability and UI preparation are also
often local. Keep mission-bound objects, reserved passengers, persistent
fires, protected people, the current fare and save semantics. Do not
classify every method returning false as blocking.

## E. What can prevent a prerequisite from ever becoming ready?

| Producer | Dependency today | Treatment |
| --- | --- | --- |
| world `streaming.rs:37–60,235–299,424–719` | Generation, requested CPU/GPU data, pending ticket and job cap, held and superseded work, resident limits, upload loans, retirement fence and CPU rejection | **I G**. Preserve ticket checks, memory ownership and cancellation through completion. Distinguish temporary capacity from an impossibly large request |
| `streaming.rs:1855–2055,2859–2909`, `streaming/support_residency.rs` | Merging camera, constructor, vehicle, physics, placement, landmarks, graph and service needs. Replacement and held-navigation pins survive retries | **P G V I**. Keep exact live inputs. Name which consumer keeps a version current. Never wait for a job that the current hold prevents dispatching |
| `streaming/worker_pool.rs:92–615`, `streaming/gpu_profile.rs:88–322`, `streaming/gpu_profile/memory.rs:40–99` | Hardware and user caps, CPU/GPU targets, pending resize, pressure checks, foreground, background, companion, measured retry, parking and constructor allowances | **I**. Charge temporary and retained bytes separately and exactly once. Make the scheduler responsible for protecting required work, rather than each feature predicting other loans |
| `streaming/r1_upgrade/enabled.rs:198–364,535–613,1134–1659` | Old and candidate generation, passage and neighboring ground, render union and GPU claims, landmarks, collision, available slots, prior scene and private upload, retirement and cancellation | **P I V**. Publish compatible CPU and render versions separately. Keep the old physical shape pinned until safe replacement. Handle unsupported source data as an error |
| `native_physics_main/enabled/recipes.rs:18–218,281–554` | Single active cook, directory slots, approach history, retention, refunds, recooking, return overlap and shape credit | **I P**. Shape identity and simultaneous memory are real. Merge budgeting, evict only optional entries and avoid recooking unchanged collision |
| `streaming/{cold_donors,returned_donors,reclaim}.rs` | Startup, expiry, reuse, old payload destruction, worker availability, GPU queue and fallback inline drop | **I V**. Bounded retirement under the original charges. Returned donors are opt-in. The R129 experiment covers soft pressure only, not every synchronous release |
| `main.rs:14468–14768,15015–15036` | Pose staging, image extraction, command recording, GPU acquire, submission, polling and queue retirement can delay a future redraw after a tick already ran | **V I**. Keep GPU safety. Time separately from simulation, include missed or unpresented frames and real camera motion |

## F. Checks on coverage and interpretation

The review follows the caller of each boolean or early exit, including
silent paths, forwards from other modules, attributed strings and all
continuation assignments. The source counts in the proposal use the
literal spelling in R129, excluding comment lines. The five counted files
are `streaming/{worker_pool,gpu_profile,cold_donors,returned_donors}.rs`
and `native_physics_main/enabled/recipes.rs`, each through its first
standalone `#[cfg(test)]` boundary, excluding that boundary, blank and
`//` lines. Keep new helper files in future counts.

`native_physics_main/enabled.rs:704–716` labels an explicit wait first,
then infers a reason from state. `r1_source_or_bin` does not prove a bin
caused the pause. The cleanup list at lines 720–736 is not an authoritative
list of active blockers. For example, it still includes
`actual_police_air_source_surface_or_picture`. In `main.rs:14747–14763`
the held flag covers R2 and city prefixes only. Use `simulation_wait`,
`consumer_wait`, clock and world progress together. Some failures cause
no new trace row. Ordinary high-refresh duplicate frames, deliberate stops,
bounded preparation and a deadlock require different diagnoses.

This audit does not establish that each theoretical blocker has occurred,
that every pending query has a finite bound, or that removing any check in
isolation is safe. Validate actual build flags, fault injection, dormant
modes, GPU/device recovery and scripts independently.
