# Source traffic admission and city identity

These Stage 6 traffic slices add bounded actor identity, actual source
spawn/constructor admission and ordinary traffic control around the existing Car,
Support, DriveGraph and Route. They do not activate native traffic or qualify population/render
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
Supported ordinary classes are Hatch/Sedan/Suv/Van/Coupe/Estate/Taxi/Pickup.
Police profiles exist, but traffic returns BodySelectionUnavailable before RNG
until its paint-driven Default/PoliceCity body choice can be readied exactly.
Two-wheelers, buses and heavy vehicles remain explicit UnsupportedProfile gates.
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

There is no default empty-near stand-in or installed native provider.
`movement_gate()` records the remaining native provider qualification. CPU source
traces exercise the production controller, including ordinary passing/merging,
queue escape, player wait/honks/retreat, loose-piece nudging, siren yielding and
signal stopping, then source speed/braking, Route progression, heading smoothing,
displacement velocity and level/grounding handover. Even with no emergency actors,
source first update consumes two RNG draws for notice; that ordering is preserved.

`node scripts/rust-reference-traffic.mjs` executes actual Traffic.spawn/update,
Car constructor/refit, prepareSpawn/pickTraffic and roadLoad/trafficWanted after
CPU-only source asset preparation. Forty-eight traces cover ordinary/explicit
hatch, sedan, SUV, van, coupe, estate, taxi and pickup at 30/60/120 Hz. Eighty-two preconstructor boundaries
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

`prepare_controller(graph, ControllerLimits)` reserves reusable controller scratch
before movement. Default limits are 65,536 obstacles per query, 4,096 external
cars, 1,024 emergencies, 256 retained pass identities per Agent, 2,048 events,
65,536 lane pieces and a 32 MiB preparation ceiling. Shared budget reservations
cover simultaneous source lane/piece arrays, obstacle records and ordered actor
lookup/memo maps; each Agent lazily reserves pass-map capacity before processing.
Lane-piece limits are checked before output growth, including when a host chooses
a smaller cap. Scratch and map capacities remain charged until actually dropped.

`update(graph, dt, &mut ControllerInputs, rng)` requires the host's explicit near
provider, external live-car state, emergencies and signal provider. Near fills a
bounded reusable ObstacleBuffer with source pre-step circle records in hash then
resting-index order. Its push operation rejects invalid data/overflow. Positions,
heights, radii and velocities remain frozen during the step; CarKey resolves live
Car/Agent state. Stable split slices preserve earlier agents' updated headings,
routes and queue state while later agents remain at their previous state. Source
merge comparisons use raw directed edge ids across retired/reloaded incarnations.
No copied whole-city snapshot or substitute movement controller is added.

CarKey uses the encoded city ID or foreground-car key 2. Render player ID 1 is
not a car key. Pass-side identity distinguishes Car(CarKey), Piece(key) and the
source YOU/player-foot sentinel as separate tags. ExternalCar supplies mode,
heading, length, working and bin_round; it is read-only input, not a spawned actor.
The host holds the real corresponding vehicle lifetime through the step. Internal
ordinary cars resolve directly from the current Traffic vector. Emergency inputs
contain actual pose/velocity/height and optional car identity (so a driver's own
siren can be excluded). SignalProvider is explicitly Absent when source has no
signal object, or Query(route, front, speed) returning distance/held. NaN/negative
infinite signal distances, invalid identities and duplicate external keys fail.
The signal implementation itself remains a host/world producer, not a fake light.

Update returns a borrowed ordered TrafficEvent slice: genuine Honk requests in
source update order, then endpoint Retired transitions in stable actor order.
Consume it before the next update; copying events is caller-owned memory. Endpoint
retirement drops that vehicle/route/lease; detach instead transfers the same
vehicle to the host. Errors may leave a partial step and the host must stop/report
them; no resource error silently removes an actor or changes route/density.
`track_support(world)` first checks all actor positions for readiness, then tracks
Support in stable order after movement, matching source host ordering without
sampling absent ground. `Agent::for_tram()` exposes the actual current stop marker.
Renderer extraction must derive a city pose from Car x/y/h plus Support and the
source body placement; stale Physical origin/axes are not a traffic transform.

`scripts/rust-reference-traffic-controller.mjs` executes actual Traffic.update,
Car/Route and actual Signals.prototype.ahead/light across 15 multi-actor cases /
22,500 steps. It preserves actual live Car references inside frozen obstacles.
Cases cover straight/bent parked cars, connectors, player foot and player-car
identities, horn/retreat timing, loose pieces, people/trams, bridge separation,
sirens behind/oncoming/crossing, red/amber cycles, opposing lanes and both stable
merge orders. Tests compare every near/signal call, RNG count and ordered outcome,
plus periodic complete source pose/route/pass-map/timer state at the unchanged
1e-8 tolerance. The 48 branch-free traces now call the same production controller
at 30/60/120 Hz. The common exact-zero endpoint fix and the unchanged baseline
source queues/merges assertion gaps are recorded in
[route world segments](rust-route-world-segments.md).

Remaining controller gates include parked-car adoption/kerb transitions, taxi
stops/reckless driving/crawl, bus runs/heavy vehicles, live traffic/free-body impact
transfer and full actor producers. These states have no live constructor in this
ordinary eight-class slice. Native world providers and integrated scenarios must
be qualified before movement admission; CPU source parity does not qualify them.
Root owns world query adapters, native dynamic extraction and source population
scheduling (lifeT .5 s, spawnT .25 s, up to ten refill attempts, surplus removal at
most three). Wanted density remains source roadLoad/trafficWanted with actual
graphics/country multipliers; assets and missing actor systems remain release
gates. No native/GPU/performance runs occurred in this slice.
