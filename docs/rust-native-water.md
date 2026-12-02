# Native mapped water: paired river, pools and weirs

This bounded presentation slice adds actual Source open water, complete quiet
pools, shoreline alpha skirts and quay rims. It does not change water queries,
swimming, terrain, support, colliders or the R1 source receipt. The corrected
optional bank pairs actual Source Base depth/colour with every water tile,
including weirs; scene/model/lamp reflections and
whole-city appearance remain unfinished. Device and visible acceptance are
separate from the CPU checks below.

## Source inputs and picture

`mapped_water::weir::prepare` consumes the actual immutable tile World, ChunkArc and digest.
It follows `ground.ts`: `splitQuietWater` (complete inset 0.04 m and area at most
3000 m²), actual polygon triangulation, the actual worker fine8 lattice / fine2 TIN recipe, flat8
and 2 m boundary conformity, afloat Label(1) height and genuine kerb-depth
sampling. The earlier raw API remains available for diagnostic compatibility;
the runtime uses the qualified worker-recipe paired producer. Shore skirts
are the actual six-metre alpha geometry; outlines omit tile-border segments
within 0.05 m. Quay rims retain the Source 0.9 m strip and real post-finish laying.
The 16-byte vertex carries position and shore alpha or the actual laying angle.
No constant water height, invented lift or terrain-footprint cut is used.

The retained shader ports `webgpu/water.ts` and `pWater`: quiet/open and
street/overview slopes, rain rings, water colour and Fresnel, actual shared sky,
sun and fog. Rim slabs use Source colour `#7c776c`, laying, existing GRIT and
current weather. Shore shade is Source `(0.08,0.07,0.06)` with squared alpha
scaled by 0.35. Normal depth testing and Source no-depth-write are retained.
The ordinary opaque scene continues to occlude water behind buildings/bridges.

The genuine `vltava-banks.webp` is 396334 bytes, SHA-256
`ddf3027f7b63b3b151510f25f4e591ff6f5b69ef73afb26fc1b50f6d1bdeeeef`.
The decoder admits only that canonical 2048×1024 RGBA image, reverses rows for
Source texture orientation, and bounds decode overlap at 24 MiB. One shared
8 MiB sRGB, linear-clamp, non-mipped texture serves all admitted tiles. Its alpha
is genuine photographed depth/coverage. The actual 38 `riverBankStations.json`
rows are projected through the current MapIndex; closest-segment selection is
cached until camera movement exceeds six metres. Source 145–230 m distance fade,
pair interpolation, panorama/depth lookup and seasonal bank attenuation remain.
No station is invented from the camera or world mesh.

`App::water_packet` supplies the actual camera, same map, current season/cover,
current tracked Metro cut and `render_life_size()` street predicate (false in
Photo). The accepted unscaled `weather.borrow().time` and same weather/sky
uniforms come from the existing asphalt packet. There is no new clock or RNG.

## Bounded owners and publication

This optional family follows the actual requested Source ground profile.
Unrequested/default World paths are unchanged. `Prepared` holds only a Weak
World plus tile/digest; it never keeps a hidden strong World owner or backref.
The coordinator binds both actual World and ChunkArc identities to its ticket.

The existing source packet remains capped at 96 MiB for R1. Water is separately
named SourceAux, at most **1 MiB per tile**, charged exactly through the existing
768 MiB cache. The worker reserves its actual conservative World/MapIndex pin
plus **32 MiB** before dispatch; **10 million work** and complete Source row/point
bounds remain. Its pending slot and permit survive cancellation until the owning
completion is acknowledged. It participates in the existing shared worker count
and respects Root's borrowed 384 MiB cooking credit. No second reservation
framework or additional cache allowance is introduced. Coordinator metadata has
an explicit 128 KiB charge. Shared atlas and renderer metadata are reported once
in aggregate retained resource diagnostics, rather than multiplied per tile.

A successful worker completion validates the exact scope/serial/ticket and live
World/ChunkArc before retaining output. GPU upload requires the matching committed
Page and current Renderer owner, charges actual vertex/index/layer-uniform bytes
before allocation, and publishes only the complete bank. Failure returns its
charge. Same-ticket base replacement releases the exact old bank before base
CPU totals change. Retirement drops output; stale/foreign completions cannot
clear a new pending job. GPU reset keeps CPU data, clears old upload receipts and
reuploads under the new owner without subtracting old GPU charges from it.

