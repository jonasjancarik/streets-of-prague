# Solstice lighting trials

## What the full renderer showed

On graphics-next we ran the full Solstice renderer inside the native game
on Vinohradská (the `manesova` preset). Each cell below is one live walk
at High, 1600 × 900 on an RTX 5060 Ti using Vulkan. The native renderer
had local GI enabled at street level. Both overhead runs used the normal
game camera. Numbers are FPS with p95 frame interval in parentheses.

| Time and camera | Native | Full Solstice prototype |
|---|---:|---:|
| 22:00 eye | 109.7 (12.08 ms) | 153.2 (8.99 ms) |
| 22:00 overhead | 234.7 (6.56 ms) | 177.7 (8.21 ms) |
| 14:00 eye | 116.2 (11.23 ms) | 162.1 (8.81 ms) |
| 14:00 overhead | 263.2 (6.84 ms) | 216.6 (7.50 ms) |

Solstice prepared 361,062 source triangles and 163 resident pages in
1.2 seconds before the walk. Its street-level result omits much of the
native workload, including pedestrians, trees, detailed vehicles and
shop artwork. It also loses the distant city beyond the local snapshot.
Native was more legible from above. These results cannot predict the
cost of a renderer replacement at equal detail.

At 22:00, all three Solstice variants used 30 local lights. The lit run
showed soft warm spill around shop frames and on the pavement. With GI
strength zero the glass stayed bright but the pavement darkened. Removing
emission from windows, displays and signs also darkened the pavement.
For example, the mean displayed RGB in a 40 × 40 patch centred at
(620, 760) was (71, 49, 28) lit, (10, 2, 0) at zero GI and (21, 7, 2)
without emission. These are screenshot values subject to exposure.
This control tests the combined indirect path. It cannot separate the
voxel contribution from Solstice's screen probes and reflections.

Keep the native materials and street scene. Test emissive spill independently.
Local evidence is in `docs/evidence/full-compare.html` and the
`live-full3`, `live-full3unlit` and `live-full3zero` folders.

## Native night experiment

### Results on Vinohradská

At 22:00 the strongest difference appeared on the pavement and lower
doorframe by the café. The small pool of light became warmer and softer.
The existing sharp edge of the painted spill remained visible. Nearby
shutters and distant trees kept their original shading. The visual effect
repeated when we reversed the order. The 40 × 40 patch at (825, 535)
in the 1600 × 900 screenshots went from RGB (92, 79, 71) to (125, 105, 88)
and from (92, 78, 71) to (125, 105, 88) on the return visit.
The foreground patch at (620, 760) stayed at (110, 91, 74) in all four
captures. Moving headlights make the road a poor place to judge spill.

The matched quick walk used the same RTX 5060 Ti, Vulkan, High settings,
binary and map for both runs. Both had 20 detailed fronts, 2,340 parked
vehicles in the street simulation and no held simulation time. The last
volume contained 60 emitting cells. Eight nonempty rebuilds took
0.33–0.43 ms each on the CPU including upload submission.

| Camera and treatment | FPS | Frame p95 | Mean CPU work | Mean GPU encoder |
|---|---:|---:|---:|---:|
| Eye, native bounce | 117.5 | 11.02 ms | 5.77 ms | 6.74 ms |
| Eye, bounce plus voxels | 110.5 | 11.80 ms | 5.39 ms | 8.30 ms |
| Overhead, first run | 230.3 | 7.40 ms | 3.71 ms | 2.02 ms |
| Overhead, second run | 247.1 | 6.64 ms | 2.92 ms | 2.49 ms |

This single pair (`voxel-repeat`) showed a 5.9% FPS drop at eye height.
Overhead changed by 7.3% with the effect inactive. The reverse-order
pairs (`voxel-return` and `voxel-confirm`) had different parking populations
and were excluded from the timing estimate. Other attempts with missing required tiles, failed
allocations or flat façades were excluded. The runner now warms the
route with an extra lap and rechecks available memory between launches.
Local comparison and close-up are in `docs/evidence/voxel-compare.html`
and `docs/evidence/voxel-shop.png`.

### Second street and control

