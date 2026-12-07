# Detailed-car moving sky reflections

This closes the actual `src/webgpu/vehicles.ts` hero/coach-glass `skyAt` consumer
in the shared Native renderer. It adds no rear-view camera: Source door mirrors
use the existing gloss/environment material, and `src/mirror.ts` owns planar wet
street/water reflection.

Sedan enamel uses authenticated Source material code1; Sedan coach glass uses
its actual glazing range. Coupe enables this only on authenticated coach-glass
finish8, leaving its ordinary passenger glass and body coat unchanged. The sky
mix keeps Source's world-position sampling, smoothstep(.26,.67,ray.y), .01 gate,
clamp4 and enamel .075+.60*rim / glass .36+.52*rim, with rim to the fourth power.
Existing finish multiplication remains after the mix. An active Native probe
(`PROBE_AT.w`, including outside the local probe fade) takes precedence.

The dome and these two consumers call the same factored Source sky composition
and LOD0 sampling function. Existing accepted atmosphere, cloud bank, noise,
cloud movement, camera/world position and samplers are reused. The maximum is
four noise, four bank and two cloud samples on eligible pixels; this is added
Source shading work, with no measured performance claim. Base-lighting-only
profiles keep the existing coat without requiring atmosphere resources.

No geometry, frame uniform, image, layout binding, render target, pipeline count
or Queue payload is added. Native Streaming prepays the bounded fragment/header
and actual descriptor scratch formula in `sop_render::hero_sky::CPU_BYTES` before
kit preparation. Existing AA/soft-shadow/probe recipes retain their source module
and layout, including single-sample probe/mirror variants and recovery. Each
actual family validates all installed group descriptors against device limits
before allocation. On the portable path both unions are16 bound images (Sedan:
one pose +four material +eleven atmosphere; Coupe:three pose +two material
+eleven atmosphere). Unsupported devices refuse before preparation rather than
assuming a minimum profile is sufficient. Native capable probe adds its existing
CubeArray only through the established capability-gated adapter.

Ordinary demo: reuse the existing parked/wet-driving route and Eye/TPV/top weather
pictures. The genuine R178 station is car[-4194.040056554852,2213.1503418484826],
elapsed33.2833333333, with two formed-Sedan draws /three instances in
`1796640650584-28792/source-parked-owned-third.json`. High/probeOff is the moving
sky review; no spawn, pose injection or new scenario is needed. The existing
weather receipt now records installed consumers when actual detailed draws
occur, and explicitly leaves appearance review open. Old frozen executables
produce a null new-consumer witness rather than a false pass.

Actual interior150m probe coverage/positive appearance and positive seated-driver
wet-mirror appearance remain separate open device qualifications. This leaf
neither closes those gates nor qualifies a whole platform/preset or performance.


Affected CPU acceptance: six existing Render cases pass, including the complete
coherent shader census (actual soft/probe variants), GL300 fallback emission,
Sedan/Coupe material/pose contracts, installed-layout refusal and mapped water.
The real Native descriptor/header/fragment prepayment is41,022B (target-sized
formula, no texture/Queue bytes). The shared sky sampler helpers and arithmetic
are unchanged; the former camera-origin argument is now explicit, allowing water
and car world-position sampling without duplicate math. Actual device views,
recovery appearance and matched performance remain unqualified for this leaf.
