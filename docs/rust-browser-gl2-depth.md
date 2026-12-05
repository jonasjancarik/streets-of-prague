# Pinned GLES Source raw depth

This follows the c8 WebGPU motion slice. Browser materials now request the SAME glow+motion/no-AO post owner on both backends, using the existing real1x Depth32Float target. Readiness is still actual successful pipeline/target/Queue preparation. No glow-only fallback, fake float view or comparison-based depth approximation is used. B1/plain Source and Native post APIs/math remain unchanged; AO/full browser post remain required.

## Exact upstream and dependency boundary

The published naga30.0.2 crate archive is871,207B with SHA256 fd0dd362bf26c0ffdd143df6da66a25d287e196eff482f117771010b207ad163, identical to the existing lock checksum.156 copied files /4,685,338B (all151 src files, normalized Cargo.toml, build.rs, README and both licenses) were verified byte-for-byte against it before editing. UPSTREAM_SOURCE.json records every original file/hash. Only src/back/glsl/writer.rs changes upstream functionality. No registry mutation, version/feature/dependency addition or duplicate graph. The private root manifest adds workspace exclude vendor/naga and patch.crates-io naga path vendor/naga. Root owns actual lock reconciliation/builds. Vendor bytes are source distribution, not game resource/Scene credit.

## Lowering and limits

Only an actual direct-global, unpaired, single-sample, nonarray D2 Depth ImageLoad qualifies. The validated Naga global/bind layout and actual Depth32Float texture remain Depth; only its private GLSL declaration becomes ordinary sampler2D, and the original integer coordinate/LOD load becomes texelFetch(...).x. The same image-load bounds machinery is retained; read-zero remains a vec4 fetch/zero ternary with scalar extraction outside it. No filtering, interpolation, comparison, reprojection approximation or depth conversion. Comparison globals retain their original sampler2DShadow declarations and compare operations. Mixed raw+sampled/compare, unresolved image arguments, other dimensions/MSAA remain explicitly refused; this is the bounded actual Source post contract.

Naga reflection still returns the SAME image global with sampler=None. Existing wgpu-hal GLES maps that real Depth binding to its texture slot and BindSampler(None), removing any previous comparison sampler. texelFetch is exact integer access and ignores sampler filtering. The newly created scene depth texture has no comparison state; no extra sampler/texture/target/uniform/Queue/clock or geometry owner is added. Source's clamped texel and exactLOD0 remain unchanged.

Source material preparation uses the existing paid current/candidate/acknowledged resource owner, post uniform560B plus its560B Queue allowance and all current/candidate HDR/bloom targets. The previously paid accepted-post CPU recipe is unchanged; no game retained resource increase. Shader compilation remains in the existing4MiB cold permit. Source motion persistence, actual full-ID car recipes, held prefixes, pause/recovery and namespace commit semantics come from the connected c8 slice.

## Focused acceptance

The existing actual_road_pose_fallback_shaders_validate_and_emit_webgl300 loop now includes genuine Source High/Output motion modules, with actual entry compaction/reflection. It asserts the real depth binding(0,1), sampler=None, ordinary sampler2D, exact texelFetch/scalar result, unchanged shadow comparison declarations and same16 combined-slot limit. Existing coherent Naga families remain. No new corpus/framework. Same ordinary browser --source-world --materials --detailed --rapier --source-saves --settings --webgl2 route now requires actual prepared motion and uses its ordinary driving/settings/reload/recovery check. Missing motion no longer counts as this feature passing.

Lane checks: exact upstream archive/source census, writer and affected Rust/JS parsers, unchanged frozen Source shader/lock and source/diff checks. NO Cargo/link/Naga execution/GPU/game/performance run. Root must resolve the private path patch into its lock, run the focused actual shader/Native/Wasm gates, link and execute the real GL2 route before any backend/visual/fit/performance completion claim.
