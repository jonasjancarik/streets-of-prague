# Shared tile-edge height profile

`edge_height::Sampler` ports `terrain-edges.ts::edgeHeightSampler` for worker
draping. Classification uses the actual Float32 normal coordinate, including
slightly inset doubles that upload onto the perimeter. Anchors stay within the
original double bounds before Float32 conversion. Fractional endpoints, collapsed
uploaded intervals, corner precedence, strict EPS checks and source arithmetic
order are preserved. Interior and outside calls remain uncached and unrounded.

The cache preserves JavaScript numeric-string key identity: positive/negative
zero share a coordinate key; omitted, false, true and each numeric label remain
distinct. Raw source numeric NaN/Infinity values cache normally. Provider errors
remain errors and cannot supply a height. The required raw callback must use
qualified immutable ground data and the same source revision throughout its life.

The oracle imports the original TypeScript function. All 43,848 exact output
queries and 16,128 ordered raw calls match across 36 cases, including origin,
fractional/large coordinates, Float32-collapsed tile spans, repeated queries,
all side forms and certified nonfinite numeric heights. The fixture records the
source hash and occupies 4,281,923 decoded bytes.

An owned fallibly reserved lookup table admits at most 65,536 cached anchors,
four million queries, 64 MiB logical buffers and 100 million charged work.
Probes, rehash scans, initialization and raw callback boundaries are metered.
Growth accounts for both old/new allocations. Native coordinates must be finite
within ±1,000,000 and spacing is 0.125–4,096 m; the source ground caller uses 2 m.
Every corpus cache's requested heap stays within its declared bound and returns
to zero after drop; maximum observed requested peak is 49,152 bytes. Exact replay,
one-unit work/byte refusal, entry/query caps and provider failures pass.

This cache belongs to worker preparation; it can allocate on a new boundary
anchor and is not admitted as a per-frame query service. Provider-owned data,
its internal query work, process/allocator reservations and complete job peaks
remain host accounting. Mesh station conformity, step/cut/raster integration,
complete source ground layers and native activation remain required. Scalar
profile parity alone does not establish seamless rendered native ground or a
performance improvement.

```text
node scripts/rust-reference-edge-height.mjs --check
scripts/rust.ps1 test -p sop-world --test edge_height --locked --offline
```
