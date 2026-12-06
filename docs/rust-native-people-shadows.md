# Native people's shadows

Source's existing `people: "full" | "simple"` preference now reaches Native's
FigureKit sun caster. The ordinary Shadows page uses the Source chips “Their
own shape” and “Simple”, with the same keyboard/controller/published-HUD pointer
commands and opaque-compatible `graphicsCustom` persistence. Unsupported stored
values remain unsupported; whole presets and Auto remain gated.

Simple is the exact `figures.ts` standing shape: six vertices, eight triangles,
raw authenticated FigureKit bounds, Source f64 construction and final Float32
coordinates. It shares the accepted 160-byte instance records and figure-size
transform. It changes neither visible geometry nor animation/identity/counts.
Fallback mounted figures use that same stream. Detailed M013/foreground and
occupied character packets keep their own full silhouettes; cycle bodies and
lamplight are unchanged. Eye/TPV override Simple to full as Source does.

Native cold/recovery preparation creates the complete caster alongside the
existing people kit. The same 512 MiB World carve pays 120 B current geometry,
120 B candidate and the complete 120 B immutable upload. The typed CPU carve
includes both optional owner headers, the 120 B shape, and actual cold
module/layout/descriptor scratch. There are no new per-frame arrays, Queue
writes, world queries, textures, AA recipes or actor banks. GPU buffer status
includes the real retained geometry; the existing sun receipt reports its
effective full/simple mode. Mode and street-view changes invalidate the actual
sun-map cache even during pause, using its existing owner/time/camera inputs.

An ordinary edit requires the current authenticated caster, quiescent existing
graphics owner and valid cached Effective comparison before persistence. Busy
or missing owners refuse without rewriting preferences. Device recovery
reprepares the saved choice through the same producer; held accepted instances
remain the only input. Browser preparation remains an explicit separate gate.

Existing affected checks: World `figure_parts` authentic source/foreign-owner
case (exact Source geometry bits/order), App persistence and localized Settings
chips, and `every_coherent_family_shader_validates_without_gpu` including the
actual stand-in WGSL. The existing first-person Settings observer cycles both
chips and captures paused overhead/Eye/TPV with genuine sun-coverage readiness,
then checks preference retention through its existing recovery phase. Worker
parser/source checks do not qualify compilation, actual fit or device views;
those remain Root's combined gates.
