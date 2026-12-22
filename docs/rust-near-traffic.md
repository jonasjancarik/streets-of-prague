# Ordinary near traffic pages

The native close-up models for the mini, MPV, small van and classic use the
existing `public/*-street.glb` artwork. Rebuild just these four from the repository
root with `node scripts/rust-generate-street-forms.mjs --extra`. The output is
`rust/assets/street-extra-v1.bin.gz` and its source and payload hashes in
`rust/assets/street-extra-v1.json`. The Rust loader checks the uncompressed
size and digest in `sop-world/src/models/near_traffic/street.rs` before
replacing the four bodies. The `street_forms` integration test checks the wheel
mounts, door pivots and lamp locations against the geometry.

## Fitted car materials

The native renderer uses the fractional `painted` tags on the ten fitted road
models and four patrol variants. The separate player hatch renderer shares the
same finish and the hatch portion of the lighting map. Clear lamp covers reveal
the projector and reflector cells underneath. Cabin glazing gets darker at grazing angles, with
extra tint on tagged rear windows and fine heater lines on rear-facing panes.
The opaque pass distinguishes polished trim,
rubber seals and optics. Wheel coordinates come from the original mesh relative
to its axle, so the shoulder grooves turn with the tyre. They fade out when the
pixel footprint gets too large to resolve them.

The Blender shell already carries its own cavity shading. Rebuild the contact
shading for the separately fitted cabin and wheels after regenerating a form
packet. From the repository root on Windows run
`./scripts/rust.ps1 run --release -p sop-world --example street_traffic_occlusion`.
This traces short rays against the existing opaque triangles, keeping stationary
calipers separate from the spinning rims. Each record in
`rust/assets/street-occlusion-v1.bin` contains the uncompressed input packet's
SHA-256, a little-endian u32 count and one linear light byte per cabin or wheel
vertex. The loader applies it once to the existing colors. This adds no mesh,
texture or draw call. Overhead traffic and the separate formed sedan and coupe
keep their own rendering paths.

## What makes one parked car differ from the next

Each car gets a kit word when it is first seen, drawn from the same number as its
registration (`sop-render/src/city_cars/kit.rs`), and keeps it for as long as the city
keeps the car. It holds fifteen optional parts, how dirty the car is, and whether a hatch
or an estate is the older body.

- **Parts** are modelled onto the finished bodies by `assets/cars/kit.py`: roof bars, a
  roof box (a ladder on vans), plastic wheel trims, bare steel wheels, old motorway stamps,
  a parking ticket and blue-zone clock, dashboard clutter, a folded sun mat, tow bar, window
  visors, a CZ oval, a flyer under the wiper, a child seat, and two van liveries. The firms
  (SOJKA, Truhlářství U Dubu, Instalatér Kapka) are invented. The parts sit between a
  body's metal and its glass and share its draw; the vertex shader folds away the ones a
  car lacks. A moving car has no mat behind the screen and no flyer.
- **Dirt** (`city_cars/dust.wgsl`) runs from just washed to filthy: road film on the
  sills and the tail, a fan of spray behind each wheel, dulled varnish, and glass that is
  clean only where the wipers sweep. It travels above the area bits of `car_area`. The
  reflection probe finds its calls by their text, so `car_probe/shader.rs` has to know the
  form a `car_coat` call takes; `car_environment`'s tests fail if one is passed over.
- **The older hatch and estate** (`assets/cars/vima_old.py`, `avanta_old.py`) are small
  upright cars of about 2000 with black bumpers. They have the later bodies' wheels, cabin,
  doors and handling, so the game still sees one class. About a quarter wear them.
- **Paint** shares are in `sop-core/src/traffic_catalog.rs`. One entry is one draw, so
  repeats are weights. Changing the list does not change how many random numbers are used.

`assets/cars/far_bodies.mjs` cuts all of these bodies down for the overhead view and for
cars beyond the close range, with the larger parts and the lettering, so a car keeps its
shape when it changes model. Its kit word travels above half its blue (`far_paint`).

Rebuild in this order, then copy the sizes and SHA-256 sums from the `.json` files beside
the packets into `near_traffic/kit.rs`, `near_traffic/street.rs` and `traffic/far.rs`:

```
blender -b --factory-startup --python-exit-code 1 -P assets/cars/vima_old.py
blender -b --factory-startup --python-exit-code 1 -P assets/cars/avanta_old.py
node scripts/rust-generate-street-forms.mjs --old
blender -b --factory-startup --python-exit-code 1 -P assets/cars/kit.py
node assets/cars/far_bodies.mjs
```

