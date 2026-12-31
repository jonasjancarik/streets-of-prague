# Native parked cars

Native parking now connects the original Source tile producer to cold startup,
menu candidates and later loaded tiles. It uses authenticated full nine-JSON
neighbour inputs, the Source sorted drive graph and buildings, actual lots
(`areas.parking` only when `lots` is absent/null), original constructor weights
and private per-tile RNG. An explicit empty lots array stays empty. Original
lamp/wire/sign recipes, real bus exclusions, trunks and same-ticket accepted
World ground feed placement. No second raster, fake floor or alternate mover
is introduced. Native's accepted ground/raster differs from the browser Canvas
implementation; it is not labelled an exact browser tileGrid reproduction.

Cold reconstruction uses the original immutable furniture/tree/sign recipes
with its candidate epoch. A live later tile uses the current mutable context.
The current scene remains intact while a candidate prepares. All escaping
JSON, graph, recipe, post snapshots and old/new result overlap stay paid by the
existing cold worker/Cache owners. Cancellation drops only that actual job;
replacement publication must authenticate the same map, source and full ticket.

A four-wheel car with [Parked intent](../rust/crates/sop-physics/src/engine/ridden.rs)
keeps the [mechanical rear brake](../rust/crates/sop-physics/src/engine/hatch.rs)
when it enters the live physics scene. An empty car keeps unattended tyre
and weather settings. The brake uses the existing wheel impulses and leaves
the stop lamps off. A collision can still push the same body, and a driver
taking it over supplies their own inputs on the next step. This models
secured parking on both level and sloping roads. It does not sample driver
habits or model a manual transmission left in gear.

An occupied car after a road contact uses a different brake. When the
traffic agent has let go, [the recorded driver](../rust/crates/sop-core/src/traffic/contact_release.rs)
can still be sitting in the cab. A seated driver in a four-wheel car
applies a 60% service brake and lights the stop lamps after a 45-tick
reaction (0.75 s). Below 1.5 m/s the driver holds the pedal immediately.
This also catches a vehicle still rolling at road speed after a collision.
A lorry at Olšanská had coasted about 250 m while waiting for speed alone
to trigger the brake. On a test plane with the measured slope, that
lorry coasted 96.88 m in 10 s with a free pedal. With the new reaction
it stopped after 24.76 m. The reaction and pedal force are game estimates.
The force goes through all four tyres, leaving the collision impulse and
actual road grip in the solve. The hold ends on takeover or departure. It is
disabled on a burnt car. [The slope tests](../rust/crates/sop-physics/src/engine/parking_brake.rs)
compare the two brakes and check that the same chassis can drive away.

The [rail crossing geometry](../rust/crates/sop-core/src/traffic/rail_crossing.rs)
projects each rail segment onto the width of the vehicle and adds space
for the rear and a 1.7 m rail envelope. The far track of a double crossing
can set the exit. A long parallel overlap offers no safe short exit.
The 18 t refuse truck regression uses the heading-relative grade of −3.8%
and cross slope of −1.6% observed near Národní třída. The truck takes
normal steering and pedal inputs until its rear clears two rails, then
the same driver holds the service brake again. On the inclined test
plane the centre advanced 15.003 m for a 15 m request, with 8 mm lateral
drift. This test isolates tyres and controls. A city intersection also
depends on live traffic, road coverage and physical obstacles.

In a streamed city with tram physics, a stopped tram 17 m or less from
a lightly damaged vehicle can prompt [its seated driver to finish crossing](../rust/crates/sop-native/src/native_tram_clearance.rs).
The four-second wait advances only on accepted 60 Hz steps. The driver
has to be at rest, upright on four wheels, at street level, below 35
damage and across that tram’s booked path. A parked origin, empty seat,
burnt body or an existing controller request excludes the vehicle.
One driver at a time may try a straight exit up to 18 m. Before starting,
the driver checks approaching trams on their actual routes. The remaining
road must be resident, paved and clear of obstacles. Another road user
entering the corridor interrupts the 0.9 m/s forward crawl request.
The seated driver then brakes. After eight seconds at rest, if forward
travel is still blocked, a vehicle up to 6 m long can also try reversing
at 0.7 m/s. The driver checks the full path in the other direction,
including the far track and the space for the front of the vehicle to
clear it. The original controller engages reverse. The same city identity,
vehicle, damage and wheel solver remain in control. This behaviour applies
during ordinary play as well as during diagnostics. The thresholds are
game estimates. The status field `trams.runtime.rail_clearance` records
the reaction timer, direction and committed crossing.

