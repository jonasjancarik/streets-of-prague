# Borrowed source bicycle and motorbike control

The shared core now ports actual `twoWheel.ts` TwoWheel.step and kerb logic.
It does not create a road actor, admit a native bike model, integrate position or
add a selectable handling mode. Bike and moto remain outside FourWheelClass.
Physical remains the sole selectable handling; the source uses this dedicated
two-wheel controller when riding either class even with Physical selected.

`two_wheel::profile(Kind::{Bike,Moto})` returns a sealed canonical source profile.
It retains actual TYPES dimensions, mass, acceleration, top speed, brakes,
steering radius, drag/weather and RIDE parameters. No four-contact Axles, car
cabin, dormant hatch PhysicalSpec or invented bicycle rig is supplied. The
dimensions remain source bike 2.3/.8/1.5 m and moto 2.8/1/1.6 m; rendering and
rider/foot/pedal animation must come from the real figures kit in a later slice.

`TwoWheel::step(profile, Rider<'_>, Inputs, optional_height)` takes a borrowed
view of the real vehicle fields: read-only x/y; mutable h/w, horizontal velocity,
braking, skids, lean and pedaling. There is no separate owned rider body or actor
identity. The helper changes heading/velocity as source does. Source Car.move
remains the later authority for position, grid/post/fence/furniture collision and
physical impact aftermath. The host must not run another position integrator
inside this helper or map bikes into the existing four-wheel Car profile path.

Inputs contain the existing Controls, source preprocessed thrust, road grip,
slope, dt and explicit Tuning. Thrust comes from the actual Car.update cap logic;
the helper does not reinterpret throttle/cap or compose steering input. Road and
slope come from the actual source wrapper's weather/selected-level ground.
Tuning supplies actual DRIVE_TUNE acceleration/vmax/brake/grip/radius/response/drag
factors; there is no new tuning producer/UI. Radius keeps source BASE ×1.65 with
the same multiplication order. Lean rate uses DRIVE_TUNE.response directly,
whereas the car's drivingSpec response ×15 is not a two-wheel lean multiplier.

Controller State is lean/slip/squeeze/bump, with owned finite snapshots and
checked `from_state`. Source pedal power/drag, engine force, friction budget,
squeezed braking, back-wheel lock, backward walking, gradient, low-speed steering,
lean lag and exponential lateral damping are retained. Step returns actual
`Fall::{Slide,Over,Kerb}` outcomes in source order. It does not apply the later
Car.update fell/tipped flags or .2/.8 velocity retention, create/eject a rider,
change player ownership, knock the player, apply damage or run a recovery flow.
Those real transitions must consume the same player/vehicle state machine before
native admission; an invisible rider is not an acceptable partial integration.

The optional height callback follows actual source presence. When provided, it
must be a pure selected-level CarGrid.view sampler with real residency/readiness.
The helper probes only where source does: old forward speed gates the check,
then current world velocity/front wheel determines kerb/slope/gradient and
near/far-side probes. No terrain/level is fabricated. Nonfinite input/probe data
or derived state returns an error without mutating the real borrowed fields or
controller: a fixed local copy makes preparation/commit transactional. A host
must hold/report readiness rather than convert that error into a fall or a floor
at zero. Normal source query order and early fall returns are unchanged.

This update allocates no per-step heap scratch and owns no graph/tile pointers,
RNG, clock or event bus. Profile/state/tuning and borrowed kinematic values are
fixed size. Native shared Car dispatch still needs a genuine tagged vehicle kind,
selected geometry/controller state, collision owner and source transitions;
existing FourWheelClass/PhysicalSpec cannot serve as hidden placeholders.

## Source evidence

`node scripts/rust-reference-two-wheel.mjs` executes actual TwoWheel.step/kerb,
drivingSpec and original AST-extracted Car thrust/weather expressions. It records
63 traces / 49,381 helper steps with all ordered height probes and source hashes.
The external fixture records x/y poses explicitly; it does not claim to port or
qualify Car.move/collisions by advancing those test inputs. Traces stop at the
first actual fall before unimplemented rider aftermath.

Cases include 30/60/120 Hz and variable dt, default/nondefault tuning, dry/wet/snow,
grades, source cap behavior, forward/reverse, coast/back brake, missing height
callback, safe/fast/high/shallow kerbs, steps outside the wheel helper's range,
sudden wet lean and downhill bicycle braking. Exact outcomes include 22 slide,
five over-bars and two shallow-kerb falls. Tests compare all sampled body/state
numbers and terrain coordinates at 1e-7, with exact query counts, fall decisions,
braking and pedal flags. Readiness/input rejection tests verify rollback and that
x/y never become controller-owned movement.

The complete oracle is retained as a deterministic 3.53 MB gzip, not a reduced
sample of its inputs/probes. Core test-only flate2 decodes through a 32 MiB
inflation cap; no runtime compression dependency or toolchain install is added.
Native bike/moto actors, dynamic body rendering, riding/boarding/collision/fall
integration, saves and device evidence remain explicit gates. This CPU helper
does not complete Stage 5 or admit two-wheel traffic/population.
