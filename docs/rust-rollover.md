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

This first helper slice does not yet hand a resting Physical body to Rollover or
run Car.rolling's scrape, corner dents and collision path. Those source transitions
follow separately. Native rollover pose/sunk-body rendering, player effects,
responders, source-save adapters, bridge rims and overboard recovery remain gates.
This does not complete Stage 5 or admit a new native vehicle family.
