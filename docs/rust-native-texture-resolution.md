# Native Source next-start texture resolution

The process captures Source textureQuality.ts savedHalf once from canonical graphics/graphicsCustom at startup. Lowest requests Half; other fixed tiers request Full. Custom only requests Half for its actual textures:"half" member. Unknown Custom values remain opaque and start Full, as Source does. Settings writes only canonical graphicsCustom.textures (and switches graphics to Custom); active Renderer images stay frozen through save import, map publication, lazy preparation and GPU recovery. Full presets/Auto stay gated.

The shared GPU policy applies only to actual TextureLoader pictures with width>256 and height>1, using Math.round(width/2), Math.round(height/2), encoded premultiplied RGBA linear resizing before existing mip generation. Original authenticated decoded CPU images and CPU mip caches stay FULL and retain their existing charges. There is no second full resized CPU image. One same-Cache TemporaryCpu loan prepays the exact 5,520-byte row; all rows are submitted before the family's existing Queue acknowledgement, and ALL submitted bytes are billed by its original full-image current/candidate/upload allowance. Current plus candidate row loans coexist honestly. Typed row/mutex/loan, policy and simultaneous preflight-plan headers are included in POLICY_CPU_BYTES; the extra retained Settings line/cache strings are included in the Native metadata carve. Rows are unlocked before any await. The sealed upload plan validates source length, target limits and row capacity before GPU scopes/allocation. Future eligible wider pictures explicitly refuse before writes; they need a new measured row quote.

All original full GPU/Queue admission ceilings remain conservative reservations in the same 512 MiB World envelope; none is increased. Actual installed texture byte getters now derive dimensions/mips from handles, including shared strips exactly once. Half mip helpers use the same literal Source mip shader/format, with their temporary 16-byte mip uniform covered by the original full-chain allowance. Service preparation additionally checks the actual current/old+candidate/complete upload quote before allocation. Full CPU-chain upload paths for tunnels, fine fences and service liveries remain unchanged.

| Installed image | Full GPU bytes | Half GPU bytes | Half base Queue payload |
|---|---:|---:|---:|
| Cloud | 17774400 | 4443600 | 4443600 |
| Asphalt / setts / mosaic each | 5592404 | 1398100 | 1048576 |
| Mosaic relief | 3145720 | 786424 | 589824 |
| Plaster | 2184520 | 546120 | 409600 |
| Facade masks | 6291448 | 1572856 | 1179648 |
| Shops / passage each | 5592404 | 1398100 | 1048576 |
| Reflection strips | 4893340 | 1223324 | 917504 |
| Furniture / bark / upholstery each | 1398100 | 349524 | 262144 |
| Fine fence | 6291448 | 1572856 | 1179648 |
| Tree leaves | 4194304 | 1048576 | 786432 |
| River banks | 8388608 | 2097152 | 2097152 |
| Tunnel wall / soffit each | 4194300 | 1048572 | 786432 |
| Fire livery | 2796204 | 699052 | 524288 |
| Ambulance livery | 11184812 | 2796204 | 2097152 |

Queue figures are logical submitted image payloads, not driver heap/RSS measurements. wgpu-core 30.0.2 may internally pad copy pitch. The original FULL family staging reservation is kept rather than replacing it with one-row credit or claiming a driver-memory gain.

Exempt origins remain unchanged: ImageBitmap/GLTF/KTX2 model images, the canonical 144-layer facade Canvas/DataArray atlas, generated/Data/Canvas maps (mosaic far bank, grit, signs, registrations, instruments, VAT, noise, grass/litter and fence/hedge canvases), and Charles stone's ImageLoader. In the mapped fence bank only the genuine street-fences photograph uses TextureLoader. Native currently has no installed Source ironwork photograph, rocketbox/crowd photograph, Hradcany night image or orthophoto consumer; these required presentation families remain explicit gaps, not fabricated Half support.

Source's later webgpu.ts TextureLoader replacement bypasses textureQuality.ts resizing. This Native slice intentionally implements the stated textureQuality.ts rule; it does not edit TypeScript or claim browser parity. The browser adapter now connects this same intended policy with its own immutable page-start capture and Source Cache row; browser cold sizing and recovery acceptance remain separate (see rust-browser-texture-resolution.md).

The existing rust-first-person-check settings route now toggles and restores the requested choice, verifies canonical persistence plus unchanged active image sizes, and compares actual cloud dimensions (2760x1610 or 1380x805). Its existing recovery phase checks the same captured policy/size. A Half cold-start run of that same route is needed to qualify actual Half images; compile/source checks are not device acceptance.

Checks in this lane: affected Rust parser and existing observer syntax/source contract only. Coherent Native/default/Wasm declarations, affected canonical preference/settings/threshold cases and actual Native Eye/TPV/top/recovery are pending Root's combined batch. No worker Cargo/link/GPU or performance run.