On Nádražní at 22:00 (`terrace`, evidence `voxel-cafe`), voxels ran
first. Both walks had 2,293 parked vehicles and ten detailed fronts.
The last grid had 144 emitting cells. The street lamps already lit the
café seating, making the added warmth beside the display harder to see.
Native and voxel runs respectively averaged 93.1 and 92.4 FPS, with
12.76 and 13.25 ms p95 frame intervals, 7.25 and 7.26 ms mean CPU
work and 9.98 and 10.01 ms mean GPU encoder time. Neither held simulation.

The Vinohradská A/A control (`voxel-noise`) repeated native bounce with
2,824 parked vehicles in both runs. FPS changed from 102.3 to 99.1
(−3.1%), GPU encoder mean from 9.39 to 9.81 ms and p95 from 12.66 to
12.85 ms. A single control pair cannot establish a statistical bound.
Nádražní's 0.7% difference falls within that variation. Keep the effect
opt-in. The main visible benefit is local to bright displays, and future
tuning should address the hard painted pool underneath the softer spill.

### How to reproduce

The current native night path estimates bounce from the lit pavement.
The experimental path keeps it and adds indirect light from nearby
emissive façades. At night, enable both `SOP_PROBE_GI=1` and
`SOP_EMISSIVE_VOXELS=1` before launching the native release build.
The voxel path defaults off. Daylight and normal overhead views bypass it.

```powershell
node scripts/rust-worktree.mjs build
node scripts/rust-compare.mjs --baseline .night/sop-native.exe --candidate .night/sop-native.exe --emissive-voxels --spot manesova --hours 22
```

Add `--reverse` to change order. Replace the candidate argument with
`--control` for two native bounce runs. The harness disables the earlier
screen experiment, uses one binary, checks for active native GI at eye
height and checks the candidate's emitter log.

The implementation takes the emissive voxel idea from Solstice. It
rasterizes the game's close walls as blockers and splats display and
apartment pane triangles into a 32 × 32 × 16 grid with one-metre cells.
Six CPU diffusion steps spread warm light through unoccupied cells.
Native materials sample interpolated height slices before diffuse shading.
There is no full-scene voxel traversal or screen-space tracing in this path.
The volume updates on snapped four-metre moves, changes in the set of
close walls, scene changes and quantized lighting changes. The atlas upload
is 128 KiB per rebuild. An experimental extra mip on the open lamp map
requires 128 or 512 KiB depending on lamp resolution.

The wall proxy misses moving occluders, doors and small trim. Window
occupancy approximates the material shader, and shop emission uses closing
codes and fixed warm colours. Existing painted spill and direct lighting
remain in both runs, so check for excess light near the shop itself.

### Modelled shop displays

The shop kit has separate shaders for the display goods, joinery and
glass. The room backdrop sits 80 cm behind the wall plane. For this
trial we inject the open room's light 25 cm outside that plane, so it
can reach the pavement. The opaque goods and interior fixtures now
sample the field at the opening. The direct lamps and reflections remain
in place. Small objects receive light but do not occlude one another
in the one-metre grid. The room backdrop supplies an area of emission,
with no individual light sources derived from the pictured fixtures.

Use the native release build and the same executable for both roles.
The camera is stationary to avoid walking straight into the window.
The seven-second timed sample faces the display. The camera then tilts
down for an untimed image of the goods, sill and pavement.

```powershell
node scripts/rust-compare.mjs --baseline .night/sop-native.exe --candidate .night/sop-native.exe --emissive-voxels --shop-view --spot bistro-sun --hours 22 --reverse
```

In the first Slezská pair (`voxel-noodles`), the voxel log recorded
3,851 noodle-bar merchandise triangles, two open room triangles and 146
emitting cells in the neighbourhood. The display, lower tiles, wood
and pavement were warmer. The shadows beneath the bowls and bottles
also brightened, reducing separation between objects. A 40 × 40 patch
of stacked bowls at (770, 406) in the downward image rose from RGB
(180, 168, 147) to (196, 182, 160). The pavement at (372, 720) rose
from (124, 108, 91) to (142, 123, 100). Both runs averaged 116.9 FPS
at eye height but differed by two parked vehicles, so the timing is
inconclusive. Overhead bypasses the voxel path. See the local slider in
`docs/evidence/shop-compare.html` and detail in `docs/evidence/shop-goods.png`.

