# Authentic Native Charles Bridge arches

Uses Source `bridgeArches.ts` and the real 1,508,416-byte `charles-arches.glb` (SHA256 `31deaa1dc0d36180d46ea2d631e175960f3e774c555878794483726baf75f50a`). All four named vault groups 1–4/5–8/9–12/13–16 remain: 20,079 indexed vertices, 11,081 triangles, actual normals/UVs/normalized 16-bit vertex colors and 633,977-byte embedded 2048×1024 JPEG. Material remains double-sided, opaque, nonmetal sandstone with roughness 0.89, using the existing Native Standard closure, Source fog and sun receiver/caster.

Placement follows Source `statues.placeBridge`: original map bbox gate, actual projected ARCH_ORIGIN 14.410235/50.08661/east direction, rotationY, root 180−datum, and all Source pier outline extrema plus 18m. The generated 143-point placement artifact is checked against the actual Source JSON by `node scripts/rust-prepare-charles-arches.mjs --check`; it is metadata, not replacement geometry. No TileId/unsigned-grid assumptions are introduced.

Main preserves Source street-view and distance-to-bridge-bounds<400m visibility, lazy preparation and 60-second retry. Paid bounded read/decode owns the real map pin; stale epoch/map/serial results cannot publish. CPU source/map ownership remains across GPU recovery. GPU data is installed only after complete validation/polling; both error scopes pop in LIFO even after a fallible mapped upload. Retired/replaced map owners clear the old bank. Installing/removing arches invalidates the existing sun-map cache.

The immutable geometry/texture bank has separate Source-MSAA and single-sample color pipelines. `Ready::draw(pass,camera_bind,atmosphere_bind,matrix,samples,stats)` performs each pass's own four-group frustum check, with no remembered main-camera visibility or camera-buffer writes. River mirrors can reuse those exact buffers with their own camera/atmosphere; the actual reflected pass remains its owner's follow-on. Arches are opaque before transparent river water. Source arches have no cutaway override. Sun depth uses the existing current-caster contract.

## Resource admission

Geometry is 1,096,764 GPU bytes. The actual atlas mip chain is 11,184,812 bytes; material 16 bytes gives 12,281,592 retained. The complete old+new+Queue+mip overlap is 32,951,796 bytes, within a 32 MiB static reservation subtracted from the existing Streaming 512 MiB GPU envelope. No GPU/cache/Scene cap rises. The private CPU wrapper/source metadata envelope is 16 KiB plus the exact Native State header in the existing cache admission. Two Ready headers plus 143-point metadata are compile-time checked inside it.

Before read/decode, Native reserves 64 MiB preparation +two bounded 2 MiB input allowances +the real retained map index; old map/input owners drop before shrinking that same credit to actual vector/JPEG/Arc capacities. GPU preparation separately reserves 48 MiB before JPEG/output/shader allocation. The retained source is about 2.2 MB; `retained_bytes/peak_bytes` and the focused actual asset test report exact Rust capacities. These are payload/header/cold admission invoices, not allocator/driver RSS measurements. Other required tile content still must fit its existing remaining budget.

## Focused checks and ordinary view

Owner checks are coherent private five-source and Native feature/default/test metadata, exact asset/placement preflight and script syntax; no Cargo, game linking, GPU or performance claim. Args/logs are ignored in `.codex-attachments/charles-arches`.

Warm existing Source crates after the combined release graph is ready:

- World `--test charles_arches actual_charles_arches_preserve_all_vaults_colors_map_frame_and_cold_invoice --ignored`.
- Render `--test charles_arches charles_arches_actual_standard_color_shadow_shader_and_joint_upload_are_bounded` (Naga +actual layout/invoice).

Use the existing ordinary route: `node scripts/rust-street-lamp-smoke.mjs --charles --arches --binary=FILE`. The real Na Kampě walk remains; the optional hook adds actual arches day/night eye/third-person views, Source overhead-hidden check, paused GPU recovery and same-position fresh Source foot restore. It uses the existing isolated noon/night save seed, not invented actors or poses. Screenshots/counters and model/map ownership are recorded; device/visual acceptance remains open and Root-serialized.

This completes visible authentic arches, not the remaining slab/pier/parapet/Nepomuk/statue family, new physics geometry, full river mirrors or browser asset adoption. Those remain explicit required follow-ons.
