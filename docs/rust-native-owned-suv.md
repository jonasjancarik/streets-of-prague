# Native owned SUV checkpoint

## Connected native check, 1 December

Release executable `42f4bcff1f10c66a16ffc5b87073d2f2997f507a04c0e30d62e8cc106a14aaf2`
passes local receipt `docs/evidence/rust-suv-smoke/1796102032702-10496` with
`scripts/rust-sedan-smoke.mjs --vehicle=suv`. Actual cold Vexa restore, ordinary
timed exit, walking, cancellation/remount of the same body, Physical throttle,
steering and wheels, pause, source save/menu/fresh reload and GPU recovery pass.
The 1,240 fixed steps include 18.6667 unpaused seconds; two processes exit cleanly
and 11 captures cover TPV, actual pedestrian eye and normal overhead.
This muted correctness run qualifies the Vexa scenario, not every named SUV,
audio/performance or a native SUV cockpit. Seated Eye retains the chase policy.

Visual review checked the source body/cabin, wheels, registration and empty-seat
presentation. The beige-looking roof highlight is not a missing panel or a tan
headliner: source `suv_2` has an opaque dark Glass sunroof above the Seat surface.
The actual cache retains its unpainted source colour; source geometry/material
and CPU ray checks identify that upper Glass face under a strong warm Phong
highlight. No geometry, material or camera alteration was made. Full finishes,
interiors, dents and other road-class gates remain open.

The existing owned-car path admits exactly the seven default-body source profiles
whose catalogue variant ID is `suv`. The first is `Schade|Vexa|1.5 T`; the remaining
names are `Schade|Kiro|1.0 T`, `Hanbit|Rovi|1.6 T`, `Sakura|Tano|2.5 Hybrid`,
`Lumen|Lorix|2.0 T`, `Kaze|Hoshi|2.0` and `Lyonel|Veluz|1.2 T`. Admission uses the
source ID and exact catalogue record, never a name-based fuel heuristic. The
Hybrid-named record retains the source `suv` engine family. SUV null/base, diesel,
electric, other styles and unrecognised names remain unavailable. Existing Sedan
and base Van policies are unchanged.

## Source and capture

`node scripts/check-rust-owned-suv-source.mjs` loads the real authored cars/figure
assets, calls the actual TypeScript `Car('suv')` constructor and `setVariant`, then
executes the car expression extracted from the original `main.capture`. Each of
the seven cases uses two constructor RNG draws and leaves `c.ram` undefined. For
paint `#12AbEF` and damage `8.5`, the captured object is:

```json
{"type":"suv","paint":"#12AbEF","variant":"Schade|Vexa|1.5 T","damage":8.5,"broken":0,"blows":[]}
```

The native capture preserves that omission of ram/box/radio. Actual logical radio,
opaque sibling fields, UTF-16 source text, damage and broken lights remain retained
when present. Source hashes for the CPU probe:

- `src/car.ts`: `51814db2120f636339c6bee408e4dc0afc82e4d31021f4c18c007157170f4d5b`
- `src/main.ts`: `37f8ab16354985148334035ba8b951e5a123be1a176f6d68b59816c5acbb9c03`

## Shared ownership and readiness

There is no new owner, controller, transition, physics implementation or render
bank. The central checked factory compares actual profile, axles, toughness and
full door geometry. Cold scene preparation requires the actual SUV far/near body,
cabin and SELF seat resources. BodyContext carries the actual class and retained
physical transform. The original Hatch stays a separate owned body. Quick source
cold seating and ordinary timed E entry/exit/cancellation reuse the existing
linear CityVehicle lease and reserved return slot.

Vacancy remains private restored-player or completed source contact-release proof.
Generic traffic detach, active occupied AI, missing support/resources and foreign
owners remain refusals. Truthful generated blows remain capturable; cold restore
still refuses those unsupported deformation inputs before identity/auto mutation.
No parked-car producer, actor injection, forced driver removal or profile reroll
is supplied. NativeCockpit intentionally does not support SUV: seated Eye uses the
existing chase fallback.

## Qualification boundary

The focused CPU checks cover all seven exact source captures/imports, omitted ram,
raw radio/unknown fields, null/other-engine/name refusal and damage-save retention
with cold deformation refusal. The existing actual near-traffic cache carrier
checks cold SUV body/cabin/SELF, original-Hatch retention, one lease/reservation and
exact source auto data. The shared owner test runs timed exit, entry cancellation,
same-ID remount and a short Physical drive for SUV as well as Sedan and Van.

Root owns Main and the live ordinary-control SUV lifecycle: source-valid cold load,
timed exit/walk/cancel/remount, short drive, save/menu/fresh load and GPU recovery,
with TPV/pedestrian Eye/overhead inspection. This CPU checkpoint alone is not device
qualification, all-class admission or an SUV cockpit implementation.
## CPU result

The actual-source constructor/capture command passes all seven cases. Core factory
checks pass (5), shared cabin/owner checks pass (9), and strict native all-target
Clippy passes. The complete real-cache cold scene carrier passes all 36 checks
including existing Sedan/Van, exact auto, catalogue and transfer cases. Its two
atomic import hard-link checks first refused inside the filesystem sandbox, then
passed under the permitted CPU command; no source or transfer guards were changed.

```powershell
$env:CARGO_BUILD_JOBS='2'
$env:CARGO_TARGET_DIR=Join-Path $PWD 'rust/target'
$env:SOP_NEAR_TRAFFIC_CACHE='<actual source-qualified near-traffic-v1.bin>'
./scripts/rust.ps1 @('test','-p','sop-native','--test','native_four_wheel_scene','--locked','--offline','--','--include-ignored')
```
