# Native Source Photo mode

From the ordinary **overhead** view, press **C**. Drag to move, scroll to zoom,
right-drag (or Shift-drag) to turn. H hides the bar; C or Escape restores the game.
The retained native bar uses Up/Down to select Time, Tilt, Rotation, Save picture
or Back; Left/Right adjusts the three sliders and Enter activates a button.
The keyboard bar is a native UI adaptation of Source's HTML controls.

Save picture opens Windows Save As owned by the actual game HWND. It writes one
full-size PNG from the real HDR/grade/output framebuffer, omitting HUD, minimap
and Photo bar draw calls. Existing files are refused; no diagnostic JSON is
written by this production action. The scripted equivalent permits only a new
PNG in the compiled workspace's existing `docs/evidence` directory (canonical
parent checked, including junction escapes). Ordinary diagnostic Capture retains
its existing PNG+JSON behavior and can show the Photo bar for visual review.

The controller follows `src/photo.ts:32–119` and the level free-camera pointer,
wheel and orbit rules in `src/testkit.ts`. Entry uses the actual ready overhead
camera and actual World terrain. It does not change `Game.view`, actors, seating,
movement authority, Wallet or gameplay RNG. Simulation is held; Source's saved
HH:mm and prior pause are restored on exit. Restoring minute precision can lose
seconds, as Source does. Photo time edits use the existing Clock; the free camera
and controls add no saved field. Source's render real-time and audio context keep
running (`main.ts:3276–3307` distinguishes settings/map pause from kit.paused).
Window hide/focus/audio lifecycle remains authoritative. Successful whole-scene
commit drops the old Photo owner; failed candidates retain it. Normal in-Photo
keys are consumed, including load/reset/job/boarding controls. OS shutdown keeps
the existing final-save behavior; no invented Photo snapshot/extra exit charge.

Source distinguishes close geometry (`main.ts:3429`, tilt **>35°**), visible sky
(`main.ts:3767`, tilt **>25°**) and street/life-size (`main.ts:3592,3755–3778`).
Photo always has FOV38, near1 and enlarged figure scale1.35; it never becomes a
street camera. Native world/near-car/cycle/crank/extra-person LOD inputs are
separated from figure scale; the original actor/animation clocks stay held.
The foreground keeps its Source overhead figure policy (`main.ts:3794`), not an
invented first-person SELF claim. Existing authored models/material and native
avatar coverage limitations remain; this is not full browser rendering parity.
FootShade follows actual Renderer world detail, independently of camera.street.

Native availability remains the current bounded radius2 world policy. Unknown
pan terrain is explicit waiting: keep the previous coherent camera/picture
policy, request the actual predicted eye and separate target terrain, and sample only ready real
terrain. There is no zero-height substitute, far terrain preload or wider budget.
High/tilted/far views can reveal unavailable native geometry; full Source
free-camera coverage is not claimed. Normal100m overhead behavior is unchanged.

For Root's serialized device qualification, build the integrated release and run:

```powershell
node scripts/rust-route-smoke.mjs --fast --photo-check --binary=<frozen-exe>
node scripts/rust-route-smoke.mjs --self-test-photo
```

The optional observer uses the installed C/bar/pointer/wheel action path via
`{op:"photo",action:"toggle|back|hide|drag|time|tilt|rotation|save",...}`. It holds
ordinary attempted input for real fixed1/60 commands without advancing actors,
checks Source minute/pause restore and unchanged normal overhead zoom, reviews
sky/detail thresholds, verifies actual PNG extent and zero overlay draw calls,
refuses overwrite, then exercises GPU recovery and returns to the ordinary full
walking/driving/save/reload route. It does not claim physical keyboard/OS-dialog
qualification or frame-rate performance. Live top/oblique/export/pedestrian-Eye
review belongs to that device receipt; CPU checks do not replace it.

The Photo↔active BikeShare combination is explicitly unqualified. Source Photo
restores HH:mm (`photo.ts:99–110`), while Source BikeShare computes positive weekly
elapsed wrap (`bikeshare.ts:145–149`); Core `bike_share.rs::Book::update/elapsed`
preserves that exact consumer. A fractional-minute rewind can therefore be
interpreted as almost a week by the existing rental. This slice does not invent
a pricing guard, reset a rental, charge on Photo exit, or change Source time
restoration. The fresh-foot observer does not claim that cross-feature money
edge fixed or qualified.

Checked without game/GPU:4 controller/UI cases (including real terrain waiting,
Source minute/pause restore, independent thresholds/scale and bounded EN/CS bar),
3 existing extra-person cases,7 cycle cases (actual M013/cranks/fitted geometry
retaining1.35 without changing rigid controller root),6 SourceFramePacket cases,
and the actual owned PNG-path/no-overwrite Main CPU check. Strict Native+Render
all-target Clippy, strict Native Rapier-feature all-target Clippy, App Wasm and
Photo/route controller/recovery Node self-checks pass. Device imagery, real OS
Save As and audible Photo continuity remain Root qualification work.

