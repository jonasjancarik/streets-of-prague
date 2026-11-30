# Prepared source Physical rim kernel

This core slice ports PhysicalHandling's source near scan, wheel and around-body
parapet contacts, on-top hull support, lowAt and clearance for the nine validated
ordinary profiles. Physical remains the sole selectable handling mode. The new
callback is a preparation boundary, not an admitted native bridge producer.

`Physics::advance_contact_rims_on` takes `RimInput { callback, limits }`. Known
source null is `Rim::Clear`, source `'air'` is `Rim::Air`, and a real wall retains
top/foot/unit outward normal. A missing callback is only valid where the source
callback is actually absent; unavailable world data is `RimError::Unready`.
`rim_query_bound(dimensions, dt)` rejects insufficient work budgets before body or
Physics mutation. The callback's coordinates and wall values are validated.

The source scan uses .5 m steps in its original order and stops on either Air or
Wall. Prepared rims then visit four wheels, the retained around-body points and
the hull at every 240 Hz substep. The source .15 m top margin, wall foot test,
.1/.4 touch coefficients, summed-normal .004 m push and max terrain/top support
are unchanged. Around-body storage is allocated once, capped at 256 points
(ordinary catalogue maximum 184). Per-step work uses fixed storage. Clearance
propagates unknown terrain NaN; lowAt returns Infinity when no nearby point exists.

An unexpected callback error after execution begins is nonretryable. Physics
retains `fatal_rim()` and returns `RimError::Fatal(cause)` without making another
callback on a later attempt. Typed Car velocity helpers surface the same error
and keep the owned instance; they never recreate Physics as recovery. Legacy
infallible wrappers require valid, non-poisoned instances. The host must stop that
actor and explicitly replace its state. This avoids a per-frame heap clone while
preventing a partially advanced frame from being resumed as if it were atomic.

The real world owner must lease every tile/query in the full moving probe
footprint before stepping. A callback-count bound or the existing native 8 m
actor gate alone is insufficient. Live actor level/gz/overboard context, open
exemptions, exact streamed rimAt, water/shore state, Support synchronization and
source overSide recovery are separate required producers. No bank, roof, water
or empty-world fallback is supplied here.

## Source qualification and exact-edge gate

`node scripts/rust-reference-physical-rims.mjs` runs actual PhysicalHandling with
authored model axles and all nine ordinary source classes at 30/60/120 Hz. Its
135 analytic-input traces retain all 3,240 steps, 2,115,575 ordered step queries,
540 constructor queries and 197,549 convenient JSON probes. A separate bounded
binary gzip stores every query kind, source return dictionary index and exact
double coordinates in 18 bytes per record, byte-shuffled losslessly for gzip
(about 21.3 MB compressed, 38.1 MB raw). Both inflations are capped at 64 MiB.
This tape is source-return replay, not a qualification of any native provider.

The replay test validates every query kind/order/count and input position within
1e-7 before returning the recorded source value. Maximum input error is
7.993605777301127e-15. It checks full vehicle pose, axes, travel, skids, braking,
hardest landing presence/location/speed, lowAt and clearance at the same 1e-7
tolerance. No source query or trace is dropped to make replay pass.

The independent analytic-input run matches all observable outputs (measured
maximum error 5.3290705182007514e-14), but raw query equality remains gated:
native performs 2,115,574 queries, with five frame tag differences and one frame
count difference. In Van/top at 30 Hz, frame 9 query 592, native x is exactly 3
while source x is 2.99999999999999911. The strict analytic wall boundary returns
Wall versus Clear; that hull point is too high for terrain and below the top
support margin, so the differing value has no dynamics effect. A subsequent
unused terrain query explains the one-count discrepancy. Ordinal probes after
that query-graph change are not treated as same-position comparisons.

The original strict analytic return assertion remains an explicitly labeled
expected-failure test at query 592. No epsilon, cell widening or changed source
algorithm hides the boundary. Source scalar/quaternion/hypot operation grouping
is retained; it does not establish bitwise equivalence at a discontinuity. Actual
shared exact-point rimAt query tests belong to the streamed provider's admission
gate, which is still open. The original dry Hatch golden remains unchanged.

The [world rim kernel/cache](rust-world-rims.md) now separately compares actual
source calls at the same explicit inputs, preserving first-sample numeric cache
semantics. It still requires a complete real streamed provider and moving lease;
neither helper constitutes native bridge admission by itself.

Clean budget rejection, all three fatal callback causes, no callback/retry after
poison, invalid wall rejection and unknown-terrain clearance are tested. This
does not admit native bridge movement, overboard recovery, new vehicle families,
or complete Stage 5.
