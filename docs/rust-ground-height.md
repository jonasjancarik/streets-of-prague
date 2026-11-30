# Complete source ground-height composition

`ground_height::Prepared` composes the actual `tileWorker::groundAt` stack:
terrain, optional TIN, ramps, road profile, road surfaces, grades, bridge walk and
kerbs. Road-surface labels come from `terraceAt`, as in the worker, rather than
the TIN's label lookup. Every wrapper retains its own omitted/false/numeric-side
behavior and fallback order. Certified NaN numeric samples remain numeric.

The borrowed `Ready` view requires already prepared immutable components. Its
constructor checks a common bit-exact reference, terrain origin and full TIN/kerb
bounds. Native coordinates and reference must be finite within ±1,000,000 and the
box must have positive spans. Construction and queries allocate nothing. The
explicit `certified_source_no_ground` constructor represents only the original
`groundAt(null)` branch; an unloaded tile or failed preparation cannot use it as a
fallback. There is no default ground certificate.

The oracle executes the original TypeScript `groundAt` function and imported
wrappers. All 52,542 queries across 139 cases match f64 bits, with NaNs compared
as NaN. Cases include all 128 optional-wrapper combinations, nonfinite source
height grids, absent terraces/labels/step lines, default reference and actual
source no-ground. Every observed prepared view/query has zero allocations and
deallocations. Mixed references/bounds and invalid query coordinates are rejected.
The fixture records source hashes and occupies 3,473,027 decoded bytes.

Component preparations retain their existing resource checks. This view adds no
owned cache, index or geometry; it does not establish one aggregate budget for a
complete world-building job or triangulation. Owned effective inputs, same-revision
native receipts, stream leases and actual provider installation remain required.
The native MVP ground provider is not switched by this slice. These are
correctness/resource checks, not native performance measurements.

```text
node scripts/rust-reference-ground-height.mjs
scripts/rust.ps1 test -p sop-world --test ground_height --locked --offline
```
