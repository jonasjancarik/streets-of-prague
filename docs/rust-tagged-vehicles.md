# Tagged shared road-vehicle state

Car retains one owned common body and a private disjoint chassis. `VehicleKind`
distinguishes `FourWheel(FourWheelClass)` from `TwoWheel(Kind::{Bike,Moto})`.
`four_wheel()` exposes borrowed source class/body style/variant/PhysicalSpec/Axles;
it returns None for bikes. `two_wheel()` exposes the separate source controller,
fall/tipped, lean and pedaling snapshot. There is no hatch spec or four-contact
axle rig in a two-wheel actor. Heavy road classes remain outside admission.

`logical_key`, `body_key`, `mass`, `vmax` and `dimensions` read the selected real
family. `from_two_wheel` prepares only core state and actual dimensions, with no
door geometry, rider, native asset readiness or pretend four-wheel configuration.
Four-wheel profile admission retains exact catalogue validation and cached Physics
reset; existing constructors, profiles and original Physical golden are retained.

Internal snapshot serialization keeps four-wheel metadata flat, with defaults for
old Hatch snapshots. It checks class/style/variant and any supplied spec/axles
against the exact source catalogue. A two-wheel snapshot carries `two` plus
`two_state` and omits every four-wheel metadata field. Unknown kinds, a mixed
chassis, invalid controller state or tipped side reject instead of becoming a
Hatch. This is internal owned state, not a replacement for source-save migration;
native family/save admission remains separately qualified.

`Car::velocity[_on]` and `Physics::new` now return Result and refuse a non-four-wheel
chassis before mutation. The existing Game MVP loop has an explicit validated
four-wheel invariant until the integration owner replaces its movement loop with
the shared tagged update/movement path. No zero-impact fallback hides an unsupported
family. Core traffic uses common source metadata accessors and keeps its existing
source lane controller; its new bike spawning remains gated.

This first API slice does not yet run TwoWheel from Car, integrate its position,
resolve collisions, apply source fall velocity retention or run main.ts throwOff.
Those changes follow through the same source Car.update/Car.move ownership and
required ordered world providers. Bike rendering, mounting/rider ownership,
player throw-off/health/knock, loose-body aftermath and saves remain live gates.

Core checks preserve all 261 source Physical traces, 48 source traffic free-flow
traces, ordinary controller oracle and the full two-wheel oracle. Tests also cover
legacy flat snapshots, disjoint bike state, exact source dimensions, mixed/unknown
chassis rejection and atomic refusal by four-wheel-only helpers. Native host direct
accesses must use `four_wheel()` for variant/class, `logical_key()` for source type
and `vmax()` for common speed; the common optional `physical` field is unchanged.
