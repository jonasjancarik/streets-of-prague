# Native general bridge finishes and held lane paint

This extends the existing static tram Page family to all actual declared road
and pedestrian decks. It uses Source `deckLayers`, road-level assignment,
`roadPaint`, `strips` and `held`; no support, collision IR, slab, level, height
field or physical solver is replaced. Railway and station finishes remain
unavailable when their genuine track records are present, rather than receiving
an invented asphalt surface. Water is separate work.

## Production path

The existing source-atmosphere streamed profile requests this bank, with no new
flag. `PreparedTile.static_tram` keeps the exact weak World/digest identity,
existing Page upload/readiness/retirement and Renderer-owner receipts. Startup,
normal neighbors and R1 replacements retain the existing request. The only
Native adapter change is in `native_static_tram`: its existing live/capture
packet call supplies the actual camera and physical render-target dimensions.
No Main, Streaming or R1 upgrade wiring change is required.

Source order is retained: full bridge mosaic, each real carriageway ribbon,
kerbs clipped off other carriageways, surveyed pavement/road overlays, tram
rails, dashed paint, solid paint. Plain pedestrian decks use the genuine bridge
asphalt. Authored deck sides, actual widths and Source colours remain intact.
No polygon, span or surrounding finish is dropped for a selected camera.

The picture samples the genuine declared `H + .12 m`, retaining support at H.
The Source H wrapper uses its actual terrain T only when H is NaN. Centrum 5_3
requires two such samples. The native implementation now follows that branch
using the existing genuine pre-kerb terrain input; no constant height is used.
The separate captured Centrum IR still refuses its nonfinite draped source
height. That existing refusal is preserved, and this demonstration uses the
ordinary supported profile rather than advertising R1 admission there.

Decks use Source DoubleSide, with per-fragment sloped normals and back-face
normal reversal. The retained pipeline pair also preserves `topOnly` front-face
culling for explicitly one-sided producers; currently admitted road/pedestrian
parts are all double-sided. Railway-only topOnly layers are still gated. Normal
depth testing, depthWrite=false and Source polygon offset remain. The prior
back-face-culling deck difference is corrected in code; below-deck appearance
still needs an actual parent-owned visual review.

Paint retains the actual 13 cm strip, 3 m on / 6 m off pattern, per-line phase,
solid joint extensions and post-finish centreline offsets. A separate 12-byte
held stream is allocated only for paint. The vertex shader uses the actual
perspective FOV and drawing-buffer height to keep Source's 1.6 px minimum width,
without changing height or support. The Source worn-paint pattern and shared
GRIT, actual weather, accepted cosmetic phase, atmosphere/fog and Metro cut are
reused. New capture diagnostics report submitted paint/double/topOnly draws and
the actual uploaded held projection factor. Counts establish submitted geometry,
not per-pixel visibility.

## Bounds and closure

The original 2 MiB raw family, 32 MiB preparation, 10 M work and existing actual
remaining capture/R1 limits are unchanged. Retained headers, vector capacities,
held arrays, actual input overlap and temporary kernel space are charged. R1
uses its actual remaining 96 MiB source packet; ordinary packets use the existing
768 MiB cache admission. The unchanged street-rail conforming projection remains
separately charged SourceAux (1 MiB/tile, 8 MiB worker, 10 M work).

The shared GPU kit now has sixteen cold pipelines (eight materials × two
sidedness choices), one 32-byte frame, one white-mask texel and its 16-byte
bounds. Each admitted level uploads its existing actual raw R8 mask plus bounds;
paint alone adds 12 bytes/vertex. There are no new pattern textures, external
assets, package CLI flags, hot I/O or per-frame resource construction. The
existing packaged executable and genuine GRIT/pavement/atmosphere closure apply.

