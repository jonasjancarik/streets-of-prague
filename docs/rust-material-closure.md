# Three187 Standard material closure

`sop_render::material_closure` contains inactive WGSL helpers and the exact authored
DFG data. No live shader, Ready API, bind layout, CameraUniform, model stream or
native application is changed. The helpers establish a source math boundary for
the later shared lighting admission; they do not create a light or an environment.

## Source inputs and operation order

The pinned source is installed Three187, with individual source SHA256 values in
`rust/tests/fixtures/material-closure.json.gz`. It executes
MeshStandardNodeMaterial.setupSpecular and PhysicalLightingModel's isotropic
Standard branch. Physical extensions (IOR/specular controls, clearcoat, sheen,
iridescence, anisotropy, transmission, diffuse roughness and retroreflection) are
outside this profile. The formed hatch's source material is Phong, so this closure
must not be applied to it as a generic replacement.

For the admitted source Standard profile:

| Input | Source meaning and bounds |
| --- | --- |
| baseColor | Linear material/map/vertex/dye RGB, finite components in [0,1] for this qualified profile |
| metalness | Actual material metalness, finite [0,1] |
| dielectricF0 | Three Standard's constant RGB 0.04, kept separately from the metallic blend |
| blendedF0 | mix(dielectricF0, baseColor, metalness) |
| F90 | Three Standard's constant 1 |
| diffuseContribution | baseColor*(1-metalness) |
| roughness | Final source getRoughness output, including geometric derivatives, in [0.045,1] |
| N,V,L | Normalized vectors in a common basis; N is the final mapped/flipped shading normal, V points toward the eye and L toward the light |
| DFG | Authored LUT sample at (roughness, clamp(dot(N,V),0,1)) |
| lightRadiance | Nonnegative finite source directional/punctual light color*intensity after any source light attenuation, before N.L |
| ambientIrradiance | Nonnegative finite Three context.irradiance, including the hemisphere; its material Lambert factor is applied inside the closure |
| environmentRadiance | Nonnegative finite Three context.radiance, already sampled/prefiltered and scaled by actual material environment intensity |
| environmentIrradiance | Nonnegative finite Three context.iblIrradiance; EnvironmentNode already multiplies its diffuse environment sample by PI and material environment intensity |
| AO | Actual material ambientOcclusion input [0,1], not directional or cloud shadow attenuation |

The shader functions receive explicit f32 values; admission must validate/map the
actual producers. These inactive arithmetic functions do not clamp or replace
invalid producer data. Internal clamps and constants match source operations.
The source grade/exposure is applied later, outside this linear closure.

The direct path removes dielectric Fresnel F from diffuse, not the blended
metallic Fresnel. Direct specular uses the separately qualified source GGX BRDF
with blendedF0 and multiplies by `1+blendedF0*(1/(DFG.x+DFG.y)-1)`. This direct
multiple-scattering compensation runs even with no environment texture.

Single/multiple-scattering terms are computed separately for dielectricF0 and
baseColor (the metallic path). The source average Fresnel uses the literal 0.047619,
not a substituted exact 1/21. Ambient diffuse energy removal uses the dielectric
single+multiple scattering. IBL specular mixes dielectric/metallic scattering by
metalness, while IBL diffuse again removes dielectric energy. The environment
irradiance is divided by PI exactly once in that path. AO multiplies indirect
diffuse and applies the source view/roughness-dependent specular occlusion to
indirect specular; direct terms are unaffected.

The source tree currently has no scene.environment, environmentNode or envMap
assignment. The inspected ordinary Rocketbox Standard path therefore supplies no
IBL producer. The helpers explicitly test zero environment input, with exact zero
IBL output. Nonzero environment test values qualify the arithmetic only; they do
not authorize adding native environment illumination. The hemisphere remains a
separate real source light and its energy removal must still run. Source street
reflection uniforms and custom car reflections are separate consumers.

## Authored DFG resource and readiness

Three187 uses `nodes/functions/BSDF/DFGLUT.js`'s authored 16x16 RG16F data (4096
precomputation samples per texel per source comment). It is not the older analytic
DFG approximation. `rust/shaders/dfg-rg16f.bin` preserves all 512 half values in
little-endian row-major order, x=roughness and y=N.V. Logical payload is 1024 bytes.
All bits are finite, nonnegative and include the source subnormal values.

The actual source DataTexture uses RGFormat/HalfFloatType, clamp-to-edge U/V,
linear min/mag filtering, no mip generation, and flipY=false. The texture node
does not flip an ordinary DataTexture on WebGPU. CPU sampling evidence uses
pixel centers (`uv*16-0.5`), clamped texel indices and bilinear filtering. The
actual DFGLUT callback supplies the coordinates and constructs the actual source
DataTexture; no hardware texture sampling is claimed by these CPU cases.

Before a live shader can consume these functions, the integration owner must
approve the shared lighting layout, bind this retained RG16Float texture and
clamp-linear sampler, check actual device/profile filterability and limits, and
prepare every required family pipeline/bind before Ready. It must account for
the 1024 logical GPU bytes and any retained CPU data. No first-use allocation or
per-frame pipeline/resource creation is acceptable. Native device sampling,
lighting/grade coherence, world/actor family dispatch and device recreation are
still integration gates. The authored table is static; it is not regenerated or
uploaded for every material or frame.

The copied LUT and translated helpers retain the Three MIT attribution. The exact
installed license is in `rust/licenses/three-LICENSE.txt`; retain that notice with
distributed copies of the data/code. The README's existing Three credit remains
unchanged. The fixture records the license and source hashes.

## Evidence

`scripts/rust-reference-material-closure.mjs` extracts and executes the actual
source methods/TSL callbacks with a numeric CPU-node adapter. It executes the
start method's actual DFG/scattering statements and all actual relevant direct,
indirect and AO methods with unsupported material extensions disabled. Nonfinite
oracle values fail the exporter before JSON serialization. No reimplementation
of the closure generates the expected values.

The 3249 cases cover four base colors, dielectric/mixed/full metalness, five final
roughness values, six viewing angles including grazing, three light angles
including below the surface, three AO values, and explicit zero environment
controls. Tests execute the actual inactive WGSL helpers through the bounded
Naga IR evaluator and compare all split energy terms at 2e-5 relative-plus-absolute
tolerance. The existing actual WGSL GGX helper supplies the BRDF. The test-only
interpreter adds function-call and mix support and continues to fail unsupported
operations. It is not a GPU or shader derivative emulator.

The 64 CPU sampler cases include texture borders, centers and between-texel
positions (2e-6 absolute tolerance). Tests compare all 512 authored half bits and actual source sampler
state. Strict render Clippy and the shared Wasm compile check pass. These results
do not qualify hardware texture filtering, native visual output, environment
generation, material extensions, performance or complete Stage 8/browser release
acceptance.
