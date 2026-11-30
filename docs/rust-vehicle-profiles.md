# Ordinary Physical vehicle profiles

The catalog covers hatch, sedan, SUV, van, coupe, estate, taxi, pickup and police
simulation. Its 87 profiles include nine base `TYPES`, 77 named `VARIANTS` and the
police city's distinct body; source
`Car.setVariant` and `drivingSpec` produce their effective Physical parameters.
Physical remains the only selectable handling mode. Commercial/heavy classes,
two-wheelers, boats and aircraft are not admitted by this cabin-equipped catalog.
The source class/controller audit and remaining contracts are recorded in
[vehicle coverage](rust-vehicle-coverage.md).

`vehicle::Profile` owns logical class, serde-default BodyStyle, variant identity,
`PhysicalSpec`, authored `Axles`
and shared `VehicleGeometry`. `variant.name` is the exact source saved identity
`make|model|engine`; `variant.id` retains the source engine/audio category. A base
profile (`None`) uses `TYPES`, not the source weighted random refit distribution.
`profile(class,variant)` selects Default body style; `profile_with_style` selects
the exact `(class,style,variant)` tuple. Police Default and PoliceCity share the
same logical police type and effective source spec, but have different authored
wheel mounts and door geometry. `Car::body_key()` / `Profile::body_key()` resolve
the actual model (`police` or `police_city`); class.body_key remains the default
body helper. Invalid cross-class styles are rejected by catalog admission.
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
Old serialized cars default to the existing base hatch specification/axles and
Default body style. Profile changes copy style and chassis atomically.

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
It also executes the actual source Physical-selection expression for all 18
road classes and refuses any profile the source would not drive physically.
CPU source factory preparation defers finish TextureLoader requests with
unuploaded Texture objects; no texture fetch, GPU readiness or visual quality is
claimed. Prepared source axle/door data still come from actual assets/factories.
For the coupe, axlesOf uses the authored front track scalar even though the
authored rear wheels sit wider; this source Physics choice is preserved.

The 261 traces cover 122,148 steps across every profile: dry, wet, snow, slope,
variable dt, acceleration, steering, braking, reversing, positive/negative caps
and handbrake. Tests compare position/heading/velocities, full origin/axes, wheel
travel, steering, skid values, brake lights and body landing events against the
actual source at 1e-7. Additional source queries cover parked weather and clearing
snow. Tests also pin source door points, dimensions/outline, camera dimension use,
atomic rejection/reset and legacy serde defaults. Physical/support/player and
boarding/flight regressions, Clippy and shared Wasm are checked separately.

Simulation qualification does **not** mark a native model ready. `Car::body_key()`
identifies the exact required body; the native host must prepare and qualify that
model's geometry, wheels, doors, materials and pipelines before admitting a live
spawn. This slice adds no class selection, native spawns or hatch-render fallback
for another class. Root keeps each unprepared source body unready. Source Three
CPU preparation in the fixture is evidence for source metadata, not Rust GPU
readiness. Native views and device measurements remain with the integration owner.

Ordinary traffic preparation now admits the other four non-police classes through
the same source controller and records 48 constructor/ordinary/explicit traces at
30/60/120 Hz. Taxi retains the paint roll before refit but its final paint is fixed
source yellow. Police traffic admission returns BodySelectionUnavailable before
constructor RNG; actual paint-to-body resolution and exact style readiness must
be qualified before that gate opens. No responder behavior is invented by adding
a police profile.

Remaining gates include other chassis, runtime tuning, police body selection,
native body/material/wheel qualification, source wheel bend/dent forces,
bridge rims/air/water/rollover handoff, all collision producers, live weather,
source camera parity and player/traffic/transit integration. This slice does not
complete Stage 5 or qualify any new vehicle as playable natively.
