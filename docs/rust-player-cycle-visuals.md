# Controlled cycle picture inputs

This native adapter reads the actual `NativePlayerVehicle` owner. The Game owns the controlled Bike/Moto, while the reserved original hatch remains its own body/support. A city cycle is never sent through `ModelId::Hatchback`. Mount/selection, genuine City lease transfer, driver controls, source SELF Look, driven animation clock, support, dismount and persistence belong to the owning gameplay/Main modules. No GPU resources or new avatar/controller are created by this adapter.

After the genuine mount has set the source SELF Look and cleared the NPC seed, cold-create `presentation::ControlledAppearance::from_owner(&game,&player_vehicle)`. Retain that small Copy value for the same lease across frames/GPU recreation; it converts actual paint/Look once. A changed ID or Look requires a new cold value. No renderer RNG, NPC rider ordinal or M013 claim is consumed.

On each actual presentation refresh, advance the controlled Core rider clock **once** with driven=true through the native body owner. Then:

```rust
let bodies = presentation::BodyContext::from_owner(
    &game, &player_vehicle, appearance,
    bridge.retained_transform(Key::Foreground).map(|p| (Key::Foreground, p)),
)?.extract(&world, night)?;
poses.update_with_bodies(&mut renderer, &mvp, &bodies)?;
poses.update_detailed_with_bodies(&mut renderer, &mvp, &game, &world,
    presentation::VisualInput {camera, dt, bodies: &bodies})?;
```

The Bridge accessor is an actual retained body receipt, not a manually made matrix. The adapter checks Foreground key, finite pose and actual original hatch owner. A resident hatch uses current `car_transform`; only `Unready` may use its genuine held transform. Wrong/nonfinite/unsupported bodies fail. A mounted SELF root uses the actual controlled cycle pose, avoiding an unloaded hidden Walker mount point. After dismount the same explicit held hatch may remain outside residency while the walking player stays ready. The ordinary ready unmounted path and old public foreground methods retain their original inputs/arithmetic.

`bodies.cycle` is `Option<MountedSelf>`. Its `cycle_instance(street,night)` returns the actual existing city-cycle bank packet with **same CityId**, true Bike/Moto/courier key, original rigid root, cold actual paint and exact Core crank matrices for a fitted Bike. The source scale is applied once: street FIGURE_SIZE1, overhead1.35; the static source factory already contains SCALE1.35. No riding clock or seed is advanced while preparing packets. Burnt/broken cycle material producers remain the existing native gap.

For street view, the existing **SELF** foreground AvatarController consumes actual `Ride.time`/`foot_down`, original rigid target, seat=None and controlled-cycle support provider. Source mounted actions release/skip walking footing and blend bikeStand/motoStand by footDown; no new IK policy is invented. Its prepared model, wardrobe, evaluator and renderer foreground slot remain unchanged. Overhead uses `MountedSelf::simple_instance(&mvp.avatar,false)` from the genuine source FigureKit/VAT and actual SELF Look; the old walking slot stays hidden, so it cannot duplicate the rider. A street simple fallback can use the same helper only when the detailed SELF path is explicitly unavailable.

Root must exclude the controlled lease from NPC/loose body and rider cohorts, then submit once through `CycleView::render_with_player(&mut renderer,&mvp.avatar,cycle_packet,simple_packet)`. This appends to retained staging, rejects duplicate/same-ID detailed NPC packets or exhausted capacity, uploads each shared bank once and restores NPC staging on Result return. The existing city body capacity1024 contains the controlled lease, reserving one slot by actual identity; NPC rider preview7 gains exactly one additional CPU staging slot for SELF. No extra static geometry, textures, bind groups or GPU buffers are allocated. `CycleView::status()` describes its NPC/ejected cohort; renderer bank counters also include the appended SELF picture.

CPU checks cover exact ordinary frame/input compatibility, actual source-spawn owner/paint/Look, parked and hidden Walker unresident support, mounted read-only clocks/claims, duplicate keys and fixed-capacity no-allocation aggregation. Main/device integration, real mounted Bike/Moto TPV/eye/overhead views, controls, dismount and GPU recreation remain the integration owner's acceptance checks. This document does not qualify player mounting by itself.

`node scripts/rust-cycle-mount-smoke.mjs --seed-profile=DIR [--seed-slot=hand:1] [--binary=FILE]` is the integration owner's bounded correctness scenario. Supply the actual recorded noon Újezd on-foot save at local[2.7,-184]. It preserves the original profile and all source fields except the isolated derived `car` subtree (actual non-courier Bike/Moto `cycle-save.json` capture) and explicit saved compass heading180, facing south away from the original hatch. This is a source-compatible test seed, not a recorded source cycle drive. Original/derived/fixture/source/executable hashes remain in fresh evidence.

Both kinds run actual fixed1/60 controls with mute/5Hz preview: admitted source resume, short southbound throttle/steer/brake, coasting cadence, ordinary immediate E exit and same-lease E remount, source SELF seed/Look and shared-bank counts, pause, real F5-equivalent `save` without a slot, two-press Saved Games menu reload, actual device destruction/recreation, then a fresh process loading that exact manual document. Mounted requested Eye intentionally remains ordinary driving chase; true pedestrian Eye after dismount aims at the real loose cycle for inspection. No Place/Spawn/velocity/clock/seed commands or fabricated empty traffic are used. Runtime admission must be complete before the device owner executes it. `--self-test` only checks source-seed/status contracts on CPU; real views and lifecycle acceptance still require the serialized run and image review. Courier/bag/rider ejection and natural-spawn availability are separate scenarios.
