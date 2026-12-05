# Native countryside density and ambience

The shared country tile data now supplies Source `builtUp`: the sum of owned
building **outer** ring areas divided by `T*T`, before visual/ground filtering.
Holes, raised parts and overlaps follow `src/tiles.ts` literally. Values are not
clamped. Original nonpartial city tiles do not create an entry.

World preparation and routing-only metadata preparation produce the same typed
receipt from the same authenticated tile. The metadata worker checks its complete
scalar decoding phase against the existing 32 MiB reservation before allocation;
World/metadata coexistence requires the same map owner and scalar value. Existing
navigation topology holds keep metadata publication out of a sealed Source pass.

Native retains these values for the same map after World retirement and GPU
recovery, as Source's map does. A Weak map reference does not pin geometry. Sorted
64x64 scalar pages cost 33,280 backing bytes each. The actual Cache prepays the
map/page headers and a staging array bounded by its tile limit plus existing
navigation World/metadata limits; each page backing is paid before allocation.
`sizeof(World)` includes its receipt vector header and `World::retained_bytes`
includes its actual capacity. `Building.own` uses the ordinary decoded metadata
owner. There is no Scene, actor, controller or GPU capacity increase.

If a page cannot be funded, only tiny scalar receipts wait. Existing mandatory
residency reconciliation retains already-playable current actor supports and can
retire optional pages, while further metadata starts pause. Actors and Source RNG
cannot consume incomplete density. Actual Cache credit release funds the retry;
no full source-worker reservation or credit relabel is used. Drop releases the
remaining actual credits and pending values. A fresh map has a fresh scalar owner.

Core's additive `at_with_beyond` / `pull_with_beyond` preserve the public clamped
wrappers. Native Source crowd scatter uses the actual Source beyond callback,
`fraction * .01`; an absent Source map key contributes zero. Strict raster edge
comparisons retain clamping at the boundary itself. Authenticated Source anywhere
still uses `Footfall(null) == .036`, without invoking beyond. The ambience 150 m
sampler consumes the identical cached callback. Its authenticated anywhere setup
also uses the real absent-raster path. No new RNG calls or actor clocks exist.

`country_density` status reports the actual page/staging/credit state and the
player's scalar sample. The existing country scenario checks it through walking,
views, recovery, save/menu and fresh startup. Add `--living-streets` for the real
Source crowd/traffic consumers and `--ambience` for their actual audio input path:

```powershell
node scripts/rust-countryside-smoke.mjs --dynamic --negative --living-streets --ambience --cache=<existing-country-cache> --archive=<central-bohemia.pmtiles> --elevation=<existing-Terrarium-inputs>
```

Focused evidence uses the existing 13 positive and one negative final outputs,
not another reference corpus. `rust-country-density-source.mjs` verifies their
hashes and executes the actual TS Footfall border/null/pull rules. For -1_2 the
18 owned buildings yield fraction `0.09022382719999916` and beyond
`0.0009022382719999916`. Rust tests cover holes/raised overlapping buildings,
strict border/null semantics, prepaid page refusal/retry/refund, foreign-map
rejection and receipt survival without a World. The existing actual dynamic
country test also compares full-World and routing-only receipts and refuses an
unfunded metadata phase.

Device, whole-country breadth and sustained working-set/performance acceptance
remain Root's required combined checks. This slice does not qualify every archive
location or change quality presets, ground relief, sky maps or source placement.