The Motol regression uses the observed 5.9 m pickup, queue position and
two track centre lines. The queue blocks its forward exit. On an empty
test surface with the observed pitch and roll, the pickup reversed
12.862 m on a 12.861 m request. Lateral drift was 10 mm, peak speed
0.719 m/s and final speed below 0.001 m/s. This isolates the manoeuvre
from incoming road and rail traffic.
A parallel pile-up, serious damage or no usable exit can leave a
genuine obstruction in place.

The [Slánská regression](../rust/crates/sop-physics/src/engine/parking_brake.rs)
uses a 7% hill in both directions with 1.3% crossfall. With only engine drag
the test hatchback rolls about 14.8 m in ten seconds. With the brake applied
its largest displacement in thirty seconds is about 1 cm. The test also
applies a separate impulse, then drives away with the original body.

The completed accepted census funds a separate Parked pool within the same
CityIds issuer/generation state, alongside unchanged primary and Crowd pools.
The actual count is logged before any ID publication. No prototype 1024 parked
limit is substituted for the census. Logical cars own the canonical Car and
linear lease; paid immutable full-ID query DTOs and cached ground pictures do
not create another controller. Current and candidate namespaces remain charged
until the actual scene swap. The Source startup order remains tile cars,
Crowd/Trams, seeded Hatch, then seeded Bike.

A real swept/contact/Walker/camera query promotes every relevant parked car,
including bare Moto, into the existing Motion/R2 admission. There is no nearest-N
physics selection. The same 1024 admitted car-body union and sparse pair guards
remain; overflow refuses before effects. Active/taken rows leave the logical
query and draw banks. Ordinary E uses the existing single nearest selector,
GetIn/ControlTransfer and same-ID body. Cancelling an approach keeps the tile
association; actual takeSeat clears it. Empty-car entry does not invent a
CrimeCarjack report. Existing canonical cabin, coat, wheel/dent, SELF and Source
save consumers handle the same car.

An untaken settled car may return to its tile only at the unsealed acknowledged
boundary, after contact/gameplay notices are consumed and while no actual query,
door/return or retained Fire reference requires its body. The same lease and
actual post-shunt pose, orientation, wheels and damage move back once. The paid
DTO/picture revision is published before obsolete support is released. Taken
cars stay outside this handback path. Tile retirement retains the same actual
car only when genuine Fire references require it.

Ordinary R reset now checks the actual Scene, Source continuations, service
credits, doors, pending returns and mission cleanup before game.reset mutates
anything. Unsafe pending boundaries defer. Surviving Traffic/Motion/response and
active parked cars retain their identity and genuine stopped state; old external
readbacks remain historical. A shared private once-only token authenticates the
new Scene epoch. The new body restores actual orientation, measured Source reference height, model-origin linear
and angular velocity and wheel state, then publishes a fresh sole-step readback.
Ordinary Car cloning shares the claim and cannot import a second body. The token
is serde-skipped; Source save fields are unchanged. Controlled-city reset still
refuses before mutation; Original reset keeps its intentional new Game pose.
Accepted CPU pictures and actual stopped support remain until the new Scene
handoff, including through GPU recovery.

Typed metadata measurements: Car 800 B (was 792), CityVehicle 1008 B, ParkedCar 968 B,
Agent 1728 B; allocated stopped record 440 B including the Arc header. Traffic,
Motion, service rigs, retained Fire cars and parked recipes use actual typed
capacity invoices before allocation. The fixed Medical/Fire wrapper is 37,584 B,
Refuse 44,672 B; existing Scene guards are unchanged. The actual live/candidate
namespace, recipe/query and view loans overlap honestly. Historical all-service
Graph evidence does not automatically qualify these additional owners.

