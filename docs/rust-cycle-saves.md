# Native Bike/Moto save boundary

`saves::Session::snapshot_cycle` snapshots the actual occupied `Game.car` and a
caller-qualified city lifetime/paint descriptor. It never snapshots the original
parked hatch as the cycle. `src/main.ts` capture supplies the external schema:
type, paint, optional carried-box colour, null variant, scalar damage, broken
lamps and blows, plus optional radio/ram. Ordinary source two-wheel knock, dent
and landing return before changing lamp/dent state. Fresh native cycle capture
therefore writes actual damage, `broken:0`, `blows:[]`, and omits undefined
box/radio/ram. It does not serialize Game, rider appearance, lease, motion,
wheel phase, lean, mode or bags lying on the ground.

`scripts/rust-reference-cycle-save.mjs` executes the actual source constructor
and capture expression for Bike/Moto with and without a carried courier box.
The focused Rust cases compare those source objects, retain opaque same-cycle
metadata including lone UTF-16 surrogates, and test source undefined box omission.
An actual source radio write remains separate from cycle capture; no radio
station is invented for a cycle.

Worker read prepares a genuine `Car::from_two_wheel` with the source geographic
pose, heading, scalar damage and typed courier colour. Native admission accepts
seven-byte `#RRGGBB` paint (case retained), current Bike/Moto bodies with no
variant, source courier colours and empty lamp/dent state. Other source-valid
CSS, variant/box/armour/dent states remain explicit native refusal with the raw
slot retained. Save validation itself remains the source-compatible shared reader.

`Resume::is_cycle` selects the opt-in `load::prepare_cycle` path. Its
`CyclePrepared` contains normal `prepared` state plus an owned `cycle` body,
support and paint. The original caller-supplied fresh hatch remains in Game;
the walker is placed beside the cycle with source heading. Native tile-local
nine-probe readiness and finite actual support are required. No lease, fake
hatch replacement or driving admission occurs in this helper. Existing hatch
`prepare`/`Resume::apply` refuse a cycle before changing candidate state.

The integration owner must check actual cycle frame/SELF/carried-box and Motion
return-slot readiness, adopt with
`CityVehicle::from_restored_cycle(budget,ids,car,support,paint)`, then use the same
`NativePlayerVehicle::take_control` ownership path as a real mount. Runtime city
IDs are newly leased; source JSON does not persist them. Only after the complete
candidate is qualified may the existing exact-document `prepared.auto_job`
transaction write auto and atomically replace the scene. The supplied original
hatch is preserved during adoption; source saves do not serialize parked actors.

Focused CPU tests cover actual source capture, Bike/Moto candidate preparation,
unchanged hatch/raw auto, unsupported fields and missing readiness. Live native
mount, renderer/dynamics admission, save-menu wiring and GPU/device qualification
are integration work; this checkpoint alone does not enable them.

## Owned scene candidate

`native_cycle_scene::prepare` connects the typed save preparation to the actual
reserved ownership and CPU presentation paths. It takes parsed Resume, fresh
caller-owned Game/Progress, qualified foot point, Mvp/CycleAssets, the host's
shared GraphBudget/CityIds and separate actual destination/original-hatch Ground
providers. The source no-box slice refuses any carried courier colour before
lease adoption or auto persistence. Missing CPU model identity, SELF rig/riding
clip, cycle body/parts or renderer readiness likewise refuses.

`Ready::from_renderer` copies actual cycle/basic/detailed, original hatch and
detailed SELF resource readiness. No default admits a fallback. The host checks
device generation/readiness again before committing after an asynchronous write.
The helper prepares the real original transform, then uses
`CityVehicle::from_restored_cycle`, fresh Motion's `reserve_control_return` and
`NativePlayerVehicle::adopt_restored(Look::SOURCE_SELF)`. Zero-dt source rider
initialization prepares actual ride/crank inputs without gameplay time or RNG.
The detailed rig and both actual source body LODs are qualified on the CPU; normal
Main refresh still owns camera-specific detailed visual evaluation and GPU work.

The returned Candidate owns `prepared`, `player`, fresh `motion`/`bridge`, cold
`appearance`, `poses`, `bodies`, `original_transform` and `city_id`. Its `car_key()`
is the adopted city identity, while the retained hatch keeps reserved key 2. No
storage or old live scene is passed to the helper. Root then runs only the existing
`candidate.prepared.auto_job`, checks the matching successful document, and
atomically installs the whole candidate with that city save baseline. A failed
candidate/write is dropped without publishing a body or retiring an old lease.

Focused CPU checks use the real local Mvp/rig/cycle assets and actual map Ground
for Bike and Moto. They retain the original hatch and a prior live lease, prove
one adopted identity/one reserved return/no duplicate loose body, preserve opaque
source data and exact auto ordering, and check missing renderer/ground, courier
and exhausted identity refusals. The existing Foot/Hatch save checks also run;
explicit module path attributes only make those same modules path-importable.
No live mount, GPU, sound or network run occurs in this lane.
