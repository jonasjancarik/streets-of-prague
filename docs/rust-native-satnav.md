# Native map and Satnav

This is a NativeKnown local-street map and Source-derived Satnav. N opens a retained north-up map; a click chooses a point inside the actual Prague boundary and current map coverage. Enter confirms, K stops navigating and Escape returns. Arrow keys pan; wheel or +/- zooms. These keyboard controls are a native adaptation of the Source pointer map. The full Source MapLibre poster, MVT labels, building/POI layers and offscreen HTML marker are still open.

The map pauses simulation through the same actual paused modal policy as Source main.ts:2030 and 3276. It consumes driving/walking controls, preserves ordinary F5, excludes Photo, Metro, a phone dialog and recovery, and restores the previous pause state on close. It creates no car, person, movement, Clock, Wallet or RNG owner. Pointer commands use the same actual output-pixel transform and handlers as the mouse; diagnostic DriveRoute and WalkRoute remain read-only.

## Retained destination and directions

The selected point/name takes priority over an actual current mission target. Stop quiets the current job target until it changes by more than five metres. The Core port follows satnav.ts target priority, progress windows, replan delays, 25m driving arrival, pedestrian path/end checks and handoff eligibility. A missing graph/ground receipt is a typed hold; it never becomes a genuine no-route result or fake empty graph. A fully valid no-route result preserves the marker and ordinary player control.

Directions use the existing bounded drive/walk graphs and metadata corridor. The selected route retains the actual search output and graph receipts under the same 128MiB GraphBudget. The native adapter authenticates graph identities and current receipt revision before giving Shift an actual next edge. Manual A/D overrides the neutral route preference. Graph retirement invalidates guidance before the next controller step. Shift still outputs normalized ordinary controls to the existing sole mover; it is compatible with the later Rapier mover and is not an autonomous movement authority.

Walking directions use the actual NativeKnown foot access query and current support level. On-foot TPV/overhead retains Source's get-in-a-car card. Pedestrian Eye can show genuine foot directions; no ground or endpoint connector is invented.

The final pedestrian card also keeps Source `satnav.ts:421`: when a reached
walking line has less than 4m left, no further turn and the actual pin is still
more than 7m away, it says **Walk toward the marker** with distance to the pin.
It does not call the end of the available path the destination. That distance
comes from the same immutable navigation update input; the HUD performs no
ground query, connector invention, movement, arrival or mission handoff.

Genuine Core `Picked` and `NearestFootpath` arrivals now borrow the existing
ordinary HUD notice row (after urgent Fire/rental notices), in English/Czech.
Source's ordinary 2.6s notice lifetime uses existing consumed gameplay time:
pause, rendering and device recovery cannot replay or extend it. Scene rebind
clears transient notice/distance data while keeping the established live-goal
rules. Historical arrival counters remain diagnostic only. Both fixed fields
and the retained text buffers fit the existing prepaid 8KiB Satnav header, with
a compile-time layout bound; no new allocation, GPU resource or save field.

