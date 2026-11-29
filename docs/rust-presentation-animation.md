# Retained foreground animation evaluation

This component slice begins at integration commit `6ad4c105`. It does not complete
avatar presentation or qualify native/browser performance.

Create one `Model::evaluator()` for each foreground actor after its model is decoded.
Retain that `PoseEvaluator`, then call:

```rust
let palette = model.evaluate(&mut evaluator, idle_time, walk_phase, blend)?;
// Copy the borrowed fixed BonePalette into the actor's existing pose upload.
```

The evaluator owns idle/walk local transforms, global matrices and a fixed 64-joint
palette. A private shared identity token rejects evaluation against a different
model, including a separately decoded copy with identical node counts. Parent-first
hierarchy order is computed at decode time. Sampling resets retained local transforms
from rest and recomputes globals in that order, so reordering times and changing blend
weights cannot retain previous-frame state. Static unskinned models keep an identity
palette and need no transform arrays. `retained_bytes()` reports evaluator storage;
the model owns the shared token and prepared hierarchy.

The valid evaluation path performs no allocation. The compatibility `Model::bones`
helper still creates a temporary evaluator for one-off callers; live hosts must retain
an evaluator to use the new path. Native wiring belongs to the integration owner.

Key sampling now holds a STEP channel's final key after that channel ends, even if
another channel makes the overall clip longer. It also wraps at the actual positive
clip duration (including clips shorter than 1 ms), holds zero-duration poses, and
keeps clock/phase arithmetic double precision until interpolation. Nonfinite inputs,
invalid blend weights, overflow and mismatched evaluators return explicit errors.

## Component evidence

`node scripts/rust-reference-poses.mjs` uses the actual installed Three `GLTFLoader`
and `AnimationMixer` on CPU. No browser or GPU is opened. The fixture records hashes
for source modules/assets and covers 224 palettes across the shipped figures/car
models plus synthetic key/hierarchy cases: partial-channel endpoints, STEP/LINEAR,
antipodal rotations, rest contributions, reversed parent/node order, delayed first
keys, negative/large times, blend weights and sub-millisecond clips.

Rust compares all 64 palette matrices at 2e-5 absolute component tolerance in forward,
reverse and repeated orders. An allocation-count regression includes the first sample
and 2,048 reordered samples for each shipped model: zero allocations and unchanged
reserved storage. These are deterministic correctness/work counts, not frame timing
or an FPS gain. CPU fixture checks can overlap feature builds; GPU checks and any
performance capture must be coordinated and serialized on the device.

The source `figures.ts` crowds use baked posed-vertex textures and per-vertex blend
semantics. This fixture checks the Three skeletal/mixer path and does not claim that
palette blending reproduces every baked crowd vertex. Named actions beyond idle/walk,
player state-machine integration, IK, Rocketbox avatars/clothing, batched city actors,
animated visibility/shadows and matched TPV/overhead visual acceptance remain open.
