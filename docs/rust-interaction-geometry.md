# Shared vehicle interaction geometry

The first interaction slice replaces MVP reach/exit guesses with source helpers.
It does not complete entry animation, ownership/theft, passengers or moving bail-out.

`interaction::VehicleGeometry` carries source length, width and door records;
`Door` retains number, side, hinge front, panel back and whether it is a real door.
The existing Physical hatch defaults to its actual four records from source
`loadCars`/`bodyGeometry` and `cars.glb`, not guessed offsets. `Car` adds this field
with serde defaults. Other vehicle simulation classes remain unimplemented.

`interaction::Vehicle` is a borrowed geometry/pose/speed query, without renderer or
world references. It ports `Car.local/beside/seat/gap`, `GetIn.goal`, nearest clear
front-door selection and ordered safe door exit. The capsule-like gap used for long
vehicles is preserved; its geometry fixtures do not imply a working bus simulation.
`DoorApproach` owns target points, and `Plan` represents enter/exit selection plus
support level. Later timed entry and boarding must consume the same geometry;
selection of a passenger entrance and permission/ownership policy remain separate.

`Game::interaction_plan` is a read-only projection with owned output. It clones
derived support caches locally, checks readiness and height separation, then calls
the common geometry helper. `Game::interact` refreshes its support caches and consumes
that plan. Entry now uses source `gap <= 1.8` rather than a 4.5 m centre radius; source
height separation is strictly greater than 3 m when both heights are known. Door
exit uses the first clear front door, the real source beside point and the car's
support view, replacing invented longitudinal retry offsets. It no longer requires
the hidden walker's old, possibly retired tile to remain loaded. Footprint readiness
is checked before a safe exit can be selected.

The source's null-door entry result is explicit: `Plan::Enter {approach: None}`.
`main.ts enterOrExit` falls back to immediate `takeSeat` in that case; it does not
reject entry just because both door approaches are blocked. A normal source exit
with no door or excessive speed instead uses `leaveCar`/`fallOut` and possibly
nearest-walkable fallback. Those behaviors are not fabricated here: only the safe
door branch is implemented. Safe exits now accept up to 2.5 m/s as the source helper
does; the old MVP rejected over 1 m/s. Entry retains the explicit 1 m/s MVP gate
until timed `GetIn` can stop the car while the player approaches. Immediate transitions
and absent open-door rendering are still acceptance gaps. Downed entry cannot finish
until source get-up, matching the source's cancellation of active entry while down.

`rust-reference-interaction.mjs` loads the actual hatch asset and executes actual
`Car` and `GetIn` helpers plus the `main.ts apart` predicate. It records 1,200 cases
and 4,800 safe exit selections, covering rotated poses, both sides/ends, walls, slope
heights, unknown/close/separate support heights, strict reach boundaries and source
door order. Hashes retain source/asset provenance. The fixtures have no fence/flight
data or timing/ownership effects. Core tests compare coordinates at 1e-9 and branch/
door decisions exactly; integrated tests cover plan consumption, blocked door
alternatives, the old hidden-walker tile regression and stated pending gates.

Two precision details matter at the strict boundaries. Native libm `hypot` rounded
an equidistant pair differently from JavaScript, changing which door won; the shared
helper uses the source-matching scaled two-component distance. Separately, default
serde_json parsed source decimal `14.868158202316831` one ULP away, changing a source
gap of `1.7999999999999996` into a rejected `1.800000000000001`. The integration owner
enabled `float_roundtrip` while retaining save compatibility's `raw_value` feature.
The exact boundary fixtures pass with those shared parser prerequisites; no epsilon
was added to alter the source eligibility rule.

Checks: source exporter, affected core tests, Physical/support/player regressions,
Clippy and shared-core Wasm. Native scenes and timing remain scheduled by the
integration owner. Full source `GetIn` phase transitions, rendered doors/seat poses,
`DriverExit` pelvis/standing blend, moving bail-out/damage, theft/ownership and
transit/passenger integration remain required work. Source burnt/overturned entry
gates also need the corresponding live vehicle/fire/rollover state; they are not
inferred from the MVP's damage counter or an invented tilt threshold.