The reverse close-up (`voxel-slezska`) reproduced those patch values
within one channel level. Its parking counts differed and the candidate
had 76.5 ms of held simulation. Exclude its timings. The `bistro-shade`
camera faced a curtained residential window in this edition, so we
excluded it despite nearby kit geometry.

The wider Slezská preset and Fantasya both produced matched samples at
22:00. Use `--spot bistro-wide --views eye` or `--spot books-sun --views eye`
in the command above. Each pair below lists native first, then voxels.

| Scene | FPS | Frame p95 (ms) | GPU encoder mean (ms) | CPU work mean (ms) |
|---|---:|---:|---:|---:|
| Slezská storefront, open | 142.0 / 136.4 | 8.26 / 8.52 | 6.45 / 6.47 | 4.52 / 5.08 |
| Fantasya bookshop, closed | 183.2 / 186.3 | 7.47 / 7.24 | 4.16 / 4.19 | 4.31 / 4.08 |

Neither pair held simulation. The bookshop produced 4,051 merchandise
triangles and zero emitting room triangles after closing. Its books stayed
dim even though neighbouring surfaces emitted light. The short pairs
(`voxel-wide` and `voxel-books`) show little change in mean GPU time.
The FPS changes have opposite signs and do not establish a general cost.
Keep this path experimental. Preserve the spill outside, but reduce the
extra diffuse light behind glass and preserve contact shadows under goods.

### Separating display fill from pane reflections

After merging rust-rc, we repeated the Slezská close-up at 22:00 on
High at 1600 × 900. The first revision (`shop-tuned`) reduced the
extra diffuse term from 0.42 to at most 0.12. It uses the model's
ambient occlusion and surface orientation to limit fill from the
opening and skips closed displays. It leaves exterior spill alone.
The red channel of the bowl patch fell from 196 to 191, still above
native's 181. The dark 14 × 14 patch at (845, 484) barely changed,
from 119 to 118 against native's 92. The first trial predates the merge.

The glass shader also used the entire street light field for its broad
glint and dirt film. That included the window's own emission after
diffusion. The second revision (`shop-clear`) leaves voxel spill out
of those two calculations. It keeps existing street lamps, pavement
bounce, the reflected street and the soft shadows under the goods.
Both revisions use the same metre grid. Neither traces individual bowls.

The final pair ran candidate first with one release executable. Both
eye samples had 3,492 parked vehicles, 22 detailed fronts and no held
simulation. The 14 × 14 shadow patch measured RGB (92, 77, 65) on
both sides. The bowl patch moved from (181, 168, 148) to (183, 170, 150)
and the pavement from (124, 108, 91) to (142, 123, 100). Removing
the glint contribution restored separation without losing exterior warmth.

| View and treatment | FPS | Frame p95 (ms) | CPU mean (ms) | GPU encoder mean (ms) |
|---|---:|---:|---:|---:|
| Eye, native | 120.9 | 9.38 | 5.30 | 7.81 |
| Eye, revised voxels | 120.1 | 9.40 | 5.47 | 7.88 |
| Overhead, native | 329.2 | 5.88 | 2.65 | 1.41 |
| Overhead, candidate bypass | 334.8 | 6.00 | 2.61 | 1.42 |

This is one seven-second pair per view. The 0.73% eye FPS difference
is smaller than the 1.70% variation overhead with voxels inactive.
Keep this opt-in. The painted pavement edge remains visible. See the
local slider in `docs/evidence/shop-clear.html` and timing report in
`docs/evidence/shop-clear/report.md`.

### Pavement light from modelled glass

The voxel experiment now integrates direct spill from shop pane triangles
by default. Set `SOP_WINDOW_SPILL=0` to restore the painted pool. The
normal game still defaults to voxels off. With voxels active, each nearby
pane contributes three area-weighted samples to a quarter-metre grid.
The calculation uses the angle to the pane, incidence on a horizontal
receiver, inverse-square attenuation with a softened near field and a
five-metre cutoff. The shader applies the result to the ground material.
The grid also masks the old decal across the opening, including when
closed. It fades back to the existing treatment 10–15 m from the snapped
volume centre. Printed fronts without pane geometry retain their decal.
The extra 128 KiB per rebuild uses existing texture space.