Photo streaming keeps two distinct interests. The exact horizontal free-eye
projection (independent of unknown elevation) drives the existing radius2 camera
visibility demand, even while the target's terrain is pending. A separate
`StreamView.photo_target` requests only that actual target tile at optional
priority1800 (`PHOTO_TARGET_PRIORITY`), with no gameplay-required flag. It stays
requested while active so a target outside the eye disk cannot repeatedly
retire/reload after becoming ready. Load/restore and mission interests remain
separate. Current-scene authentication refuses stale Photo interests before
publication; outside-map target terrain remains waiting instead of becoming
invented support. No resident/CPU allowance or radius is increased.
## Connected native route, 1 December

Immutable `2bb49d77` (source `a34f7b09`) passes the combined ordinary route at
`rust-playable-route/1796159295728-27320`. Seven selected Photo sky-threshold,
oblique bar, clean export, hidden bar, recreated clean frame, restored100m
overhead and returned pedestrian-eye views were reviewed. Genuine detailed
facades remain visible in the oblique image; the full960×640 PNG has no HUD or
minimap, no diagnostic sidecar and refuses overwrite without changing its bytes.
The recorded path is Windows' canonical extended path to that same actual file.

Real controls preserve actors/Wallet/mission sequence while held, restore Source
HH:mm and prior pause, retain the active Photo over GPU recreation, and return to
ordinary walking/Physical2_1→2_2 driving/settings/save/fresh resume. The full
combined route has zero collisions. Source radius2/far-camera coverage, active
BikeShare minute-rewind billing, physical keyboard/dialog and broader Source
appearance remain separate limits.

Visual review found a real UI defect: the shared bitmap font did not draw the
selected row's `>` chevron. Runtime fix `6a8cb313` is integrated with affected
HUD/strict checks, but this frozen executable predates it. Photo controls/export
and lifecycle pass; final cursor-visible UI acceptance awaits a new candidate.

The earlier same-binary receipts remain failed observer evidence:
`1796159066253-34888` expected a returned refusal although the command client
rejects error responses; `1796159135987-29420` compared a literal path against
its Windows extended-path form; `1796159204024-7632` passes Photo but fails the
following asphalt observer's absent capture-ground field. The script corrections
keep native admission, canonical ownership and overwrite protection intact.

The combined check advances219.367 simulated seconds in11.751 command seconds,
about18.7×, with fixed1/60s physics and explicit held Photo commands. It is muted
correctness evidence, not FPS/audio or complete Photo/platform qualification.

## Visible cursor qualification, 1 December

Frozen `b485c5f0` (source `9d3ffdfd`) passes the same combined ordinary scenario
at `1796160059302-22008`, with R1 unrequested. Four selected oblique bar, clean
export, recreated clean frame and fresh-resumed TPV views were reviewed; the
selected row now has a visible chevron. Clean full-size PNG/no-overwrite,
Source restoration, GPU recovery and zero-collision Physical/save/fresh lifecycle
still pass. Unchanged camera/material policies reuse the earlier seven-view
review; the earlier missing-cursor executable remains unchanged.

Commands advance219.367 simulated seconds in9.895 command seconds (22.2×), not
FPS/audio. This closes the bounded fresh-foot Photo control/UI/export slice.
Physical dialog/keyboard, far-camera coverage and the documented active-rental
minute-rewind edge remain open. The same binary's separately requested R1 early
GPU-recovery failure is distinct evidence, not concealed by this default-path pass.

The combined Photo/paving route attempt `1796162293886-6412` on frozen
`2a3230ba` stopped before Photo entry: overhead was unpaused, all20 wanted
tiles were coarse-ready and no jobs remained, but actual Photo admission was
false. This guard has no paving-upload dependency. SourceScene and the published
modal/restore/recovery conditions were ready; the receipt did not expose the
remaining real window focus/occlusion/suspension flags, so their precise failing
condition is unproved. Preserve this failed attempt, without a Photo visual claim.

The observer now allows at most160 status-only polls at50ms intervals for actual
published admission. It sends no simulation ticks, focus override or Photo action
retry, and requires unchanged actors, Source time, scene and GPU owner throughout.
Persistent unavailability still fails. The returned receipt records the poll
count; future persistent failures need actual window-guard diagnostics rather
than relaxing production admission. CPU checks: `node --test scripts/rust-photo-check.test.mjs`.

The next combined native build also publishes the actual focus, occlusion,
suspension and exit-request flags under `photo.window_input`, so a persistent
refusal can identify those live conditions. These are read-only diagnostics;
no admission, focus, camera or gameplay behavior changes. The frozen `2a3230ba`
does not contain these fields and is not rebuilt for this diagnostic alone.

The 2 December shared `77ac0e18` batch passes Photo together with the complete
representative paved route (`1796169300578-42872`). Entry needs zero extra status
polls. Visible controls, clean 960×640 export without HUD/minimap, normal-view
return, GPU recovery and save/fresh lifecycle pass. The oblique UI and actual
clean export were reviewed. The earlier availability failure stays preserved;
this result does not identify its original window condition or qualify hardware,
free-camera full-city coverage, audio or performance.
