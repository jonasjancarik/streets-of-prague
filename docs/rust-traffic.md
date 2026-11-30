# Source traffic admission and city identity

This first Stage 6 traffic slice adds bounded actor identity and actual source
spawn/constructor admission around the existing Car, Support, DriveGraph and
Route. It does not activate native traffic movement or qualify population/render
performance. The selectable handling remains Physical only. Source AI traffic
uses its own lane-constrained kinematics; replacing it with Physical steering
would change source behavior.

## Actor lifetime

`city_identity::CityIds::new(&GraphBudget, capacity)` creates one shared allocator
for a host/Game lifetime. The host must share it across future city populations,
not construct an allocator per subsystem. The agreed default host capacity is
1,024 slots; an explicit preparation cap rejects more than 1,048,576. Slots are
preallocated and charged to GraphBudget before allocation. Identity generation
starts at one; `CityActorId::encoded()` is `(generation << 32) | (slot + 3)`.
Existing PLAYER=1 and PLAYER_CAR=2 remain reserved. IDs are scoped to that allocator
and host lifetime, not persistent/global identities. Serialized inspection exposes
slot and generation separately; a host must not pass bare IDs between Games.

An owned non-Clone ActorLease keeps its slot live. Dropping it increments the
generation before reuse; u32 generation exhaustion permanently retires that slot.
Stale generations never alias their replacement. `CityIds::owns(&lease)` checks
allocator ownership without consuming the lease. The allocator reservation remains
charged while any lease retains it, even after the host handle drops.

`traffic::CityVehicle` owns the lease, the existing driving::Car, its Support,
source paint metadata and an 8 KiB conservative body reservation. It is non-Clone.
`Traffic::detach(id)` stably removes the Agent and moves the same CityVehicle to
the caller, preserving identity, Car transform/velocity/profile and support
history. It clears grounded/road_level like actual source Traffic.release. The
host can transfer this value to a later loose/Physical owner; only dropping the
vehicle retires its identity. No imaginary driver or occupant actor is created.
Parking/re-adoption, collisions and player vehicle-transfer wiring remain pending.

## Spawn preparation and source RNG

`SpawnSampler::new(graph, Vec<Arc<DriveEdge>>, SpawnKind)` owns a bounded ordered
candidate list. Ordinary sampling uses length × roadWeight, explicit types use
length. Actual source subtraction and fallback order are preserved, including
duplicate candidates and exact cumulative-boundary behavior. No graph-wide scan
or default spatial policy is added. The host's source edgesNear callback supplies
tile-receipt candidates when a replenishment pass is scheduled.

`Traffic::new(graph, ids, limits)` reserves its bounded stable agent vector before
allocation. Default agent cap is 1,024 and metadata preparation cap is 16 MiB.
Both are resource admission gates, not reduced density targets. `agents()` exposes
immutable ordered Agents and sealed Car/Support/Route/source-state getters.

`prepare_candidate(graph, sampler, rng, avoid)` executes source Traffic.spawn
through its last expression before `new Car`: up to 40 attempts, weighted edge,
12 m path cutoff, ordinary randomType, lorry-road replacement rolls, station,
avoid, source spacing (12/20/24 m), then courier-box draws. The source distinction
between explicit bus type and an ordinary random class is preserved. Avoid gets
`(Point, &DriveEdge, station)->bool`; a source-null avoid is explicitly always true.
It is not a replacement for collision input during movement.

The successful sealed SpawnCandidate owns its selected edge/station/type/ordinary
flag/courier colour and a 512-byte reservation. `admit(graph, candidate, body_ready,
rng)` resumes at exactly the constructor boundary: paint draw before variant
refit draw, source Route creation and its RNG, then cruise draw. Supported vehicle
state comes from the already qualified source Physical profile catalog; no second
body or alternate movement implementation is created. `spawn` composes these phases.

Readiness/profile/capacity gates return `SpawnOutcome::Blocked {candidate, gate}`
before constructor RNG or actor allocation. The host must retain/report that exact
candidate and stop the current replenishment pass. It can retry admission of the
same candidate when its asset becomes ready. It must not reselect/reroll, substitute
a hatch, alter wanted counts or describe the resulting sparse scene as parity.
Supported profiles are currently Hatch/Sedan/Suv/Van; source estate/coupe/taxi,
two-wheelers, buses and heavy vehicles remain explicit UnsupportedProfile gates.
Their source traffic selection weights and preconstructor choices are retained.
`body_ready(FourWheelClass)->bool` means that exact source body, materials and
pipelines are prepared. Existing variants share each class's source body; their
source paint/variant choices are retained separately. It does not mean a fallback
debug hatch is a qualified source asset.

Invalid samples, foreign graph handles, quota/overflow failures return errors,
without publishing an Agent. Errors after valid constructor RNG begins cannot
rewind the caller's RNG; callers stop/report that pass. A pending candidate owns
retired-edge geometry until dropped. Samplers own ordered handles/weights and
their conservative reservation. Source Route quotas and body/identity reservations
stay charged through actual ownership, rather than through active graph membership.
Fixed vector capacity is charged using `size_of::<Agent>()` on the current target.

## Movement gate and evidence

There is deliberately no live update method accepting an empty-near stand-in.
`movement_gate()` reports that ordinary obstacle/signal/emergency semantics are
not yet qualified. A cfg(test)-only branch-free kernel matches actual source
Traffic.update traces; it is not a live movement implementation or population
qualification. It verifies source speed/acceleration/braking, route progression,
heading smoothing, displacement velocity and level/grounding handover. Even with
no emergency actors, source first update consumes two RNG draws for notice; that
ordering is preserved in reference traces.

`node scripts/rust-reference-traffic.mjs` executes actual Traffic.spawn/update,
Car constructor/refit, prepareSpawn/pickTraffic and roadLoad/trafficWanted after
CPU-only source asset preparation. Twenty-four traces cover ordinary/explicit
hatch, sedan, SUV and van at 30/60/120 Hz. Eighty-two preconstructor boundaries
cover every source type, short paths, motorway lorry selection, duplicates, spawn
rejection, spacing and 40-attempt exhaustion. For unsupported classes, the exporter
extracts the actual source spawn method via the TypeScript AST and replaces only
its `new Car` statement with return of the selected candidate. It does not mirror
the selection algorithm. Source/map asset hashes, RNG calls, avoid calls, paints,
variants, collision circles, route legs and states remain inspectable in fixtures.
Weekly density checks sample all half-hours plus day/week boundaries. Numeric
tolerance is 1e-8; choices and call counts are exact. Resource tests cover actor
and agent saturation, asset-ready retry without reroll, non-Clone transfer, stale
and exhausted generations, foreign graph/lease rejection and retained budgets.

The next controller slice must preserve source pre-step obstacle circles and
live referenced Car/Agent state during stable sequential updates. Source near
returns pooled data in spatial hash then resting-index order; positions/velocities
are snapshots, but references see earlier agents' updated heading/route. Signals
supply source ahead distance plus held, emergencies supply actual siren bodies,
and honks/removals remain ordered outputs. Full ordinary passing/merging, queues,
yielding and controller fixtures are required before live movement admission.
Root owns world query adapters, native dynamic extraction and source population
scheduling (lifeT .5 s, spawnT .25 s, up to ten refill attempts, surplus removal at
most three). Wanted density remains source roadLoad/trafficWanted with actual
graphics/country multipliers; assets and missing actor systems remain release
gates. No native/GPU/performance runs occurred in this slice.
