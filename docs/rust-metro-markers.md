# Native metro entrance pictures

This slice draws mapped entrance markers only. Metro rides, station selection,
tickets, trip time, underground trains and interaction remain unavailable.

`metro_markers::Catalogue` reads the **same map data root** as its shared
`Arc<MapIndex>`. Coordinates in the three current `metro.json` files differ:
their equal byte counts do not make them interchangeable. Source merges stations
by exact name, retaining the first entrance array and appending line memberships.
The current data has 57 stations and 331 resulting entrances; Újezd has zero
in-map entrances, Centrum 90, Praha 331. No entrance is invented for Újezd.

Placement preserves Source `Metro.place/sync`: nearestWalkable(30), moved >0.3m
facing, same-station strict 6m merging, strict camera rectangle, actual ground
height and default High streetNear(55) with 1.15 retention. A missing tile/grid or
nonfinite height cannot become pavement or zero height. The retained owner holds
only that marker pending; it does not hold gameplay. The 32m readiness footprint
preflights the existing radial search and ±1m clearance samples.

The canonical exporter executes the existing `metroMarker.ts` casing, faces and
Canvas print functions and `metro.ts` overview constructors. It runs only on a
blank, intercepted, GPU-disabled Chrome page; it opens no game or network asset.
The generated AGPL-3.0 geometry/artwork retains its source in this repository.
No operator emblem or new font asset is introduced. Regenerate with:

```powershell
node scripts/rust-generate-metro-markers.mjs
```

The embedded `metro-markers-v1.bin` is 1,199,369 bytes, SHA256
`208e9345416a7d3a510653a73568783817f404f8dba82fdbe6d730db8a394681`.
It carries source/generator hashes, literal material/Canvas state, 532 vertices,
918 indices, four part ranges, six generic base/emission pairs, 57 station pairs
and three overview icons. The semantic print SHA256
`f47b620e467617c0a1cc8ce57296da74dcc8e681975f9fc6c847b808cff5f8ae`
binds actual line order, refs, colours and all station names. Map coordinates are
separately bound by the catalogue's raw hash and MapIndex owner.

The encoded bank stays immutable. Generic prints/icons decode cold; each station
pair decompresses independently on one bounded worker. Eight retained station
pairs and one incoming pair fit the 24 MiB CPU picture cap. The fixed GPU arrays
contain 14 base and 14 emission layers, plus three overview icons, below 26 MiB
with mips. Fine artwork can be pending while the genuine Source generic print is
shown; this native asynchronous preparation difference is reported. More than
eight simultaneous detailed stations or 128 shown entrances refuses the whole
frame explicitly. No truncation or hidden station substitution is allowed.

Focused CPU checks cover real map coordinates/alias ordering, source placement,
merge/facing/hysteresis/missing support, all 57 decoded print hashes, bounded
packets with no refresh allocation, material WGSL validation and asset ownership.
GPU appearance, normal TPV/eye/100m-overhead readability and scene/device recovery
require the integration owner's ordinary scenario. No visual or performance
acceptance is claimed by the CPU export.
