# Native Source-effective Hus lawn

Source `memorialLawn` removes the mapped park around Hus, subtracts its exact polygon (including its stone-step hole) from pavement and planting beds, and adds the lawn to `no_trees` and `ipr_lawn`. Previously Native refused the affected sound surface and retained the overlapping raw pavement geometry.

`scripts/rust-prepare-memorial-lawn.mjs` executes the actual Source `memorialLawn`, `centroid` and `inRing` declarations using the existing polyclip implementation. It records declaration hashes and exact raw tile/landmark-manifest hashes. The embedded 61,220-byte result covers the actual Praha, centrum, lattice and bridge-preview inputs; identical Praha/preview records share one result. Original maps and models are unchanged.

The cold tile worker requires the current map identity, tile, bounds and both input hashes to match before applying an affected result. Unknown or stale affected inputs refuse publication. The same modified metadata and sound polygons enter the existing `withPatches` receipt before World construction. Render pavement, Ground, source-ground capture, land use, trees and footfalls consequently consume the same geometry. The existing receipt binds the actual MapIndex owner, raw-source digest and bounds; no separate ground or raster authority is introduced.

The map source owner charges the embedded bank, and the existing worker recipe pays decode/copy overlap and both retained metadata copies. The actual Praha carrier measured 69,624 additional retained bytes and a 1,118,768-byte preparation peak; its prepared sound owner was 129,672 bytes. No Scene, actor, GPU or global Cache cap changes.

Focused checks: exact Source regeneration (`--check`), strict World production/test declarations, and one actual current runtime-module CPU case against immutable coherent dependencies. That case checks grass at `[-3185.54,3132.43]`, the preserved hard stone hole, unchanged other road groups, and stale tile/manifest/map/budget refusal before mutation. The actual-data World test is `tile_sources::memorial::tests::actual_hus_shared_geometry_footfall_and_stale_refusal`, with `SOP_MEMORIAL_DATA` pointing at `public/data/praha_now`.

The existing ordinary landmark observer adds `--hus-lawn`:

```powershell
node scripts/rust-landmark-smoke.mjs --hus-lawn --binary=PATH
```

It uses the actual northern WalkingWay edges, checks grass/hard surface readiness, finishes in Eye view at the real lawn path point before the Source-solid monument pedestal, requires a genuine grass footfall, and captures TPV/Eye/overhead views plus the existing paused same-owner GPU recovery. Receipt1796426122560-26796 already reached that point and produced grass footsteps12/13; its subsequent attempt onto the blocked pedestal remains a preserved failed route. The separate stone-hole hard-surface query remains intact. Root owns complete device/visual acceptance; no new reference corpus or performance qualification is claimed.

Stage 4 remains incomplete. PMTiles range access, countryside generation/join/elevation and arbitrary-location breadth are separately required; this bounded effective-input correction does not close them. The R55 full-city menu construction failure is preserved and awaits the independently patched R56 route evidence.
