# Combined source ground refinement

`ground_subdivision::prepare_refined` composes the original `finish` and
`cutAtSteps` subdivision predicates with the existing exact subdivision kernel.
The source side callback and afloat flag determine the step-crossing branch;
there is no independent switch that can silently omit it on ordinary ground.

The ordering is step crossing, then road boxes or raster coverage, then adaptive
bending when enabled. Length-only splits still short-circuit all callbacks.
Step labels, raster labels/heights and bender labels/triplets have separate
caches, as in the source. Raster probes run at quarters in ascending order;
bender probes run midpoint, first quarter, last quarter. An absent side remains
omitted in raster height queries and remains `false` in bender queries. Explicit
numeric label zero is distinct. Certified nonfinite heights stay numeric and
cached; provider errors stop the job without publishing partial geometry.

The raster integral image is prepared even on an afloat layer where road
refinement will not run, preserving source construction. Source nonzero coverage
bytes count equally. The lookup includes the original extra linear-filter texel,
uses source north-to-south rows, and caches the first oriented edge decision.
Actual ready raster bytes must come from a qualified producer; this module does
not replace Canvas rasterization with a guessed mask.

One 128 MiB / 100M-work budget covers the integral image, all three cache families,
all edge maps, source box/raster retained charges, validation and subdivision
buffers, including copies and old/new growth overlap. Raster inputs are capped
at 2048 by 2048; the maximum integral image has 4,198,401 u32 entries. Existing
vertex/index caps and twelve-pass source cutoff remain unchanged. Provider-owned
effective query data and internal query work require their own full job admission.

The oracle executes the actual source `subdivide`, `bender`, `refineRoad`,
`cutAtSteps`, `refineRasterRoad` and `coverageBounds`. The arrangement cutter is
an explicit observation boundary, not a replacement implementation. The fixture
has 360 cases, 12,082 complete vertices, 84,555 indices and 36,467 ordered provider
calls. All outputs and calls match exactly, including signed-zero coordinates,
NaN/Infinity, all-zero coverage, sparse/outside masks, water, numeric labels and
adjacent values around the strict 8 cm raster threshold. Its decoded size is
3,284,625 bytes. Scoped maximum requested heap is 20,228 bytes and maximum charged
work is 8,111 for this corpus. Exact byte/work frontier replay, one-unit refusals,
invalid input and first/middle/last provider failures release all staging.

This result still needs exact arrangement cuts, winding, edge conformity, final
draping and layer construction with effective same-revision inputs before native
ground publication. It does not change the native MVP ground or its readiness.

```text
node scripts/rust-reference-ground-refinement.mjs --check
scripts/rust.ps1 test -p sop-world --test ground_refinement --locked --offline
```
