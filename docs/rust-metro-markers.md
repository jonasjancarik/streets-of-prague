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

## Native connection and observer

`native_metro::Prepared::decode` binds the real map catalogue and canonical bank.
Újezd proves there are no entrances within the source30m placement reach, so it
does not decode or allocate the unused print bank. The Main child reads at most
1 MiB from the existing data source, on startup only; parse/decompression stays
on bounded workers. `State::refresh` receives actual Ground/camera; `draw` runs
immediately before both window and capture draws. The proposed Main patch has
no new CLI flag, keyboard action, gameplay clock or save-field mutation.

`decode_request` admits one physical station-pair worker, including a stale job
after a page reset. Its private context/serial/scene receipt cannot install into
a foreign State. Matching completions clear the physical job before checking
current demand. Already decoded pairs survive ordinary camera changes and GPU
loss. A new renderer starts with empty detail slots; `gpu_reset` marks retained
pairs for cold upload before the next packet. Whole menu loads reset placement
and Source merge history while keeping immutable artwork.

The focused CPU support probe builds actual Centrum tile5_10 and qualifies
Malostranská entrance58/station9. Original `[-758.8,1035.1]` moves to
`[-758.8,1034.1]`, angle0, actual height10.57845220921991. Starting foot position
`[-758.3,1024.6]`, ordinary northward approach to `[-758.3,1030.5]`, and the genuine
cold Hatch's constructor/settled envelope have finite, loaded, unblocked support.
This check uses the native source grid and terrain, not a flat replacement.

```powershell
cargo test --manifest-path rust/Cargo.toml -p sop-native --test native_metro --locked --offline -- --include-ignored --nocapture
node scripts/rust-metro-smoke.mjs --self-test
```

After integration, the device owner runs:

```powershell
node scripts/rust-metro-smoke.mjs --binary=ABSOLUTE_QUALIFIED_EXE
```

The observer owns its child, dynamic ports, isolated profile and GameLock. It
creates an actual native on-foot hand:1, changes only its clock to noon after a
clean shutdown, validates it with the original Source upgrader, then resumes
without `--at`. It walks normally to the real marker and captures TPV, actual
pedestrian eye, ordinary100m overhead, pause and retained GPU recreation. Captured
packet/draw counts prove submission, not per-pixel visibility. All images still
need human review; no lane GPU run has occurred.

The initial retained CPU picture/catalogue owner is about9.44 MB including the
embedded encoded bytes. Eight retained detail pairs plus one incoming pair keep
the bounded owner below24 MiB. GPU arrays are25,143,340 bytes plus bounded vertex,
index, pose/material/noFlip buffers (reported separately). Cold mip view/binding
objects exist only at asset arrival; no pipeline/texture creation occurs on an
unchanged frame. Driver allocation overhead, render targets, global lighting,
shadows and the rest of the world remain separate accounting/qualification.

The native lamp material consumes actual current `SourceLightingSnapshot.dark`;
Source's global `LAMP_ON` is assigned later in its frame and can lag by one frame.
This scheduling difference and the shared native lighting/shadow scope remain
explicit. The overview icon/pole stay north-aligned; only the street casing and
printed faces use the source placement angle.

The first real observer receipt `rust-metro-smoke/1796143515125-46680` remains
a failed record (two clean exits). Its old seed `[-758.3,1024.1]` had a clear
center but a blocked south neighbor. Source `people.ts::nearestWalkable` checks
all four one-metre neighbors too, and correctly resumed one metre east. The
replacement cold start above passes that exact actual-World five-cell predicate
and returns unchanged; its genuine Hatch constructor/settled envelope and the
ordinary northward walking corridor also pass the actual support probe. Only the
isolated observer start changes; no gameplay/save placement or marker is patched.

## Connected marker qualification, 1 December

Repeat `docs/evidence/rust-metro-smoke/1796144242315-44260` passes on frozen
`c8ad6b6f` (source `2457763f`). The genuinely Source-resumable cold start above
is retained unchanged after reload; only the isolated save's noon clock is
prepared as documented. Ordinary walking reaches the actual Malostranská
entrance. Pause freezes gameplay and GPU recreation preserves CPU placement,
clock and ready retained pictures. Both owned processes exit0.

