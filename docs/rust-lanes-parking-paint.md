# Source lane, arrow and parking paint

This completes the Source `ground.ts roadPaint`, `turnArrows`, `bayLines` and
`parking.ts kerbPaint` consumers in the existing funded Native ground recipe.
It does not place parked actors. That separately owned producer retains its own
same-ticket land/posts/no-parking/neighbor/shade admission.

The builder uses authentic street IDs, direction, width, surveyed kerbs, parking
orientation, lane count, surface, speed and name. Source road-class gates,
cobble/tram exclusions, two-way duplicate order, one-way lane placement and
same-level road-mouth clipping remain intact. Dashed lines restart per polyline
and carry their phase through bends. Original streets feed junction arrows and
kerb rows; clipped level spans feed the local ground's dividers and bay sides.

Map-wide turn rows come from the already bounded/coercing traffic-sign reader.
Only its original ordered UTF16 turn rows survive the cold decode. The same
map-wide TileSources owner retains and charges them; the raw JSON and unrelated
sign/point/direction owners drop before ordinary tile construction. A genuinely
absent optional asset produces Source's null-sign/no-arrow result. Unknown IO or
resource failure refuses the requested source owner; it is not guessed empty.
The actual immutable traffic-sign bytes have a digest, carried into paint status.
Historical manifest-only decode wrappers explicitly lack this new source receipt.

Parking bay outlines use Source `areas.parking`, not the parked-car `lots`
fallback. Sections are decoded once with the World's metadata and retained in
its existing decoded metadata allowance; they share the parking input DTO.
First-match zone polygons and holes, the original outer-ring average, blue RES,
white dashed MIX/VIS, plain unzoned bays, tile-cut suppression and street-facing
sides match Source. Kerb rows retain the actual Source offset/driving-path length,
divided-road veto, mapped-area exclusion and five-metre crossing exclusion.
Unknown category strings do not silently become unzoned white paint.

Bridge paint remains in its already-connected `static_tram/decks` owner with
its exact deck-track selection. New tunnel lines use the same existing Source
`tram_level_lines` selection and the
actual declared, unmasked sampler with its existing ramps/grades. They are never
lowered to terrain. The Source tunnel paint floor offset is retained. Ordinary
terrain lines reuse the same step cuts, refinement, road depth and tile-edge
finish as courts/crossings. Geometry is render-only; a production assertion
checks the physical-source receipt before and after the complete family.

The old material indices 0..24 and roles 0..10 remain unchanged. Lane, parking
and arrow paint append indices 25/26/27 and roles 11/12/13; the vertex remains
44B. The existing paint shader, weather/light/relief resources and 48B asphalt
frame are reused. True strip widths are .13/.15 metres, held by the established
overhead rule. Arrow polygons retain their real width. There are no new textures,
uniforms, per-object bind groups or frame clocks. Six extra pipeline handles
(current plus candidate) are prepaid through the existing Native Streaming CPU
admission permit; the existing dynamic three-copy shader-source invoice grows
with the actual source text. Opaque backend RSS remains unqualified.

Worker admission prepays bounded source/clip owners plus a 16MiB complete
procedural scratch envelope. Every vector grow checks its exact typed old/new
allocation before reserving; dashed temporary storage must fit beside the held
source output. The same 20M work counter covers decisions, sampling, finishing
and held-width projection. Each finish uses at most the existing 32MiB phase
allowance and actual remaining worker credit. Complete output stays within
4MiB; staged chunks, old/current/candidate and largest Queue upload retain the
existing page/Cache admission. Oversize/cancel leaves old ready geometry intact;
no rows are clipped to make an owner fit.

Focused evidence uses only actual Home tiles 1_1 and 2_1. Source observation
produces respectively one divider run/five arrow polygons/eight RES plus fourteen
MIX parking runs, and zero dividers/arrows/seventeen RES plus ten MIX plus one
unzoned run. This observes the actual TS functions; it does not claim that the
Native World or device has already executed successfully. Source hashes, exact
walking edges and current points are retained by the ordinary observer.

`scripts/rust-route-smoke.mjs --road-paint-check --seed-profile ...` extends the
existing ordinary Home Foot route. It reaches real WalkingWay segments near an
actual arrow and a mapped parking line, captures Eye/third/overhead with real
material/draw witnesses, returns to its starting geography/heading, then uses the
existing GPU/Source save lifecycle. No teleports, invented connectors or surface
waivers are added. Actual World/Naga execution and view acceptance are Root's
combined checks.

Focused Root filters:

- `source_dash_phase_bends_and_cancellation_remain_exact`
- `mapped_bays_preserve_tile_cuts_and_street_side`
- ignored `actual_home_lanes_arrows_parking_same_floor_and_physical_receipt`
- `actual_lane_parking_arrow_shader_and_old_tags_remain_complete`
- the existing sports and crossing finish/shader filters

This closes these procedural paint families only. Whole traffic-sign models,
parked-actor population, other World breadth and performance qualification remain
separate requirements.
