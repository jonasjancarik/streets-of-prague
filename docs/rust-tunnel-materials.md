# Source tunnel finish slice

The renderer consumes the independent `MaterialFamily`, sidedness and visibility
metadata prepared by `sop-world`. `FlatLit` remains the default. `TunnelWall` and
`TunnelSoffit` select shared texture bindings; two shared unlit pipelines handle
front/double sidedness. The existing 44-byte `Vertex` carries UV at byte 36,
shader location 3. Material tags add no per-vertex field.

The native host reads `public/tunnel-wall.webp` and `public/tunnel-soffit.webp`, then
awaits `Renderer::prepare_tunnel_finishes(&wall, &soffit)` before readiness and before
uploading any textured chunk. The renderer does not access files. Preparation is
explicitly fallible: malformed/animated/oversized textures, unsupported filtered
sRGB upload/sampling, missing anisotropy support and GPU validation errors fail.
Encoded input is capped at 2 MiB per texture; each decoded mip chain is capped at
8 MiB and the actual device dimension limit is checked before pixel decoding.
This is not Portable/browser release acceptance.

The source `src/tunnelFinish.ts` uses `MeshBasicMaterial`: the map is sRGB and the
material becomes white once loaded. The textured shader therefore returns the map
without normal lighting, vertex-color multiplication or the pre-load fallback
tint. TextureLoader defaults supply flipY, clamp-T, linear magnification,
linear/mipmap-linear minification and mip generation. The source overrides U to
repeat and anisotropy to four. Decoded rows remain top-first; shader V is inverted.
GPU storage is `Rgba8UnormSrgb`, so filtering reads linear colors and the sRGB
output attachment handles output encoding.

Mip generation matches the source Three WebGPU mip pass's bilinear sampling at
destination texel centers, in linear light before sRGB encoding. In particular,
three source rows becoming one sample the middle row, rather than averaging an
area. Device rounding and the actual sampler still require native visual checks.
Both shipped textures are 1024 by 768, with 11 mips each, totaling **8,388,600 GPU
texture bytes**. This is a payload/storage count, not a performance gain.

`retained_tunnel_texture_bytes()` reports actual retained texture levels separately
from buffers/actor textures. `tunnel_preparation_chain_bytes()` records the transient
decoded RGBA mip payload; the CPU chains are dropped after preparation. It does not
claim peak process/decoder allocation. The two texture bindings, sampler and two
pipelines remain resident across tile installation/retirement. Draw submission
only selects them using material/sidedness; visibility checks remain independent.
Texture decoding, mip generation, resource creation and binding creation are absent
from the draw path. Textured chunk uploads require prepared bindings.

`node scripts/rust-reference-tunnel-materials.mjs` executes actual source material
creation/view changes with a CPU TextureLoader stub. The fixture records before/
after colors, visibility, sides and exact texture defaults. Rust tests compare
that contract, decode both real WebPs, verify full mip dimensions/bytes/alpha,
linear-light/odd-size sampling, invalid inputs and capability errors. Naga parses
and validates the unlit shader and CPU UV layout without creating a GPU device.
Shared material/sidedness/visibility append, partition and earth-cut regressions
belong to the integration prerequisite.

The integration owner tags actual tunnel surfaces, reads assets, calls preparation
before native readiness, records diagnostics and checks actual pipelines and UV
orientation in overhead and eye-height/TPV scenes. No GPU run, native timing or
release/stage completion is claimed by these component checks.