`assets/cars/preview_street.py` renders any packed body without the game; its options are
at the top of the file. `old` picks the older bodies, `far` the cut-down body and `kit=1+4`
shows parts.

Each far body comes in two sizes. The smaller one (about 1,400 to 1,700 triangles, with real wheels,
mirrors and lamps) takes over when the car is about 75 pixels long at 1080p. `SMALL` in
`sop-render/src/city_cars.rs` sets that from distance and lens together, so binoculars and
the overhead camera switch at the same size on screen. The packet keeps both, and the older
two bodies, as runs of one index buffer; a size costs a draw only when some car needs it.

## What the car's surfaces are made of

`city_cars/near/materials.wgsl` gives each finish code its own roughness, relief and wear,
at real scale in metres on the unmoved body. It binds no textures.

| Code | Substance | Treatment |
| --- | --- | --- |
| 1 | Lacquer | Mirror with faint orange peel; flakes only in silvers, greys and blues |
| 2 | Brightwork, black gloss | Mirror; the dark mouldings a little softer |
| 3 | Seat cloth | No mirror, 3 mm weave, heathered yarn, fuzzy rim |
| 4 | Plastic or rubber | Leather grain and uneven sun fading; seals are plain, dull rubber |
| −1 | Wheels | Satin alloy under brake dust, worn tread, dull sidewall with dried road water |

Rough surfaces drop the lacquer's mirror (`coat`) for a broad lobe, `street_sheen`. Seals
share code 4 with plastic: they are authored a cooler black, and the blue to red ratio
tells them apart because baked shading scales both alike. Cabins get codes from
`src/cabinGeometry.ts`. Black parts take less of the brown road film, which used to turn
them to mud. All relief fades out before a grain gets smaller than a pixel.

## Building another modern car

The estate (`assets/cars/estate.py`, `estate_form.py`) is the pattern for the next ones.
Panels are cut out of four smooth skins, so shut lines, lamps and arches always meet.

**Shared, take as they are**
- `panelwork.py`: skins, cutting, seams, mouldings, bands.
- In `estate.py`: `ring`, `arch_band`, `leg`, `join`, `line`, `half`, `recess`, `lamp_map`,
  `ribbon`, `body_edge`, and the order of work in `body_side`, `glasshouse` (seals,
  printed glass edge, cowl), `underside`, `roof` and `fittings`.
- In `estate_form.py`: `_lower`, `_upper`, `loop_surface`, `flare`, `coons`, `skins`.
- Wheels: `src/streetWheels.ts`. Give a new class its own rim name.
- Materials follow the part names in `src/sedanFinish.ts`; nothing to do per car.

**Per class**
- Fixed by the game and not to be moved: `AXLES`, `HUB`, `HINGE`, `POST`, `LATCH`, the door
  pivots in `make`, the footprint and the plate heights.
- The form: `PLAN`, `ROWS`, `FOOT`, `HEAD`, `BONNET_CORNER`, `COWL_CORNER`, the crowns in
  `_bonnet` and `_roof`.
- The face: outlines `HEAD`, `TAIL`, `GRILLE`, `MOUTH`, `PLATE_BOX`, the lamp insides, and the
  shut lines `DOOR_*`, `GATE_*`, `BUMPER_*`, `VALANCE`, `CHIN`, with the window outlines
  `round1` to `round3` in `glasshouse`. A van has no `round3` and needs side and rear doors.
- Heights for `kit.py` (roof bars, box) and `FULLER` in `far_bodies.mjs`.

Stay under 47,000 triangles close up. Check a form in `preview_street.py` first.

## Room left in the close-up bank, and a smaller vertex

`near_traffic/kit.rs` holds the close-up bodies to 30 MiB (31,457,280 bytes) in memory. With
the new estate and hatch they take 31,274,556: ten fitted bodies 22.10 million, the sedan's and coupe's
base pages 2.27, the kit 3.73 and the two older shells 3.18. A new body costs 52 bytes a
vertex and 4 an index. At about 45,000 triangles each, the next SUV and van just fit.
If they don't, thin the kit first: that changes assets only.

Follow-up, not started: `NearTrafficVertex` is 13 floats, 52 bytes. Positions and hinges in 16
bits, an octahedral normal, an 8-bit colour and one tag word would fit in 24. For the bank's
418,000 vertices that saves about 11.7 million bytes. It touches:

- the loaders `near_traffic.rs`, `near_traffic/kit.rs`, `near_traffic/street.rs`, `hatch.rs`,
  `formed_sedan.rs` and `formed_coupe.rs` in `sop-world/src/models`;
