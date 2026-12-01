# Independent extra Crowd presentation

`native_people_view` prepares actual Source simple FigureKit/Look/VAT pictures for
up to seven nonambient Crowd leases. It does not enable cycle gameplay, prepare
cycle or courier meshes, claim rider seeds, create an M013 controller, or advance
an animation clock. Group1/person0 remains with the existing walking CivilianView.
Other people preserve their actual Look, current named-action/crossfade sample,
held root, source transform and full City ID/generation. The street size is1;
normal overhead size is1.35, using the existing simple-person shader/part mapping.
This is the actual simple fallback, not detailed clothing/face/footing admission.

## Cold and live host contract

```rust,ignore
let source = native_people_view::Assets::prepare(&mvp.avatar, figures_bytes)?;
let mut view = native_people_view::PeopleView::new(source.clone(), &mvp.avatar)?;
// After the actual SourceScene and original figure/VAT resources are ready:
let gpu = renderer.prepare_simple_people(&mvp.avatar, &source.figures).await?;
renderer.install_simple_people(gpu, &mvp.avatar)?;
view.update(&mvp.avatar, actual_crowd_poses, native_people_view::Input { street },
            renderer.simple_people_ready())?;
view.render(renderer, &mvp.avatar)?;
```

`mvp.avatar` above denotes the actual already prepared figure Model; host wiring
uses its existing model owner, not a decoded replacement with equal geometry.
`PersonPose` carries the same fields as the old cycle DTO, which remains available
through `native_cycle_view::PersonPose`. NativeCrowd supplies its actual snapshots;
no contacts object, camera clock, dt or RNG is required. Source owner mismatch,
duplicate lease/ambient alias, invalid Look/action/rigid transform, and more than
seven extra people reject before replacing published instances/cache/status.
All inputs and Looks are checked even while the independent simple GPU bank is
unready. In that case published visible count is0, with actual requested people
reported separately. Root owns ready/error handling and actual body admission.
`Assets::supports(&Model, SourceLook)` checks the actual FigureKit owner and live
Look conversion without RNG/allocation, for pre-spawn admission. It takes no
fabricated pose or support. The host combines that proof with actual independent
`renderer.simple_people_ready()`; no cycle/bag readiness is involved.

Main must select exactly one writer of the simple-person instance stream:
PeopleView when cycles are disabled; the existing CycleView aggregate when cycles
are enabled. Two calls would overwrite rather than combine streams. The existing
CivilianView detailed packet remains in its one aggregate city-avatar update.
Main refreshes NativeCrowd poses even without cycle contacts. Actual gameplay owns
passenger/ejection membership; presentation accepts no invented person or Look.

## Resources and lifecycle

Assets retains only the actual PreparedFigureParts sidecar and its model owner.
`Assets::retained_bytes()` charges it once, separately from the shared Model/VAT.
PeopleView owns two seven-instance publication buffers, seven copied input poses
and a fixed seven-entry Look cache; `retained_bytes()` includes all of them.
First, reordered, changed-look and replaced-lease successful updates do not allocate.
The existing renderer retains geometry, part data and bindings and validates its
model/renderer/SourceScene generation before upload. This slice changes no GPU
resources, shader or pipeline. Root reinstalls the simple bank from the same cold
source after GPU recreation and updates current actual poses again. `reset()`
clears the cohort/cache without resizing and is called on whole-scene replacement.

Focused CPU checks use the real figures.glb and prepared action atlas, exercise
actual action/Look/root packets and owner/limit failures, and retain the existing
cycle first-rider/ejection checks. No device/game/performance run is part of this
checkpoint. Root owns TPV/pedestrian Eye/normal overhead and gameplay acceptance.