`mapped_water` status reports the atlas hash, shared CPU/GPU bytes, exact
per-tile statistics/refusals and current bank frame. Capture DrawStats report
open/quiet/shore draw and index counts; these prove submitted cohorts, not
per-pixel visibility or reflection completeness.

## Preserved depth finding and deliberate scope

The first direct `groundLayers` probe at Ujezd `3_3` used `fine:2` and
`steps:null`. Its 14/16 hidden-face result is **INVALID as Source runtime
evidence**. It bypassed two actual `tileWorker.ts` inputs: lattice fine is
undefined (`ground.ts` defaults it to8), and actual height labels cause the
worker to pass `steps:[]` even when metadata has no terraces.

That distinction matters: Source `stepSides([],water)` exists and cuts Base
at the real water outline. The corrected one-tile CPU probe uses the genuine
lattice/labels, no absent grade/road/TIN input, fine8/flat8 and Some(empty steps).
On the SAME16 samples it finds **0 hidden**: actual Source Base depth lies
0.284–0.300 m below Source water. Source Base is5538 vertices/27516 indices;
water is8660 vertices/49950 indices. The old14 result must not be described as
a Source game/data limitation or used to select visible faces. Both probes
remain preserved as separately labeled local evidence.

Source's street depth pass draws its Base at −0.3 m, with original colour
geometry writing no depth; normal overhead has no such pass in this native
no-post profile. `groundDepthView` also enables it when Source AO+post is on;
that unsupported post mode is not inferred from camera detail. Native must
prepare the genuine Source outline/label receipt and pair it atomically with
water before replacing any existing GroundBase depth behavior. A blanket
footprint hole or guessed lift is not an equivalent substitute.

Before the paired correction, the integrated runtime **refused every
weir-bearing tile's whole water bank**, before work and again before GPU upload. That historical refusal and its evidence remain preserved. The complete pair
below now supplies the required render input; original Base remains the intact
fallback on refusal, cancellation and reset. No support/IR change is implied.

## Practical ordinary scenario

`node scripts/rust-water-smoke.mjs --binary=ABSOLUTE_FROZEN_EXE`

The CPU self-check is `node scripts/rust-water-smoke.mjs --self-test`.
The scenario owns its isolated profile, two child processes, shared GameLock,
fixed 1/60 stepping, bounded logs/captures and binary/source/observer hashes.
Cold native `--at=2.7,-184` validates real ground and the current native cold
Hatch anchor/body envelope. A genuine manual on-foot save is changed only to
noon and validated by the Source v1/v2 reader, then resumed without `--at`.
That current native Foot anchor is not a full Source stock-geography parity claim.

The player walks ordinary actual graph paths to the Home quiet pool and the
level-one Most Legií footway. The pool is at `[-76.91,-286.225]`; its real nearby
footway is `1295555725>1295555742>0`. The bridge approach uses actual
`2570781804>2570781805>0`, looking at genuine same-side river `[110,15]`. Native support,
solid/cell and water/deck separation are checked before pictures. Eye/TPV and
normal 100 m overhead views cover each; existing ordinary Weather controls add
Rain, then GPU recreation retains the same Source water owner. The route returns
on foot and restores heading through actual Eye/orbit controls before exit.
There are at most ten captures, including the two ordinary Weather UI pictures.
No live teleport, phase forcing, collision bypass, pixel-identity oracle or OS
mouse injection is used. Root must review pool/rim, river/bank readability,
building/bridge occlusion, rain and recreated views on a qualified frozen build.

## CPU checks

The focused actual packet probe covers requested normal/R1 Home, neighbor,
dense `1_1` and the explicitly gated weir tile, including the same directed
facade cache. The Native lifetime carrier uses actual Home/weir data to verify
cancel/ack, foreign completion rejection, exact SourceAux release, reset-retained
CPU and final Weak World retirement. Complete WGSL Naga validation and canonical
atlas tamper/profile checks are offline. Packaging tests rederive asset closure
and tamper refusal with the new genuine atlas whitelist entry. No native game,
GPU, audible-output, frame-time or whole-water acceptance is claimed here.

Final actual directed-cache packet check (normal / R1 base and separate water):

| Tile | Base normal / R1 | Water normal / R1 | Max water work / preparation |
| --- | ---: | ---: | ---: |
| Home `2_1` | 123155832 / 96387910 B | 333108 / 333108 B | 2742401 / 2039603 B |
| Neighbor `2_2` | 126905305 / 100427771 B | 437704 / 441940 B | 3816711 / 2533863 B |
| Dense `1_1` | 15067509 / 21714765 B | 14000 / 14000 B | 93268 / 1061568 B |

