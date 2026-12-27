# Native CastleHorizon

The skyline uses eight survey views of the Hradčany ridge and a separate night floodlight photograph. The native renderer prepares all views during startup and device recovery. The skyline has no colliders and does not participate in shadows or mirrors.

The 165° camera looks north from the Újezd side. St Nicholas used to occlude the palace during the colour and depth bake. Packing later removed the church as foreground, leaving a gap in the ridge. In `pipeline/castle_horizon_bake.py`, use a 1,020 m near clip for that camera in both passes. The live church still draws in front. The other seven views keep their vertex, UV and index data.

## Actual inputs

The 1,040,756 byte `hradcany-horizon.glb` has SHA-256 `af98d5a6900313d05cdb64df846df1158fb529c33bf13380c46efd120fb1204e`. Its eight bearings are 0°, 45°, 90°, 123.6°, 165°, 215°, 265° and 315°. It has 19,760 vertices and 76,002 u16 indices. Keep signed quantized xyz, the original 0.05 node scale and normalized UV16. The GPU adds the view identity to each 16 byte vertex and uses a separate base vertex for each bearing. The embedded 2048 × 1024 WebP uses a top-left origin.

The 68,978 byte `hradcany-lights.webp` has SHA-256 `e75eb2bcaa7df7168f2ad5bfc23bfb6213e5053fc45c59fdb2b665783d9cbf15`. Only this 1024 × 512 RGBA texture is reduced to 512 × 256 on Half. Both canonical CPU images stay full size. The samplers use anisotropy 1 at all filter settings.

Use the existing exact MapIndex local projection at[14.40052,50.09077], horizontal east derivative for turn and180-reference vertical datum. Binding owns only Weak MapIndex. This is global Source skyline content: the origin lies outside Ujezd's indexed tiles, and no fabricated tile ticket or World readiness is needed. Actual Source geographic eligibility is retained.

Source street camera policy includes Photo/free detail>35 degrees; overhead has none. Camera facing/FOV, distance490..785 and2200..4800, murk .025...43, .91 strength, .008 cutoff, .39...61 bearing crossfade, .003 view cutoff, .004 light cutoff and exact two-view alpha weights remain. Tint is actual final hemisphere radiance*.30+sun radiance*.105; lights use the same Scene clock's dark*floodlightsAt. The former Native lamp formula is factored unchanged once and checked by the existing Source-rule test target. Same real sphere/frustum clipping, no synthetic perspective or floor query.

Draw in the existing Source HDR pass after opaque foreground and before near-car glazing: dayA(-20),dayB(-19), then additive lights(-18). Both variants are double-sided/single-pass, depth-test LessEqual, no depth write, fog, normal lighting or extra grade. The current Source output/post chain encodes exactly once.

## Paid ownership

The two original images occupy 10,485,760 bytes and the geometry occupies 468,164 bytes. The loader reserves 32 MiB before decoding and reduces the reservation after dropping the encoded input, JSON and temporary data. The final charge includes all eight views, the source images, the typed structures and their Arc headers. The renderer separately charges the assembled shaders and 64 KiB of descriptor and temporary space until upload completes.

For the ridge alone, full mipmaps occupy 13,981,016 bytes and geometry occupies 468,164. Including 144 bytes of frame data gives 14,449,324 bytes at Full or 12,352,172 bytes at Half. The full initial upload costs 10,953,924 bytes. Two temporary mip uniforms hold 32 GPU bytes until completion. Replacing a full ridge, including the previous image, a new one and the upload, peaks at 39,852,748 bytes. `castle_horizon/mod.rs` adds the separate tower, expanded frame rows and mip work to those figures. Both fit within the existing 512 MiB world payload budget.

Gpu drops Renderer before kit credits. Canonical source owns its CPU loan via Arc. Incoming Cache publication stages all image/kit/Queue funding and actual map binding first, then transfers on the actual Mvp commit. Failure/cancellation preserves the current owner. Recovery keeps full CPU recipes/accepted source clock and reconstructs the same family. No per-frame geometry/image allocation, registry, mover or RNG is added.

## Ordinary route and focused gates

Existing scripts/rust-lamp-post-smoke.mjs --castle-horizon uses the normal Ujezd foot approach and turns the real Eye/third camera toward the authenticated projected origin. The matching --shadows variant reuses its genuine Source noon seed; default reuses its pre-midnight night seed. Each bounded branch captures Eye/third/top and paused GPU reconstruction without replaying lamp contact. Default lamp/weather scenarios are unchanged. Public station is about 1.35 km from the actual origin, inside Source's full-distance region. Visual review must distinguish geometry/occlusion from mere submitted draws.

World filter actual_hradcany_complete_raw_catalogue reads the actual existing GLB. Render filter flood_factor_keeps_existing_source_native_lamp_bits checks old lamp bits. Existing every_coherent_family_shader_validates_without_gpu includes the actual CastleHorizon shader. Parser/source/asset census is local; declarations, Naga, runtime, fit and device/image review remain Root batch gates. Native-only scope; full browser content and Source AA/presets/Auto remain required. AA's 65-pipeline foundation is unchanged.
