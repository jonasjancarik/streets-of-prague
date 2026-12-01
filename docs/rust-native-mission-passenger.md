# Native Source Taxi passenger provider

Native streaming now has a separate optional activity target: a finite real
mission position adds at most nine map interest samples covering the Source
20 m stand search and support footprint. It does not consume an actor identity,
change required player/camera tiles, replace save-restore demand, create tiles
outside coverage, or hold the player for a remote job. Three affected streaming
checks and strict native all-target Clippy pass. Main will supply the actual
runtime demand when its mission host is connected; the current field is empty.

The host can now resolve Source's optional transient `Car.burnt` property on the
actual retained body, instead of inferring it from damage or treating a missing
car as unburnt. Constructors leave it undefined; runtime body snapshots preserve
undefined/false/true. Burnt bodies are refused by current player admission and
occupied-car/cycle saves until their actual Source exit is represented. This is
body-state support, not implementation or qualification of fire, explosions,
burned materials or fire-driven control transitions. A focused snapshot/admission
check and strict native/Wasm checks pass.

This checkpoint supplies `native_mission_passenger.rs` and narrow NativeCrowd
ownership seams. Native Taxi admission remains closed until Main connects the
real mission offer/J/K/dialog/money/faction consumers and generic all-Look figure
resources. No Main, renderer, world or Cargo code changes here.

## Actual source behavior

`missions.ts:224` pickUp calls the existing Crowd.spawnAt, makes the person wait
with source Flee/time1/zero velocity, then walks them towards the current actual
car at1.9m/s. Their movement, walls, fences, animation and knocked-down state
continue through the existing Crowd controller. The first stopped-near tick only
starts boarding; the next ticks drive that source intent. Driving off resets the
boarding timer without inventing another controller. Once within half-width+.9m
or after strictly more than6 seconds boarding, source retires that actual person
and stores the actual cargo Car identity. It creates no seated mesh or door/GetIn
animation. Taxi passenger booking in taxi.ts is a separate agent/role.

`missions.ts:264` dropOff needs the same cargo body, speed at most1.2m/s, and the
actual destination within14m. It tests sides in source order[-1,+1], using actual
car width/heading, and creates a NEW Crowd.spawnAt person at the first free side.
That person departs through existing Flee movement for2.5 seconds at1.6m/s. If
both source side cells are known blocked, source still completes without spawning
a person. It clears cargo. The old boarded person's identity is not resurrected.

This implementation follows those rules and calls source-specific Core intent
helpers. It introduces no second movement, player boarding, seat, occupant or
collision implementation. The actual shared person/car pass sees the same actors.

## Host ABI and order

Create one `NativeMissionPassenger`. Implement required `RenderReady::preflight`
using actual retained generic SourceSimplePeople figure/wardrobe resources, and
`person(&Person)` for EVERY exact source appearance. M013-only readiness and a
cycle-gameplay flag do not prove this. Never reroll Look/model to satisfy it.

Call `reserve(crowd,graph,protected_ejections,render)` LAST in the real mission's
acceptance preflight. protected_ejections must be the genuine outstanding mounted
NPC obligations across Traffic and loose bodies; missing ownership cannot become
zero. The shared CityIds must have more free identities than that obligation,
and the real Crowd capacity must have an additional spare slot. Render/capacity
refusal happens before reservation/actor/RNG changes. This bounded native cohort
does not reuse or steal another person when full.

Bridge TaxiMission Host.passenger_tick to
`tick(run,Pickup|Dropoff,plan,cargo,dt,&mut Context)` AFTER Crowd and Bags, BEFORE
the existing car/person contacts. Context borrows actual Ground, WalkGraph,
NativeCrowd, player position, optional ActualCar{key,&Car}, actual Wardrobe,
shared source RNG and RenderReady. It never clones a Car or infers controlled role
from Foreground. The Flee intent moves on the NEXT Crowd step, as in source.

Bridge Host.passenger_end to `end_step` in source order. After the scheduler has
ended all begun steps, call `release`; an actual waiting person remains in Crowd
with source Flee time0, and a departed person keeps its real lease. Release drops
only vacant future capacity. It never deletes a person to finish cleanup. If a
construction is still pending, normal cancellation must genuinely admit/release
it or return Unready retaining that candidate. Preloaded all-Look resources keep
that partial native readiness case out of ordinary live play.

Use `reset_epoch` only for actual whole-scene replacement. It can abandon an
unadmitted construction and release its reservation, including after a diagnostic
failure; it does not clear a faulted old Crowd for reuse. Scene destruction drops
all old owners normally. A token from another Crowd or old run cannot authorize
cleanup/admission in a new owner. Root must call normal source stop before
discarding a live mission coordinator; a bare provider drop is not a source end.

