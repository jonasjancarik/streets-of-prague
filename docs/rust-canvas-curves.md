# Bounded source full-circle Canvas rasterization

`sop_world::canvas_lines::render_opaque_curves` composes existing fills/strokes
and source full circles in order, retaining raw opaque red-channel bytes.
`CurveDraw::Existing(Draw)` preserves the established Draw ABI;
`CurveDraw::FullCircle { center: [f64;2], radius: f64, paint }` retains source
doubles until Blink's actual float cast. Each circle is a separate source fill.
The source producer and native furniture wiring remain separate from this
qualified primitive.

The admitted circle path is an empty identity path, clockwise 0..2pi, opaque
Paint, no path/mask effects and the verified ArcPaint branch. The rounded
source float radius must be at least 1. Negative source float radii are Invalid;
zero/tiny/two-half-arc cases are Unsupported. Inputs must be finite and their
doubles fit Limits.coordinate (at most 8192). Arbitrary sweeps, transforms,
ellipse APIs and transparency are not represented. The old rasterize and
render_opaque entry points retain their line APIs and cost contracts.

Pinned Chromium 158.0.8127.89 `skia/config/SkUserConfig.h` explicitly defines
`SK_SUPPORT_LEGACY_CONIC_CHOP`. This selects the legacy branch of pinned Skia
3279352fdf1fbbd01a6dd024a52d3f178a6d5f07 `SkConic::chop`, including its exact
float expression order and double fallback. The newer t0/t1/t2 expression is
not the configured reference. Source hashes, URLs and licenses are recorded in
`rust/third_party/skia/curve-sources.json`.

`conic.rs` preserves source tolerance 0.25, power selection capped at 5 (32
quads), recursively subdivided rational controls, source Y-monotonic repairs,
the maximum-power pair-of-lines branch and final finite-point repair. The
two-argument `SkPointPriv::EqualsWithinTolerance` is `!CanNormalize`, not the
separate three-argument nearly-zero overload. The helper admits only positive
finite weights and finite control inputs. Full-circle admission validates
the narrower source input domain before calling it.

Caller-owned `[Point;65]` storage is 520 bytes. Recursion is bounded by source
level 5. A callback charges all admitted work to the caller's shared budget;
the five-step power loop is charged by its fixed bound. Quad-count and work
failures return explicit errors. This is not a separately available memory or
work allowance.

## Executed CPU evidence

`rust-reference-canvas-conics.mjs` verifies the exact primary file hashes and
Chromium configuration, extracts the actual configured C++ function bodies,
and compiles them with a minimal scalar/type adapter using clang 23.1.6,
C++20, `-O2 -ffp-contract=off -static`. It does not link or instrument a complete
Blink/Skia renderer; SIMD/backend and actual AA coverage still require the
independent Chrome pixel references.

The immutable private fixture has 34,235 unique source conics: every admitted
quarter from the existing actual Chrome circle corpus, adjacent float radii
around all power transitions, large/fractional centers, reversed Y and private
weight/degeneracy stress inputs. Original source `computeQuadPOW2`, configured
`chop`, recursive subdivision and `chopIntoQuadsPOW2` produce the reference
power/count/control bits. Rust matches every output bit in both forward and
reverse evaluation order, with zero measured heap allocations during helper
calls. Quad and work cap failures plus invalid inputs are exercised separately.
This is conversion qualification, not circle pixel parity or a performance gain.

Reproduction (paths must point to the bounded lane source cache/compiler/output):

```text
node scripts/rust-reference-canvas-conics.mjs --source-dir CACHE --compiler CXX --output-dir CACHE
scripts/rust.ps1 test -p sop-world --test canvas_conics_private --locked --offline
```

## Integration and shared budget

The approved renderer contract keeps old `Draw`, 48-byte native Edge layout, existing
line entry signatures, six line-only buffers and exact line-only work unchanged.
A separate `CurveDraw` wrapper and `render_opaque_curves` entry interleave
existing fills/strokes with full opaque circles whose center/radius stay double
until the actual Blink cast boundary. The first circle domain is the verified
ArcPaint full-circle branch (rounded radius at least 1), with separate source
fills retained even when circles overlap.