Feature metadata for Core→World→App→Physics→Render→Native and the existing
real-Home test declarations pass in the isolated bounded graph. The same
`real_home_two_chassis_share_one_step_keys_support_and_wheels` case now covers
post-shunt handback, new-epoch import and clone replay refusal; execution belongs
to the shared batch. The existing runner accepts `--parked-check` to exercise
real empty-car E/cancel/remount, road driving, cabin/recovery, Source save and R
reset before its existing Foot menu/fresh continuation. This is separate from
occupied-traffic theft. JS parsing and its original profile/selector self-test
pass; no device result is claimed here.

The Native accepted census and main/shadow/river selected draw union still need
the combined runtime measurement. CPU census growth alone does not establish
GPU fit: the existing near/cycle banks enforce 1024 inputs before culling and
must refuse real overflow rather than omit cars. Actual accepted census/render fit and ordinary device acceptance remain with
the combined candidate. Natural pavement departures are connected below;
remaining admitted-class and offscreen-policy coverage stays an explicit audit.

Source references: `src/tiles.ts` builds the sorted 3x3 neighbourhood and tile RNG;
`src/parking.ts` owns offers, demand, constructor and placement order;
`src/main.ts` installs tile cars and clears tile association only at takeSeat.

Accepted picture handoff is synchronous with the same lease: promotion inserts the
existing cached parked transform into the paid Bridge picture before the logical
row is masked, and acknowledged handback removes that same full-ID Bridge row
before it becomes logical again. Capacity/phase checks precede body or lease
changes. No animation clock or extra solve runs during this transfer. Named
restored Hatch pictures survive reset when their same Motion owner survives.

`State::visit_accepted_light` exposes the same accepted logical four-wheel rows
with body transform, canonical four-height ground transform, actual selected
support floor and pre-kerb terrain-below. These cached values are distinct; a
tilting post-shunt body never substitutes model-origin height for lamp ground.
Promoted/taken rows remain excluded and use their existing active picture path.

Final current-Root integration metadata passes both Native feature and strict
default paths, plus all existing Physics test declarations. The bounded metadata
outputs total 127,584,435 bytes. JS parser and existing observer self-test pass.
These are source/type checks; the accepted Native census, rendered cohort fit,
parking Moto interaction and ordinary reset/menu/fresh device flow remain the
combined candidate acceptance work.

Natural pavement departures now use Source pavement.ts cadence: initial seeded
10–25s wait before startup Hatch/Bike, existing half-second city-life credits,
3s retry, then25–60s after success. Only visible undamaged stationary pavement
four-wheel cars15–80m away qualify. The same chosen10–30m run and complete
width/post/fence/loose-car checks survive real support waits. Native uses a
deterministic bounded interpretation of Source's nontransitive random sort;
V8 private-sort draw parity is intentionally not claimed.

The same lease moves from logical parking or Motion into Traffic.adopt before
Source retirement/refill. Actual route/cruise draws finish before detachment.
No driver person is invented: ordinary Traffic driver authority remains implicit
until the existing genuine eviction cursor. The non-vacant cabin/import marker
keeps historical parked-body proof distinct from an empty car. Departures enter
the sole finite Rapier roster even beyond the primary camera catchment, keeping
normal Source crawl/merge/steering/stop rules through existing pedals. The first
sole step may remain stopped before its normal AI intent arrives; no velocity
servo, route teleport or second solve compensates for that adapter ordering.

Candidate order stores full IDs in24B entries and is paid from the same Cache
for current/candidate lifetimes before allocation. The fixed1024 picture bank
now uses a paid full-ID-to-slot map (bounded2048 hash buckets); its new Graph
loan precedes allocation, while held IDs reuse their sorted existing storage.
Primary/Crowd/Parked addresses never enlarge the car-body domain. The physical
1024-car union includes Original; a pure count/Graph/current-route refusal keeps
the selected run but lets the existing tail make progress. Actual missing path
ground retains the same positive Population token. Later held Crowd callbacks
cannot repeat the earlier pavement cadence.

