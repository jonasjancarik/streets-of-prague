# Private native stone comparison

This is an isolated, uninstalled candidate for source stone kinds 2–4. It is
not complete-wall readiness: all 17 source kinds and sidecars remain retained,
and the two zero-stone packets have no draw capability. No coarse wall can be
hidden through this API. Source Lambert, plaster relief, grime/contact/wet,
sky AO, cutaway, cloud attenuation and depth fog are evaluated together. Local
lamps, geometric shadows, other 14 kinds, auxiliary facade details, production
camera/sun producers and host Depth32Float admission remain separate gates.

The source reference and policy were frozen before this candidate. The reader
checks the complete gzip's 45,014,762 decoded bytes and SHA
`db616652a00dbcf6690de577dc8465d4d4506bccd2484d0f8ef42ce081622b6b`,
all 130 images, 43 independent source CPU grades, 18 WGSL programs, active
uniforms and provenance. It retains raw packed projection/view/sun bytes,
including signed zeros; stale Mesh normal/modelView fields are not inputs.
Both actual captured normal matrices are identity in this bounded profile.
The family-only 320-byte transform binding preserves separate projection/view
products and view/world normal roundtrips. Its 160-byte identity suffix is
immutable; the 160-byte hot prefix plus separate StoneFrame32 are updated.
Existing Camera80 and shared group3 layouts stay unchanged.

All nine pipelines, 114 geometry buffers, material samplers/binds, canonical
textures, targets/views, output pipeline and maximum readback buffer exist
before the first draw. Direct draw commands create no hot geometry resources,
bindings, pipelines or texture views. The candidate's source NOISE sampler is
repeat/linear/mip-nearest, LOD 0–32, anisotropy 1; it shares the canonical R8
texture but cannot reuse the cloud sampler's different LOD state. Plaster uses
the previously qualified literal nine-pass GPU mip path; every level's full
SHA must match the source before material preparation completes. The CPU mip
candidate is untouched.

Logical retained payload is 4,755,432 bytes (2,570,560 geometry, 2,184,520
plaster and 352 uniforms), plus shared resources counted once: 17,907,008
bytes. Complete immutable CPU packets reserve 16,543,552 bytes. New-family
limits are cumulative 16 MiB GPU geometry, 64 MiB complete CPU reservation and
64 packets; each existing complete CPU preparation also retains its checked
work/overlap bounds. Canonical decode retains 17,774,400 bank bytes and
1,638,424 plaster bytes, with 1,489,386 encoded input bytes overlapping. Existing
canonical decode regression envelopes remain explicit; no arbitrary WebP
scratch guarantee or general JSON heap ceiling is asserted. The committed
reference has a 64 MiB decoded-input cap; parsed JSON is a separate tool cost.

Per device the probe retains color targets 131,072 + 262,144 + 65,536 bytes,
262,144 readback bytes and Grade48. Depth is the actual source descriptor
Depth24Plus/usage23, 16,384 texels, LessEqual/depth-write, CCW/back culling.
Its physical storage/mapping is opaque and guarantees at least 24 depth bits;
matching descriptor does not assert matching browser/native physical precision.
Cold all-mip readback is temporary and separately reported. A replaced shared
generation, foreign owner/device or actual device loss rejects old Ready kits.
No one-use bundles or per-frame replacement resources are created.

CPU preparation only, from the integration checkout (all paths below are
examples; choose fresh directories and the actual built binary):

```powershell
$env:CARGO_TARGET_DIR=Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS='2'
./scripts/rust.ps1 run -p sop-world --example stone_reference_geometry --locked --offline '--' "$PWD/.codex-attachments/cache/stone-native-geometry-v1"
./scripts/rust.ps1 build -p sop-render --example stone_gpu --locked --offline
node scripts/rust-native-stone-gpu.mjs --plan --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry .codex-attachments/cache/stone-native-geometry-v1
```

Only the integration owner with the exclusive device correctness lease runs:

```text
node scripts/rust-native-stone-gpu.mjs --gpu-authorized --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry .codex-attachments/cache/stone-native-geometry-v1 --out docs/evidence/rust-stage8/stone-native-FRESH
```

The wrapper builds nothing, takes the shared exclusive game lock and releases
it on child completion/failure. CPU/GPU work has a 300-second in-probe session
bound plus 30-second GPU waits; the wrapper terminates its direct child at
360 seconds. Native and recreated devices each execute all 130 draws twice,
compare exact repeated raw pixels, and apply the unchanged every-pixel frozen
gates. Each completed job writes raw pixels and a receipt immediately. There
are no edge exclusions, percentage passes or tolerance changes. Output uses
the existing current grade helper into UNORM with one explicit OETF, against
the independent actual source CPU grade; this is not universal GPU postFX
qualification. A failed/incomplete run preserves partial artifacts and never
qualifies. The complete source bank exceeds the diagnostic Portable profile's
2048 texture limit, so Portable preparation must explicitly fail before GPU
allocation; this says nothing about actual browser limits. A terminal genuine
device.destroy test requires the actual Destroyed callback, a Result error and
old Ready rejection; panic is a failure. No benchmark or performance claim.

The isolated lifecycle probe conservatively charges both complete devices,
one target/readback kit, a checked 3 MiB cold mip readback cap and the 4-byte
mip uniform concurrently: 49,191,556 logical GPU bytes. The replacement shared
generation is dropped before recreation. This overcounts disjoint resource
lifetimes; it excludes opaque physical depth storage and driver allocation
overhead, and is not a general renderer/device memory measurement.