One optional dense 44-byte QuadState vector parallels physical edge indexes;
the existing sorter changes index links rather than moving edge storage. State
is reused for the maximum one-circle peak, with zero states for line/sentinel
edges. No edge map, per-edge allocation or custom polygon approximation is
introduced. Monomorphized LineOnly/CurveOps walkers preserve the original
line path while adding source quadratic updates, `keepContinuous` and QD/QDD
smooth predicates only to the curve path.

Clipped source conics first become quads, then pass exact source Y/X extrema,
quad root/chop and source clamp branches before analytic quadratic edge setup.
Contained paths take the distinct un-clipped source path. Fixed stack scratch
is bounded by 65 conic points and the source clipper's 54 points/18 verbs.
Preflight uses the actual bounded source conversion/count path before allocating
output, raster kit and optional state storage. It uses actual source counts
rather than a gross per-quad clipping bound that rejects actual tree tiles.

CurveLimits controls are subordinate to the SAME total scratch/work budget
(normally 128 MiB / 100 million), including metadata, owned source stroke
geometry, quads, state sidecar, raster output and temporary overlap. Ordered
mixed draws reuse one prepared raster kit; calling the allocating old renderer
once per draw is outside this contract. CurveLimits exposes cumulative circle,
generated-quad and retained-circle-edge caps plus a peak curve-byte subcap.
These do not grant another scratch or work allowance.

The shared private walkers now accept monomorphized CurveOps hooks at the
actual source update and smooth-predicate points. Their established entry
functions instantiate zero-sized LineOnly hooks, preserving signatures and
work charges. The new explicit mixed entry installs the optional arena only
within its own prepared render operation.
QuadState uses one padded byte to preserve original quad type after count
reaches zero; its stride remains 44 bytes. Source combineVertical must retain
that distinction when a final quadratic segment happens to be vertical.

A baseline was executed from committed pre-hook walker revision
6b4a5092af8f68bc1efb6b8b3fd551183d909f2d. All 598 line cases retain exactly
their original charged work: total 19,280,902 and maximum 892,093. The baseline
records the actual native Draw size (24 bytes with 8-byte pointers), and the
regression asserts it is unchanged on that pointer width. Edge has a separate
compile-time size assertion (48 native bytes / 40 Wasm bytes). Existing six
allocation and source pixel tests remain green. These are allocation/operation
contract checks, not a CPU timing or FPS claim.

## Private analytic quadratic state checkpoint

`quadratic.rs` now separately preserves source fixed setup, winding, coefficient
shift/count, forward differencing, both snap branches, inverse/division behavior,
zero-height skipping and segment updates. Its dense QuadState is exactly
44 bytes on native and Wasm. The 32-byte Segment is temporary stack state;
existing Edge storage is unchanged. This helper requires finite controls with
actual source FDot6 integer coordinates in [0,4096*256] and monotonic quantized
Y. Source conic arithmetic can drift a control a fraction of a quantum beyond
the oval's float boundary; source integer conversion is validated directly.
There is no added float clamp or epsilon. A separate 64-case/192-state compiled
source fixture qualifies those small control excursions at both canvas edges.

The pinned Chromium Skia BUILD.gn points at the pinned SkUserConfig.h; neither
enables legacy-alpha or even-rounding variants. The CPU oracle compiles actual
`SkAnalyticQuadraticEdge`/`updateLine`/quick-inverse/division function bodies with
the recorded minimal fixed/type adapter and the same C++ flags as above.
Five thousand ten input/mode cases produce 14,298 exact 21-field states, comparing
setup and both straight/convex-style update sequences and generic-style
goY/keepContinuous/update sequences. They include zero-height rejection,
winding reversal, 64-step curves, quarter boundaries and four cases that reach
the source quick-inverse zero entry (which returns zero). Every field matches
in forward and reverse case order, with zero measured helper heap allocations.
Work exhaustion and invalid/domain inputs fail explicitly. `smooth` matches
the source quadratic QD/QDD predicate while curve count remains positive.
This is not a walker or trapezoid coverage test.

Reproduce the new private oracle with the same source/compiler/output options:

```text
node scripts/rust-reference-canvas-quadratic-edges.mjs --source-dir CACHE --compiler CXX --output-dir CACHE
scripts/rust.ps1 test -p sop-world --test canvas_quadratic_edges_private --locked --offline
```

## Private quadratic clipping checkpoint