The neighbor's raw source96 attempt still refuses: its real remaining235525 B
cannot contain441940 B water. This is preserved; the exact separate SourceAux
charge makes it fit the existing shared cache without widening source96.
The diagnostic `3_3` whole raw weir bank is682836 B /5447797 work /4654920 B
preparation, but runtime admission intentionally refuses it as explained above.
Home/neighbor water samples coincide with current GroundBase to ordinary f64
rounding; the corrected Source worker recipe finding is distinct, not generalized to them.

Checked offline: all8 actual requested normal/R1 packets (4.01 s test), complete
WGSL Naga and canonical atlas/profile/tamper cases (2 tests), the actual Native
bank-station/cancel/ack/replace/reset/retirement carrier (1 test), and Native +
World +Render all-target strict Clippy with `sop-native/rapier-physics` (58.76 s).
The first two strict attempts found only new collapsible-if style warnings;
those failed logs are preserved separately. Three existing focused packaging
closure/tamper cases and observer syntax/actual-source self-check also pass.
Root owns the final merged release/Wasm and device/visual qualification.

## First connected route, 2 December: visual defect remains

Frozen `6276c103`, receipt `1796203433214-25844`, passes the actual pool and
Legií river walk, Clear/Rain UI, cold/noon-save/resume, GPU recreation and route
return with two clean native exits. 318.07 simulated seconds complete in
32.75 command seconds (about 9.71×); no performance or audible-output claim.

Visual acceptance fails. Reviewed `quiet-pool-eye.png` and `vltava-top.png`
show large Base triangles covering the water; river Eye/TPV were also reviewed.
The complete water bank is installed, but the Source Base/depth relationship
is missing. The owner is extending the exact paired Base/kept-boundary fix to
ordinary pools and river as well as weirs. Original Page fallback, actual
building/bridge depth, unchanged terrain/support IR and existing budgets must
remain intact. Runtime PASS is preserved separately from this visible failure.

## Corrected paired Base/water publication

The 6276 runtime-PASS/visual-FAIL above is not relabeled. Both ordinary water
and weirs now require one complete pair before the original Page draw is changed.
The producer runs the genuine worker Base recipe with actual labels/terraces
and water outlines. It clips that actual packed Base to the visible water
footprint, retaining its real piecewise-linear heights. This is separate from
terrace-water label outlines, which may differ. Native ground outside the
footprint retains original attributes, barycentrically clipped only at actual
boundaries. Wholly unchanged chunks reuse the exact original Page index buffer
and one original draw; partial chunks own kept indices and 44-byte boundaries.
No height query, constant offset, support surface or IR is substituted.

The Base picture uses actual BASE colour and shared land/weather resources,
normal depth test, DoubleSide and no depth write. Only the existing real street
predicate emits its Source -0.3 m depth geometry; normal overhead and Photo's
non-street picture emit no ground-depth pass. Actual negative-level tiles retain
the Source FrontSide depth distinction. Building/bridge/deck depth is unchanged.
There is no global frag_depth, Always test, terrain hole or global culling change.

The pair stamps the exact ChunkArc before Page upload. Water and override become
visible together only while the matching committed Page, Weak World, digest,
ticket and Renderer owner remain current. Missing/refused/stale/reset banks use
the untouched original Base, with no water from that incomplete pair. Existing
replacement hooks release the old exact pair before base totals/owners change;
CPU survives GPU reset and is reuploaded under the new owner. GPU-side retained
metadata is additionally reserved against the same 1 MiB SourceAux allowance
before upload, then released on failure/retirement with that exact bank.

Final one-pass actual-data check covers ALL21 small-map water tiles plus actual
R1 Home/neighbor with the directed fine cache and requested standing/land/fence/
tram profile. Source96, cache768, preparation32 and work10M caps are unchanged.

