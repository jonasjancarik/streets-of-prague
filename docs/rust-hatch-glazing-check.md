# Authored hatch glazing fog readback

This focused correctness harness covers the existing
`BaseLightingAtmosphereNoPost` hatch family. It prepares the actual complete formed
hatch and other required resources, then renders the unchanged car with stationary
wheels and closed doors. It adds no renderer, gameplay-camera, profiler or native
application policy. Full carCoat/reflections, weather/dents, complete car geometry,
other material families, native view/lifecycle acceptance and performance remain
separate gates.

The actual `car.ts` passenger glass is double-sided, vertex-colored Phong, opacity
0.7, transparent, fog-enabled, NormalBlending, `premultipliedAlpha=false`,
`depthWrite=false`, `LessEqualDepth` and `forceSinglePass=true`, with specular 0.22
and shininess 45. Source `bodyGeometry` appends its glazing group after opaque
geometry. The oracle reads these source objects and invokes the actual Three
WebGPU blend-state method: RGB uses SrcAlpha/OneMinusSrcAlpha, alpha uses
One/OneMinusSrcAlpha. This agrees with the supported native base family's state.
The oracle qualifies that family's actual Phong/fog/alpha closure, rather than
claiming the complete source material's additional carCoat/reflection consumers.

## CPU and source boundary

`hatch_glazing_gpu --cpu-plan` returns before creating a wgpu instance. It prepares
the actual CPU hatch, then emits explicit identity-view Camera80 matrices and
rigid car transforms. The fixture uses fixed framing at 8 m, the actual fog midpoint
and beyond the actual fog far edge, from both sides. Narrower FOV at greater
distance keeps the authored panes readable without scaling the model. These are
test frusta, not an additional native camera policy. Runtime planning always uses
the current executable's exact projection/inverse matrices and coherent SkyFrame;
it does not duplicate Core near/far policy in JavaScript.

The source oracle loads the previously source-generated complete hatch geometry,
verifies source/GLB hashes, and runs actual Three ray intersections. It preserves
all passing glazing triangles in authored index order, with nearest opaque depth,
interpolated source colors/normals, explicit front-facing orientation and source
paint/coat parameters. It rejects triangle edges, plate/lamp/wheel underlays and
uncertain opaque/glass Depth32 ties using the supplied projection's depth domain.
There is no substituted glass plane. Selected CPU reference coverage is:

| Views | Actual probes | Opaque underlay | Background/multiple panes |
| --- | ---: | ---: | ---: |
| Near left/right | 16 | 2 | 14 |
| Partial fog left/right | 16 | 1 genuine cabin | 15 |
| Full fog left/right | 16 | 0 | 16 |

Distant opaque candidates rejected for depth ties remain a bounded coverage gap.
The committed 4 KiB reference captures explicit fixture matrices and 48 actual
face/layer references; runtime selection can differ with current Core matrices.
The Rust CPU test independently intersects the current prepared hatch and matches
all 48 source-selected opaque/glazing hits in order.

Color reference execution uses actual Three Phong/Hemisphere and source cloudLit
callbacks, actual Three range/fog callbacks, and actual source output-grade
callbacks. It preserves fog before blending with unchanged alpha, half-float
storage after opaque and each transparent layer, and grading after the complete
HDR composition. ECMAScript `Float16Array` provides ties-to-even binary16 rounding
of f32 inputs. Source color remains linear until the single output OETF.

Wrong-alpha, wrong-depth-write and output-before-blend controls differ by up to
160, 76 and 94 encoded bytes respectively in the selected fixture. The wrapper
requires meaningful discrimination of each control, then compares hardware pixels
within 2 encoded bytes. The maximum and every observed error are saved; this small
continuous-color bound cannot excuse a missing glass layer or opaque replacement.

## Execution

The integration owner builds and runs the actual GPU path under the wrapper's
exclusive device lease. Both the example and wrapper require explicit GPU
authorization. The shared resource kit was moved from the atmosphere example into
`examples/support/source_fixture.rs`; the existing atmosphere checks retain their
behavior and do not inherit a new rendering policy.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS = '2'
./scripts/rust.ps1 build -p sop-native --example hatch_glazing_gpu --release --locked --offline
node scripts/rust-hatch-glazing-gpu.mjs --plan-only
node scripts/rust-hatch-glazing-gpu.mjs --gpu-authorized
```

`--debug` selects the debug example executable. CPU-only regression checks:

```powershell
node scripts/rust-hatch-glazing-gpu.mjs --self-test
./scripts/rust.ps1 test -p sop-world --test hatch_glazing_rays --locked --offline
```

The diagnostic plan is capped at 512 KiB before parsing, 6 views and 32 probes per
view; the measured CPU plan is under 81 KiB. Device preparation checks its current
geometry counts/draw ranges and exact camera/packet/model metadata against the
plan before drawing. One 192x128 RGBA16Float+Depth32 target is 294,912 logical bytes.
The complete immutable foreground/lighting/canonical atmosphere kit is prepared
before the source scene is installed; only owned hatch poses change between views.
Both RGBA8Unorm and BGRA8Unorm readbacks are checked. Evidence and failure logs go
under ignored `docs/evidence/rust-stage8/hatch-glazing-gpu/`.

The integration owner's actual RTX 5060 Ti/Vulkan 621.40 run passed all 96 planned
readbacks across both formats, with maximum encoded-byte error 1. It includes the
partial-fog cabin underlay and ordered multi-pane/background probes; negative
controls remain discriminating. The reports retain unqualified whole-material,
scene and performance flags; this is a bounded family readback result.

Two transport checks were qualified before that run. Original source hashes
remain pinned; only exact raw/LF/CRLF equivalence is accepted for source text
across Git checkouts. Node JSON changes 0.0/-0 spelling to 0, so plan validation
compares exact numerical values rather than serde_json integer/float variants.
A unit check rejects a one-ULP nonzero change and changed strings. No numeric
epsilon or golden repinning was introduced.