- every pipeline built on `city_cars::near::vertex_layout`: the near bank with its patrol
  cars, the formed sedan and the formed coupe, each with its sun shadow pass, and the vertex
  inputs of their shaders;
- the contact shading in `street-occlusion-v1.bin`, whose example reads 52-byte rows and
  whose records are keyed by each packet's SHA-256.

Colours are linear, so store them as square roots, as the far bodies do. The older shells are
matched to the newer cars' wheels and cabins by exact position, so round both alike.
16-bit indices would save another 3.6 million; no body has more than 65,536 vertices.

## Original close-up models

The first near-traffic slice uses the source's actual intermediate close pages:
`prepareStreetCar` calls `bodyGeometry(type, undefined, true)` before the denser
formed body finishes loading. All eight ordinary classes retain their real
body, model-specific wheel assemblies/mounts, cabin, closed underside, glazing
and source paint/hinge/lamp/plate markers. It does not reuse the foreground hatch
for another class. The original `PreparedTrafficBodies` remains the far and
overhead geometry. The later formed coachwork and full vehicle materials remain
separate work, not invented detail in this cache.

Generate the optional working cache from the actual current source and assets:

```powershell
node scripts/rust-generate-near-traffic.mjs
# Optional explicit output path is the first argument.
```

The default is `.codex-attachments/cache/near-traffic-v1.bin`, ignored local data.
The generator executes the actual TypeScript builder, Three geometry and GLB
loader on CPU. It launches no browser/GPU and changes no public source asset.
The native game receives only the prepared binary, never a JavaScript runtime.
Generated provenance records Three revision, source/generator hashes, original
cars.glb hash, payload hash, actual classes and complete solid/glazing ranges.
Source-code pins are migration diagnostics; the runtime authenticates the actual
cars.glb input and complete cache checksum. Changed source should regenerate the
cache as part of reconciling the port ledger.

`models::near_traffic::PreparedNearTraffic::decode(cache, cars_glb)` checks the
versioned 64-byte little-endian header, complete SHA-256, metadata/payload sizes,
source stage, actual cars.glb SHA and all eight class/range/mount/cabin budgets
before allocating geometry. A 52-byte vertex contains position, normal, linear
color, hinge and painted marker; indices remain u32. Every primary triangle must
belong to its actual opaque or glazing range. Finite attributes, exact computed
bounds and index ownership are then validated. The immutable CPU owner is
independent of CityActorId gameplay leases and of renderer/device ownership.

The current cache is 8,710,262 bytes, with 8,704,052 bytes of geometry. Expanded
geometry and encoded input each have a 16 MiB cap; metadata is capped at 256 KiB.
Input is borrowed, so CPU preparation can overlap input+output; these are logical
owned-payload bounds, not a process-RSS or JavaScript-generator scratch claim.
The host retains one CPU Arc for GPU recreation, and can release cache input
after decode. Preparation is optional: absent/rejected data retains the far bank.

Focused actual-source checks can be run after generation:

```powershell
./scripts/rust.ps1 test -p sop-world --test near_traffic --locked --offline -- --include-ignored --nocapture
```

The CPU tests cover all eight distinct models, complete groups, wheel/cabin
markers, source identity, malformed sizes/ranges, indices and nonfinite values.
They do not qualify a live near draw. Root integration owns ordinary TPV/eye/
overhead traffic checks, source camera-distance LOD, real wheel motion, fallback
removal without double draws, and actual device recreation. Drivers, formed
replacement, full reflection/weather/dent/local-lamp behavior and performance
remain explicit until their real consumers are integrated.

## Native renderer hookup

Prepare the optional bank after the far traffic bank, foreground formed hatch
(registration atlas owner) and any SourceScene have been installed:

```rust,ignore
let ready = renderer.prepare_near_city_cars(&prepared).await?;
renderer.install_near_city_cars(ready, &prepared)?;
renderer.update_city_cars_with_near(camera, aspect,
    sop_render::near_city_cars::NearView { street, reach: 30. }, &instances)?;
```

`reach` is explicit source graphics input: 12/16/20/30/40/60 for lowest through
max. The host supplies actual street-vs-overhead view policy. Each borrowed input
slice contains `Instance { id, class, model, paint, lamps, position, heading,
forward_speed, angular_velocity }`. Model is the real current rigid traffic
transform, position/heading are current map-space Car x/y/h, forward speed is the
actual velocity projection, angular velocity is Car.w, and paint is retained
linear RGBA with alpha 1. Lamps are the host's actual source night/braking bits.
The renderer never reads the uninitialized NPC Physical origin or invents
suspension travel. Existing far-only update remains available when the cache or
near bank is missing/rejected. The host must use that path for every car until
the complete near bank is ready.
Successful use of the original far-only API also clears the previous near draw
publication, so falling back after an optional resource failure cannot draw both
bodies. Retained visual wheel/plate identity is preserved for a later retry.

