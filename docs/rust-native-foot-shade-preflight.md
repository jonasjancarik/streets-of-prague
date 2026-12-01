# Wall-foot shade: actual ground-contact blocker

No native FootShade renderer is admitted by this checkpoint. The real facade
cache retains 166 authored shade triangles on 2_1 and 320 on 2_2, but the nearest
target fails the required ground-contact preflight against current prepared
native rendering and support. This is a geometry/producer finding, not a visual
or performance qualification.

The probe builds actual Ujezd tile 2_1 with its original index, tile JSON,
height/TIN/IPR bytes and directed facade cache. It uses final prepared render
chunks, retaining street visibility, and evaluates their actual upward-facing
triangles at all three shade vertices and their centre. It separately reads
the retained World's real support and terrain support. Both ordinary and R1
capture builds are checked; R1 returns a real complete physics receipt without
error. No render mesh is used to create collision, and no data is modified.

## Actual target and measurements

The genuine source strip is 5.21 m from the default walker. Its centre in render
coordinates is [7.871723175,12.351724625,184.604461670], with corner alpha
[.34,.34,0]. Its authored height is 12.351724625 at all three vertices.

| Actual prepared surface at centre | Height | Shade below surface |
| --- | ---: | ---: |
| R1 paving render | 12.413584739 | 61.860 mm |
| World support/terrain | 12.413585021 | 61.860 mm |
| Ordinary paving render | 12.478585037 | 126.860 mm |

Across the three actual shade vertices, the R1 render deficits are
48.275–79.570 mm; ordinary paving deficits are 113.275–144.570 mm. The ordinary
builder adds a separate .065 m pavement presentation lift; R1 removes that
part but the authored strip is still below the real support and paving.

Source `map/streetFacade.ts` already adds `FOOT_SHADE[2] == .03`. These bytes
therefore do not lack their Source lift. Stronger depth bias, an invented
translation, height clamping or per-vertex draping would hide the dependency
rather than establish faithful ground contact. No such change is made.

## Initial producer hypothesis

Source `streetFacades.ts` executes `refoot(w)` immediately before submitting
the detailed wall. It queries the actual world's ground at each source
triangle's three original corners, takes their minimum, and adjusts the
facade-coordinate Y values only when the absolute shift exceeds .02 m.
`buildStreetWall` then derives the strip from that affine wall foot.

The existing offline `rust-prepare-facade-route.mjs` directly passes its worker's
wall facade coordinates to `buildStreetWall`; it does not execute this runtime
refoot against the complete actual world ground. This is the concrete missing
producer seam to investigate, alongside the ordinary pavement depth basis.
Those measurements alone did not prove that omission explains the gap. The
follow-up below executes the actual Source behavior before choosing a correction.
R1 producers and the original cache remain unchanged.

## Refined Source result: ground depth, not this wall's refoot

`scripts/rust-check-facade-foot-ground.mjs` reuses the actual cold Source wall
exporter up to its read-only construction seam. It truncates the program before
cache serialization/output, finds the exact reported strip and executes the
original `StreetFacades.refoot` method on its two real source wall triangles.
The sampler uses the actual Source tile-worker ground function plus the actual
`tiles.ts` kerb caller and `kerbDrop` implementation. Canvas runs only in a blank,
GPU-disabled Chrome 158.0.8127.89, with requests blocked and owned shutdown.
This Ujezd index has **no TIN**; the named tile has no magistrala or bridge
underpass. All queried source vertices lie within the real ready tile; outside
coverage is an error. No missing ground becomes zero. This is the ordinary
Source profile without experimental road-profile/surface overrides.

The Source kerb drop is zero at these paving points. Source and native support
match exactly at all three shade vertices, and the original runtime `refoot`
changes **zero** facade-coordinate values. The before/after shade geometry is
bit-for-bit identical. Its low affine foot comes from the source wall triangles'
minimum ground over a roughly 32 m frontage; the paving rises under this part
of its straight strip. Missing runtime refoot in the exporter is therefore
**not the cause at this target**, and regenerating it would not fix this strip.

The relevant Source rendering contract is in `surface.ts`: ordinary visual
ground layers do not write depth; their original base mesh writes depth .3 m
lower at render order -3001, and `onceAPixel` orders/stencils their coverage.
At the target centre that Source depth is about 12.113585, so the unchanged
shade at 12.351725 remains about .238 m above depth, although below the visible
paving. Native ordinary and R1 paving currently write depth at their visible
surface. That difference blocks this contact shade. It does not demonstrate
incorrect native support, collider heights or a missing .03 m Source lift.

The refined JSON is separate from the initial native probe and initial Source
audit. It records source/kernel/refoot/depth hashes, actual query values and
the unchanged triangles. It also checks the actual native encoded-input source
digest and exact per-vertex support, refusing a stale/foreign native report.

```powershell
node scripts/rust-check-facade-foot-ground.mjs
```

Run the native diagnostic below first with its report path set to
`.codex-attachments/facade-foot-shade/ground-probe.json`. The Source checker writes
`source-ground-depth-audit.json` beside it. Old caches and source/public inputs
are never written. This is one actual regression investigation, not a general
render or numerical corpus. A separately reviewed native conforming-ground
decal adaptation may preserve the visible Source contact shade without importing
the whole private depth/stencil pass; no such renderer is admitted here.

## Reproduce the CPU-only diagnostic

```powershell
$env:SOP_FACADE_CACHE='ABSOLUTE_EXISTING_FACADE_DIRECTED_ROUTE_CACHE'
$env:SOP_FOOT_SHADE_REPORT='ABSOLUTE_OWNED_EVIDENCE_DIRECTORY/ground-probe.json'
cargo test --manifest-path rust/Cargo.toml -p sop-world --test foot_shade_ground_probe --locked --offline -- --ignored --nocapture
```

Use the lane's separate Cargo output directory. The report retains actual
render triangles, colours, interpolation results, source digest, support and
profile. The test passing means the diagnostic ran with real ready inputs;
it does not mean FootShade is render-ready. This checkpoint has no game/GPU
run, new runtime resources, source-data writes or gameplay/physics changes.
