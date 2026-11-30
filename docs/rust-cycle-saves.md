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
