# Source ambience spatial producers

`sop_world::ambience_spatial` provides the missing static density and major-road
queries used by source ambience. There is no live actor, native event assembly,
cache policy, weather/season owner, sound attachment or main admission in this
slice. Physical remains the only gameplay handling mode.

The native worker route is:

```rust,ignore
let raster = audio::load_density_raster(source, FootfallMeta::decode).await?;
let (meta, png_size, red) = raster.into_parts();
let density = FootfallMap::from_red(meta, png_size, &red)?;
// actor x/y, with actual country state supplied only when needed
let busy = density.busy_150(x, y, |_, _| Beyond::Missing)?;
// Existing complete, ordered navigation candidates within 150 m
let road = road_noise(navigation.near(&nearby_150)?.drive(), x, y)?;
```

Central actor footprints inside the full density extent never invoke the beyond
callback; returning Missing for outside samples qualifies that limited area without
inventing countryside data. Root owns the 150 m NearbyTiles refresh/coverage and
accepted navigation receipts. The existing `Navigation::near` checks all receipts
before exposing each tile's source-order drive entries, retaining duplicates.
Do not substitute a global graph scan or an incomplete graph's empty list.

`FootfallMap` stores exactly the source Float32 shares `(red/255)^2`. Bilinear
sampling occurs between cell centres, with source clamped index behavior. The
extent is x0+w*cell and y1-h*cell, not the descriptive metadata's opposite box
corners. The source drawImage at (0,0) does not rescale: excess PNG pixels are
cropped to metadata dimensions and uncovered canvas pixels remain black. These
details have actual-source fixtures, including deliberately unequal image/meta
sizes and descriptive bounds that differ from raster extents.

The map prepares source dx-outer/dy-inner circle offsets for radius 150 and step
max(cell,150/12). Queries allocate/free nothing. At most 625 candidate offsets are
prepared; the current 25 m Praha grid uses 113 samples. The raw average is divided
by .2 and source-clamped for ambience busy. `Beyond::BuiltUp(share)` means the
actual main.ts builtUp ratio, multiplied by .01 inside the query.
CheckedSourceAbsent yields the actual source map lookup's zero only after the
caller has checked that absence; Missing aborts without a partial value. The
standalone at_clamped/around_clamped_150 APIs mean the source's explicit null
beyond callback, not main.ts's installed country hook.

`FootfallMap::source_failed_load()` is only the source's completed loadFootfall
catch policy, whose at/around value is .036 (ambience busy .18). It is an explicit
caller decision after a genuine source-eligible failed attempt, never pending
data. Native unsupported profile or resource-limit errors do not automatically
become a source failure/fallback. No Default implementation creates a quiet map.

`audio::load_density_raster` validates metadata with the injected shared parser
before PNG I/O, matching source ordering. It reads footfall.json/footfall.png from
the configured area AssetSource and returns typed metadata plus intrinsic red
dimensions/data. Current qualification is opaque gray8 PNG without colour profiles,
transparency, alternate precision or animation. Unsupported layouts have explicit
phase-tagged errors. There is no PNG dependency added to sop-world and no relaxed
generic decoder/manifest change.

Bounds are metadata 16 KiB, encoded PNG 8 MiB, 4,194,304 intrinsic/metadata cells,
and PNG decoder internal budget 16 MiB. Share storage is at most 16 MiB plus a fixed
10,000-byte offset allocation and small metadata. Current 1382x1048 Praha uses
5,793,344 share bytes plus 10,000 offset bytes. During preparation the intrinsic
red bytes and output shares overlap; source-owned encoded reads and decoder state
have separate costs/bounds. Encoded limits apply after the source-owned read.

`road_noise` preserves source weights, projection, distance and max/fade arithmetic.
It intentionally reads `DriveEdge.raw().pts` and `.hw`: `path()` is the lane-offset
driving path and produces a different sound distance. Source road weights are
motorway/trunk/primary 1, their links .8, secondary .6, secondary_link .5, others 0.
The fade is full within 40 m and gone at150 m. Edge and segment work share a 65536
unit limit; exhaustion rejects without a partial noise value. Iterator order and
duplicate entries are retained, including source weight-based early skips.

`RefreshCadence` ports only busyT: initial timer 0, subtract actual unscaled render
dt, strict <0, reset to .5, no catch-up loop. Invalid dt leaves it unchanged. Source
initial busy .5/road 0 are recorded constants/fixtures, not ready spatial samples.
The root owner retains its actual cached values and handles failures/readiness;
ordinary actor/scene epochs must not invent a source cache reset. Other inputs
already have real owners: Progress clock t%86400/3600, weather rain/snow, actual
Season curves, qualified Events shelter, and aloft 0 for the admitted non-helicopter
actor. Rain/snow max, not pavement wetness, drives ambience's wet input.

`scripts/rust-reference-ambience-spatial-audio.mjs` executes actual Footfall/
loadFootfall through ImageBitmap/OffscreenCanvas, roadNoise with actual DriveGraph
and TileWorld.around candidates, and the source main refresh block. Captures include
four density datasets, eight real Praha places/patches, fifteen road cases, and
nine cadence steps. They cover crop/pad, cell centres, strict outside boundaries,
source terminal failure, checked absence versus missing callbacks, lane-offset
traps, duplicate edges, zero-length segments and strict 40/150 m boundaries.
The source oracle is blank, GPU-disabled, requests blocked and CPU-only; no game,
playback, GPU scene or competing capture is launched. PNG/source hashes and sparse
actual raster shares are committed with fixtures.

Three world tests and two native loader tests pass. Native whole-image shares and
queries match the source canvas; density and raw-road queries allocate/free nothing.
Malformed/oversized metadata/raster, source I/O order, unsupported PNG profiles,
missing beyond and work exhaustion have explicit tests. Sop-world and sop-native
all-target Clippy with warnings denied, rustfmt and whitespace checks pass. No
device/performance/live-native-admission claim follows from these CPU results.