| Tile/profile | Existing base packet B | Water + pair CPU B | GPU geometry B | Work | Preparation B |
| --- | ---: | ---: | ---: | ---: | ---: |
| Home ordinary | 123155832 | 626860 | 615212 | 6787033 | 6722432 |
| Home R1 | 96387910 | 684244 | 671804 | 7077815 | 6722432 |
| Neighbor ordinary | 126905305 | 958076 | 946156 | 9103087 | 7390666 |
| Neighbor R1 | 100427771 | 1011164 | 998956 | 9433040 | 7532890 |
| Weir3_3 | 1438665 | 720664 | 717496 | 5531512 | 3711060 |
| Weir4_0 | 12280758 | 841712 | 831560 | 6541274 | 3857772 |
| Weir4_3 | 10066567 | 403964 | 395756 | 3250627 | 2991096 |

Geometry figures exclude the small actual GPU layer uniforms; CPU figures precede
the separately checked GPU-wrapper metadata charge. Prior10M work refusals and
neighbor1122920B retained refusal remain local evidence. The final implementation
avoids recopying boundary-disjoint faces, retains shared original Base vertex
identities while clipping, removes unused index capacity, and reuses wholly
unchanged Page buffers. It drops no faces and introduces no quantization/tolerance
relaxation; exact16-byte equality alone compacts identical Source Base vertices.

The ordinary river/pool observer requires paired Source Base draw proof and
mode-correct depth counters, and aims from the existing north Legii footway at
the same-side river rather than across its carriageway. Optional short scenario:

    node scripts/rust-water-smoke.mjs --binary=ABSOLUTE_FROZEN_EXE --weir-check

This starts at real authored4_0 footway endpoint [513.42,-443.85], retains actual native cold Hatch geography,
creates/validates the same genuine clock-only noon save, then walks about6.15m along
authored footway1467701353>1467701357>0 toward [504,-438.26] on the actual weir.
Seventeen genuine World support/cell/water samples qualify the cold Foot/Hatch
union offline; the scenario resamples actual runtime clearance/body corners.
Eye/TPV/normal100m top, ordinary Rain and recreated GPU views must show the real
weir and Source Base pair. The existing river/pool route remains a separate full
ordinary path, with no actor patch, injected water or traversal claim from this
short diagnostic. All new images still require Root's serialized visual review.

Paired handoff checks on the compatible2eba07e0 union: actual21+2 packet probe
passes (5.31s); actual Native cancel/ack/stale/retry/weir/replace/reset/Weak-retire
carrier passes (0.17s); water and land shaders validate with Naga (2 checks).
Strict Clippy passes for changed World/Render libraries (20.05s) and the affected
Native water carrier with rapier-physics (15.44s). Observer syntax, Source-data/
launch-group self-check and diff whitespace check pass. Canonical atlas and
packaging closure are unchanged; their earlier focused checks are reused.
Root owns the one final merged all-target strict/release/Wasm and GPU review.


## Weir observer parked-car correction

Frozen0a1573d5 ordinary water receipt1796207825563-21980 passes runtime and
Root visual review: pool Eye and river Eye/top have continuous water, without
the former Base facets. This does not qualify the weir view. Its separate
receipt1796207935599-18060 fails an actual walking obstruction before pictures;
both owned children exit0 and that failed receipt remains preserved.

The old [515,-452] start was south of the authored footway endpoint and put the
real original Hatch at [513,-447] directly across the route. The observer now
starts at that actual endpoint [513.42,-443.85]; the native Hatch origin remains
[start.x-2,start.y+5], beside the6.15m authored approach instead of across it.
One focused actual4_0 World check proves17 dry/clear/finite Foot and conservative
Hatch-envelope samples (0.12s); runtime additionally checks actual current Hatch
collision-circle clearance against the complete approach and resamples its real
support every metre. Ordinary path, body, save geography and collision guards
are unchanged. Node syntax and actual-data/launch-group self-check pass. No
Native rebuild or lane GPU run is needed; Root owns the same-binary replay.

## Corrected connected views, 2 December

Frozen `0a1573d5` passes ordinary pool/river receipt
`1796207825563-21980` and short authored-weir receipt
`1796211162397-15044`. Root reviewed pool Eye and river Eye/top/Rain, plus
all five weir Eye/TPV/top/Rain/recreated views: continuous water, actual Source
weir and no covering Base facets. The genuine parked Hatch remains present
and legitimately occludes part of the close view. The repeated weir observer
failure `1796209881065-26460` is preserved: its camera query incorrectly
required regular water height at authored weir geometry. Ordinary camera aim
now uses actual bank Foot support as its height reference, without changing
water, terrain, collision or the immutable binary. Earlier failed receipts
remain failed. Scene/model/lamp reflections and full water acceptance remain
required follow-ons.
