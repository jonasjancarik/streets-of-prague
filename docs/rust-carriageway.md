# Source carriageway mask and real 194 approach

`sop_world::carriageway::Mask` ports `src/carriageway.ts`, the actual road provider
used by `crowd.road` and `BusStops.place`. It paints at two cells per metre,
bottom-up, with each polygon's rings using even-odd crossings at cell centres.
It combines the effective tile's road, sett, dirt, parking and trambed polygons,
in source order. Kerb fading, flipped Canvas rasters and polygon containment are
different providers and are not substituted.

Prepare one immutable mask on the tile worker. Keep it with the tile owner and
retire it with that owner. Queries are constant work and allocate nothing. A
missing source road/areas field, absent source context or preparation refusal
remains an unavailable `None`, rather than a prepared empty mask. An actually
known empty set is distinct. Bridge-preview geometry remains disabled by the
named native profile. Source `memorialLawn` and `withPatches` leave these five
groups unchanged, so unrelated foot/passage/Hus preparation failures do not gate
this field. The source comparison additionally checks the actual `4_8` manifest.

Each streamed World now owns its optional mask and diagnostic; the existing tile
job prepares it before Arc publication. Failure does not fail collision/coarse
preparation, and no global mask-ready barrier is added. World accounting charges
only actual cell capacity plus owned diagnostic capacity: inline owners are
already included in World's size. Existing cache retirement and retained GPU
recovery World references therefore carry this field's exact lifetime.

Shared `Ground::road_at(x,y)->Option<bool>` defaults to `None`. Arc, actor Support
views and native PreparedGround/GroundView/Streaming delegate from the actual
resident World. `NativeCrowd::Environment::road` now uses that optional field.
The new bus callback also returns `Option<bool>`; `Placement::MissingRoad`
rejects an unavailable query before changing the sign. Root owns departures
Main/HUD activation. Legacy/unimplemented providers retain `None`.

Preparation caps are 4,096×4,096 pixels /16,777,216 cells, 4,096 polygons,
16,384 rings, 131,072 vertices and 100 million charged operations. Coordinates
must be finite within ±1,000,000 local metres. Counts are checked before mask/
intersection allocation; unpublished work is discarded on any refusal. Retained
storage is the cell array plus the mask owner; bounded temporary polygon refs and
intersection scratch are separate. The work counter is an admission charge,
not a performance measurement.

## Actual local CPU probe

Run the explicit local example (no window/GPU/audio/network):

```text
cargo run -p sop-native --example departure_probe --locked --offline -- WORLD_DIR TRANSIT_DIR FRESH_OUTPUT
node scripts/rust-check-carriageway.mjs FRESH_OUTPUT
```

`WORLD_DIR` is existing `public/data/centrum_now`; `TRANSIT_DIR` is the owned
source-generator output documented in [native departures](rust-native-departures.md).
The probe refuses an existing output directory. It uses actual native `Assets`,
`TileBytes::fetch/build_with_sources`, CPU World, source DriveGraph and Support.
The complete 30 m target query and approach fit inside actual tile `4_8`, so no
neighbor is invented or omitted. Collision/support is the current **NativeKnown**
world policy, not a claim of full source collision-raster equivalence.

Local successful record: `.codex-attachments/nearby-stop-probe-1/`:

- 194 → Florenc, Malostranské náměstí, platform identity `U361Z4P`, catalog index70.
- Actual placed east/north: **−1099.408949361919,704.060680257653**; source heading
  **1.468526094444659**; actual native terrain-relative height
  **15.259113590901878**.
- Source mask is 500×501 (source ceil semantics at this noninteger origin), all
  **250,500 cells match**, 43,916 marked. Mask SHA-256:
  `68a663f0aa7db603bc4bc1072e9d4d89818546e25952adc2422262fa39479b08`.
  Retained owner/cells:250,580 bytes; work charge:957,354.
- Safe on-foot start: **−1099.408949361919,684.060680257653**, exactly20m south;
  source foot headingπ/2, level0, start height14.798910130752224. The full straight
  approach passes actual 0.3m body-stencil support/dry/solid checks every0.25m.
- The actual native `Game::tick` then walks with ordinary throttle1, no actor
  placement or invented obstacles:11.04m into the source9m stop range, zero
  collisions, no flight, finite level0 support. The fresh parked hatch uses the
  same relative placement as the existing native fresh-resume policy.

The fresh isolated `profile/` contains actual source SaveData v2 produced by
`capture_fresh`, validated geographic projection/restore and atomic FileStorage:
`hand:1` Monday12:00 and `hand:2` Saturday12:00, with only `clock` patched between
them. They use the actual shared Progress new-session wallet/health/fixed-clear
policy and the existing native fresh-session empty jobs/reputation fields. No
Game serialization, user profile or imported progression was changed. The source
on-foot restore's retained north heading remains authoritative.

`report.json` retains coordinates, descriptor, support, body trace and profile;
`source-carriageway.json` pins the actual source/tile/mask hashes and compares
the entire mask against unmodified source `paint`. Visual sign placement,
walking HUD readability, GPU lifecycle and native performance are still checked
by the integration owner. This CPU result does not replace those receipts.

The shared-field rerun is `.codex-attachments/nearby-stop-probe-shared-1/` and
preserves the same source mask, placement and11.04m walk. The probe now consumes
the World-owned field, checks a contextless tile still produces the same coarse
chunks with `road_at=None`, verifies the heap charge once, and checks retained
recovery/final World Arc retirement. Core Arc/Support optional delegation,
crowd delegation and bus MissingRoad/no-mutation checks pass independently.