All eight immutable GPU bodies use the exact 52-byte geometry stream. One
144-byte source pose per instance drives wheels, paint, lamps and closed ordinary
doors; no per-car GPU resources or bindings exist. The full 1,024-instance bank
uses 8,851,508 buffer bytes; its registration texture is the existing foreground
atlas, charged once. If that foreground owner is removed/replaced while an old
bank still retains the atlas, the renderer's texture accounting charges that
remaining old resource and readiness fails. CPU staging/history is 577,920 bytes,
separate from the retained 8,712,774-byte immutable CPU source. Renderer aggregate
buffer/texture totals include these named line items once. Logical GPU preparation
payload is capped at 32 MiB; format/storage/device limits and source profile's actual
1x/4x samples are checked before readiness. All static resources are prepared
cold; a bounded 30-second submission wait completes them before install.

LOD uses the actual camera's horizontal distance and source KEEP=1.15 hysteresis.
Near actors are removed from the far instance stream in the same checked update;
all overhead actors use far geometry. Both CPU partitions must succeed before
either GPU write or published count changes. The source opaque page draws with
depth writes, and 0.7-alpha source glazing draws after opaque actors without
depth writes. Both current SourceScene profiles reuse the foreground's coherent
Phong/lighting/fog behavior and current camera. The original foreground shader
and occupied car detail remain separate.

Source visual registrations are not a new save/simulation registration claim:
CarPool's real `wheelTravel` hashes rounded x/y on the first near render, consumes
no RNG, and retains the result alongside roll phase for that Car. This renderer
does the same per generation-qualified CityActorId. Temporarily absent poses
retain that visual state; a recycled native CityIds slot replaces its older
generation. History is bounded to the current native registry's 1,024 slots.

`near_city_cars_ready()`, `near_city_car_status()` and
`retained_near_city_car_{buffer,texture,cpu}_bytes()` expose readiness/accounting.
Near status `far` counts far candidates; `city_car_status().visible` remains the
actually culled far count. DrawStats separately reports near draws/instances.
Source window/capture calls must first update both banks for the same actual
camera/aspect; a mismatch rejects the draw before query reservation or writes.
Recreated renderer/source resources need a fresh ready bank from the retained
CPU Arc; target resize alone keeps the scene owner. No cache IO or GPU preparation
runs during ordinary frame updates.

Focused CPU tests validate legacy/base-light/atmosphere shaders and pose layout,
full-capacity allocation-free reordering, source LOD, positive NPC registration
(no suspension shader branch), absent/recycled IDs and failed publication.
Root still owns live Vulkan/4x TPV/eye/overhead checks and device recreation;
neither CPU checks nor pre-formed detail complete the full near-car presentation.

## Actual seated drivers

`models::traffic_drivers::PreparedTrafficDrivers::decode(car_drivers_glb)` retains
the three actual baked source donors from `public/car-drivers.glb`. Their 14,757
vertices preserve F32 positions/normals and normalized RGBA16 source colors in a
32-byte stream; all authored alpha values must be 65535. The 70,521 indices stay
source triangles (expanded to u32). No wardrobe/texture/avatar is substituted.
Source asset input is capped at 1 MiB, JSON at 128 KiB and retained CPU resources
at 2 MiB, with accessor ranges/counts checked before vertex allocation.

After the near body bank has been installed, prepare and install the optional
driver bank from the host-owned immutable CPU Arc:

```rust,ignore
let ready = renderer.prepare_near_city_drivers(&drivers).await?;
renderer.install_near_city_drivers(ready, &drivers)?;
// Every frame/independent capture, after SUCCESSFUL near-body publication:
renderer.update_near_city_drivers(&[
    sop_render::near_city_drivers::DriverInstance {
        id: occupied_traffic_id,
        role: sop_render::near_city_drivers::DriverRole::Civilian,
    },
])?;
```

