# Source vehicle/controller coverage

This audit covers every `car.ts` TYPES road class plus the other player-driven
vehicle families. Physical is the only selectable handling mode. A simulation
profile does not qualify its native model, boarding flow or associated gameplay.
The integration owner owns native source-body/material/pipeline readiness and
actual scene acceptance; no new native spawn was enabled by this audit.

## Road classes

Source `Car.update` chooses PhysicalHandling when handling is physical, mode is
player, `!!S.cabin` and not `S.two`. The exporter executes that actual AST-extracted
expression for all 18 TYPES entries. NPC traffic remains the already ported Route
controller; responder AI/controller choices remain separate source behavior.

| Logical class | Source player controller with Physical selected | Geometry/boarding | Rust admission |
| --- | --- | --- | --- |
| hatch, sedan, SUV, van | PhysicalHandling | Authored GLB mounts and doors; existing shared GetIn geometry | Existing 46 exact profiles |
| coupe | PhysicalHandling | Two real doors; front-track scalar follows actual axlesOf despite wider rear visual track | Base + 1 variant |
| estate | PhysicalHandling | Authored four doors/mounts | Base + 15 variants |
| taxi | PhysicalHandling | Own authored mounts/four doors; fixed yellow after paint/refit RNG; street/app variant frequencies differ | Base + 18 variants; ordinary spawning uses freq, taxi jobs remain gated |
| pickup | PhysicalHandling | Own four doors/mounts; source heavy flag is false | Base + 1 variant |
| police | PhysicalHandling while player-driven | Default and city body have different wheels/doors; paint selects actual body | Two exact body profiles; live paint/style admission and responders gated |
| bike, moto | Dedicated TwoWheel.step | Figures-kit body, lean/rider/foot/pedal animation; no car doors | Helper plus tagged Car update/movement source-qualified; native/rider/aftermath admission remains gated |
| truck, artic | Source non-cabin fallback | Procedural commercial hull/cab, source-generated synthetic door points; lorry route restrictions | Handling policy pending explicit decision; no fallback or invented Physical admission |
| bus, minibus | Source non-cabin fallback | Bus hull/cab/driver and passenger doors; wheelbase turn placement, stops/boarding/schedules | Handling policy and transit producers gated |
| fire, garbage | Source non-cabin fallback | Procedural body/cab, fake-front door geometry, crew/working equipment | Handling policy and responder/refuse producers gated |
| ambulance | Source non-cabin fallback, although heavy flag is false | Dedicated body/cab, source fake-front doors | Handling policy and ambulance producer gated |

There are now 87 source Physical profiles: nine logical cabin-equipped classes,
77 named variants and the police city's second chassis. BodyStyle is distinct
from logical type. Default police axles front/rear are 1.46/-1.29 m; police_city
uses 1.5300000000000002/-1.55 m, and both door layouts remain authored source data.
No fake police_city gameplay type or arbitrary PoliceCity hatch is admitted.
`profile_with_style` and Profile::valid pin the complete tuple. Legacy snapshots
default BodyStyle; invalid combinations leave an existing car/Physics unchanged.

The seven non-cabin classes deliberately remain outside PhysicalSpec, whose cabin
and four-sprung-wheel model are real source inputs for admitted classes. Forcing
that controller onto them would be a gameplay change, while porting their source
fallback would preserve source behavior but require a separate handling-policy
decision. Neither was silently implemented. Source synthetic/fallback axles for
these bodies are read-only audit data, not qualified wheel rigs. Artic must not be
represented as an ordinary four-contact Physical car by convenience.

## Two-wheel contract

The bounded [two-wheel preparation](rust-two-wheel.md) ports actual TwoWheel state (lean, slip,
squeeze, bump) and its source RIDE/PEDAL/grip/braking/kerb logic. It updates a
borrowed rider-body interface: reads x/y and writes heading/angular velocity,
horizontal velocity, braking/skids/lean/pedaling. It owns no actor identity and
does not integrate position. Source Car.move remains the sole later position and
collision owner. Profiles retain actual bike/moto dimensions and source fields,
without invented four-wheel Axles, cabin or a dormant hatch PhysicalSpec.

Source returns typed slide/over/kerb outcomes. Car then sets fell/tipped and keeps
.2 or .8 of velocity, before shared player/rider knock/fall behavior. Those real
transitions must be wired before live admission; the helper must not fabricate a
driver, delete a rider or bypass the existing player state machine. The optional
height callback is the actual selected-level CarGrid.view sampler. Kerb checks
probe the front wheel, slope behind, gradient around a point .5 m ahead and the
step's far/near sides; missing/absent producer data must stay a readiness gate.
The complete 63-trace / 49,381-step actual-source oracle qualifies this borrowed
helper's math/probe/fall decisions. A separate [tagged Car movement oracle](rust-tagged-vehicles.md)
qualifies core dispatch, position, grid collision and fall velocity retention
through actual source Car.update/move in bounded fixture scenes. It does not
qualify native dynamic collision producers, rider transitions or population.

## Other driven families

Player pedal/swan boats use `Boats.pedal` and actual water-fit/bank queries. Cruise
boats and ferries use fairway/course, locks and passenger flows; they are not road
Car profiles. The player Chopper in helicopter.ts has dedicated thrust/yaw/climb,
damage/landing and skid support against below/rooftop/grid queries; pursuit
Helicopters have their own response behavior. TramDrive uses actual track Route,
junction choices and tram-specific traction/braking/doors; it cannot consume a
DriveGraph car lane or a road-car Physical profile. Metro/funicular/ferry rides
remain passenger/transport flows, with their source boarding and clock producers.
Each family needs real typed state/query/geometry contracts and its own source
fixtures before native admission. No boats, aircraft or trams were mapped to hatch.

## Evidence and release gates

The ordinary exporter executes actual source Car preparation, setVariant,
drivingSpec, axlesOf, door/seat helpers and PhysicalHandling.advance/travel. It
compares wheel fits directly against actual 16-value GLB mounts and records both
police bodies. Texture loading is deliberately deferred during CPU geometry
preparation, so it proves no native texture/material/renderer readiness. All
261 Physical traces / 122,148 steps and 48 source traffic constructor/free-flow
traces preserve existing numeric tolerances and source RNG cadence. The original
dry-hatch fixture is unchanged byte-for-byte. Common actor support, timed boarding,
player/flight and collision tests remain required integration checks.

Stage 5 still needs other chassis/controllers, rollover/rim/water producers, native
dent/wheel rendering, health/fall aftermath and real class-specific boarding/seat/camera/render checks.
Stage 6 cannot qualify population until exact source selections have their real
assets/controllers and native providers; unsupported selections remain explicit
gates, never rerolls or density reductions. Existing source queues/merges quality
gaps remain separate from source/native controller parity and were not weakened.
