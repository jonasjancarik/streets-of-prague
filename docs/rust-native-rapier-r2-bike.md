# Owned Default Bike in the shared R2 Scene

This opt-in slice migrates the genuine owned Default Bike alongside the existing
Original Hatch. It uses the actual City lease and the existing second-body slot;
the Van keeps its existing four-wheel controller. Both controllers update before
the **one** Scene step. Each publishes its own origin-point velocity, full pose,
angular velocity, wheels and gameplay effects. Neither migrated body advances in
the legacy mover or appears in the kinematic peer table. Source lane assistance,
Satnav, the single cycle-contact Step, SELF quick-exit/health, rental/mission
identity, deferred population and logical Source saves retain their existing owners.

`ExternalMotion` retains its four-slot storage and gains a checked `wheel_count`
of two or four. For Bike, slots two and three are zero/false, including suspension
travel. No field is added to Source v1/v2 saves. The same dynamic Bike survives
ordinary dismount, loose ownership, remount and GPU recreation. Whole scene loads
construct new physical state from the real logical save and geographic startup
stock helper; they do not serialize Rapier.

## Source inputs and explicit native tuning

The actual Bike profile supplies mass90kg, dimensions2.3×.8×1.5m, acceleration3.2,
vmax9, brake10, radius2, drag.6, weather1.3 and toughness1.5. Read-only RIDE values
supply lean.7, response2.6 and friction.85. The real street wheels are front+.53m
and rear−.52m, centred at y.334m; canonical tyre vertices independently give
radius.33400005m within source Float32 tolerance. Physics stays life-size;
Source1.35 is applied only by overhead presentation.

Source does not author a rigid Bike COM/inertia or balancing actuator. This
adapter explicitly uses a combined90kg uniform gameplay box, COM y.70m, floor
.08m, and two load-weighted10Hz ray springs with .045m rest/.02m travel.
Hardpoints include actual static sag. The rear wheel receives engine force, the
front steering, and both real brakes. Actual Source wet/snow conditions scale
baseline tyre friction without compounding previous values. The controller does
not clamp body velocity.

The native balance aid reads actual roll/rate, local inertia and current ray or
chassis contacts. It applies3Hz damped torque about the real forward axis, capped
at twice mass×gravity×COM-height. The lean target uses Source RIDE and current
speed/steer/grip. There are no locked rotations, actor pose writes, fake ground,
extra world steps or independent animation clocks. Parked balance targets the
existing Source lean convention. A real supported roll/pitch beyond1.1rad enters
the existing SELF fall/quick-exit/health path. Actual Source `tipped` side then
feeds the same bounded torque target, rather than copying the old visual pose.
Ordinary remount clears Source tipped state and allows at most120 physical steps
of contact-supported righting. Failure returns to the same Source fall path.
These are deliberate native physical tuning decisions, not Source numeric parity.

## Real moving wheel picture

`rust-reference-bike-wheels.mjs` executes the real `figures.vehicle` Tyre producer
and `twoWheelerStreet` rim/spoke loop with a temporary semantic attribute. It does
not edit Source or reconstruct wheels from a bounding box. The two generated
layouts match every original Float32 attribute and index word in `cycles-v1`:
overhead660 vertices/3060 indices and fitted3896/11760. The76-byte compressed
`SOPCYW01` sidecar identifies frame/front/rear triangles. Runtime authenticates
the sidecar and the complete original vertex/index hashes before partitioning.
Each part preserves its original indices, winding and attributes.

The normal16-layout NPC/default GPU bank remains the default. Only the R2 cold
preparation enables six additional real split meshes and two additional packed
instance slots. Native admission requires that exact Source bank and current
renderer's wheel readiness. At most one owned Bike wheel packet is admitted.
The real two wheel rotations, steering and suspension readback transform its
tyres/rims/spokes; Source cranks keep their existing real ride clock. Separate
`cycle_wheel_draws/instances` count actual submitted wheel draws. GPU loss retains
the CPU model and physical owner and recreates only the renderer bank.

The immutable index partition adds59,280B plus charged fixed headers to the
existing source owner; cold tag/hash scratch fits the existing bounded source
preparation allowance. Enabled GPU buffers remain under the existing16MiB cycle
bank. R2's primitive reservation already includes the second cuboid; no shape,
Scene, worker, map, cache or GPU limit increases. Current actual Home pair uses
24,433,488B shapes and312,810B owner records, below63MiB/1MiB. Traffic, Motion and
cycle-view pose/readback storage continues to report actual capacities via
`size_of`, including the optional fixed wheel packet.

## Practical observer and validation

Root owns serialized device acceptance. The existing runner now supports:

```powershell
node scripts/rust-cycle-mount-smoke.mjs --rapier-r2-check `
  --seed-profile=GENUINE_UJEZD_NOON_FOOT_PROFILE --seed-slot=hand:1 `
  --near-traffic-cache=AUTHENTIC_NEAR_CACHE --binary=FROZEN_EXE
```

It derives only the actual Source Bike descriptor/saved heading from the genuine
on-foot seed, preserves all other fields, and launches with both R1/R2 flags and
normal traffic/crowd/cycles. It checks ordinary drive/steer/brake, E dismount,
pedestrian Eye inspection, same-ID remount, pause, F5/Source validator, menu load,
fresh process and genuine Destroyed-callback/GPU retention. Captures check the
actual two submitted wheel draws and Source packet, plus the same Scene clock,
full IDs and absence of duplicate proxies. It does not reroll population or
patch world support. Root reviews normal overhead and street/SELF appearance.
This first observer retains the established small Újezd corridor; it does not
claim full-city, Moto, courier-box or fall-animation visual qualification.

Focused CPU evidence: real Home Original+Bike dynamic pair, one step and live
lease120 times; two-ray drive/steer/brake/park; supported fall/Source tip/force
righting on the same body; atomic wet/snow and invalid-unused-slot refusal;
existing real Home Van pair. The initial balance check failed with the wrong
roll sign and was corrected before the passing result. A100Ns synthetic angular
disturbance was legitimately recovered by balance; the deliberate300Ns fall
fixture exercises loss of balance and recovery. These fixtures are not a live
Prague collision or performance result. Renderer CPU checks validate both split
wheel packets and unchanged default layouts/shaders. Node self-tests verify the
Source seed and strict two/four-slot receipt contract.

Required follow-ons remain Moto and other classes, default Foot/starter-Bike
Source startup geography, broader physical balance/impact tuning and actual
device acceptance. Existing explicit police/tram/upper-wood and unsupported
contact guards remain; this slice does not waive them.
