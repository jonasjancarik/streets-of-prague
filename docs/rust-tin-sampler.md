# Exact source TIN height queries

`tin::SourceSampler` prepares the complete source `tinSampler` lookup over an
immutable `Arc<Tin>`. Its flat triangle/step lists preserve source cell enumeration
and triangle order. It retains the actual constrained mesh and Float32 point-side
heights; it does not change the existing legacy mesh/render lookup or activate a
new native provider.

Queries preserve source barycentric grouping, first-inside decisions, nearest-side
weights, strict 0.3 m step and 0.5 m triangle distances, V8 hypot and fallback order.
Same-side kerbs are excluded from the two-sided step shortcut. The installed
source callback defaults omission to false before fallback, preserving numeric
zero and water/true separately. Certified nonfinite numeric results remain
numeric; missing fallback data propagates as an error. Invalid native coordinates
fail before the fallback.

The actual TypeScript builder and sampler supply 83,256 queries across seven
cases, including three recorded map meshes, wall/kerb sides and adjacent boundary
points. Triangle order and labels match the source builder; every sample f64 bit,
label and ordered fallback call matches, with NaNs compared as NaN. Prepared height
and label queries allocate/deallocate nothing. No epsilon or threshold was changed.

One 128 MiB / 100 million work admission includes the retained legacy mesh owner,
conservative existing map-node storage, new flat indices and temporary cursors.
Explicit upper caps are two million vertices/steps, four million triangles,
1,048,576 grid cells and eight million combined index references. Counts, shape,
indices, source Float32 height representation and box coordinates are checked
before publication. Index buffers use fallible reserves. Exact-work replay and
late work/byte/reference/cell refusal release all fresh indices and retain the
original owner. This is bounded sampler preparation over an already built mesh;
it does not establish the peak/work admission of the separate triangulation job
or qualify every installed map tile.

Source origin/query/reference coordinates are finite within ±1,000,000 and tile
spans are at most 4,096 m. Full same-revision terrain/TIN/ramp/road/bridge/kerb
composition, effective worker inputs and stream leases remain native admission
gates. These are correctness/resource checks, not timing measurements.

```text
node scripts/rust-reference-tin-sampler.mjs
scripts/rust.ps1 test -p sop-world --test tin_sampler --locked --offline
```
