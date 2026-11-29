# Ordinary Physical vehicle profiles

The first parameterized slice covers hatch, sedan, SUV and van simulation. Its 46
profiles are the four base `TYPES` records plus 42 actual named `VARIANTS`; source
`Car.setVariant` and `drivingSpec` produce their effective Physical parameters.
Physical remains the only handling mode. Coupe, estate, pickup, taxis/responders,
heavy/articulated vehicles, two-wheelers, boats and aircraft are not admitted by
this bounded four-class catalog.

`vehicle::Profile` owns class/variant identity, `PhysicalSpec`, authored `Axles`
and shared `VehicleGeometry`. `variant.name` is the exact source saved identity
`make|model|engine`; `variant.id` retains the source engine/audio category. A base
profile (`None`) uses `TYPES`, not the source weighted random refit distribution.
Traffic spawning/weights, random variant selection and runtime developer tuning
are separate producers. The generated catalog uses the source's current default
driving multipliers, including radius ×1.65 and response ×15.

`PhysicalSpec` stores height, mass, acceleration parameter, top speed, grip, drive,
brake, steering radius/response, coasting drag, reverse share, weather sensitivity
and cabin limits. Source drive force derives from acceleration and mass; no
horsepower/power parameter is invented. Length and width have one authority:
`Car.interaction_geometry`. `Car::dimensions()` combines those with spec height.
`Car::outline`, source interaction queries, physical hull/inertia and driving
camera dimensions read those values. The integration owner updates the host's
existing extra car/walker obstacle test to the same dimensions.

`Car::from_profile` / `admit_profile` accept only exact exported catalog records,
including identity, source parameters, wheel fit, dimensions and door order.
This bounds preparation without accepting arbitrary masses, unbounded outlines
or unknown chassis. Invalid admission leaves the car unchanged. Successful
admission updates all profile fields together and drops cached physics, old door
state and travel; the next Physical update prepares the new body. Raw public
fields remain for compatibility, but profile changes must use this admission path.
Old serialized cars default to the existing base hatch specification and axles.

Physical initialization now follows actual source tallness, drive-dependent mass
share/centre, inertia, ride frequencies, roll stiffness, spring travel/droop, grip,
tyre peak slips and boxy/cabin hull corners. Every mass, length, width and axle use
in the integration/tyre/kerb model reads that admitted profile. Runtime forces use
source steering response/radius, acceleration and top/reverse speed, brake/engine
drag and FWD/RWD/AWD force shares. The original dry hatch fixture is unchanged
byte-for-byte and still passes its existing tolerance; it was not regenerated.

`Controls.cap: Option<f64>` implements the actual source Physical control cap.
The host validates finiteness; negative finite caps are meaningful and must not
be clamped to zero. `overLimit=max(0,forward-cap)` can apply braking, while only
positive throttle is reduced by `clamp((cap-forward)/2,0,1)`. Reverse throttle
retains the source behavior. Keyboard literals use `cap:None` or defaults.

`Car::velocity` remains the dry-compatible API. `velocity_on` takes explicit
`RoadConditions {wet,snow,street_snow,driven}` and applies the actual source factor
`1 - weather*max(.25*wet,.45*snow*street_snow,.25*snow)` for driven vehicles, or 1
for loose/parked bodies. These inputs correspond to source wetness, snow cover
and `1-cleared`; they are not inferred from render materials. Physical has no
arcade-only AWD weather shortcut. A native weather producer is not added here.

`scripts/rust-reference-vehicles.mjs` loads the actual cars/figures assets and
executes `CarPool.prepare`, `Car.setVariant`, `drivingSpec`, `axlesOf`, door/seat
helpers and `PhysicalHandling.advance/travel`. It rejects missing/nonfinite 16
number wheel mounts and checks prepared source axles against those authored
mounts, rather than quietly accepting guessed fits. Source weather math is
extracted from `Car.update` with the TypeScript AST. The script generates both
the production Rust catalog and the independent recorded traces.

The 138 traces cover 64,584 steps across every profile: dry, wet, snow, slope,
variable dt, acceleration, steering, braking, reversing, positive/negative caps
and handbrake. Tests compare position/heading/velocities, full origin/axes, wheel
travel, steering, skid values, brake lights and body landing events against the
actual source at 1e-7. Additional source queries cover parked weather and clearing
snow. Tests also pin source door points, dimensions/outline, camera dimension use,
atomic rejection/reset and legacy serde defaults. Physical/support/player and
boarding/flight regressions, Clippy and shared Wasm are checked separately.

Simulation qualification does **not** mark a native model ready. `class.body_key()`
identifies the exact required body; the native host must prepare and qualify that
model's geometry, wheels, doors, materials and pipelines before admitting a live
spawn. This slice adds no class selection, native spawns or hatch-render fallback
for another class. Only the already qualified hatch remains live. Source Three
CPU preparation in the fixture is evidence for source metadata, not Rust GPU
readiness. Native views and device measurements remain with the integration owner.

Remaining gates include other classes and chassis, runtime tuning and variant
selection, native body/material/wheel qualification, source wheel bend/dent forces,
bridge rims/air/water/rollover handoff, all collision producers, live weather,
source camera parity and player/traffic/transit integration. This slice does not
complete Stage 5 or qualify any new vehicle as playable natively.
