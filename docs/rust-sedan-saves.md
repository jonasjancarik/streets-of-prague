# Owned Sedan save preparation

This bounded native slice keeps source SaveData v2 authoritative for a genuine
empty/restored-player Sedan. It does not declare traffic cars empty, create an
occupant, replace a Sedan with the MVP hatch, or change the shared save format.
Native Main and the vehicle/presentation owners install the admitted scene.

The accepted profile is `Sedan`, default body style, with either the exact source
catalogued petrol `variant.id == "sedan"` and its full `make|model|engine` name,
or the explicit native null-variant base profile. The source constructor refits a
variant even when paint is supplied; null native profiles do not claim constructor
RNG or natural-spawn parity. Diesel/electric/emergency/unknown profiles, arbitrary
CSS paint, boxes and ram geometry remain explicit native refusal gates. An actual
named variant is never blanked, rerolled or replaced to pass admission.

`Session::snapshot_owned_four_wheel` takes the real owner key, class and paint.
It branches on actual `Game.driving`, rather than the existence of boarding or
an ownership envelope. Before timed entry seats the player, source capture saves
the Walker and `car:null`; while timed exit still has the player in the car, it
saves that real Sedan. The raw source car fields are type, paint, variant,
damage, broken lamps, blows and ram, plus an actual radio-owner write when present.
Absent box/radio fields are omitted. Source saves omit city leases, velocity,
Physics, roll, visual wheel/plate state and the original parked hatch.

Capture validates the actual exact catalog profile, doors, axles and mass inputs.
It copies actual scalar damage and DentState, preserving the existing failed-query
gate. The same lifetime uses the established lossless baseline and stable-blow
patching; opaque UTF-16 metadata, unimplemented progression and unknown compatible
fields survive. A different lifetime uses the explicit new-car capture path.
Radio intent/preferences do not invent a car station: only the real owner write
can replace `car.radio`; otherwise its compatible raw value remains unchanged.

`Resume::is_owned_four_wheel` identifies the opt-in prepared path.
`load::prepare_owned_four_wheel` returns `OwnedFourWheelPrepared { prepared,
vehicle }`, where the vehicle contains a genuine `Car::from_profile`, tracked
Support and the saved paint. Original caller-owned fresh Hatch/Support remain in
`prepared.game`. The old ordinary Foot/Hatch apply path refuses this owned Sedan.
Typed preparation allocates no actor identity, return permit or native body asset.
It uses the same source vitals/clock/season/weather and remembered-radio helpers.

Source `main.ts` resume calls `enterOrExit()` with its default `quick=true`.
Ordinary E calls it with false. Thus the later reserved owner adoption must
quick-seat on cold restore and use the actual timed transition for subsequent
ordinary E/exit. The earlier native default-Hatch resume used timed entry;
its separate quick-seat correction is owned by integration and is not part of
this helper's edits to the ordinary apply path.

The full scene transaction must qualify real destination/original ground,
preformed Sedan body, cabin/door fittings, SELF resources and the genuine reserved
return capacity before calling the existing exact `Prepared::auto_job`. A matching
successful write acknowledgement then permits one atomic whole-scene install,
using the adopted CityId as the save/audio baseline. No normalization or fresh
capture replaces the loaded raw document during that auto write. Failures retain
the old scene and last good slot; fresh candidate leases/permits retire via RAII.

Focused CPU checks cover source fields and optional omissions, actual named Sedan
profile restoration, timed entry/exit capture roles, damage/radio/opaque retention,
original-Hatch preservation, exact loaded auto ordering and unsupported profile/
box/paint/ram or missing-ground refusal. Live E, model/seat drawing, Physical
driving, menu/fresh reload and GPU recovery need Root's serialized device receipt.
No live native, GPU, browser, network or audio run is claimed here.

## Owned scene candidate

`native_four_wheel_scene::Ready::from_renderer(renderer, near_source)` checks the
actual renderer/device/source-generation state and CPU near-bank identity. Its
private identity proof is checked again against `Inputs.near`; matching numeric
class flags alone cannot certify another prepared source. Inputs also provide
the real Mvp, destination Ground and separate original-Hatch Ground. The actual
DriveGraph and host CityIds supply the same budget for fresh Traffic and the
restored player body.

Preparation qualifies actual source far/near Sedan geometry, SELF rig/get-in clip
and driver-donor bounds. A pure cabin preflight checks both source donor parities
against the real body transform without inventing a camera or visual registration.
The first preformed-body slice accepts scalar damage and supported lamp masks,
and refuses nonempty blows/ram before lease allocation or auto write: dent
deformation and dent-adjusted roof/seat fitting are not implemented for this bank.
Typed reads and later captures still retain all those real damage fields.

The helper preserves the original real Hatch and retained transform, prepares
fresh Motion/Bridge/Traffic, constructs the genuine restored-player factory body,
reserves its actual return slot and invokes `adopt_restored_four_wheel` with
SOURCE_SELF. It returns one Candidate containing prepared save state, native
owners, presentation/body inputs, retained ControlledMotion and immutable near
source ownership. There is no storage call. Root runs only its exact auto job,
checks the acknowledgement and resource readiness again, then installs the whole
scene with that fresh city save/audio identity.

The optional actual-asset CPU tests are ignored by default because the near bank
is an explicit external `--near-traffic-cache` input. Run them with
`SOP_NEAR_TRAFFIC_CACHE` pointing to the qualified bank and
`cargo test -p sop-native --test native_four_wheel_scene --locked --offline -- --ignored`.
Their cfg(test) CPU readiness constructor does not claim GPU readiness. Actual
Prague assets/ground exercise one owned lease/return, no duplicate loose body,
original Hatch, source raw/auto ordering and resource/ground/dent/identity refusal.

## Connected capture and logical radio

The [native device receipt](rust-native-city-cabins.md#connected-device-receipt-1-december)
now passes manual/menu/fresh saves for the admitted named Sedan, including seated
exit-open and already-on-foot exit-rise/entry captures. Actual `Game.driving`
selects occupied car versus Walker/car:null, even while the host retains a body
for the remaining boarding animation. Original failures stay documented there.

Restored radio input is keyed to the actual body lifetime, with one shared
`Arc<SaveData>` retaining that body's admitted value. `with_preserved_radio`
copies only its finite raw radio field into an occupied, same-key snapshot;
an actual `with_radio_station` write takes priority. This prevents a foot save
from losing a known car field when no audio device exists, without seeding the
original Hatch or serializing the rejected-number selection marker. File tests
cover valid stations, fractional/large rejected numbers, foreign/on-foot refusal
and actual-write precedence. They preserve admitted `field_raw` bytes; the shared
source-compatible numeric normalization policy is unchanged.
