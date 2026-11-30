# Source closed Canvas line strokes

`Draw::ClosedStroke { rings: &[Ring], width: f32, paint }` is the actual
`ringPath`/`closePath` stroke used around buildings in tree placement. Each ring
closes explicitly; all rings form one stroke operation. The existing open Stroke
API still treats repeated endpoints as line segments. The new API has no cap
choice: closed contours join their final and first segments, without end caps.

The port follows pinned SkPath::Iter's implicit final line to the initial point,
SkPathStroker::finishContour close/join, and its two distinct output contours:
outer, then reversed inner. Nonzero winding preserves holes without connecting
the rings through an invented cap. Teeny segments keep the actual Butt behavior.
Exactly coincident whole paths retain Chromium's exact zero-bounds admission.

Pinned SkStroke::strokePath recognizes a single closed rectangle before the
generic stroker. Its strokeRect emits an expanded rectangle and only emits the
opposite-winding inset when width is less than both original dimensions. That
source branch matters for thin rectangles: general overlapping outlines change
coverage. Existing pinned rectangle detection is shared; no epsilon is added.
The existing Skia/Chromium source hashes and BSD notices cover these derivations.

Source generated bounds allow 6*N+14*R points and two output rings per source
ring, including the implicit final segment. Preflight accounts for both rings,
all generated edges, owned/scratch memory and charged work before publishing.
The existing normal-width domain (strictly 1 < width <= 32), coordinate cap and
atomic error behavior remain in force. No allocation grows implicitly.

`scripts/rust-reference-canvas-closed.mjs` calls actual unmodified Geo, ringPath
and fillPolys in GPU-disabled Chrome 158.0.8127.89. All 1,176 images / 5,195,031 raw
red bytes match. References cover both directions, explicit repeated endpoints,
duplicates, move-only/zero/teeny contours, thin rectangles, nesting/holes/overlap,
self crossings, clipping, miter limits, small Mask/large RLE and actual combined
building fill/closed-stroke sequences from four tiles in each installed map.
The complete inflated fixture is bounded to 64 MiB. Defensive checks cover the
extra contours/points/edges/scratch, exact work budget and unavailable hairlines.

This qualifies the shared CPU operation. Full tree land-paint recipes, placement,
world height/bridge room and native admission remain separate integration gates.