The minimap retains the actual line values, paints selected destinations blue (#6cc4ff) and job targets green (#5ee6a8), and draws clipped instanced segments ahead of the actual station. It keeps the established sampled actor/cadence and does not rebuild road masks for a moving route or marker. An active route adds two draw calls; the old no-route path stays one draw.

The world ribbon follows Source satnav.ts: WIDTH=2m, STEP=2.5m, CHEVRON=3m, FADE=14m, actual per-segment level height +.25m, unlit/fog-free transparent double-sided material and -4 depth bias. The literal Source 64x32 band/six-point chevron is evaluated procedurally with constant fragment work. The Source UI arrow offset advances from the existing update dt, independently of saved game time. Walking routes have no world ribbon, matching Source walkTo.

Only actual ready composed NativeKnown World heights are used. Missing terrain leaves explicit disconnected gaps; geometry never bridges a missing sample or uses zero-height fallback. A 16,384-sample preview cap retains the real first portion and reports omitted samples. It does not claim far-terrain completeness or add far GPU terrain demand. The Source 40m destination pillar/cone and HTML edge arrow are not included in this adaptation.

## Ownership and bounds

The selected point/name is live process state, absent from Source saves. Successful same-process loads keep only that value after proving the actual MapIndex projection/origin/size/tile membership/built domain equivalent. Every old route is dropped. A different domain clears the goal; failed candidate loads leave the live owner unchanged. Fresh process starts with no destination. Presentation reset rebinds the goal, drops preview values and rebuilds against real owners. GPU recovery retains CPU goal/route values and reuploads into the new renderer.

Precharged CPU bounds under the shared GraphBudget are 8KiB for Satnav pins/HUD, 4MiB for the map's copied roads, Source Prague outline and query scratch, and 3MiB for old/new route preview staging. Existing search/work/candidate limits remain unchanged. The small charged header remains owned through a load rebind until the new graph binding replaces it; it cannot authorize guidance while its revision is invalid. No neighbor World or cloned PreparedTile is retained by the preview.

GPU buffers are fixed: map roads/outline/views, world ribbon vertices/indices/progress, and minimap route segments/view. They are included in Renderer aggregate buffer accounting and family status. Geometry uploads happen only on actual route/terrain or map-picture revision changes; uniforms are fixed size. Diagnostic JSON/status allocations are explicit and do not occur in the controller path. This is a correctness/resource design, not an FPS or performance qualification.

## Main handoff

The narrow composition is native_satnav_main.rs plus additive Main fields and hooks:

- N/map pointer/key handlers share one map owner; the hardware F5 path remains reachable.
- update_satnav runs after the actual mission/city update using real Runtime::target and the same cached handoff label eligibility. It does not reorder controller, Crowd, Bags, contacts, R1 publication or population maintenance.
- The existing pre-tick lane-assist filter accepts the authenticated optional route preference. No mover or collision API changes.
- Existing metadata interest uses actual pending map selection/view centre while open, otherwise the selected/job Satnav target; drive/walk diagnostic queries create no interest.
- refresh builds retained route values from actual GroundView and Streaming::joined(), appends bounded HUD rows and supplies minimap/map pictures. Source overlays hide the minimap while the map is open. Photo and Metro policies remain independent.
- Scene commits/rebinds, reset and recovery preserve the ownership behavior above. SourceFramePacket's optional navigation-map display defaults off.

## Practical observer

Root owns live execution and visual review. The lane runs no native game or GPU checks.

    node scripts/rust-satnav-smoke.mjs --binary=rust/target/release/sop-native.exe --near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin

The runner copies the unchanged genuine Praha foot seed hand:1796120040582 from docs/evidence/rust-map-seed/1796120036036-47364/profile; SHA256 8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd. Its start is (-4191.708683,2248.027686), with the genuine original Hatch nearby. It uses ordinary walking/timed entry and qualified ordinary alignment, then clicks the actual Petřínská route endpoint from tile52_61, drives using W+Shift with neutral junction intent, observes Source arrival, clears/reselects, pauses/recovers the GPU and checks F5/menu/fresh Source save behavior. Actual contacts/damage and obstruction failures are retained; standing trees and traffic are real obstacles, never filtered out. No position, heading, clock, profile, spawn, target or readiness command is injected.

The observer uses an exclusive game lock, owned PID cleanup, capped logs/receipts, immutable input/binary/source hashes and actual fixed1/60 completed-step receipts. Its correctness acceleration is not a frame-rate claim. It records normal overhead, TPV, driving Eye, map and pedestrian Eye views for review. Root must review normal-zoom readability and actual Eye-height realism before visual acceptance.

CPU-only checks cover the real Praha selection/missing receipt/name flow, same/foreign map rebind, charged retirement, genuine gap-separated level geometry, Source priority/arrival/retained plans, manual junction override and renderer WGSL/DPR coordinate validation. No broader reference corpus was added.

The focused declaration case
`native_satnav::tests::final_foot_card_uses_actual_pin_distance_and_core_arrival_notifies_once`
uses an existing real Core walking-search output to a blocked pin, preserves
the contact approach and checks EN/CS final distance, both genuine Core arrival
kinds, once-only notification, expiry and rebind. Its execution is pending the
Root batch. The existing ordinary Satnav observer additionally records the real
arrival notice, captures it at Eye and verifies expiry without another award.
The parser and its existing real-Praha selector self-test pass locally; no
game/GPU/device/performance execution is claimed for this follow-up.

## Connected neutral-junction checkpoint, 2 December

Frozen `e2b66591` (source `070b5c63`) passes
`docs/evidence/rust-satnav-smoke/1796173243804-5788`. Ordinary map click selects
Petřínská. After genuine manual alignment, the driver releases Shift and
reacquires it with zero steering. The actual incoming Zborovská edge
`25674673>25674684>0`/serial29 selects and enters the authenticated Petřínská
edge `25674684>25674694>0`/serial31. Unrelated streamed revisions25→26→27
revalidate the same identities; they do not freeze the graph or replace proof
with a readiness flag.

Actual arrival, Stop/reselection, paused genuine Destroyed callback/reupload,
ordinary exit, F5/menu/fresh Source save behavior and two clean exits pass.
Collision/damage stay zero; Wallet remains10,000 Kč. Same-process load retains
only the live goal value and rebuilds guidance; a fresh process has no goal.
Seven selected map/TPV/driving-Eye/normal-overhead/recovery/menu/fresh images
were reviewed. Guidance is readable; the existing coarse walls, cockpit and
close-wall saved viewing direction remain presentation limits.

This focused route advances81.52 simulated seconds in11.06 seconds of fixed-step
commands (about7.4 times real time). Straight cruise can hold input for six real
1/60s ticks; acquisition, turns and interactions remain single-step. It is not
FPS, audio or physical keyboard/controller qualification.

The earlier `1796172745313-34668` passes actual arrival/save/recovery and has
seven reviewed views, but its manual acquisition left a retained turn intent.
It goes straight and replans around a longer route: it is functional lifecycle
evidence, **not neutral Satnav junction acceptance**. The first corrected attempt
`1796173026707-41328` remains failed because its observer rejected an unrelated
metadata revision. Script-only corrections retain explicit edge identity and
actual consumer checks; the executable was not rebuilt for these repeats.

## Shared Source UI driving credit

The ordinary Native and browser Drive here request now uses the same Core
`find_way_actual` implementation. It preserves `find_way`'s search order,
nearest/tie decisions, semantic limits and final geometry; historical callers
keep their original maximum constructor. The Source UI's 4MiB work ceiling had
reserved10,490,368B before its first nearby callback, even for a short route.
That cannot start with the captured browser's408,131B free Graph credit.

The shared adapter prepays the existing4096-entry NearbyTiles workspace and
both exact callback reference Vecs before allocation/clone on the SAME graph.
Core's existing actual Scratch owns node/name/heap growth, target staging,
chain capacity, the genuine nine-point junction temporary, points/levels,
joins and named turns before growth. It validates real surviving capacities
before transferring its allocation into the same DriveWay. Refusal drops the
candidate and its buffers before their credits; an accepted old Way stays
alive during replan. No graph, route, goal, actor, save or RNG rule is replaced.

The existing Core routing case uses the actual25-tile Ujezd data, captured
car[-4.364189100183233,-185.33939892836185,-1.5346903829135798] and Všehrdova
pin[-67.22220343600755,130.31715132327764]. On64-bit Native it measures168,688B
minimum complete peak (including65,648B caller workspace),18,223B escaping
output (186,911B accepted-current plus complete candidate peak), exact
historical route parity, old+candidate coexistence and complete
refusal/drop refunds under408,131B remaining credit. The map itself supplies
2225edges/14330polyline points/2468references; the captured14950point shared
total also contains other retained routing owners, whose complete byte cost
is preserved by the pressure loan. This CPU input qualification is not an
actual browser, device, memory-footprint or performance claim. The earlier
fixture-count failure remains recorded. Walking search retains its existing
separate path and is not qualified by this driving correction.

Focused local commands (existing toolchain/locked offline presentation slot):

    cargo test -p sop-core --test routing actual_ujezd_source_directions_fit_captured_browser_headroom -- --ignored --exact --nocapture
    cargo test -p sop-core --test routing actual_source_directions_route_cursors_and_resumable_walks -- --exact

The first command requires `SOP_POLICE_ROUTE_DATA` pointing at the genuine
`public/data/ujezd_now`. Root's existing browser navigation full-profile route
must next get beyond Drive here planning into a real ribbon/turn/line; ordinary
Native Satnav uses the same adapter. No new observer or replay corpus is added.

## Shared actual-paid pedestrian workspace

Ordinary N/map/Confirm keeps the picked goal. After a genuine E exit, Eye uses
Core WalkingSearch with real walker support/level and the unchanged World
clearance callback. Third person and overhead retain Source's get-in-a-car card.
Native and browser path-share this one adapter; no new Main state, save field,
movement, clock or route rule is added.

The old pedestrian adapter reserved794,624B before its Nearby query and then
requested the historical10,490,368B maximum Scratch. Source UI now prepays the
actual4096-entry Nearby storage, typed search/two-callback loan headers and the
unchanged8KiB fixed callback/reply context. Both exact candidate-reference Vecs
are funded before cloning. WalkingSearch::new_actual places the existing actual
Scratch into its existing Option: no Search field/size growth. Resume rejects
a foreign budget before any callback/clock or owner mutation. State boxes,
node/name/heap growth, chain capacity, exact selected slice workspace, points,
turns/names and final output are funded before allocation. The actual surviving
capacities are validated before the same allocation escapes with WalkingWay.
State/temporary payloads drop before credits on refusal, yield cancellation or
retirement; the historical constructor remains unchanged.

The existing real25-tile Ujezd case also queries the same Vsehrdova pin on foot
from the genuine authored footway endpoint[-7.92,-164.34] nearest the Source
Original startup foot. It admits only roundoff-equivalent zero-length connectors,
so this graph test fabricates no clear ground or off-network link. Its exact
line, turns, flags and4yields/7access/9clock calls match the historical search.
On64-bit Native the complete peak is168,992B (including74,120B caller workspace),
retained output6,154B and current-walk+candidate175,146B, under408,131B available.
The real drive-output to walk-candidate overlap is also checked; all failure,
foreign-budget and yielded cancellation refunds remain explicit. Native uses
its existing128MiB Graph budget; browser keeps32MiB. Larger actual obligations
can still truthfully refuse; this is not a universal/full-city fit claim.

The existing navigation observer records its actual E-exit location before
switching to Eye, then waits for genuine on-foot guidance to the SAME picked
place, preserves the no-car indicator rule, and restores the previous view
before ordinary re-entry. No CPU fixture endpoint is used to place the player.
The live connector/World and actual exit-location qualification belongs to the
next serialized game run; CPU input parity does not certify physical passage.
