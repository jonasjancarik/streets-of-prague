# Canvas structure-mask qualification

`scripts/rust-reference-canvas-masks.mjs` runs the unmodified `levelMask`
function extracted from `src/ground.ts` in a blank, GPU-disabled Chrome canvas.
It records `rust/tests/fixtures/canvas-masks.json.gz`; it does not start the game.

The Chrome 158.0.8127.89 corpus contains 598 masks and 7,866,982 binary cells:
the ten original level masks, 24 additional structures from Újezd, centrum and
Praha, and 564 synthetic cases. These cover fractional/thin edges, small-mask
and larger bounds, rotated convex and concave paths, holes, nested even-odd
contours, overlapping contours versus successive fills, self-intersections,
retracing, degenerate paths and clipping outside the canvas. The exporter checks
the original ten mask hashes before publishing the fixture. Decoded JSON is
17,173,627 bytes, below its 64 MiB export cap.

Inputs retain world-space bounds and polygons, derived device-space Float32
points, source/method hashes, browser version and actual-map provenance. Expected
cells come from the source Canvas readback, not a Rust or geometric approximation.
Replay with `node scripts/rust-reference-canvas-masks.mjs`; browser/source updates
require reviewing the pinned baseline and original-hash checks.

Production `levels::Mask::new` now uses the bounded pure Rust
[pinned Skia line kernel](rust-canvas-lines.md), replacing the analytic-area
approximation. The world-coordinate adapter preserves the source Double transform
before Float32 Canvas coordinates and checks dimensions, polygons, contours,
vertices/edge expansion and device coordinates before allocating input copies.
Those copies are additional to the kernel's six bounded output/scratch buffers.
The exact, unignored gate checks all 598 masks through this production adapter;
the original level lattices/ramps/grades also require exact original mask cells.
No boundary-distance tolerance or epsilon remains in these tests.

`mask_audit` additionally prepares every declared structure in the installed maps
using the default limits. It checks admission/build success, rather than providing
new Canvas expected values for those unsampled masks:

| Map / build | Structure tiles | Masks | Cells prepared |
| --- | ---: | ---: | ---: |
| Újezd / 2026-11-25T01:06:14Z | 13 | 16 | 3,442,150 |
| Centrum / 2026-11-25T01:05:16Z | 88 | 137 | 32,550,003 |
| Praha / 2026-11-29T08:09:30Z | 2,082 | 2,486 | 620,870,007 |

The largest individual mask contains 251,001 cells. Run from the repository root:

```powershell
./scripts/rust.ps1 run -p sop-world --example mask_audit --locked --offline '--' ../public/data/ujezd_now ../public/data/centrum_now ../public/data/praha_now
```

This audit is a correctness/resource check, not a native performance measurement.
The full world test suite, all-target world Clippy with warnings denied and shared
Wasm compilation also pass on the integrated adapter and public trunk preparer.
The native release bridge check passes 28 source-height checks across tiles 2_2
and 3_2 while walking and Physical driving. Nine overhead/TPV/eye captures preserve
the separate ground below the deck; all three walking views were inspected.
These checks use the existing partial presentation, not a full-city visual gate.

Exact masks are one prerequisite for the complete source base grid. Trees,
furniture, fence semantics, ownership/readiness and integrated movement still
need their own qualification before native collision or FollowCamera switches.