`clip.rs` preserves source quadratic unit-root solving (including the double
discriminant), float lerp/chop, Y then X extrema and source extrema flattening,
Y clipping, left/right vertical edge emission, source clamp/failure branches,
reverse winding and conservative right-cull policy. It uses a fixed source
54-point/18-verb packet (472 native bytes). Failed work/verb budgets return an
error; the next call resets its used ranges. No geometry or pixels are published
by this private helper. Inputs are explicitly finite and bounded, with clipping
inside the future [0,4096] canvas domain.

An independent compiled-source adapter executes the actual pinned SkGeometry
and SkEdgeClipper function bodies. Rust matches all verb/control bits across
11,108 cases, 5,158 verbs and 14,512 points in forward and reverse call order,
with zero helper heap allocations. The cases include source conic-derived
quads, both right-cull choices, nonmonotonic extrema, quarter/float clip edges,
root underflow/degeneracies and winding reversal. Full budget exhaustion,
packet reuse after errors and invalid bounds/coordinates are exercised. These
are command/control comparisons, not a claim about the final coverage bytes.

```text
node scripts/rust-reference-canvas-quad-clipping.mjs --source-dir CACHE --compiler CXX --output-dir CACHE
scripts/rust.ps1 test -p sop-world --test canvas_quad_clipping_private --locked --offline
```

## Mixed renderer qualification

The mixed path connects the bounded arena and shared walkers.
Preflight executes bounded source geometry/counts without heap allocation, then
allocates one prepared metadata sequence, the shared six raster buffers and one
dense state sidecar. Circles are separate source fills. Existing fills, owned
source strokes and circles interleave in order using that same kit.

All 117 admitted ArcPaint cases from the original 149-case reference match every
raw red byte, including nine actual tree cases and ordered fill/stroke/circle
composition. The other 32 negative/zero/tiny-radius inputs return explicit
Invalid/Unsupported within this scoped API. The original reference is unchanged.

An additional 1,522 actual GPU-disabled Chrome 158 cases retain 5,340,160 pixels:
curve/clip and subdivision-power boundaries, 4096-pixel canvas edges, overlapping
fills, all 256 red paint values over five red backgrounds, and actual white paint.
Default and forced ArcPaint-enabled bytes match exactly. Rust matches every
admitted byte; disabled ArcPaint differs in two geometry cases, as recorded.
The first 239 boundary cases' pixels were verified unchanged when paint coverage
was appended. The new full raw-red SHA256 is
`b7fb56b1c45cf3a0b258f762e83b4f5d5bde4b17578cc3a4ffef393ac61a2a4c`.

```text
node scripts/rust-reference-canvas-circles.mjs --boundary-fixture --scalar-exe SCALAR_EXE
node scripts/rust-reference-canvas-quadratic-edges.mjs --quantum-fixture --source-dir CACHE --compiler CXX --output-dir CACHE
scripts/rust.ps1 test -p sop-world --lib canvas_lines::curve --locked --offline
```

Both one and one hundred circles use exactly eight heap allocation requests:
prepared metadata, the six shared raster buffers, and the optional arena. Every
injected allocation failure releases all earlier allocations; no failed output
is returned. Mixed owned open/closed strokes exercise all their additional
allocation failures and cleanup as well. A minimum shared scratch-cap search
bounds measured requested-heap peak bytes; cap-1 fails before any allocation.
The same scratch cap also charges caller wrapper metadata overlap and typed
temporary buffers, including bounded source recursion. Compiler call-frame and
allocator overhead are outside these logical/requested-byte metrics. The old
line entry retains exactly six allocation requests. No timing/FPS claim follows.

The public entry is exercised independently by `tests/canvas_curves.rs`, including
the actual source ordered stroke/circle case, radius cast boundary, shared
budget failures and empty-image equivalence with the old entry. Full furniture
zone production now separately matches complete source raw bytes, including
recorded real surveyed lamps; see [furniture placement](rust-furniture-placement.md).
Effective native input/asset selection and host wiring remain separate. All
admitted cases must continue matching raw Chrome bytes, including
new curve/clip boundaries and composed red fringes. Unsupported small-radius
fallbacks must fail explicitly rather than being relabelled as the oval branch.
The primitive corpus labels synthetic Float32 reserved pairs explicitly; the
complete furniture producer adds actual source asset-decoder/ownership-loop inputs.
