# Retained native traffic body rendering

Cold once per Renderer/device, before SourceScene preparation:

```rust
renderer.prepare_city_cars(mvp.traffic_bodies.as_deref().unwrap()).await?;
```

This uploads all8 actual source ordinary bodies from PreparedTrafficBodies once,
including source PART colors/paint mask/underside. No replacement proxy, actor
identity, gameplay movement or random consumption is created by the renderer.
Body vertices remain40B (position/normal/color/painted), instances80B:
model64+LINEAR RGB/alpha1 paint16. Source identity/class/paint selection and real
ground placement belong to NativeTraffic/host. Public input is:

```rust
renderer.update_city_cars(camera, aspect, poses.map(|p| city_cars::Instance {
    class: p.class, model: /* actual host world transform */, paint: p.paint,
}))?;
```

Every candidate validates finite affine nonsingular positive model and linear paint.
Unsupported Police bodies/mirrors are explicit errors in this ordinary8-class kit.
Actual transformed source body bounds are tested against the actual camera's six
clip planes, conservatively retaining uncertain intersections. Work cap16384
candidates; visible cap1024. Rejected input leaves the previous GPU prefix, class
ranges and drawable status unchanged. Successful updates pack a contiguous range
per class and issue ONE buffer write of80B per visible car, zero writes when empty.
No per-frame heap allocation, binding, pipeline or static geometry creation.

Fixed retained GPU instance capacity81,920B plus actual source body vertices/index
buffers (shared8-class static total <=64MiB). Cold staging uses1024 tagged88B slots
on64-bit native plus1024 packed80B slots,172,032B payload plus exact struct/vector
metadata. Getters report actual capacities/handles; the immutable Mvp source Arc
is a separate CPU charge. `retained_city_car_buffer_bytes()` is ALREADY in Renderer
buffer totals. `retained_city_car_cpu_bytes()` reports renderer staging/storage,
not the host source asset. `city_car_status()` returns candidates/visible/culled
and8 class counts; `city_cars_ready()` reports cold preparation.

Legacy --stream draws the retained bodies with the current native Lambert style.
SourceScene builds an optional traffic pipeline using the existing World material
shader plus vs_traffic, unchanged Camera80 and shared lighting/fog group3. All
source-profile1x/4x sample choices are inherited. Source paint and inverse-transpose
normal transforms remain instance inputs; opaque city cars draw before foreground
actors/glazing. At most8 class draws use one shared instance stream, no car binds.
DrawStats has city_car_draws/city_car_instances and includes actual body triangles.
Frame upload bytes/calls include the actual prefix once.

The host must update with the actual camera/aspect before window/capture draws;
the source path rejects a stale culling camera BEFORE query acquisition/uniform
writes. Legacy draws the last successful packed subset. Window/capture extent
changes therefore need a fresh update, as with other camera-owned frame inputs.
begin_streaming/tile arrivals leave traffic resources untouched. New Renderer on
device recreation prepares again from the retained source Arc. No driver avatars,
dents, animated wheels/doors, local lamps, reflections or full close-car fidelity
are claimed. No performance qualification or GPU run is supplied by this slice.

CPU tests cover all shader variants/Naga, capacity/reordering/culling, failure
atomicity,64 full-capacity updates with zero allocations, stream/capability layout,
and Send preparation without executing a device. Root owns native ordinary-view,
moving-route and GPU lifecycle verification.