Source save fields, money and crime rules are unchanged. A naturally departing
car uses existing occupied E/ejection/return, same-body reset/import and arrival
retirement. The existing city runner adds --pavement-check (optionally together
with --parked-check), observing real cadence and same-ID finite movement without
placing cars, editing clocks, forcing heat or applying NPC controls. A genuine
absence of a suitable local Source subject remains an explicit observation gap.

The parking worker invoice uses its own qualified 384MiB aggregate bound and
actual retained loan, while each individual JSON/World keeps the existing
read/decoded limit. The nine-JSON plus bus staging quote alone is253MiB plus
393,216B of stop rows; adding a genuine pristine Home necessarily exceeds the
256MiB single-tile guard. Applying that tile guard to the aggregate prevented
startup before the first parking read or accepted census. No budget or content
limit is increased, and no invoice component is removed. Actual retained inputs
and completed recipes are still checked against their same paid Cache loans.

Departure source checks: the isolated coherent feature metadata chain passed
before the latest Root reconciliation. Reconciled Core, World, App and Physics
production declarations and Core unit declarations pass; the Render step then
reported the unrelated SourceGlow uniform-size cast, fixed upstream by109576ee.
The remaining combined Native/default/external declarations and actual tests are
Root batch work. Existing runner parser/self-test passes; no departure device,
census or performance result is claimed here. The bounded metadata set is
128,798,579 bytes, using captured unchanged third-party dependencies and own
coherent Source metadata only.


The R103 live-tile append exposed a separate picture limit: the initial249-car
cohort fitted the old1024 logical input vectors, but the complete later Source
cohort did not. The render error occurred before distance selection. The Source
census, car/ID ownership, detailed1024-car bank and physical1024-car union remain
unchanged.

Before a candidate or live append publishes, Native now reserves complete host
Instance/area/Moto staging and requests census+1024 logical renderer capacity,
bounded by the existing16384 candidate-work limit. The renderer quote pays
Request/Ready headers, all far Tagged+80B Packed rows, near full-ID/two-history/
far-fallback vectors, and the complete new80B GPU buffer plus one full Queue
upload. Native also pays its completion/future envelope and Queue callback.
Current and replacement loans overlap; old GPU credit releases only after the
actual Queue acknowledgement. Immutable meshes, textures, detailed poses,
dents and pipelines stay shared. GPU recovery repeats the same preparation for
the already-published census before the next fixed step.

Main, sun and independent river visibility keep all logical far rows. The
existing exact near selector (full-ID hysteresis, Source street/reach, player
priority and char/body flags) refuses an overfull detailed selection before
changing accepted history, cockpit masks or uploads. Native keeps the accepted
picture and holds actual parking admission/sole-step readiness; there is no
nearest-N truncation. Missing model/identity errors retain their strict errors.
An old scene and a cold replacement have separate paid lifetimes and separate
picture selections.

Focused regression:
`city_cars::near::tests::full_parked_census_keeps_far_shadow_rows_and_holds_dense_near_before_mutation`
uses2048 real separately pooled Parked IDs, preserves all offscreen sun/river
ranges, verifies dense-near refusal leaves accepted history/sequence/counts
untouched, then retries the same cohort in ordinary overhead view. It also
retains duplicate full-ID rejection. Affected Render production/unit and Native
feature/default declarations pass strict Clippy metadata against the exact
immutable r103b artifact graph; no Cargo, codegen, link or GPU run was performed
in this lane. Execution and the next actual first-tick/census/selected-union
acceptance belong to the combined Root candidate.


The next actual live run (cfa61288/Sourcefe3bcb5f,
1796510358354-30992) passed the prior logical render-input guard, then exposed
the same distinction in under-car composition. Native had gathered every
logical parked car into the Source1500-patch output bank. Source main.ts first
selects drawn cars within viewRadius()+12 (including cutaway and controlled-car
priority), and car.ts applies UNDER.most1500 to that cosmetic output.

