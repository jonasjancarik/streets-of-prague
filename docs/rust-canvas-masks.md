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

The current production structure mask still uses the earlier analytic-area
approximation. Its exact Canvas parity gate remains open. A study using Chrome's
pinned Skia revision, `3279352fdf1fbbd01a6dd024a52d3f178a6d5f07`, matches all ten
original masks, including convex-walker and low-alpha blitter behavior. That
study does not yet qualify the expanded corpus, clipping, the Rust implementation
or native world readiness. No production mask or camera collision provider was
changed by adding this fixture.

Exact masks are one prerequisite for the complete source base grid. Trees,
furniture, fence semantics, ownership/readiness and integrated movement still
need their own qualification before native collision or FollowCamera switches.
