# Inactive shared lighting preparation

This slice prepares retained resources only. It changes no active material,
pipeline layout, draw binding or illumination. CameraUniform remains 80B and the
existing world/actor/hatch/avatar APIs remain intact. Full LOOK/HDR output grading,
fog/dome, shadows and family lighting admission are separate work.

## CPU/source identity

The complete source `src/clouds.ts` map was executed independently on Node 24.22.3
(V8 13.6.233.17-node.63) and a blank Chrome 158.0.8127.89 page (V8 15.8.62.31) with
GPU and software rasterizer disabled. Both actual Three187 DataTextures produced
the same 65536 bytes. SHA256:

`2c1846a1f8f0a7ab19aedb4d8160615d152166dbd2bb8701fd1395d7ab7fb396`

`scripts/rust-reference-clouds.mjs` records complete source/core hashes, engine and
platform metadata, source sampler state and the entire Node byte oracle. The
runtime `assets/cloud-r8.bin` stores the matching reference-browser bytes. No Rust
noise generator or engine-dependent transcendental resolver is introduced.

Source map construction uses seeded u32 LCG arithmetic, Float32 lattices and
rank values, floor/round and stable sorting. It calls neither Math.sin nor
Math.random. LCG integer multiplication stays below 2^53 before the source's u32
conversion. Even so, full Node/Chrome bytes were compared rather than assuming
cross-engine equivalence. This evidence is map-specific; it does not resolve the
separate appearance Math.sin gate.

## Resource/API contract

`LightingUniform::from_snapshot(&SourceLightingSnapshot) -> Result<Self>` creates
the sealed 128B packet. Its eight vec4 fields contain sun direction, sun radiance,
final hemisphere sky, final hemisphere ground, pre-tune SKY_REF, STREET_REF,
cloud UV/strength/span, and exposure/night/dark/window occupancy. Direction/color
padding is zero. No LOOK matrices or complete output-grade inputs are packed here.

Finite/representable float, normalized direction, nonnegative linear radiance and
source scalar bounds are checked. The packet rejects unsupported negative tune
radiances. Cloud UV 1 is accepted after f64-to-f32 conversion: a source double just
below 1 legitimately rounds to 1, and repeat sampling preserves that boundary.
Negative exposure remains the actual source curve-bypass signal. There is no
fallback snapshot or clock read in packet construction.

`Renderer::prepare_lighting(&LightingUniform).await -> Result<ReadyLighting>`
validates the device/profile limits and actual adapter format capabilities before
creating the following immutable resources:

| Resource | Source state | Logical GPU bytes |
| --- | --- | ---: |
| Uniform | 128B, one retained UNIFORM/COPY_DST buffer | 128 |
| DFG | 16x16 RG16Float, exact authored half bits, clamp-linear, one mip | 1024 |
| Clouds | 256x256 R8Unorm, actual source bytes, repeat-linear, one mip | 65536 |
| Total | Source samplers/layout/bind retained; backend overhead excluded | 66688 |

Both textures are linear data, with no sRGB transfer, mip generation, flipY or
anisotropy. The data/samplers match the actual source DataTextures. Uploads read
immutable compiled data directly, with no per-preparation Vec decode/copy. Static
logical source payload is 66560 bytes shared by the process, separately from GPU
residency; this is not a claim about linker padding or executable file size.
Preparation payload is 66688 bytes including the initial uniform. Backend handles,
descriptor allocation and staging overhead are not counted as logical texel bytes.

ReadyLighting retains a private per-Renderer Arc owner, both textures/samplers,
the uniform, bind and layout. `install_lighting(ReadyLighting)` checks that owner
before replacement. An old device/Renderer packet cannot be installed in a new
Renderer. `lighting_uniform(&LightingUniform)` requires prepared/installed
resources, revalidates the packet and writes exactly 128 bytes once; it allocates
no application geometry, texture, bind or pipeline. Profiling upload accounting
records that write. The LIFO error-scope pop futures are both obtained before
awaiting either, preserving the native Send preparation contract.

The resource layout is reserved for future group 3: uniform binding 0, DFG
texture 1/clamp sampler 2, cloud texture 3/repeat sampler 4, all fragment-visible.
Ready exposes its layout/bind for later coherent renderer wiring; this slice does
not bind it in a render pass or compile a consuming pipeline. Native hardware
preparation, owner-mismatch rejection, texture sampling, update/recreation and
future family pipelines still require the integration owner's device checks.

## Family/Portable audit