Native now uses that genuine Source square and actual support/cutaway height
before under-car ground queries. Unknown required support still holds the
accepted picture. Complete light bodies, full-ID ordinal scratch and both
complete shade input vectors are census paid before parking candidate/live
publication, within the existing16384 logical work envelope. The first1500
eligible shade rows retain Source's original bounded output; selected-candidate
and source-limited counts are explicit. No car is removed from the logical,
main, independent sun/river, foreground or physical owner banks. The under-car
kit is a primary ground patch, not an independent reflected caster.

The downstream audit also keeps Source grid1024, pool6000 and glow8000 output
limits and their existing insertion/clipping policies. CarAreas and parked-Moto
buffers already grow from the accepted census. Native spray now prepays the
complete emitter/retained-live-owner union as well. Its shared World constructor
accepts the existing16384 logical work bound instead of the old inferred2048
light-body bound; browser still requests and funds2048 until it has parking.
Growth copies actual owed remainders without changing the4096-drop ring,
0.7s life, Source effect RNG, emission policy, clock or accepted sequence.
Current/new CPU loans overlap until their actual old buffers are gone; no GPU
bank grows in this correction.

Focused existing filters:
- Native street-lamp carrier:
  `native_vehicle_lights::tests::actual_census_inputs_keep_source_shade_pool_limits_and_paid_ownership`.
- World lib:
  `spray::tests::logical_census_growth_preserves_actual_ring_remainders_clock_and_rng`.

The Native case uses2049 real Parked IDs, actual cars.glb metadata, paid
refusal/growth/release, complete body ordinals, Source1500/6000 outputs and
view/cut/controlled rules. The World case checks ring/clock/remainder/RNG parity
and actual retained owners beyond2048. Strict coherent World→App→Physics→Render→
Native production, World/Native unit declarations and Native default metadata
pass against exact immutable r104 artifacts/r103b dependency edges, with
123,805,957 bytes of isolated outputs. No Cargo, codegen, link or GPU run was
performed here. Runtime execution and next actual first-step/selected-union
acceptance remain combined Root work.

## R173 private constructor Source lifetime

R173 frozenf79409a7/source75d08678 clears the former1539-step post-plan refusal
and reaches3124steps/52.0667s. It ends on the unchanged600s whole-scenario guard,
not a demonstrated90s permanent readiness failure. The last cold cohort has an
active52_63 worker at serial852. Its old CPU-credit label was stale: resume had
cleared the credit wait and installed pending work without updating the label.
The diagnostic now distinguishes pending work, real waiting kind and needed
extra bytes; it grants no new admission right.

Previously the selected parking home lost its existing Source demand as soon as
the worker launched. Async reads, MoreCredit and publication still require that
exact ticket. A multi-home cohort also needs completed earlier recipes. The new
bounded49-ticket adjunct copies only authenticated Cohort.tickets and prepays
its exact1176B x64 inline bank in Native Streaming CPU_ADMISSION_BYTES before
construction. Validation finishes before the bank changes; no candidate array,
World copy, actor/ID/RNG/solver or new resource manager is created.

All private cohort homes remain CPU-only demand through read/credit retry and
actual registry publication. The selected wire dependency remains separate.
Neither main/GPU interest nor shape/item/CPU/GPU limits change. Actual cancel,
map/epoch replacement, required-World yield and successful publication clear the
claims. Escaped workers keep their existing payload/credit until completion; stale
serial/epoch/ticket callbacks cannot install a result. Legitimate Source input
retirement still refuses rather than retargeting the recipe.

The local focused check uses authentic Újezd2_1/2_2 Worlds and the actual claim
setter/parking Key to prove multi-home CPU retention, generation/serial/epoch
refusal and escaped-loan refund. The full Native Work/Cohort MoreCredit, resume,
cancel and obsolete-completion case is in the existing worker invoice target for
the Root combined unit gate. It is not a producer/RNG/physics replay. Ordinary
parked/pavement publication and whole-route closure still require the next frozen
candidate. No practical speed or FPS improvement is claimed from the R173 data.

## Explicit silent batch event-turn budget

