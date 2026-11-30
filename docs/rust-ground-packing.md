# Source ground final draping and arrays

`ground_subdivision::pack_draped` completes the height-present tail of source
`finish` after refinement, arrangement cutting and edge conformity. It consumes
the prior geometry/sides and carries forward its charged work and peak. It does
not certify that earlier stages used effective source inputs.

Each vertex evaluates the actual height, then the layer's actual kerb depth,
then subtracts in f64. Water layers use label 1, ordinary cut layers use their
numeric labels (including zero), and an uncut layer forwards strict false.
All height/depth calls finish before typed-array packing. Positions and optional
alpha convert once to f32; normals remain exactly `[0,1,0]`; indices become u32.
Unused vertices, source index order, empty-present alpha and numeric nonfinite
results remain present. A later native mesh admission must reject unsupported
numeric arrays explicitly rather than dropping vertices or inventing heights.

The existing 128 MiB / 100M-work caps include prior work/peaks, current input
capacities, side data, complete output arrays, allocation growth overlap and
packing work. Provider storage and internal query costs remain a caller
admission. Input/index/side mismatches refuse before queries. A provider failure
discards the unpublished job; no partial arrays escape.

The oracle executes actual `ground.ts::finish`, observing its boundary just after
conformity. Refinement/cut/conform functions are explicit observation stubs, not
purported implementations of those stages. All 64 cases, 256 vertices, 576
indices and 512 ordered height/depth calls match exactly, including Float32
rounding, subtraction cancellation, signed zero, NaN, infinities and overflow.
The fixture decodes to 55,583 bytes. The small source corpus peaks at 716
requested heap bytes; a larger allocation test separately checks the exact
byte/work frontier and cleanup, including previous-stage charges. Empty-present
arrays and first/late provider failures also pass.

Full winding/cut/layer composition, actual same-revision producer inputs and
native installation remain open. This CPU array handoff is not GPU readiness.

```text
node scripts/rust-reference-ground-packing.mjs --check
scripts/rust.ps1 test -p sop-world --test ground_packing --locked --offline
```
