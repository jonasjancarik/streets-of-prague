# Ordered road-surface sampling

`sop_world::road_surfaces` preserves the complete source sampler over an ordered,
decoded patch list. It supports polynomial fits, weight-aware height grids,
recursive feathering into later patches, and lower-only corridors. Polynomial
feathers call the original base directly, as the source does; height-grid feathers
sample the remaining patches. Label and base failures propagate at their original
call boundaries. Certified NaN, infinity and signed-zero results retain JavaScript
arithmetic, including `Math.min` behavior.

An installed nonempty wrapper defaults an omitted side argument to boolean false.
An empty list preserves the original base function's omitted argument. Numeric
label 0 skips the strict-false terrace check while following the fitted surface.
These distinctions matter when composing this wrapper with longitudinal profiles,
bridge walkways and kerb heights.

The actual unmodified TypeScript sampler provides 147,240 reference queries across
12 cases, including three installed Praha tile patch lists. Every output f64 bit
and ordered label/base call matches; NaN payloads are compared as NaN. Cases cover
overlapping patch types, full/feathered/zero weights, lower-only recursion, absent
labels, label refusal, missing base data, infinities and negative zero. A separate
20,000-query allocator check observes no allocation or deallocation.

Preparation borrows immutable complete patches and performs no copy or sort. It
rejects invalid shape/edge weights and explicitly bounds patch count to 128, each
grid to 128 by 128, retained input capacity to 32 MiB and native coordinates and
reference height to ±1,000,000. Those are admission failures, not ignored patches.
Queries validate coordinates before providers. The bounded patch count also bounds
recursive depth and total patch visits; source order is retained.

The packed file reader, effective tile/build association, terrace provider and
complete `tileWorker::groundAt` composition remain separate work. This module is
not yet a native ground provider and establishes no rendering or timing result.

```text
node scripts/rust-reference-road-surfaces.mjs
scripts/rust.ps1 test -p sop-world --test road_surfaces --locked --offline
```