R173 recorded5882 Step requests,3124 completed steps and2837 readiness replies.
At least2966 of3045 non-readiness replies (97.4%) completed exactly one step;
5730 replies carried full status. The pavement witness started at step282 and
continued in requested30-step groups. These counts motivate bounded scheduling
work; they do not establish an FPS result or a10x gain.

Native's opt-in `--test-step-budget-ms25..250` requires both `--scripted` and
`--mute`; absence keeps25ms. The observer accepts the explicit
`--test-step-budget-ms=250` and forwards it only when requested. Old binaries
remain usable with the unchanged default observer arguments; the new flag needs
a matching new binary. The existing120-step bound, exact1/60 Source checks,
controls/readiness/error/lifecycle guards, every per-step refresh, final Queue
submission and event-turn yield remain in place. Neither600s nor90s timeout is
raised. Batch receipts separate existing work/status wall costs and aggregate a
fixed six reason rows in the existing observer statistics, without per-frame
logging or a new profiler. Actual practical throughput/whole-route acceptance
must be measured on the next frozen candidate; no gain is promised.


## R174b natural-departure preconditions

Frozen Native `692c52dc` / Source `ce73b480` clears the former private parking
home/readiness cycle and completes the full unchanged 90-second natural wait.
It reaches 5,682 steps / 94.7 simulation seconds, but records no departure. The
failed receipt `1796619428958-29516` remains failed. The scheduler has no pending
choice or support hold at the final capture; its ordinary retry wait is 1.5s.
This does not prove a local eligible car had a clear Source route: the old
observer waited at the saved Hatch without establishing that precondition.
The final nearest sixteen parking rows are all non-pavement. The capture does
not expose every logical pavement row, so it cannot establish the complete
candidate or obstacle rejection census. Source eligibility requires `seen=true`.

The existing parking status now includes at most four nearest stationary,
undamaged actual `e.pavement` four-wheel rows which pass the Source edge-end
and heading precondition. Each row carries the full ID, current home ticket,
pose, selected level, actual edge/station, and Source random-run interval.
`station_ready` means only those preconditions; it promises neither visibility
nor support/obstacle clearance. The existing accepted-registry scan visits every
row once, with at most four comparisons per pavement row and fixed-size scratch
prepaid by `Registry::header_bytes`. Last-search counters and one bounded
full-ID/point/reason record distinguish distance, missing owner, motion/damage,
visibility, short/misaligned route, solid ground, fence, post, other car and
changed-pose rejection. Their inline storage is included in the existing
`size_of::<Registry>()` prepayment. There is no per-step log, body copy, query
manager, new world pin, timer/RNG draw or modified adoption/clearance rule.

Before waiting, the same observer uses genuine public `WalkingWay` directions
to reach a point behind an actual candidate. Missing membership or walking
access is a fixture/precondition failure before the cadence wait, distinct from
an actual Source search rejection. A real departure during metadata yields or
walking is recorded immediately and interrupts the existing walking helper;
the baseline precedes the approach and the observer never requires that already
departed target to remain in the parked registry. The 90-second wait, 600-step
same-body movement proof, all ordinary views and subsequent parked interaction
remain unchanged. No actor, position, timer or game clock is injected.

Local proof covers Native production declarations, the exact helper against the
unchanged real Core `PavementRun::choose` fixture (including the 6m/end/heading
boundaries), and existing-script CPU precondition/negative/first-step-departure
callback checks. These establish policy/observation contracts, not actual
route clearance or successful natural movement. The qualified ordinary Native
candidate must still supply those runtime proofs; no performance gain is claimed.


## R174b parked-road egress setup

The separate parked lifecycle attempt `1796622058850-26428` ends on its unchanged
600s whole guard at 3,144 steps / 52.4s. The final parking cold/wait and held
consumer are clear. A mid-run parking hold is not a permanent scheduler fault:
its saved witness has one unlaunched home, ample CPU headroom, no outstanding
required GPU and no active job/credit receipt proving a persistent conflict.
The final upgrade also has no pending optional candidate or GPU-admission wait.
No admission, cancellation or physics policy changes are justified by this run.
Of 5,956 requests, 2,804 preparation replies consumed 201,377ms client time; the
single mid-run witness cannot attribute all cumulative preparation time to parking.

