# Ordinary source rollover

The core ports actual Rollover new/lying/push/step/face/tripSpeed for the existing
nine ordinary source profiles. Its fixed six-point shape is rebuilt from validated
profile dimensions; bikes and missing heavy classes have no substitute chassis.
No selectable handling mode, native actor or render readiness is introduced.

Rollover owns a copied Snapshot (angle/rate/lift/moving/pivot/pivot_x) and immutable
shape, with no per-step heap allocation or tile pointers. Restore validates finite
state and the real six-point pivot range, then rebuilds shape from the selected
profile rather than accepting serialized dimensions. Step checks its work cap
before mutation and uses a fixed local candidate for atomic failure. It does not
truncate dt or alter the source substeps, 1e-4 corner tie rule, .42 retained spin,
.3 rest threshold, gravity or strict hardest-corner selection.

Source lift can be negative between corner changes: it still references the prior
pivot after that substep's turn. This is source-valid intermediate state, not a
reason to clamp, replace or reject it. Face uses the actual wrapped-angle .6/2.4
thresholds. Lying and later pushes keep source pivot/lift initialization exactly.

`node scripts/rust-reference-rollover.mjs` executes actual source Rollover and
TYPES. The complete bounded gzip retains 279 traces / 53,190 steps, 956 corner
landings and 11,453 negative intermediate lifts across 30/60/120 Hz and variable
dt, both sides, three trip speeds, lying bodies and later pushes. It also records
face thresholds at adjacent doubles and each class's actual trip threshold.
Tests compare state and source step outputs at 1e-7, exact corner/face presence and
periodic restore/continue behavior. Invalid input and work caps preserve state.

## Shared Car phase and Physical handoff

FourWheelState retains optional source Rollover and lean, separate from the legacy
numeric Physical angle `Car.roll`. Read-only `Car::rollover`, `lean`, `overturned`
and `sunk` expose source state; the shape still rebuilds from the validated profile
on restore. Bike snapshots cannot acquire a four-wheel rollover. Native save
capture must gate active rollover separately from DentState.undamaged, since a
body can be rolling without an active dent.

Physics exposes actual up/tipped/tumbling/planted/roll_angle/speed/spin/still and
wheel contacts. Still advances only when tipped and both true 3D speed and spin
are below .35, exactly after publish. Source roll angle is left-axis z over up z,
not the existing numeric Physical angle. When tipped && still>.6, tagged Car update
creates source lying state, drops Physics, zeros plan motion and sets lean before
shared Car.move. The old velocity-only helper instead returns RolloverActive on
an already rolling body; it cannot silently create fresh Physics in that phase.

Subsequent Car.rolling preserves source scrape/damping, no driving/braking/skids,
corner dent before lateral displacement, lean, landing damage and audible crash
order, then the same owned position/collision path. Returning to wheels clears
Rollover; a later Physical frame creates Physics normally. The source return impact
includes the actual corner landing×2.2 even below the damage/audio threshold.
No additional callback or asynchronous event bus invents an impact producer.
Limits include actual rollover substeps; a local fixed candidate checks them
before changing the body. Required prepared world providers still have no live
empty default.

`node scripts/rust-reference-car-rollover.mjs` executes actual Car.update, Physical
and Rollover through lateral-blow/kerb fixtures, tip/wall fixtures and lying bodies.
The 243 traces / 54,810 steps cover all nine ordinary classes at 30/60/120 Hz,
44 real Physical handoffs and 270 rolling corner landings. Every frame compares
plan body, lean/sunk, phase/overturned flags, actual Physical handoff state, source
corners, ordered damage/notifications and exact world query counts at 1e-7. Full
damage records are retained at every change and carried losslessly between them.
The complete ~3.18 MB gzip inflates through a 32 MiB cap. The SUV controls stay
Physical in this particular kerb fixture; no handoff is forced to change coverage.

Native rollover pose/sunk-body rendering, player effects, responders, source-save
adapters, bridge rims and overboard recovery remain gates. This does not complete
Stage 5 or admit a new native vehicle family.