| Existing family | Existing slots | Later group 3 integration |
| --- | --- | --- |
| FlatLit world | Camera 0 | Explicit empty slots 1/2 |
| Unlit tunnel finish | Camera 0, texture/sampler 1 | Empty slot 2; preserve source unlit behavior |
| Generic atlas actors | Camera 0, pose/vertex textures 1 | Empty slot 2 |
| Formed Phong hatch | Camera 0, car/plate 1 | Empty slot 2; retain Phong closure/glazing behavior |
| Canopy | Camera 0, pose 1 | Empty slot 2; retain Lambert wing/unlit LineBasic cords |
| Detailed Standard avatar/phone | Camera 0, pose 1, material 2 | Existing 3 slots + shared 3; keep phone Lambert |
| HUD | Screen resources | Display/HDR ordering separate; no source light consumer |

Worst current avatar aggregate needs 4 groups, 4 fragment uniforms, 4 fragment
textures and 3 fragment samplers. The generic actors' two float atlas textures are
vertex-visible, independently within the per-stage texture limit. Lighting's
group has 5 entries; two avatar vertex streams plus 4 groups require the combined
limit 6. The device validator checks these bounds, uniform 128/max buffer 128,
texture dimension 256, one layer, and at least 3 non-sampler descriptor entries.
Actual family validators still own the large pose/vertex limits. The D3D12 live
descriptor pool is device-wide: this local preflight does not reserve all other
families' descriptors; actual scoped resource creation must also succeed.

Current native and Portable limit profiles pass these CPU checks. Real adapter
RG16Float/R8Unorm filtering plus TEXTURE_BINDING/COPY_DST support is mandatory;
unsupported formats fail explicitly. No unfilterable replacement or analytic
DFG substitute is selected. Portable-shaped checks do not establish browser
device execution or browser release acceptance.

`Renderer::retained_buffer_bytes()` includes the installed 128B uniform.
`Renderer::retained_texture_bytes()` includes every currently retained scene
texture, including the 66560 lighting bytes. Named lighting buffer/texture/total
accessors are **already included** in these aggregates; do not add them twice.
Actor-only texture totals retain their prior scope. Uninstalled Ready resources
remain preparation-owner residency until installed/dropped and must be tracked
by that owner if multiple prepared bundles overlap.

## CPU checks and remaining gates

Tests compare all source cloud bytes, sampler state, uniform layout/content,
finite/float-boundary failures, low-limit/format rejection and Send preparation.
First/reordered 4096 source state + uniform packet constructions allocate zero
heap blocks. This counter does not measure wgpu's internal staging allocations.
Strict render Clippy and shared Wasm compilation pass. No GPU or native game
scene was run by this lane; the only browser work was the authorized blank CPU
source oracle. There are no performance claims or complete Stage 8/release gates.

## Native device and host input checks

Streamed native readiness now prepares and installs this bundle before the first
presented frame. The host copies actual Clock.t modulo86400, the unrounded owned
season day, actual weather cloud/mist/cover/flash and current street/overhead view.
Cloud drift reads independent monotonic process time. It never derives weather
or time from a render frame count. Each inactive-path refresh packs and writes
one 128B frame uniform. The explicit native `--source-lighting` profile instead
uploads a coherent Lighting128/Grade48 pair during its HDR draw; see
[base lighting](rust-base-lighting.md). The bounded Stage 2/3 baseline keeps its
previous resource path.

`node scripts/rust-lighting-gpu.mjs` executes the real Renderer on the RTX 5060 Ti/
Vulkan driver 621.40. It rejects an update before installation and a foreign
renderer bundle, checks exact resident deltas, submits 257 updates, drops the
device owners and prepares again with Portable limits. The correct total is
128 uniform bytes + 66560 texture bytes = 66688 logical GPU bytes; an initial
test assertion transposed the texture total and was corrected. The renderer's
accounting and source payload were unchanged.

The integrated avatar scene passes 2,581 ordinary control steps and 12 captures,
including all three views, moving clock/weather inputs, timed seating/driving/
exit and a real phone idle successor. Its lifecycle mode passes resize, minimize/
restore and complete suspend/resume GPU recreation with both avatar and lighting
resources ready. Native/render strict Clippy, affected CPU tests and shared Wasm
compilation pass. These correctness checks allow other CPU builds and are not
FPS or performance evidence.

The new aggregate texture counter covers Renderer-owned scene assets. Native
surface/depth/capture targets remain separately owned and overall GPU allocation
is still recorded by the allocator report. Named lighting line items are already
included in buffer/scene-texture totals. Static executable table bytes are not
reported as a new per-instance heap copy. The optional base-lighting profile has
separate device/target/output checks. Full family effects, transparency parity,
postFX and browser device/release acceptance remain open.
