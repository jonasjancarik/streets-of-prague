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

## Owned dents, wheel bends and landing order

FourWheelState now retains bounded `damage::DentState`: eight fixed Blow records,
checked version, four broken-lamp bits and the source ram flag. The private chassis
boxes this fixed state once at construction, keeping the enum compact and avoiding
first-impact or per-step record allocation. Read-only `Car::damage_state()` and
`FourWheelState::damage_state()` expose blows/version/broken/ram/undamaged. Source
save capture must gate unsupported generated damage through those fields until
complete source-save adapters and rendered bodies are qualified. This owned
snapshot is not a new source save format.

`Car::knock_dent`, `dent_at` and `landed_dent` port actual Car.knock/dent/landed and
the eight-record nearest/merge order, crumple limits, lamp reach and ram protection.
Two-wheel calls retain the real source no-op behavior. Internal restore decodes
records through a fixed-capacity sequence visitor, rejects a ninth record without
growing a Vec, and validates finite fields/directions/depth/radius. At full capacity
the source can merge equal opposite pushes into a zero direction (length||1); that
inert record remains valid and is not replaced or dropped. A dedicated actual
Car.dent regression creates and roundtrips this case. Invalid data or checked
version exhaustion leaves the previous dent state unchanged.

The source's actual blowsMove displacement and wheelBend are ported, with the same
fold/roof/tent/cap formulas and wheel hub coordinates. `Physics::bend` validates all
four shifts before mutation and retains source toe, grip loss and scrub drag.
Car velocity helpers refresh it only when the source dent version changes. Invalid
derived shifts fail before taking/creating Physics; `VelocityError` distinguishes
RequiresFourWheel from Damage. Existing successful numeric wrappers and the
original undamaged Hatch trajectory remain unchanged.

The tagged update now consumes the exact landing contact: above .8 m/s it applies
source landing damage (including touch scale), owned knock and the source Car-kind
crash before shared movement. `Contact.normal` is Option because this landing
knock supplies no push vector. The required MotionWorld.knock callback is a
notification after the owned dent/lamp mutation and must not apply it twice.
Step exposes the exact contact and combines its real speed×2.2 with movement
impact using the source threshold/order. Grid collision also applies its owned
knock before notifying its provider; dynamic collider ports must use the same path.

`node scripts/rust-reference-damage.mjs` executes actual Car damage methods,
original AST-extracted private blowsMove, wheelBend and actual Car.update. Its
13 sequences cover 717 operations and 5,264 displacement/wheel probes, including
exact/adjacent dent and lamp thresholds, capacity/merges, ram protection and bike
no-ops. Fifty-four source Car runs / 11,340 steps exercise bent-wheel travel and
26 hard landing frames at 30/60/120 Hz for all nine ordinary classes. Tests compare
every frame's actual contact, full damage records, trajectory, wheel toe/grip/scrub,
bend version and ordered knock/crash notifications at 1e-7. The independent source
Car.move oracle additionally checks owned dent state after grid collisions. Gzip
decode stays capped; there is no runtime compression dependency or device claim.

The source GLB contains police_ram; PoliceCity reuses the police accessory through
the original bodyGeometry alias. Other ordinary ram flags are refused on restore,
matching actual missing source accessory bodies rather than granting invisible
front protection. No native ram, dent shader, broken-lamp finish or wheel-deformation
readiness is claimed by these CPU helpers.

Resting tipped-body transfer and Car.rolling are [source qualified separately](rust-rollover.md).
Bridge rims and overboard recovery still require their source state and ordered world producers. Native render deformation,
wheel meshes, injury/recovery and heavy handling remain separate gates. This does
not complete Stage 5 or enable new native actors.