The controlled Sedan3480 remains in a solved contact with Pickup3479. Their
initial Source dimensions place the pickup 6m ahead, leaving only 0.75m between
bumpers. The real Original Hatch is behind: its initial rear gap is about1.845m,
and the final projected gap is about1.206m. A4m reverse of this particular car
must refuse. Parked-only and Traffic-only gap estimates omit that Original body.
The old observer selected the first walk-accessible car and applied forward
pursuit without checking this bay setup.

The observer now qualifies actual active and logical candidates against exposed
Source dimensions, including Original, Traffic, Police, Motion and logical cars.
Unknown local physical/cycle shapes and an incomplete nearest-sixteen logical
census refuse. The completeness bound includes the actual Source catalogue's
maximum parked-body radius and the actual walker/car offset. Crowd/known officer
positions are checked, and unlocated external people refuse. This conservative
planar corridor is only test-driver feasibility, not another collision solver.
The actual mapped-street orientation is read from the bounded, hashed Source tile;
it is a direction hint, not a fabricated `CarWay` or a claim of static clearance.
The real driving way is requested from the resulting actual occupied-car pose.

Candidates facing the street with a clear front are preferred; otherwise a clear
short reverse is allowed. A logical row may be approached by ordinary walking,
but the existing post-walk finite same-ID body check remains mandatory before E.
Reverse uses normal controls and actual finite physics, one step at a time, with
repeated body clearance, unchanged authority/damage, bounded distance, braking
and progress guards. A boxed-in car, changing corridor or unknown shape causes a
prompt setup/obstruction failure rather than a600s push against another car.
No car, clock, timer, collider, identity or RNG is changed by the observer.

The initial actual road plan, selected Source input hash and bounded control/
progress records use the existing direction recorder and trace marks. Ordinary
road driving keeps its separate >10m assertion and full lifecycle/recovery/save
checks. It reuses existing `cruiseStepCount` at maximum6 only on admitted straight
controls away from a waypoint; turns, maneuvers and solved owned contacts stay at
one step. All internal1/60 checks and the600s guard remain unchanged. CPU evidence
and protocol tests do not qualify physical egress, visible behavior or speed;
those require the next coherent qualified ordinary run.

## R175 bounded walking setup

The frozen parked approach followed a genuine61.219m WalkingWay but hit the
unchanged120s observer wall bound after550 approach steps, while moving normally
at2.90m/s and with physics ready. Its U-shaped route stays within20m of the
final goal, so the former goal-distance condition unnecessarily forced one-step
commands on the long straight segment. This is a setup/observer failure, not a
proved collision obstruction. The failed receipt remains1796626673657-1104.

The observer now queries all four already-admitted local choices and selects
the shortest genuine WalkingWay, preserving egress/Source ordering for ties.
Only aligned current segments at least3m from their waypoint use the existing
six-step maximum; turns, near nodes and nonfinite headings stay single-step.
Actual ordinary controls, all readiness/collision guards,120s/7200 bounds and
natural clock/actors are unchanged. Existing marks record the selected actual
ID/goal/length/egress and all four query outcomes before walking. CPU checks
exercise the captured route and prior route/ownership/egress/pavement contracts;
they do not qualify real traversal or performance. Device replay remains open.

## Opt-in successful owned-drive replies

`rust-traffic-theft-smoke.mjs --parked-check --brief-owned-drive` requests the
existing Step protocol's `brief_owned_drive` only inside ordinary reverse and
road pursuit. The reply retains current game/owner/full-ID/body/contact/Scene,
all corridor obstacles and the existing role/validation inputs. Controls,
counts,1/60dt and readiness checks are unchanged. Default, error, status,
mark and capture paths retain full records; existing wait behavior is unchanged.
Older servers may ignore the optional member and return full status.
Status is still assembled before moving the retained Values into the reply.
Three actual R181 owned captures preserved all21 consumer comparisons and eight
negative guard messages; their minified projection was about31% smaller. This
measures transport payload only, not wall time or a gameplay/performance pass.
