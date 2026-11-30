# Full-circle Canvas source checkpoint

This is an isolated scalar and dispatch audit, not a native circle rasterizer.
`canvas_circle_audit.rs` is compiled only by its integration test and is not
registered in `sop-world::lib`. The existing Draw API, line/stroke rasterizer and
six line-only buffers are unchanged. The separately qualified full-circle API,
exact curve AA and resource proofs are described in
[rust-canvas-curves.md](rust-canvas-curves.md). The separately qualified complete
furniture zone producer now covers actual surveyed-lamp inputs; see
[furniture placement](rust-furniture-placement.md). Native admission remains open.

The scoped source command is an empty identity path with opaque fill, no path
or mask effects, `beginPath(); arc(x,y,radius,0,Math.PI*2); fill()`. It covers the
actual `src/map/furniture.ts` tree and surveyed-lamp clearance helper. Source
tree radii are `max(hypot(matrix column0),hypot(column2))+.8` metres, then doubled
by the grid resolution; reserved lamps use 2 metres, hence 4 device pixels.
These circles clear red zone values 40/80/120 to black. Raw intermediate red
bytes matter to exact zone equality; occupancy thresholds cannot replace them.

## Executed reference and bounds

The checked-in fixture records GPU-disabled blank Chrome **158.0.8127.89**, Node
24.22.3, exact launch arguments and source hashes. No game or GPU context was
started. Its 149 cases retain **2,824,940 raw red pixels**, including fractional,
clipped, tangent, overlapping and ordered fill/stroke examples, cast/feature
boundaries, nine actual source tree-instance cases, and synthetic Float32
reserved-lamp inputs. The upstream tree fixture has no worker-produced reserved
lamps; that real producer is not qualified here. All sampled output is opaque
red-channel data. The concatenated red SHA256 is
`1df84463910311cfaec8012b720a48f027bd4ddfafa5755d21b29f7e70120050`.

Default and forced `CanvasUsesArcPaintOp` enabled pixels match byte for byte in
all 149 cases. Forced disabled differs in three cases: a radius 4 fractional
center (1 byte, max 2), a tangent radius 16 pair (6 bytes, max 3), and actual
praha 80_59 tree circles (1 byte, max 4). This distinguishes the executed default
route from the old fallback, rather than relying only on the feature's stable
source declaration. Disabled outputs retain hashes/difference counts, while
default outputs retain their full raw pixels. The nine recorded source cases
contain 8,366 trees, with device radii from 3.146923610940699 to
14.906461178221004; this is not an all-map radius limit. These are future AA references;
the Rust test does not claim pixel parity with a circle renderer.

Separately, a C++20 source-derived scalar adapter compiled by clang 23.1.6 with
`-O2 -ffp-contract=off -static` records **17,036 traces**. It is not linked Blink
instrumentation. Rust matches every cast, rectangle edge, angle, control and
weight bit. In 330 admitted traces, deriving the center from the rounded oval
differs from reusing the original float center. Input double bits preserve
signed zero. The audit admits only
finite `abs(x/y/radius)<=8192`, explicitly rejecting other inputs rather than
claiming Chromium's complete saturated-cast/NaN/overflow behavior. The fixture
inflation bound is 32 MiB (actual 18,806,102 bytes); its size is about 1.53 MiB
compressed. No allocation/performance claim
for a future curve rasterizer follows from this scalar checkpoint.

## Pinned dispatch and arithmetic

Primary files, immutable revisions, hashes and license paths are recorded in
`rust/third_party/skia/circle-sources.json`. The Chromium tag is 158.0.8127.89 and
its Skia revision is 3279352fdf1fbbd01a6dd024a52d3f178a6d5f07.

1. `CanvasPath::arc` receives JS doubles, casts operands to floats, then checks
   finiteness and negative radius. A negative subnormal double can become -0
   and enter the zero-radius lineTo branch rather than throw. Full 0..2pi becomes
   float 2pi and exactly 360 degrees through float `RadToDeg` multiplication.
2. With the stable ArcPaint feature enabled, empty paths and radius>=1 store an
   ArcBuilder (`closed=false` here). The recorder forms float LTRB from rounded
   x/y/radius, then emits DrawArcOp. Actual furniture radii select this route.
3. Open DrawArcOp calls `SkCanvas::drawArc`. The CPU bitmap device inherits
   `SkDevice::drawArc`, which calls `SkPathPriv::CreateDrawArcPath`. A full 360
   opaque fill takes `addOval`, including for this open-arc representation.
   This CPU route does not use an ellipse distance-field or polygon fill.
4. Default clockwise oval start index 1 emits Move(right,cy), then four rational
   conics through (right,bottom)/(cx,bottom), (left,bottom)/(left,cy),
   (left,top)/(cx,top), (right,top)/(right,cy), then Close. Each weight is the
   authored `0.707106781f` (bits 0x3f3504f3). SkRect centers use a double midpoint
   of the already rounded float edges; replacing them with original x/y or a
   float midpoint changes inputs.
5. Radius < 1 or explicitly disabled ArcPaint instead enters Blink AddEllipse's
   two 180-degree arcTo calls. This checkpoint records that branch but does not
   fabricate its controls or admit it as an oval. Negative/zero radii are
   classified separately. Arbitrary sweeps, transforms and ellipse APIs are
   outside this scope.

## Next API and AA prerequisite

Before production edits, the proposed command preserves full source doubles
for center/radius until the Blink cast boundary and existing opaque Paint.
The first admission should require the qualified ArcPaint full-circle branch;
source furniture fits that domain. A public command must validate each input,
retain ordered **separate fills** for overlapping circles, and account for any
command/curve sidecar bytes without charging or reallocating the six line-only
buffers when no curves are present. No public command is added by this audit.

Literal pinned Skia curve processing is the prerequisite: `SkAutoConicToQuads`
at source tolerance 0.25, source power-of-two/chop arithmetic, Y-extremum splits,
`SkAnalyticQuadraticEdge` fixed/forward-difference state and curve advancement
in analytic walkers/clipping. A custom circle polygon, analytic distance test,
coverage threshold or epsilon would change the source behavior. Curve/control/
edge/work budgets need explicit preflight and failure cleanup before that
implementation is admitted. The existing raw reference pixels must pass exactly
afterward, including composed red fringes and real tree cases.

## Reproduce the CPU checkpoint

Compile `scripts/reference-canvas-circle-scalars.cpp` with a C++20 compiler using
the flags above into an ignored lane cache. Record its `--version` first line in
`CIRCLE_SCALAR_COMPILER`, then run:

```text
node scripts/rust-reference-canvas-circles.mjs --scalar-exe ABSOLUTE_SCALAR_EXE
scripts/rust.ps1 test -p sop-world --test canvas_circles_audit --locked --offline
```

The exporter pins Chrome 158, extracts the unchanged actual Geo/circle/tree and
reserved-loop bodies, blocks external page requests, and refuses fixtures over
32 MiB inflated. The source-derived scalar outputs and executed browser pixels
are deliberately identified separately in the fixture.