CPU-only evidence is retained in `.codex-attachments/rails/general-*`; initial
syntax, missing-render-fallback and captured IR failures are not relabelled.
The actual Source constructor selection audit SHA is
`7d628ad17dc6008bba8d6ed4b55965ea381dd2e40b906c4259837fd2c51b3fc2`.
The actual Centrum 5_3 metadata SHA is
`ec5eafb2b651cbe6464a2a6fc1c9a247c40c7e94b507d39241ad98cb830ddfb7`.

| Complete selected tile | Ordinary packet | R1 packet | Bank | Work | Preparation peak |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ujezd 2_3 plain pedestrian decks | 9,349,748 B | 16,732,280 B | 9,192 B | 16,463 | 1,057,792 B |
| Centrum 5_3 road decks and paint | 9,899,379 B | Explicit existing nonfinite IR refusal | 742,804 B | 2,011,642 | 1,650,344 B |

Centrum has all five real street spans, five dashed and ten solid runs, nine
parts, 18,251 vertices / 101,298 indices, including 3,335 held vertices. Its
geometry/held/mask GPU payload is 987,244 B. Ujezd's payload is 258,048 B.
These are complete actual packets, not reduced picture fixtures. Final complete directed-facade Home packets are 123,155,832 B ordinary and
96,387,910 B R1; neighbor 2_2 is 126,905,305 B ordinary and 100,427,771 B R1.
Dense 1_1 is 15,067,509 B ordinary / 21,714,765 B R1. All R1 packets remain
below the unchanged 100,663,296 B cap. Full captured/ordinary source faces,
standing/land/fence owners and facade groups are retained.

## Ordinary demonstration

```powershell
node scripts/rust-deck-finishes-smoke.mjs --self-test
node scripts/rust-deck-finishes-smoke.mjs --binary=FROZEN_QUALIFIED_CANDIDATE
```

The owned, isolated native child starts at the exact midpoint of ground footway
`10782642362>12319459025>0`, `[-780.455,-717.84]`, in Centrum tile 5_3. It probes
actual ground, the genuine cold Hatch origin/body envelope and Source safe-resume
clearance. Its real manual save is Source-validated and only its clock is changed
to noon after clean shutdown; a new child resumes without `--at`.

Ordinary walking enters actual bridge footway `1467701325>1467701337>0` at
`[-751.76,-689.14]`, then walks 32 m to `[-720.1148,-684.3880]` on level one.
The camera looks at a genuine dashed station on road
`5293873623>353286237>0`, about 12.52 m away. Eye, TPV, normal 100 m top and
recreated-GPU TPV pictures must submit real deck and paint geometry with the
actual held-frame input. The walker returns along the real route to the ground
start, and ordinary Eye controls restore heading before returning to TPV.

The bounded observer records the actual source hashes, route bytes/digests,
support receipts, bank/draw proof, binary/observer SHA, clean owned exits and
four images. It does not claim per-pixel identity, R1 Centrum, audio, FPS or
performance qualification. Root owns the serialized GPU run and readable paint,
mask/seam, sidedness and ground-clearance review.

## Connected native acceptance, 2 December

Frozen `08f001c2` (Rust `9961df2d`) passes ordinary receipt
`1796197263337-37760`: cold supported start, Source-validated noon save/resume,
real bridge entry and32m level-one walking, GPU recreation and return to ground.
Root reviewed all four Eye/TPV/normal-overhead/recreated pictures. Asphalt,
paving, solid/dashed paint and deck joins remain visible; held paint reads at
normal overhead zoom and the recreated picture keeps the same material/actor.
Both owned native children exit0, with no readiness retry. Fixed1/60 commands
cover50.633 simulated seconds in8.989 command seconds (about5.63×).

This accepts the bounded general deck/paint view, not full Stage4/8, underside
scene coverage, R1 Centrum, water, railway/station finishes, sound or performance.
The surrounding unrendered river remains an explicit presentation gap. The
separate Van/police/rider failures on this combined candidate do not relabel
this passed material route or close their own acceptance gates.