Run both sides with emissive voxels and the same executable:

```powershell
node scripts/rust-compare.mjs --baseline .night/sop-native.exe --candidate .night/sop-native.exe --emissive-voxels --shop-view --window-spill --spot bistro-wide --hours 22 --reverse
```

For the close-up use `bistro-sun` and omit `--reverse`. Both pairs used
an 8.6 GiB launch threshold, Vulkan, High and 1600 × 900 on the RTX 5060 Ti.
Each seven-second eye sample had 22 detailed fronts, 3,494 parked vehicles
in the wide pair and 3,492 in the close pair. No simulation time was held.
The candidate processed 12 glass triangles. Each cell lists painted first.

| Slezská, 22:00 | FPS | Frame p95 (ms) | CPU mean (ms) | GPU encoder mean (ms) |
|---|---:|---:|---:|---:|
| Wide | 138.9 / 140.9 | 8.30 / 8.31 | 4.60 / 4.64 | 6.50 / 6.43 |
| Close | 119.7 / 121.0 | 9.55 / 9.58 | 5.37 / 5.11 | 7.95 / 7.88 |
| Wide overhead | 360.2 / 363.7 | 5.66 / 5.89 | 2.41 / 2.39 | 1.44 / 1.41 |
| Close overhead | 339.5 / 341.8 | 6.42 / 5.87 | 2.58 / 2.54 | 1.42 / 1.45 |

Overhead bypasses the experiment. The small FPS gains are comparable
to run variation. The six wide-view CPU rebuilds including upload
submission took 0.48–0.79 ms painted and 0.71–0.83 ms with pane lighting.
These stationary samples do not establish walking costs.

The bright stripe at the wall receded, paving texture became clearer
and the abrupt diagonal edge beside the door softened. In the wide
downward image, 20 × 20 patches at x=690 changed from red 146 to 114
at y=350 and 91 to 120 at y=550. The bowl and shadow patches stayed
unchanged. This remains a flat-ground approximation with no direct
occlusion by the bicycle, pedestrians or intervening walls. Review
`docs/evidence/window-spill.html` and the `window-wide-b` and
`window-close` reports before extending this beyond the experiment.

### Shadows from the shop window

The experimental pane path now defaults to dynamic shadows. Set
`SOP_WINDOW_SHADOWS=0` to keep the spill without the shadow pass.
The normal game still defaults to voxels off. One camera looks out from
the area-weighted centre of the lit panes on the nearest eligible wall.
It renders the current bicycle, pedestrian and vehicle meshes plus benches,
bins, bags and stop signs to a 1024 × 512 depth map (2 MiB). Each frame
a 25-tap filter writes pavement occlusion to the spare 128 × 256 region
of the light atlas. Only the direct pane contribution is attenuated.
Existing voxel bounce, streetlamps and the shop interior are preserved.

Run the same executable twice with pane lighting held on:

```powershell
node scripts/rust-compare.mjs --baseline .night/sop-native.exe --candidate .night/sop-native.exe --emissive-voxels --shop-view --window-shadows --spot bistro-wide --hours 22 --reverse
```

For the close view use `bistro-sun` and omit `--reverse`. The two
comparisons used 8.4 and 8.3 GiB launch thresholds respectively.
Both ran at 22:00 on the RTX 5060 Ti, Vulkan, High, 1600 × 900.
Each eye sample had 22 detailed fronts and 3,494 parked vehicles.
Each overhead sample had 3,361 parked vehicles. No simulation time
was held. Each cell below lists shadows off then on.

| Slezská | FPS | Frame p95 (ms) | CPU mean (ms) | GPU encoder mean (ms) |
|---|---:|---:|---:|---:|
| Wide | 137.5 / 135.1 | 8.37 / 8.56 | 4.79 / 4.94 | 6.50 / 6.72 |
| Close | 120.4 / 116.0 | 9.58 / 10.08 | 5.21 / 5.30 | 7.94 / 8.21 |
| Wide overhead | 362.1 / 356.2 | 5.55 / 5.82 | 2.40 / 2.45 | 1.41 / 1.40 |
| Close overhead | 357.9 / 345.9 | 5.82 / 5.90 | 2.43 / 2.52 | 1.43 / 1.42 |

