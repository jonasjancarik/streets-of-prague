# Native retained minimap

This slice supplies real loaded streets and the active actor's heading to the
native display. Main integration and live visual/device qualification are separate
from these CPU checks. It adds no asset, network request, map loading demand or
save schema. Directions, police dots, map clicking and the stored minimap
toggle await their actual producers/UI; none is synthesized here.

## Actual mission goal input

`State::update_with_target(dt, show, actor, count, dpr, target, query)` adds one
optional actual `NativeMissionRuntime::target()` position. The existing
`update` overload delegates with None. Main owns this connection; use neither
streaming demand nor an offer/plan point as a substitute for the live step.at.
The target samples at the same source 12Hz look as the actor. Hidden updates do
not sample it, None clears it on the next look, and scene reset removes it.
Invalid/nonfinite or more than 16,777,216m relative target coordinates refuse
before advancing the look clock or replacing the retained target.

The source `main.ts:4098–4099` passes a job Satnav goal in green `#5ee6a8`.
This native connection uses the same style for the actual runtime target
directly; it does **not** claim a Satnav target/route producer. Source
`minimap.ts` projects north-up with `k=round(150*dpr)/1120`, keeps far goals at
`size/2-7*dpr`, and draws a radius-five CSS-pixel filled disk with a two-pixel
ink `#140d0c` stroke, after roads and before the player's arrow. The normal
round-map clipping and border remain. These geometry/style rules are implemented
in the existing minimap panel shader, with its native SDF antialiasing; no
Canvas pixel-equivalence claim is added.

`Frame.goal` retains target-minus-actor metres so changing only Frame.dpr for
an independent capture recomputes the correct marker position and edge clamp.
The previously unused last vec4 of the same 48-byte uniform carries goal.xy and
presence; no new buffer, texture, pipeline, graph scan or target allocation is
needed. A moving target changes only this fixed panel uniform, never the road
revision, road uploads or masks. `State.status().target` is the actually sampled
world point; `Renderer::minimap_status().goal` gives the diagnostic panel-pixel
offset at the current output DPR. The goal shader work is limited to the existing
150-CSS-pixel panel. No GPU timing or live visual qualification is claimed.

Focused CPU checks cover near/zero/cardinal/diagonal/far goals, fractional DPR,
capture DPR override, bounds/refusal, clearing/reset, existing road cadence,
zero allocations for 200 moving-target updates and unchanged road revision.
WGSL parsing/validation uses the existing device-free minimap check. Root must
still inspect the installed indicator in the real fare route.

The reference is `src/minimap.ts` at `a0deae5a`, SHA-256
`8992bf2d0a2405f1f6b346ae79853695f95e2fc170843b4c41a0a9503b84b806`,
and the minimap placement rule in `index.html`. The panel is north-up, 150 CSS
pixels across at top 58/right 12, with 560 metres from centre to edge. It uses
the source paper/ink colours, alpha, arrow polygon, border and shadow. The three
road widths are 1.5/2.4/3.2 CSS pixels, in thin-to-wide order with round ends/joins.
Streets use **raw edge points**, never the offset driving lane.

## Ownership and Main connection

`native_minimap::State::new()` allocates the retained numeric picture, staging
buffer and dedup table once. Main passes actual occupied Car position/heading or
Walker position/heading. `Navigation::minimap_edges` visits only known graph
receipts in the existing nearest-tile/source receipt order; it borrows edges and
counts missing receipts without cloning an Arc or claiming empty streets.

```rust,ignore
map.update(dt, show, Actor { x, y, h }, navigation.drive.count(), dpr,
    |centre, radius, builder| navigation.minimap_edges(
        coverage, centre, radius, nearby, |edge| builder.add(edge)))?;
renderer.update_minimap(map.layer(), map.frame(width, height))?;
```

The host handles a map error as a map diagnostic, not a Game readiness gate.
`status()`, `retained_bytes()`, `Renderer::minimap_status()` and
`DrawStats::minimap_draws` expose the state and retained resources. No call above
does file I/O. Use actual window scale factor (capped at two). Capture may override
the returned public `Frame.dpr` to one for its independent output size; this only
rerenders the retained picture at that ratio and does not change gameplay time.

Looks run at the source 1/12-second cadence. Hidden updates return before changing
clock/wait. The 3x picture recentres at an axis displacement of at least 252 metres,
on DPR change, or on a changed monotonic `DriveGraph.count()` after strictly more
than two seconds. Canvas dimensions round `150*dpr`, then use three times that
dimension for the road picture. Retiring a receipt alone does not increment the
source learned-edge count: stale cached streets can remain until a source rebuild
condition. The native implementation preserves that behaviour deliberately.

Missing receipts are diagnostic, and a known partial subset can build the map.
If no receipt is available or a bounded preparation refuses, the last good picture
remains; initial absence stays unavailable. These counts do not certify complete
geographic coverage. Missing/failed tiles do not trigger a new game demand or
freeze a player. The layer is copied numeric geometry, so retirement cannot leave
a graph lease pinned. `reset_scene()` invalidates the picture on page-equivalent
load/scene replacement. GPU recovery republishes the same CPU layer into a fresh
Renderer without resetting Game or the minimap's source clock.