## Capacity, readiness and observations

The one-run private NativeCrowd reservation owns a real future CityIds lease,
without an actor/collider/render instance. Source spawnAt transfers that lease
to the actual newly admitted person. Source retirement releases the actual old
actor and immediately reserves a fresh generation for respawn/dropoff. The
reservation is vacant while no actor exists (including onboard), and occupied
while the actor lives; pending candidate occupancy is not counted twice.
`spare_ejections` subtracts only genuinely vacant reserved Crowd capacity; the
shared allocator already charges its future identity. NativeCrowd status exposes
the reservation separately from actual active person poses.

Constructor RNG, ordinal and Look are retained until exact appearance/support
readiness succeeds. Ambient prepare/admit cannot take a mission candidate. A
temporary native world/appearance absence returns explicit Pending with a hold
reason; source job timeout/away clocks still run in TaxiMission. Unexpected
partial errors latch a nonretryable diagnostic fault. Real knocked-down state is
examined before a movement-only terrain hold can conceal its source failure.

`demand(step,plan)` reports the actual pickup/stand/destination/pending point.
`step_at(step,plan,crowd)` is separate: the UI/marker follows the actual waiting
or approaching person's live x/y on Pickup, falling back to plan.from when no
actual person exists, and uses plan.to on Dropoff. The scheduler host suppresses
it during offer/idle/briefing, whose source steps have no world target.
Root must stream its genuine coverage, including the20m stand search and8m actor
footprint; there is no invented nearest POI. The actual source jobPlaces assembly
is main.ts:2010: current ride.passengers stops in original order followed by
in-map taxi.PLACES transformed by the real map projection, cached on first use.
That concrete producer/Main adapter is still needed.

Stand selection reuses `placement::nearest_walkable` at the source MissionWorld
radius20, with actual NativeKnown base cells and typed unavailable coverage. It
does not treat a missing tile as clear or invent height. All actor support uses
the existing NativeCrowd/Ground sampler. This is the current native collision
profile, with its documented source grid/fence fidelity gaps.

There is one mission, one pending actor and one reserved slot under the unchanged
ambient/capacity≤8 policy. Existing GraphBudget/CityIds own actor/index memory;
the new coordinator/receipt state is fixed-size. The shared per-step allowance
remains100k: exact stand/source spawn work uses a remaining-cap overload, with a
conservative4096 logical-work reservation for regular native support/pose calls.
No allowance is raised. Ordinary waiting/approach is bounded and does not scan the
whole graph. Only explicit status/capture creates diagnostic JSON; no history
buffer or per-person GPU binding is added.

A mission awaiting appearance owns one same-Crowd, non-Clone parked constructor
receipt. It retains the exact Person and spawnAt request without rewinding RNG or
serial, freeing the global Core constructor slot for protected genuine ejections.
A private owner brand refuses foreign restoration without consuming the receipt.
Only one parked receipt is allowed per Crowd; its actual payload/owner memory
stays charged to GraphBudget until restoration or drop, even if it outlives the
original Crowd. The owner brand's64 bytes are charged too. Native slot capacity
counts that pending person once. Ambient admission cannot take it. Protected
staging is preferred by the general pending viewer while both exist.

Focused CPU carriers use the existing source graph fixture and actual
spawnAt/Crowd.update Flee algorithm to walk into pickup, retire, return genuine
cargo identity and create a fresh dropoff actor. They cover protected capacity,
wrong cargo, pending appearance/no reroll/no ambient theft, normal pending cancel,
foreign owner and epoch cleanup. Original Crowd/ThrowRider source fixtures remain
unchanged. These are ownership/controller checks on explicit toy native ground,
not a real Prague route, live Taxi, device or GPU qualification.

The focused regression first demonstrated that the old global pending slot
blocked a protected ejection. It now runs the actual NativeCrowd.throw_cycle_rider
and Core ThrowRider against an existing source-recorded Bike rider while a mission
appearance is pending, then restores/releases the unchanged mission constructor
without extra draws. The source ejection actor survives that cancellation. A Core
check also verifies retained budget, one-receipt bound, exact request/serial and
foreign Crowd/allocator refusal without losing ownership.

Final CPU checks pass:38 core library checks, the existing Crowd3 and ThrowRider2
source checks, and combined native Crowd2/cycles2/passenger3 carriers (including
their shared road-readiness checks). Strict native all-target Clippy and shared
Core Wasm compilation pass. No device/game/GPU process was launched. Root's
actual465 ordered place producer and Main/HUD/generic figure wiring remain
separate integration work; this commit does not claim a playable Taxi mission.