Mean GPU time rose by 0.22–0.27 ms at street level. FPS fell 1.8–3.7%,
but also fell 1.6–3.3% overhead where the effect was inactive. The two
seven-second stationary pairs are insufficient to isolate the FPS cost.
Discarded attempts included an invalid viewport, an unstable parking
census with inactive GI and a failed memory reservation.

The extra side and third-person images are untimed. In the wide side
view the 20 × 20 patch at (690, 476) beneath the bicycle changed from
RGB (118, 98, 76) to (99, 81, 65). In the close third-person view,
the player's shadow at (566, 661) changed from (112, 94, 77) to
(85, 71, 63). A patch outside it at (536, 555) stayed (100, 82, 64).
NPC draw calls were logged. The visible human comparison uses the player.
Furniture and individual passing NPCs were not isolated visually.

See `docs/evidence/shop-shadows.html`, `shadow-wide3` and `shadow-close3`.
The camera represents one wall at a time and uses a flat receiver at
shop floor height. Thin spokes soften away. Overlapping shop lights,
slopes and transitions between nearby walls need further checks.

### Live quality changes

On the graphics branch, run
`node scripts/rust-menu-tour.mjs --shop-levels --size 1600x900 --out docs/evidence/shop-levels`
with a fresh output directory. The test enables the experiment, uses
the Display menu and Apply, then checks the submitted lighting state,
retained textures and both cameras after the street loads.

At Slezská the sequence Ultra → High → Medium → Low → Lowest → High
completed in one session (`shop-levels4`, 7.5 GiB launch threshold,
no traffic or crowds). At eye height the detailed wall counts were
24, 22, 8, 4, 0 and 22. Ultra and High retained the pane lighting
and shadow map. Medium released both experimental textures and kept
native pavement bounce. Low retained direct lighting and the modelled
shop. Lowest used a simplified wall. Neither low preset ran extra GI.
Returning to High restored the display and shadows. Overhead skipped
the extra GI at every level. The clock and bicycle position changed
during the tour. This scripted check does not measure FPS or switching latency.

The small lamp maps cannot accommodate the full 256 × 256 atlas.
Both creation and use check the size. Auto may retain a larger map,
so the effective tier also gates the experiment. A replacement failure
on a distant tile with unchanged ground and roof settings previously
rolled back Ultra → High. The menu now checks whether a failed replacement
actually prevents a required or protected page from meeting those settings.
The tree identity check still rejects the unrelated replacement on
tile (65, 56) and retains its previous data.

## Full native renderer trial

Use the graphics-next worktree. Keep the upstream checkout under local evidence.
Skip the clone and checkout steps if that revision is already there.

```powershell
git clone --filter=blob:none --sparse https://github.com/SamG-Coder/solstice docs/evidence/solstice
git -C docs/evidence/solstice sparse-checkout set crates
git -C docs/evidence/solstice checkout 7f12a9e7e22088c67099092ba39b46b3bca509d1
node scripts/rust-worktree.mjs build
node scripts/solstice-full.mjs
$env:SOP_NIGHT_TARGET=(Resolve-Path .night/full-game).Path+'/target'
node scripts/rust-worktree.mjs cargo build --manifest-path ../.night/full-game/rust/Cargo.toml --release -p sop-native --bin sop-native
Remove-Item Env:SOP_NIGHT_TARGET
node scripts/rust-compare.mjs --baseline .night/sop-native.exe --candidate .night/full-game/target/release/sop-native.exe --solstice-full lit --spot manesova --hours 22,14
```

The runner requests native probe GI on the baseline. Both roles disable the
separate screen experiment. For a single night control use `--hours 22`,
add `--full-only` and replace `lit` with `unlit` to remove window, shop and
sign emission while retaining street lights. Use `no-gi` to set the environment
GI multiplier to zero with the emitters visible. GI still runs in that mode.
Other debug views are `clusters`, `voxels` and `diffuse`.