## Retained rendering and bounds

The worker-free bounded builder admits at most 16,384 unique roads, 65,536
segments, 131,072 input references and two million charged builder operations.
It uses a fixed 65,536-entry serial table; every collision probe is charged.
Scratch clearing, point conversion and stable width-group scans are included.
Numeric positions are finite and bounded to 16,777,216 metres relative to the
picture centre before f32 conversion. Preparation refuses the entire replacement
on a limit, preserving the previous numeric picture. It never silently truncates
roads or changes graph order to fit. Retained CPU buffers/table are below 4 MiB;
actual vector capacities and inline owner size are reported by `retained_bytes`.

Pipelines, bindings, three 900x900 R8 masks, a 1,048,576-byte instance buffer and
192 bytes of uniform buffers are prepared cold. Road segments are rasterized
into a separate MAX-coverage union for each width; the three source alpha strokes
are then composited over the round background. This avoids darkening every
polyline segment joint. Masks redraw only for a new accepted road layer or output
DPR; actor/extent uniforms update only on a changed sampled frame. There is one
panel draw before the existing HUD, in both ordinary and source-display paths.
Analytical edge antialiasing and mask quantization are renderer choices, not a
claim of identical Canvas pixels.

The masks retain 2,430,000 texel bytes; buffer bytes are reported separately.
These are application resource sizes, not driver VRAM/RSS measurements. Driver,
pipeline and command-encoding internals are not included. Missing R8 filter/blend
capability exposes an unavailable map instead of blocking Renderer construction.
No texture/buffer/pipeline is recreated for an ordinary look, pause or map rebuild.

## Focused checks

CPU checks cover source twin/dedup/width order, raw versus offset points, hidden
clock and rebuild boundaries, DPR recentering, actual local Ujezd tile `2_1`,
missing receipts and retirement without Arc retention, whole-picture refusal on
the segment cap, and zero allocations during 200 ordinary looks/scheduled picture
refreshes after construction. WGSL is parsed/validated with Naga without opening
a GPU. Native strict affected Clippy and shared renderer Wasm compilation are
required checks. No game, GPU, playback, browser or performance run is claimed.

The integration scenario is the existing cold TPV walk/drive route across a
streamed boundary: verify actual streets and arrow at TPV/eye/overhead, sampled
heading and loaded-street updates, readable placement, pause, save/restore and
GPU recovery. Root owns that serialized device run and the resulting receipts.

## Connected native receipt, 1 December

Main now passes actual occupied Car or Walker pose, window DPR and loaded graph
receipts; scene load/reset invalidates the copied road picture and device recovery
reuploads it. A map error remains a map diagnostic. The connected Bike/Moto
receipt `1796080695551-44416`, binary
`05b60bf03efea93917be5d9c87475c74c107417a15c949c72ab507ec4386b0a0`,
passes real E dismount/remount, short riding/braking, pause, manual/menu/fresh
loads and GPU destruction/recreation with the map drawn exactly once in all
sixteen captures. The arrow follows the occupied cycle, then the actual Walker
after dismount. Pedestrian Eye is1.74988m above its genuine support. TPV, Eye and
normal overhead captures were reviewed for placement/readability.

The observed map grows from97 roads/278 segments to227 roads/696 segments as
real receipts arrive. Known/missing tile counts remain explicit (7/18 initially,
20/5 later), so this is not complete geographic coverage. The GPU retains
1,048,768 buffer bytes and2,430,000 mask bytes; CPU state reports3,145,976B.
The GPU bank rebuilds from that same CPU owner after device destruction.
The full streamed-boundary/recentring route, stored toggle, directions/goals/
police and matched complete-scene performance remain open. No audio or FPS
acceptance follows from this silent accelerated check.

The established route `1796081735686-18228` also passes the real streamed
`2_1`→`2_2` boundary and return, prepared facades/stone, GPU recreation, F10
pause/settings and fresh-process save/reload with the minimap connected. This
route stays within the252m recenter threshold; the source recenter boundary has
focused CPU coverage but no long-distance device receipt yet.

## Connected mission goal, 1 December

Source `6324c995` / frozen executable `f9ca9ccc…f1192d` passes the ordinary
Taxi offer/approach/give-up lifecycle at `1796120448697-47808`. All 16 captures
were reviewed. The waiting-person overhead capture visibly shows the green
goal at the actual runtime target, with matching world coordinates in native
state and the expected pixel projection. It clears after give-up and remains
absent through save/menu/fresh reload and GPU recreation; both processes exit 0.
The renderer retains its existing 1,048,768 buffer bytes and 2,430,000 mask bytes.
This is the direct job-target adaptation described above, not a Satnav route or
individual nearby-passenger appearance qualification. Real-time FPS/audio remain
open; the muted fixed-step run advances 104.47 unpaused seconds in 4.94 seconds
of step-command time, with no readiness yields. The downloadable `db256` preview
predates this marker.