The role list comes from actual occupied traffic in the same current body-pose
ID cohort. A detached Loose car has no role and no invented driver. Far roles
are accepted but draw no near driver; unrelated/missing/duplicate IDs fail.
Civilian donor selection is the source visual registration modulo two; the
explicit Officer role selects donor 2. Source `SeatedDrivers.putAt` supplies the
fit using each model's actual `[layout[9]-.14, layout[3]+.205, -layout[10],
layout[5]]` and the real donor height, with the original 1.01 maximum scale.
The published current car root supplies the world transform. Dent-seat
displacement remains absent until a genuine deformation producer is connected.

One retained 64-byte instanced transform stream serves all donors, with no
per-driver GPU binding/resource. Source Lambert vertex color is multiplied by
linear 0.78 with FrontSide culling, shared source lighting/cloud/fog, and the same
actual scene 1x/4x samples. Drivers draw before glazing. The foreground seated
player stays on its existing detailed avatar path. No first-use resources exist.
The GPU bank is 754,308 static buffer bytes plus 65,536 pose-capacity bytes =
819,844 bytes, with no new textures. CPU role/transform staging is 155,792 bytes.
These named bytes are included once in renderer aggregate buffer totals.

Near-body publication gains retained full-ID tags and a sequence/pending marker;
its CPU staging is now 586,120 bytes, plus 1,128 bytes of actual cabin coordinates
and small bank handles/headers. Every successful near-body or all-far update
clears previous driver draws until fresh matching roles are published. Scene,
device, model and exact near-bank owners are checked before writes; source draws
also reject mismatched body/driver sequences. A new near bank or GPU device needs
new driver readiness from the retained CPU source, with no render-frame IO.

`near_city_drivers_ready()`, `near_city_driver_status()` and
`retained_near_city_driver_{buffer,cpu}_bytes()` report readiness, donor counts
and ownership. DrawStats separately records driver draws/instances. Focused CPU
checks cover actual asset colors/bounds/indices, all eight seat fits, source role
selection, omitted roles, pending/unknown/duplicate IDs, all shader variants and
32 full-capacity reorderings with zero allocations. These are preparation
checks; root still owns real source-profile 4x/day/night views and device
recreation. Dents, local/geometric shadows, cutaway/reflections and full vehicle
material parity remain separate profile gates.

## Observed native integration, 30 November

The host now reads `--near-traffic-cache PATH` on its loader worker, authenticates
the actual cars.glb, and retains the prepared body and actual driver Arcs across
GPU recreation. It supplies current rigid transforms, Car.w, velocity projection,
broken lamp bits and actual traffic/loose ownership. The lamp threshold uses
the source sky dark value. Driver roles come from the same published occupied
Traffic poses; transferred Loose cars are excluded. Both ordinary rendering and
independent capture publish bodies and matching drivers for the actual camera.

The initial body/wheel/cabin/glazing run is retained at
`docs/evidence/rust-traffic-smoke/1796064492702-32968`, binary SHA-256
`3893b91cad4b5d62f0423d123bfa6a4dd21a90200d3f8ef8595b269796b69d39`.
It passed the ordinary walking/lane wait with actual honking audio, TPV/eye/
overhead and real GPU recovery at 4x samples. The inspected close SUV used one
near body and nine far candidates, with two close opaque/glazing draws; top view
used the far bank. Its empty cabin was the then-open driver integration gap.

Actual occupied drivers now pass the fast silent checks:

- Noon `docs/evidence/rust-traffic-smoke/1796066051477-45860`: a naturally
  passing SUV was inspected with ordinary camera orbit in TPV and at eye height.
  The publication had ten occupied role candidates, one near SUV, nine far
  candidates and one visible donor-1 driver, drawn before glazing.
- Night `docs/evidence/rust-traffic-smoke/1796066144788-33972`: ordinary walking
  into the lane produced a close waiting SUV. The inspected
  `near-encounter-eye.png` shows its seated source driver through the windscreen
  with source headlamp bits. Overhead had zero near bodies/drivers, and actual
  device recreation retained CPU sources, IDs and the coherent publications.

Both driver runs used binary SHA-256
`8fe448038149809f3863ce11a9475d1dbdf2db8bbf8ee7b88354b10ce2960246`.
The host reports body GPU buffers 8,851,508 bytes and driver buffers 819,844 bytes,
with zero additional textures. Actual CPU driver preparation is 754,540 bytes;
renderer accounting additionally includes its retained staging/handles.

The first driver smoke (`1796065905696-46648`) remains failed: its assertion
required ten driver candidates even when the close-body cohort was empty. The
renderer intentionally clears driver publication in that case. The corrected
check verifies that rule and captures the real car while it is near; the source
implementation was not altered to turn the old result into a pass.

Use the traffic smoke with `--near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin`.
`--fast --lane-check` checks the ordinary close encounter silently; `--audio
--honk` keeps live output/timing separate. These receipts do not establish
frame-time gains, all eight live classes, full traffic density, formed coachwork
replacement, local lighting/shadows, dents or the full native release gate.