The script stages the renderer and native shell under `.night/full-game`.
Start in eye view to build virtual meshes from a 125 m neighbourhood of
resident game tiles. Solstice renders the world on the game device. The
game supplies the camera, simulation, car transforms, HUD and capture.
The pages stay resident. Long-distance streaming and rebuild hitches are
outside this short walk. Material colours are quantized, apartment occupancy
is approximate and shop art, detailed vehicles, pedestrians and vegetation
lack parity. Light intensities are experimental. Treat frame rates as
prototype measurements. The two paths draw different amounts of content.

## Live native game

The native experiment runs with `SOP_SOLSTICE_GI=1`. Leave it unset for
the current renderer. From the graphics-next worktree in PowerShell, use
the same release executable for both roles to isolate the switch.

```powershell
node scripts/rust-worktree.mjs build
node scripts/rust-compare.mjs --baseline .night/sop-native.exe --candidate .night/sop-native.exe --solstice-gi --mode thorough --hours 14
```

The runner sets the switch only on the candidate and checks the activation
log. Both builds render the game's geometry, sky, lights, traffic and people.
The experimental path reads resolved linear HDR and sample zero of stored
depth before bloom and the normal display pass. It reconstructs normals,
converts depth to reversed Z, traces 64 rays per 16 × 16 pixel tile and
filters radiance with two spatial passes and a reprojected history.
Solstice's screen tracing, spherical harmonic projection, integration and
occlusion shaders are from [7f12a9e7](https://github.com/SamG-Coder/solstice/tree/7f12a9e7e22088c67099092ba39b46b3bca509d1/crates/solstice-render/shaders)
under the [MIT license](../rust/crates/sop-render/src/solstice/upstream/LICENSE).

This tests the screen portion of indirect diffuse lighting. The game has
no albedo G-buffer or object motion vectors here, so the composite modulates
already-lit surfaces and motion comes from the camera. Check moving silhouettes
for trails and thin geometry for missing contact shadows. Rays leaving the
screen keep existing lighting. Virtual geometry, voxel GI and specular
reflections from Solstice are outside this trial. Extra transient images
and buffers belong to the target and are outside the game's memory estimates.

## Standalone model test

Run from the graphics-next checkout with Node, Git, Cargo and a native GPU.
Use a fresh disposable Solstice checkout. The prepare step modifies its renderer
and viewer, and expands the quantized positions and normals of the Old Town
Square south perimeter into floats. The game and original GLB stay unchanged.

```sh
git clone --filter=blob:none --sparse https://github.com/SamG-Coder/solstice.git docs/evidence/solstice
git -C docs/evidence/solstice checkout 7f12a9e7e22088c67099092ba39b46b3bca509d1
git -C docs/evidence/solstice sparse-checkout set apps crates tools
node scripts/solstice-lab.mjs prepare
cd docs/evidence/solstice
cargo build --locked --release --config profile.release.lto=false -p bake -p viewer
cd ../../..
node scripts/solstice-lab.mjs bake
node scripts/solstice-lab.mjs preview
node scripts/solstice-lab.mjs bench
```

The benchmark takes the shared game slot and saves PNGs and logs under
`docs/evidence/square`. It runs ambient, GI, GI, ambient for each camera.
The control skips volume updates, screen probes and traced reflections,
using a normal-dependent sky term instead. Both paths retain Solstice's
virtual geometry, direct shadows, clouds, temporal accumulation and exposure.
No local lights are present. The overhead camera uses the game's 90 m
height and 38° vertical field of view. Eye height is 1.7 m.

Each capture slides 6 m sideways over 300 frames at a fixed simulation step.
The first 60 frames warm up the renderer. Use the script's median, p95, p99,
maximum and throughput from the remaining 240 synchronized frames. The
viewer waits for GPU completion every frame and saves the PNG afterward.
Its built-in average includes startup. The GPU section means exclude warmup.

This isolates the cost of Solstice lighting on one static model and a generated
ground plane. It does not exercise gameplay, traffic, street props, streaming,
or the Streets of Prague renderer.
