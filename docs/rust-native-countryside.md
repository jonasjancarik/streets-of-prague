# Native authenticated country corridor

This first playable Stage 4 country slice follows the real footways east from Újezd into the generated streets at Betlémské náměstí. It uses the original Source map domain and an authenticated immutable extent on the same MapIndex. It does not enlarge the city constructor/RNG bounds or introduce a movement, terrain, navigation or clock authority.

`scripts/rust-prepare-countryside.mjs` executes the actual Source Countryside and countrysideJoin code, CountrysideTiles.whole and TileWorld.edgeHeight. It reads the real 296,894,324-byte PMTiles v3 archive by bounded ranges and the real Terrarium PNG. Original city files remain unchanged. The thirteen prepared cells comprise the five partial eastern city cells plus country columns 5–6, rows 1–4. The current payload is 1,833,072 bytes; the 19,152-byte manifest records Source/dependency versions, original archive attribution/version metadata, exact archive ranges, original map/join/height inputs, elevation and every output hash.

The compiled Source descriptor prevents use with a different producer version. Native validates every original input and elevation file, PMTiles identity/length and all 30 dependency ranges (1,691,646 bytes) before exposing the adapter. Every subsequent tile/height read is hash checked before a worker sees it. HTTP range reads require the exact 206 Content-Range and identity encoding; a whole-file 200 response is refused. No 296 MB whole-file read or permanent vector-tile cache is introduced.

Country tiles follow normal TileBytes, Source-ground/capture, cook, cache/ticket, GPU publication, navigation and save paths. Existing partial city metadata receives the exact Source whole() result. Parking, shelter bounds, shell/label neighbors, contact shade and sleeping-body pins use the same authenticated effective tile bounds. Source area, projection, size, origin and original tile list remain unchanged. Saves contain the existing Source geography and area, without country fields. Menu/fresh loads bind the same verified extent before admitting outside geography.

Resource admission remains bounded: a manifest is at most 512 KiB, one range at most 4 MiB, and the actual cold owner/next-read overlap must fit 16 MiB. The retained recipe is charged with MapIndex (including its Arc header). The Native transport owner is prepaid through the same Cache before allocation. The pin grid retains only the original 25 city membership bytes; outside membership uses the same authenticated sparse recipe, without allocating a dense extent. The Scene invoice uses those actual base dimensions. Actor, solver, chunk, shape, GPU and global Cache caps are unchanged.

Preparation, in the canonical checkout with existing dependencies:

```powershell
node scripts/rust-prepare-countryside.mjs --data=public/data/ujezd_now --archive=public/data/countryside/central-bohemia.pmtiles --out=DERIVED --write-descriptor
```

Review the Source descriptor before accepting a new producer version. Publish only the derived output directory; do not overwrite original maps. The initial authenticated output is retained in the feature lane's `.codex-attachments/cache/countryside` for Root review/publication.

Native launch adds `--countryside-cache=DERIVED --countryside-archive=ARCHIVE` to existing streamed Physical/Rapier flags. The existing controls and WalkingWay observer are reused by:

```powershell
node scripts/rust-countryside-smoke.mjs --binary=GAME --cache=DERIVED --archive=ARCHIVE
```

The route starts on actual leaving edge `25657956>431263231>0`, crosses into the genuine generated graph, and ends at `[806.09,294.44]`. It captures normal TPV/Eye/overhead views, paused GPU recovery and Source F5/menu/fresh reload at the actual dry country geography. No placement command, forced connector, alternate route graph or geometry waiver is used.

Focused evidence includes actual Source generation, preserved partial input groups, 504 exact quantized shared height samples and the same generated 5_3 result from an independent Source request order. Strict local World/App/Render/shared Physics/Native production/default/test declarations are checked without Cargo or a Main link. Ignored real-data tests use `SOP_COUNTRY_DATA`, `SOP_COUNTRY_CACHE`, `SOP_COUNTRY_ARCHIVE`: `actual_extent_preserves_city_domain_and_refuses_stale_inputs` and `actual_corridor_archive_ground_capture_and_navigation`. Root owns their linked execution and the ordinary device route; neither device appearance/collision acceptance nor performance is claimed by metadata/Source checks.

The signed-grid follow-on preserves the eight-byte TileId layout and positive serialized IDs, while admitting actual negative Source keys. Original city dimensions/list and the Source save schema stay unchanged. Inclusive tile-work checks reject reversed/overflowing spans and preserve existing limits. Three additional real Source outputs (-1_1, -1_2, -1_3) are prepared with `--tile=-1_1 --tile=-1_2 --tile=-1_3`; every byte of the thirteen positive tile/height outputs is unchanged. The new bank remains an authenticated prepared extent, not a dynamic-generator fallback. The actual signed sleeping-support test checks base-only membership allocation, full owner identity, atomic refusal and retirement. Root owns linked execution and visual/collision acceptance.

Still required: dynamic Native MVT generation, full archive/150 km extent, complete city perimeter joins/water union/places and arbitrary-location mode, plus the ordinary negative-grid device route. The bounded corridor is a usable first slice, not Stage 4 completion. Existing city cold/moving/walk/menu/fresh qualification remains owned by Root.
