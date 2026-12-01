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

## Producer seam to qualify next

Source `streetFacades.ts` executes `refoot(w)` immediately before submitting
the detailed wall. It queries the actual world's ground at each source
triangle's three original corners, takes their minimum, and adjusts the
facade-coordinate Y values only when the absolute shift exceeds .02 m.
`buildStreetWall` then derives the strip from that affine wall foot.

The existing offline `rust-prepare-facade-route.mjs` directly passes its worker's
wall facade coordinates to `buildStreetWall`; it does not execute this runtime
refoot against the complete actual world ground. This is the concrete missing
producer seam to investigate, alongside the ordinary pavement depth basis.
The current measurements alone do not prove that omission explains the whole
gap: the same-source full-world ground/refoot must be compared before choosing
a correction. Any future cache/producer change must preserve the prior cache,
bind its actual inputs, and regenerate authentic Source geometry rather than
patching these shade positions in the consumer. R1 producers are unchanged.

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
