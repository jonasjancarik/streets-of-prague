# Source Physical contact and aftermath

`physical::Landing { speed, x, y }` now retains the actual hardest body/ground
contact from PhysicalHandling. The original hull order and three contact passes
are preserved. Only the first pass selects a contact, using strict greater-than;
substeps also keep the first winning contact on a tie. Coordinates are p+lever
before body lift and integration. No centre-of-car or drop-height estimate stands
in for that contact.

`Physics::advance_contact[_on]` returns Option<Landing>.
`Car::velocity_contact[_on]` returns Result<Option<Landing>,RequiresFourWheel>.
Existing advance/velocity speed-only wrappers map that same result to speed or
zero and keep their prior trajectories and numeric return behavior. Tagged bikes
are refused before Physics creation as before.

`node scripts/rust-reference-physical-contacts.mjs` executes actual source
PhysicalHandling.advance using prepared authored axle mounts for all nine
ordinary Physical classes. The 108 traces cover 30/60/120 Hz and variable dt,
0.3/3/12 m changes of the fixture ground, level and sloped surfaces. Every frame's
source contact is checked, with exact presence and coordinates/speed at 1e-7;
sampled body/axes/wheel travel also remain matched. The oracle retains all 36,450
steps, 418 contacts and 160 contacts harder than .8 m/s in a bounded gzip. Its
environment moves the ground explicitly and integrates the flat test pose as the
existing Physical helper fixtures do; it does not qualify Car.move or an actor
fall/recovery flow. The original dry Hatch golden is unchanged.

This contact slice does not yet consume landing damage/dents, change wheel grip
from dents, transfer a resting tipped body to Rollover, or handle bridge rims and
overboard recovery. Those require their source state and ordered producers. Native
render deformation, wheel meshes, injury/recovery and heavy handling remain
separate gates. This does not complete Stage 5 or enable new native actors.
