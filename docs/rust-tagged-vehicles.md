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

`driving::motion::MotionWorld` supplies required ordered world producers; there is
no empty native adapter. `Car::update_player` dispatches the real selected chassis
and sends it through `Car::move_body`'s shared position/collision owner. Source
TwoWheel gets the actual Car thrust cap, weather, heading-based grade and optional
selected-level height callback. A fall records fell/tipped and retains .2 of
velocity over the bars or .8 otherwise, before movement. `take_bike_fall` consumes
the pending source outcome; the host must run actual main.ts throwOff through the
shared player exit/knock/health coordinator before admitting bikes live.

Movement preserves source quarter-metre substeps, ordered furniture then glass
mutations, posts, fences, grid resolution, strict hardest-blow ordering and the
single source crash notification at speed >=1.2. Source outline sampling, normal
fallback (including nonzero speed below 1), thirty push-out steps, bounce/spin and
class/variant-specific toughness are retained. Bike knock returns immediately as
source does; four-wheel dent/lamp state is core-owned before the host notification.
No collision, draw-body or position integrator is invented for bikes.

The world prepares the selected-level view, finite resident query data and real
collision registries before mutation. Optional height absence must reflect actual
source absence. TreeEscape begin/end wrap non-Physical movement only; at handles
the real selected grid, ignored trunk and Physical rim exceptions when available.
Missing producers return Unready. Limits bound motion substeps, outline samples
and Physical substeps before movement; a two-wheel candidate also checks its new
speed before committing controller/body state. No sample or timestep is truncated
to meet a limit. Fixed local candidates use no per-step heap allocation. A resource
failure after four-wheel Physics advances requires holding/reporting the step;
this legacy Physical helper is not a transactional world rollback facility.

The FourWheel branch uses the existing qualified Physical helper followed by the
shared move path. Step exposes exact landing contact, landing_speed and combined
source impact. [The aftermath oracle](rust-physical-aftermath.md) qualifies actual
hard-landing damage/dents, wheel bends and knock/crash order. Rim/overboard and
native rollover pose remain prior gates; [core handoff/rolling](rust-rollover.md) are
source qualified. The original movement fixture covers a planted Hatch
on flat ground and actual optional height absence, while direct move fixtures
cover class-specific collision response and owned dent state.
Source overboard movement's furniture/post/fence bypass still needs its real state.
No native host should admit an unavailable branch through an empty provider.

Core checks preserve all 261 source Physical traces, 48 source traffic free-flow
traces, ordinary controller oracle and the full two-wheel oracle. Tests also cover
legacy flat snapshots, disjoint bike state, exact source dimensions, mixed/unknown
chassis rejection and atomic refusal by four-wheel-only helpers. Native host direct
accesses must use `four_wheel()` for variant/class, `logical_key()` for source type
and `vmax()` for common speed; the common optional `physical` field is unchanged.

## Actual movement source evidence

`node scripts/rust-reference-car-motion.mjs` executes actual Car.update, private
Car.move and collideGrid with explicit empty source dynamic registries. It records
65 traces / 19,871 steps and eleven real falls, every ordered height/grid query,
world mutation call and source crash/knock payload. Tests compare numbers at 1e-7
and exact query counts, outcomes and callback order. Cases cover 30/60/120 Hz,
weather/tuning, level+grade, cap, absent height, kerbs/shallow falls, fast substeps,
walls/corners and blocked low-speed normal fallback. The complete ~6.1 MB gzip is
read through a 64 MiB inflation cap. Instrumented render-only sync notifications
are outside the oracle; no renderer or dent-mesh qualification is claimed.

An exporter records the original source toughness for every ordinary variant and
both bikes, without changing any Physical trajectory or the original Hatch golden.
Resource/readiness tests verify no two-wheel partial commit or movement when a
producer is missing, slope is nonfinite, or a supplied work limit is exceeded.
Bike rendering, mounting/rider ownership, player throw-off/health/knock, loose-body
aftermath and saves remain live gates. This does not complete Stage 5 or admit native
two-wheel population, heavy handling, traffic or a new handling setting.