All five TPV, actual pedestrian Eye, normal overhead, paused Eye and recreated
Eye captures were reviewed. The green M, Czech station name and genuine placard
are readable; the Eye HUD overlaps part of the highest board while the lower
station name/placard remain visible. Coarse surrounding facades remain an
explicit appearance limit. This qualifies bounded entrance pictures, not metro
boarding, tickets or rides. The first failed seed receipt remains above.

Fixed commands cover6.333 simulated seconds in0.199 command-wall seconds
(about31.8×); paused ticks do not advance simulated time. These correctness
numbers do not measure render performance or audible output.


## Native Source fewReach consumer

The Native marker host now passes its existing cached Effective.street.few_reach
instead of a fixed High1.25. World Placements continues to use the unchanged
strict distance-square test: entry55m times the scalar, retained detail times
1.15; overhead has no detailed station print. The canonical inputs are1 for
Lowest/Low/Medium,1.25High,1.6Ultra and2.4Max. A cached preference change reaches
the next actual-camera refresh without a movement requirement. No new slider,
preset/Street/Auto unlock, station, route, ticket, Inspector rule, save field,
clock or placement/RNG change is introduced.

Native presentation files are native_metro.rs and native_metro_main.rs; the
latter reads the same cached graphics inputs before its existing exclusive
GPU/marker borrow. The accepted scalar and derived entry/keep radii appear in
existing marker status. The only retained representation delta is one
Option<f64> in State, included by its existing size_of<Self> CPU invoice and
existing bounded preparation allowance; no output, print, buffer or Queue bank
grows. The original source catalogue, placement, async context/epoch/serial,
completion ownership and stale-job checks remain unchanged. GPU reset invalidates
uploads while retaining CPU prints/placements and the actual last input; the next
ordinary refresh reads the same persisted Source policy. Source save records are
unaffected and opaque Custom preference members remain handled by the existing
shared GraphicsPrefs owner.

All three genuine datasets retain57stations and331entrances, using Source's
first occurrence of each station name. SHA256s of their actual metro.json files:

- Ujezd:1c8aa9fc6678b02e2d636d6ab88ea087bc3786d2b912fa44fca3534f60f22bb0.
- centrum:1c9314bb79a438cdf8cbbbed0194928b6964c7bdffe669edcee1405dfe550ca5.
- Praha:3fdedfc8c18b640edbaba81bcce25ca4c05ea61e6c1cbd223945dcad6170e29c.

At Source Max the retained detail radius is151.8m. A real nearestWalkable(30)
placement moves an entrance by at most30m. A conservative364m square of original
entrances therefore contains every possible retained detail cohort (182m radius
bounds151.8+30, with0.2m outward slack). Sweeping square boundaries at all actual
source x/y coordinates, counting distinct station identities, finds at mostTWO
stations in every map: the actual Muzeum/Hlavní nádraží neighborhood. The existing
EIGHT independently owned station-print slots suffice for that full actual
obligation, without nearest-N selection or truncation. This is cold input
preflight; it does not run per frame or allocate a gameplay index. The existing
ordinary metro observer records/rechecks that same complete catalogue bound.

The128 visible-instance guard is unchanged: fewReach affects only print detail,
not the source-radius/shown predicate. All331 logical entrances stay in the
catalogue. This is not a claim that every possible broad camera fits128 visible
markers; actual overflow remains an explicit existing refusal. Marker models,
source prints, current/candidate/Queue payment and independent views are unchanged.
Other genuine fewReach consumers remain required follow-ons: trams, boats/ferries,
funicular fittings and helicopters. Their policies do not become complete from
this metro-only adapter, and whole quality gates remain closed.

Focused existing checks extended: World
metro_markers::tests::source_first_entrances_pavement_facing_merge_hysteresis_and_missing_support
now covers all four canonical scalar values, strict entry/retained boundaries,
no-motion row changes and the original missing-support/reset path. Native
--test native_metro source_data_missing_height_worker_ownership_and_page_reset
checks actual policy/status/pose identity across quality changes and GPU reset,
then retains all original stale/foreign completion checks. The existing ignored
actual_centrum_entrance_support_probe caller is updated without changing its
High policy or genuine support inputs.

Ordinary device command remains node scripts/rust-metro-smoke.mjs --binary=FROZEN.exe.
Its real TPV/Eye/overhead/paused/recreated pictures now verify the actual cached
policy, full catalogue and existing instance/print limits. Parser/source/Node
checks in this lane are not a compiled Native, rendered quality-transition,
performance or full-preset qualification; Root owns those combined gates.
