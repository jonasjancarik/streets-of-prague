# Native Source postprocessing

The native atmosphere profile (`--stream --source-atmosphere`) now finishes the
picture as `src/webgpu/post.ts` does on High and Ultra, on the retained linear
HDR scene:

1. **Motion blur** while driving and seen from the street (third person or
   cockpit, not overhead). Each pixel is reprojected from the scene's depth by
   the camera's travel during a 16 ms shutter (eight taps, longest smear 4.5% of
   the picture's height). The player's vehicle stays sharp. The four nearest other
   vehicles under way within 60 m are smeared by their motion relative to the
   camera, so a car keeping pace stays sharp. They are chosen from every car
   Source's `allCars()` lists, in its order: the parked original Hatch and other
   loose or parked cars, traffic, police, fire engines and ambulances. Each body
   counts once, and the player's own is never one of them. It starts at about
   20 km/h and is at full strength by about 60 km/h. Turning the camera does not
   blur, and flying a helicopter never does (Source blurs only `inCar`).
2. **Ambient shading** (Custom only, off by default) as Source does it: Three's
   GTAO at half size (radius 1.5 m, thickness 1.5 m, exponent 1.6, 12 samples)
   over the scene's final depth, then Three's denoise wherever the colour is
   read. The shading darkens the motion-blurred colour by `ao^power` with Source's
   power per level (light 0.8, medium 2, strong 3.5), before the glow reads it.
   The sky is never shaded, because its depth is the far plane. Glass, smoke,
   rain and spray write no depth, so they take the shading of what lies behind
   them, as in Source. The HUD is drawn after post and is never shaded.
3. **Bloom** as in Three's BloomNode. A quarter-size high pass reads the
   motion-blurred (and shaded) picture, followed by five halving separable Gaussian mips and a
   composite. Day and night strength, radius and threshold blend with `Sky.dark`.
   The threshold is divided by the actual exposure, and wet streets glow more at
   night.
4. The existing single grade/tone curve and sRGB encoding of colour plus glow.
5. **Darker corners** applied to the encoded picture.
6. Minimap, HUD and fade draw afterwards in display space, so text never blooms.

Pausing holds the same picture because nothing in the chain depends on time.
Photo export and capture include post, like the Source canvas.

## Controls

| Native | Source |
| --- | --- |
| `--post tier` (default), `on`, `off` | graphics tier `post` (High/Ultra), `?post=on/off` |
| `--motion-blur on` (default), `off`, `full` | Settings "Motion blur when driving", `?motionblur=off/full` |
| `PostState.blur_strength`, `vignette_strength` | developer panel tunes (ship at 1) |
| `--ao tier` (default), `off`, `on`, `1`, `2`, `3` | `?ao` for one visit (`on` is medium) |
| `PostState.ao_level` | graphics Custom ambient shading 0–3 (Source `POST.aoValue`) |

`native_post_main::PostState` is the typed contract for the settings owner. That
owner persists the motion-blur preference and the Custom ambient level, and sets
`tier_glow` from the graphics tier. It applies changes through
`App::set_post_state`. Changing between levels 1–3 or turning shading off takes
effect on the next frame. Turning it on when it was never prepared rebuilds the
post pipelines and the presented target once, as Source rebuilds its pipeline when
`POST.ao` changes. If that rebuild fails, the previous owner and target are kept.

The shading's code is compiled only into separate pipeline variants (GTAO, high
pass and output with shading). With the Source default (off), the picture uses
the same shaders as before, and no shading resources exist.

## Resources

The bloom targets belong to the scene target. They are prepared with it at
startup, on resize and after GPU recovery, and with each capture target. They use
Rgba16Float: bright, plus horizontal and vertical textures per mip. That is
1.13 MB at 960×640, about 3.8 MB at 1920×1080 and about 15 MB at 3840×2160, with
an explicit 32 MiB cap. Retained buffers are a 560 B frame uniform and 2,560 B of
blur kernels. When post is installed, the scene depth is created sampleable and
read as sample 0 of the 4× depth. Status reports these under
`shared_lighting.post`, `capture_post_texture_bytes` and `capture_draw.post_*`.

With ambient shading prepared, each scene target also owns one half-size R8Unorm
GTAO texture, cleared white each frame. Its size is `Math.round(0.5 × side)`:
150 KB at 960×640, 506 KB at 1920×1080 and about 2 MB at 3840×2160. It counts
toward the same 32 MiB post cap and is prepared with the bloom chain at startup,
on resize, after GPU recovery and for each capture target. The retained additions
are an 864 B uniform and a 4 KB noise texture. Of the uniform, 208 B are written
per frame; the noise and kernel are written once. The denoise noise is Three's
Simplex texture, of which only the red channel is ever read. Source draws its
table from `Math.random` each session, while native uses one fixed seed, so the
grain is the same in every run and capture. Status reports
`shared_lighting.post.ambient` and `capture_draw.post_ambient`.

Per pixel, the shading costs one GTAO pass at a quarter of the pixels (24 depth
reads along 3 slices × 4 steps, plus 13 for the centre and its normal). The
denoise then runs in the output and the bloom high pass, at 17 positions, each
reading the GTAO texture and 10 depths. That is Source's own cost profile (about
3 ms at 2× on an M5 by Source's note). Native timings are not claimed.

## Wet-street mirror (Settings "Wet streets: Full mirror")

Source's `src/mirror.ts` "Full mirror" is drawn natively with the same rules:

- **When.** Only with Full mirror chosen (Source `reflections`, default
  `lights`; never on Lowest) and only while the ground is wet
  (`weather.now.wet > 0.02`). Natively the ground under the view must also be
  ready.
- **From where.** The mirror uses the scene camera reflected in a plane at the
  ground under what the camera looks at (Source `camGround`). That height is
  followed smoothly at `min(1, 3·dt)` per frame, so the plane does not bob over
  kerbs, and it is read through the car's or walker's support (bridges, decks).
  The scene's projection is copied, with Lengyel's oblique near plane at the
  ground, so nothing under the street is drawn.
- **What.** Only what Source marks `mirrored` (`MIRROR_LAYER`):
  - building and wall facades with their shop boards, culled by the reflected
    camera itself, so walls above the top of the screen still show in the
    puddles;
  - lamps: the lamp models with their close lanterns and panes, knocked-down
    posts, and the heads' flat glows. Source's `mirroredGlow` makes the glow
    DoubleSide, so it is seen from below. That applies to the street view too,
    so natively the glow quad is no longer back-face culled anywhere;
  - signals (poles, boxes and lamps);
  - every road vehicle Source keeps in its `CarPool`: distant traffic (every
    instance), near and police cars, the Hatch, buses, lorries, ambulances, fire
    engines, and the bicycles and motorbikes with their pedal cranks
    (`cycleCranks`);
  - trams and trees.

  The ground, water, weather, people, furniture, wires, lamp banners and the
  hung lamps' cables, and landmarks are not on that layer and are left out. The
  sky is left out too: the target is cleared transparent, so the puddles keep
  their own mirror of the sky wherever nothing stands.
- **Whose visibility.** It is the mirror's own, never the scene camera's
  culled sets:
  - Facades are culled by the reflected camera.
  - Distant traffic draws every instance.
  - Near and police cars, services, trams, two-wheelers, lamps and signals draw
    every instance they staged. That staging goes by distance or owner, never
    by the frustum, just as Source frustum-culls each `InstancedMesh` only as a
    whole.
  - Trees keep Source `trees.ts`'s own detail selection. It reads only the
    eye's x and z, the horizontal view direction, its |y| and the field of
    view, and the reflection changes none of them.
- **How the ground reads it.** As `webgpu.ts` `mirrorOf` does: through the
  ripples' wavering, with `MIRROR_K` 0.06. At night, what is brighter than 0.3
  adds 0.5× more, times the lamps' actual `on` (Source `LAMP_ON`). Asphalt, setts,
  pavement and the land patterns read it. Their shaders always carry this branch,
  as Source's ground graphs do. When no mirror is drawn they bind an "off" binding
  and keep exactly their sky mirror.
- **Isolation.** The reflected camera has its own uniform buffer and bind group.
  So do the families that project through their own uniforms:
  - The facade kits read a reflected copy of their `StoneTransforms` (group 2).
  - The signal heads read a reflected `View`. Their poses are staged relative to
    the scene eye, so that view is computed in f64 as reflected projection ×
    view × translation(scene eye).

  No scene buffer is written between the mirror pass and the scene pass, so
  neither pass sees the other's camera. The mirror pass's draws are counted
  apart from the scene's.

| Native | Source |
| --- | --- |
| `--reflections tier` (default: the saved setting), `none`, `lights`, `mirror` | `?reflections=none/lights/mirror`, localStorage `reflections` |
| `native_mirror_main::ReflectionState`, `App::set_reflections` | Settings > Graphics > Wet streets |

`App::set_reflections` is the settings owner's entry point. Choosing Full mirror
prepares the mirror owner and rebuilds the presented target once. Leaving it
releases both. If either step fails, the previous owner and target are kept.

**Resources.** Each scene target owns one half-size mirror (`Math.round(0.5 ×
side)`). The mirror is drawn with the scene's own pipelines, so it has the same
format and sample count as the scene: a resolved Rgba16Float texture the ground
samples, plus the 4× Rgba16Float colour and 4× Depth32Float depth it is drawn
into. Neither of the last two is stored past the pass. That is 56 B per mirror
texel:

| Window | Mirror bytes |
| --- | --- |
| 960×640 | 8.6 MB |
| 1920×1080 | 29.0 MB |

The cap is 32 MiB, a quarter of the scene target's own 128 MiB budget, because
the mirror is a quarter of the area. Source's mirror target is not
multisampled; natively it must match the scene pipelines it reuses.

The mirror textures are prepared with the scene target at startup, on resize,
after GPU recovery and for each capture target, and are absent unless Full
mirror is chosen. The mirror owner retains 480 B of buffers: an 80 B
reflected camera, the 320 B reflected `StoneTransforms` and the 80 B reflected
signal `View`. It also keeps two bind groups, made on first use for the
installed facade kit and signal bank and remade only if one is replaced. The
ground hook retains its 96 B frame uniform, a 96 B "off" uniform and an 8 B off
texel. A drawn frame uploads 176 B, plus 320 B when a facade kit is installed
and 80 B when signals are staged.

**Ground group 2, measured on the actual shaders.** The carrier assembles the
four real ground shaders with Source's real `source_shaders.rs`. It measures
what each entry point uses, and writes the result to
`post-metadata/ground-mirror-limits.json`. With the mirror hook every fragment
stage gains exactly one uniform buffer, one sampled texture, one sampler and
one bind group (group 2 was empty before). No storage is added, and the vertex
stages are unchanged.

| Fragment stage | Uniform buffers | Sampled textures | Samplers |
| --- | --- | --- | --- |
| asphalt (4 entries), setts (2) | 5 → 6 | 10 → 11 | 5 → 6 |
| pavement (2) | 5 → 6 | 12 → 13 | 6 → 7 |
| land | 7 → 8 | 10 → 11 | 5 → 6 |

The ground layouts add the same three FRAGMENT entries at group 2. Browser
admission must count them together with its own layout totals; no cap is
raised here.

Status reports `shared_lighting.mirror`: the setting, the gate, owner and
target readiness, extent, bytes and plane. It includes the renderer's
`family_uniform_bytes` and `family_binds_made`. Draw statistics are under
`capture_draw`:
- `mirror_passes`, `mirror_facade_draws`, `mirror_typed_facade_draws`,
  `mirror_culled` and `mirror_triangles`;
- `mirror_signal_heads`, `mirror_lamp_glows` and `mirror_cycle_instances`;
- `ground_mirror_binds`.

Per frame, the cost is a second render of the mirrored
layer at a quarter of the pixels; Source calls this setting demanding. Native
timings are not claimed.

**Not covered by this:**
- The river's model mirror (`RIVER_MODEL_LAYER`: boats, ferries, bridge
  fixtures).
- The paved river banks and the static tram deck, whose group 2 is already in
  use, so they keep their sky mirror.
- The cars' environment atlas (`reflections.ts`) and any vehicle mirror.

These remain separate capabilities.

## Lights reflect (Settings "Wet streets: Lights", the default)

Source `src/streaks.ts` with the WebGPU material in `src/webgpu/glows.ts`
(`setStreakShade`), and the ground's `LAMP_MIRROR` term in `src/webgpu.ts`
(`groundGraph`, shading.ts `LAMP_MIRROR = [0.8, 1.5]`).

**What players see.** On a wet night, each lit lamp head, car and tram light,
traffic-light flare and lit crossing light leaves a soft streak on the ground,
where its mirror image falls. The streak starts a little towards the camera
from the light's foot and is smeared out towards the camera; higher lights give
longer streaks. It is brightest in the puddles (the ground's own puddle
pattern) and flickers while it rains. Separately, on every wet ground, where
the lamps' light is bright the wet shine now also mirrors the lamps themselves.
This applies with every reflections setting, as in Source.

**Rules (as Source).**
- Streaks are drawn only with `lights` chosen (the default; `--reflections
  lights` or `tier`), never with `none` or `mirror`. They are drawn only while
  `wet >= 0.03` and the lamps' `on >= 0.03`. Day, dry streets and Full mirror
  draw none.
- Inputs are exactly what this frame drew, in Source order:
  1. the lamp bank's glows (lamp heads, then the cars', then the trams'
     lights, as appended);
  2. the car signal heads' flares (the lowest lit lamp; red and amber together
     flare from the amber), from the placed pole root;
  3. the crossings' glows (green man or red man).
- Each light within the lamps' own view radius (Source `viewRadius() + 10`) and
  at least 0.2 m over its ground gets a quad, with the camera at least 1 m over
  that ground. The quad is at `k = up / (high + up)` of the way towards the
  camera, `0.3 + 0.1 up` wide and `0.9 + 0.5 up + 0.05 far` long. At most 4096
  quads are drawn.
- Ground height is `world.heightAt` (deck-aware `GroundView`). Natively, a
  light over ground that isn't ready yet is skipped and counted as `pending`.
- The streaks are drawn additively without depth writes, after the opaque
  scene and before the lamps' panes and glows (renderOrder 3). The lamps'
  actual `on` is read from their frame uniform, as the glows read it.
- The streaks are staged for the camera that is drawn: the live frame and every
  Photo capture stage their own. A draw whose camera isn't the staged one draws
  none and counts `stale`; it never shows another view's streaks.
- The ground term: every Source ground (asphalt, setts, pavement, land, the
  static tram deck and the paved river banks) lights through
  `source_ground_lit`. It is derived from the assembled `source_lambert`
  itself, reads the lamps' light `l` once, and adds
  `l * smoothstep(0.8, 1.5, luma(l)) * 0.85 * shine`.
- Open water (webgpu/water.ts `waterShine`) reads the lamps' light once, at its
  wave-offset point (`world + slope * 6`). It lights the water's colour with it
  and adds `l * smoothstep(0.05, 0.2, |slope|) * 0.45`, after the mirror and
  before the sun glints. Only facets that lean catch a lamp: broken streaks on
  the river, not a lit sheet.

**Resources.**

| Resource | Lifetime | Size |
| --- | --- | --- |
| Streak instances (storage, 4096 × 48 B) | retained with the renderer (startup, GPU recovery) | 196,608 B |
| Streak frame uniform (wet, rain, time, gain) | retained | 16 B |
| CPU list the streaks are built into | retained, reserved once | 196,608 B |
| Per drawn frame | | `48 n + 16` B written, 2 calls (only when the list changed) |

No per-frame allocation and no new texture. The ground term adds no binding and
no texture read beyond the lamp lookup it already did (now read once).

Status reports `shared_lighting.streaks`: the setting, wet, lamps' `on`, the
gate, readiness, the gather (`offered`, `drawn`, `unlit`, `far`, `low`,
`pending`, `capped`), `stale` and bytes. Draw statistics are
`capture_draw.streak_draws` and `capture_draw.streaks`.

## River model mirror (every reflections setting but `none`)

Source `src/mirror.ts` `renderRiverMirror` (and its `drawPlane`), the
`riverLevel` gate in `src/main.ts`, `src/riverReflection.ts` (the bank
stations), and the `model` term of `waterShine` in `src/webgpu/water.ts`.

**What players see.** On the Vltava, seen from a quay, a bridge or a boat, the
hulls of the sightseeing, pedal and swan boats, the ferries and their pontoons,
and the gas lamps on the bridge parapets have reflections that meet them at the
waterline. The reflections waver with the waves. Where they are solid, they
cover the water's mirror of the sky and the photographed banks. Seen from
above, the river shows its sky and banks as before.

**Rules (as Source).**
- Drawn with the reflections set to `lights` (the default) or `mirror`, never
  `none`, and never on the Low tier (the native atmosphere profile is High).
- It also needs all of these:
  - the open or still water drew in the last scene (`waterDrawn`);
  - the banks' strength is over 0.05, which needs a street view near the
    river;
  - the camera is at least 0.08 m above the plane.

  The plane is `lerp(a.y, b.y, mix) - 0.35` of the selected bank stations,
  i.e. the surveyed water level.
- Only Source's `RIVER_MODEL_LAYER`:
  - the bridges' slab layers (`ground.ts` `deckSlab`, `slab: true`, which
    `surface.ts` enables on the layer): the deck, its fascia, the parapets or
    stone balustrades and the lightwell steel. Natively these are exactly the
    World's `bridges::slab` triangles. `add_bridges` (and the captured R1
    branch, after its collision faces are emitted) tags them with the
    render-only role `BridgeSlab`. The page chunks that carry it are drawn
    first, in the scene's own DoubleSide world material, and culled by the
    river camera's own frustum. Nothing is chosen by bounds or material, and
    roads, deck surfaces and the ground are not included. Collision, support
    and the main picture are unchanged;
  - boat hulls (the far or street model with its glass), but not the cruise
    boats' occupants and not the wakes;
  - ferry bodies and their pontoon piers;
  - the Charles Bridge arches (`charles-arches.glb`), with this camera's own
    bounds;
  - the lamp model used on bridge parapets (`models[ON_PARAPET]`), far and
    close.

  The camera is reflected in the plane, as for the wet-street mirror, with the
  oblique near plane. The picture is cleared transparent and has no sky.
- Cadence: never twice within 65 ms. The last picture is reused for up to
  140 ms while the plane moved less than 0.15 m, the eye less than 1 m and the
  view turned less than 0.08 rad. Otherwise it is drawn again.
  - A Photo capture draws its own picture for its own camera.
  - The live view then redraws its retained frame (the sink holds the
    capture's picture).
- The size is the longest side 320 px (`min(0.5, 320 / max(w, h))` of the
  drawing buffer, `Math.round` per side). It is drawn into the top-left of the
  water's one 320 × 320 sink.
- The water reads it as Source does:
  - It projects with `RIVER_MIRROR.matrix` and offsets by the slope
    (`(s.x + .27 s.y, s.y) * (.20, .145)`). It reads only inside the picture,
    clamped to the picture's own edge texels.
  - Where `model.a >= 0.97` it skips the detailed sky and the banks.
  - It then composes `seen * (1 - .85 a) + rgb * (.81, .84, .82)`. Still water
    never reads it.

**Not yet drawn (required, not done).** This family is on Source's layer but
is not drawn natively, so the reflections lack it:
- The Charles Bridge statues and Nepomuk (`statues.ts`). Their owner adds them
  to this pass.

Source re-skins Charles Bridge's plain parapet with its sandstone
(`bridgeStone.ts`, `charlesStone`). Natively the parapet keeps the plain slab
colour in the scene and in the reflection alike. That is a separate gap in the
scene.

Status says so in `shared_lighting.river_mirror.families` and
`complete_family: false`.

**Resources.**

| Resource | Lifetime | Size |
| --- | --- | --- |
| Water sink: Rgba16Float 320 × 320, the water samples it | retained with the mapped water (startup, GPU recovery) | 819,200 B |
| Water river uniform (matrix + active, rect, texel) | retained with the mapped water | 80 B |
| River camera uniform (its own, never the scene's or the wet-street mirror's) | retained with the river owner | 80 B |
| River owner 4× Rgba16Float + 4× Depth32Float, 320 × 320 | retained with the river owner (startup, recovery; released with `none`) | 4,915,200 B (409,600 B single-sampled) |
| Per frame | | 80 B water uniform (only while active, once on turning off); 80 B camera on draw frames |

There is no per-frame allocation and nothing per scene target, so resize and
capture allocate nothing. The water's fragment stage binds one more uniform
(7 → 8) and one more sampled texture (11 → 12). It binds no new sampler (it
reuses the bank sampler, Source's LinearFilter clamp). Other stages are
unchanged. The measured delta is in
`.codex-attachments/post-metadata/river-water-limits.json`.

Status reports `shared_lighting.river_mirror`:
- readiness and `decided` (`off`, `inactive`, `draw` or `reuse`);
- `level`, `bank`, `water_drawn`, the serials, extent and plane;
- live `draws`/`reuses` and the family readiness.

`mapped_water.scene_model_mirror_ready` and `river_sink_gpu_bytes` are on the
water status. Draw statistics are `capture_draw.river_mirror_passes`,
`river_mirror_reused`, `river_mirror_slab_draws`, `river_mirror_slab_culled`,
`river_mirror_boat_draws`, `river_mirror_ferry_draws`,
`river_mirror_arch_draws`, `river_mirror_lamp_draws` and
`river_mirror_triangles`.

The bridge slabs add no GPU resource and no upload. Their chunks are already
on the GPU for the scene. The only cost is one more indexed draw per slab
chunk inside the river frustum, on draw frames. On the CPU, each tile with a
bridge holds one more 24 B role range. Its slab triangles no longer share a
chunk with other double-sided plain-material triangles in the same 64 m cell,
so a few more chunks may exist. The vertex bytes are the same, apart from
fewer shared vertices at those splits.

## Car environment atlas (the cars' mirrored street)

Source: `src/reflections.ts` (`KINDS`, `kindAt`, `STRIPS`, `STRIPS_ON`),
`src/main.ts` (`setCentre`, `NEAR_WATER`, `carPool.area`), `src/car.ts`
(`CarPool.areaOf`, `AREA_STEP`, `CAR_GLOSS`, `CAR_REFLECT`, `CAR_STRIPS`,
`CAR_STREET`) and `src/webgpu/vehicles.ts` (`carStreet`, `carCoat`).

What players see: every nearby car's paint and glass mirrors a street. Above
the horizon it is the sky; along it, the strip of `public/reflections.webp` for
the kind of area the car is in (old town, tenements, estate, villas, river,
park or country); below it, the road. A slanted panel mirrors more than one
facing the camera, glass 3.5 times as much as paint, and everything more when
wet, when the paint is also a little darker. Snow settles on roofs and
bonnets. At street level the reflection is softer (three mip levels down)
and weaker, as in Source. Lamps add their light to the gloss at night.

- **Families:** the Original Hatch (and the restored Source Hatch body), the
  near bank (every ordinary class, including the driven city car), the police
  bank, the formed Coupe and the formed Sedan, in the scene and in the
  wet-street mirror. Each uses its Source weight: close bodies ×
  `vWheelCoat`, passenger glass × 1, the Sedan's coachwork by finish (.018,
  .065, .085 or `vWheelCoat`) and its coach glass × 1.
- **Kind of area per body** (`kindAt`): open water within 40 m (the five
  `NEAR_WATER` points through the same `GroundView.water_at` the boats use)
  gives the riverbank. Otherwise the cadastral area from `districts.json`
  decides, and an unlisted area within 8 km of the Old Town Square gives
  villas. No area at all (or no `districts.json`, as for `ujezd_now`) gives the
  countryside. A body keeps its kind until it has moved 25 m. The kind rides in
  the lamp flags at `AREA_STEP` 256 (`paint.w` in Source), so no new varying,
  buffer or upload carries it. Gameplay, saves and physics never read it.
- **No vehicle mirror camera.** Source has no render-to-texture side or rear
  mirror. Door mirrors and mirror glass are ordinary car parts lit by this
  same gloss; nothing else is drawn for them.
- **Strips on:** `wantStrips(look) && loaded`. Native renders High, so the
  strips are wanted; until they are in, or if they fail, the cars keep the
  made-up street (Source's stand-in).

Resources (exact; nothing per frame, per target or per car):

| Resource | Owner, lifetime | Bytes |
| --- | --- | --- |
| Strips: `reflections.webp`, 1024 × 896 sRGB, 11 levels | car environment, prepared once before any car family (startup, GPU recovery); the facade displays adopt the same texture | 4,893,340 B, moved from the display owner's line (which drops to 5,592,404 B) |
| Stand-in texel (1 × 1) | from `Renderer::new` until the strips are in | 4 B |
| Car frame uniform `[strips on, street view, wet, snow]` | car environment | 16 B, written only when it changes |
| Sampler (repeat across, clamp down, trilinear) | car environment | — |
| CPU: kinds kept per body, districts | native `CarAreas` | 81,920 B of rows (2,048 × 40 B, reserved once) + the districts (≤ 4 MiB; `praha_now` decodes once, off the frame thread); status `cpu_bytes` is exact |

Bindings: every car family reads group 2, bindings 8 (uniform), 9 (texture)
and 10 (sampler). The Original Hatch had an empty group 2 and binds the
environment's own group. The near, police, Coupe and Sedan material groups
gain the three entries. Each of their fragment stages gains one uniform, one
sampled texture and one sampler; the varyings gain one flat `u32` (location
10 in the Hatch family, 13 in the Sedan).

Status: `shared_lighting.car_environment` reports the renderer (strips
loaded and shared, staged frame, uploads, bytes) and the areas (centre,
districts file, per-picture kinds, the Original Hatch's kind, lookups and
reuses).

## Ground relief and sky view

Source: `src/tiles.ts` (`relief`, `tinRelief`, `shadowersFor`, `refreshSky`),
`src/map/skyView.ts`, `src/shading.ts` (`LATTICE`, `broad`, `SKY_LEAST`),
`src/webgpu.ts` (`groundColor`, `groundGraph`) and `src/webgpu/common.ts`
(`skyAmbient`).

What players see: slopes facing the north-west sun are lighter and those
facing away darker, with the ground's broad variation baked in, on every
ground surface. Courtyards, narrow lanes and the foot of tall walls get less
of the sky's light, never less sun or lamplight. From above, every block
reads as a ring of bright roofs round a darker well.

- **Relief** (per tile, in its existing paid worker: `sop_world::ground_relief`).
  A TIN tile (14,586 of the 14,595 Prague tiles) gets `tinRelief`: one texel a
  metre (251²), each texel's slope sampled half a metre either side on the side
  its middle lies on, through the World's own TIN sampler with the lattice off
  it. The main-station tiles (59–61 × 61–63) and every `ujezd_now` tile have no
  TIN and get `relief`: one texel per lattice point (63²), banks and retaining
  walls as steps, and the edge slopes read from the four edge neighbours'
  heights (Source's `edges()` once they are loaded). The shade is
  `round(128·clamp(1 + 1.1(lit − 1), .55, 1.35))/127.5` with V8's `Math.hypot`,
  times `broad`, stored as three.js `toHalfFloat` does (mantissa truncated).
  `bare` heights are not in the current data and are not read.
- **Sky view** (`sop_world::sky_view`, shared with the shell walls' share):
  the 1 m field of the terrain plus the grounded (`minh` < 3), non-stairwell
  buildings of the tile and its eight neighbours, 16 rays × 15 reaches.
  `shadowersFor` drops neighbour outlines beyond the 60 m margin before the
  worker; ours keeps them, which changes no texel (they fall outside the
  field). The neighbours are read with the tile, so the map is Source's final
  state after `refreshSky`. The four glazed Wilsonova stairwells cast no sky
  shadow, as in Source; this also corrects the shell walls of tile 60_62.
- **Shading.** `source_ground_relief(p)` replaces the shader's own broad term
  (`fbm(.004p)·.14 + .93`) before wet darkening, puddles and snow; without a
  published tile it is exactly that broad term. `source_ground_sky(world)` is
  `base_lambert`'s ambient factor (`open·.7 + .3`), the hemisphere light only.
  Asphalt (and area and sheltered), setts (and area), pavement, every land id,
  Charles stone and setts, the tram bed, open water (after `pWater`) and its
  paved banks all read them. Every tier: Source gates neither on quality.
- **Quality contract.** `sop_world::ground_quality::Controls` is the plain
  by-value struct (`look`, `close_relief`, `street_detail`, `ground_fine`,
  `ground_flat`). A host builds it from its cached graphics choice with
  `sop_app::ground_controls::from_effective(&Effective)` (native:
  `graphics_settings.inputs()`), field for field and validated; a refused
  Custom value keeps the previous Controls. The tier values exist only in the
  graphics owner's `LEVELS` (`Tier::settings()`); no second preset table.
  Relief and sky view read none of these fields.
- **Mandatory before a page shows.** With materials the browser refuses a
  packet whose Shell or relief receipt failed or is missing (as it already did
  for the Shell); with physics, one whose physics IR failed. That is the
  tile's explicit failure receipt (no retry loop), never an unrelieved page. A
  page that physics needs is shown only once its cooked payload is installed.

### Browser Source worker recipe (the R65 Bus crossing)

The browser never fetches the offline facade cache, so its seed and every
Source tile job hold World's existing no-facade recipe
(`WorkerBudget::for_facade_cache(false)`: capture 336 MiB + Source pavement
scratch 32 MiB = 368 MiB), as native already does without a facade cache.
The job carries that recipe with its loan and checks the pair before any
phase; World's checked profile refuses facade buffers under it and checks
every phase (relief, Shell, partition, chimney, wires, bins) against the same
368 MiB. The collider cook that follows a build inside the same loan is
checked against the loan actually held, not the 384 MiB maximum. Material
decode keeps its own 384 MiB cold envelope.

The R65 evidence (`1796446455821-10084`: Bus in 2_1 heading north, 2_2
required and queued, no job) held 417,755,400 B of the 805,306,368 B limit,
so the 384 MiB loan was refused by 15,102,216 B. The 368 MiB loan admits
with 1,675,000 B left; relief adds 133,466 B (2_1's receipt, upper bound)
and the renderer's 65,536 B, leaving 1,475,998 B
(`node .codex-attachments/bus-admission.cjs` recomputes all of this from the
evidence, the source constants and the actual ujezd data). On the GPU, 2_2's
page (Queue copy × 2 plus its relief copy) has 17,869,458 B beside the
current page, the actors and the material charge with the relief atlas.

Resources (exact):

| Resource | Owner, lifetime | Bytes |
| --- | --- | --- |
| Receipt per tile (relief + sky texels, f16) | the PreparedTile, charged in its residency | ≤ 251²·2 + 250²·2 = 251,002 B plus the struct; prepared in ≤ 4 MiB of the same worker |
| Atlas: R16Float 2D array, 251² × 2 layers per slot | renderer, prepared before every ground material (startup, GPU recovery) | native 51 slots: 12,852,204 B; browser 10 slots: 2,520,040 B; plus the uniform |
| Uniform: grid, 32 × 32 toroidal tile directory, 64 slot records | renderer | 7,200 B; a page writes 48 B on upload and 4 B on publish/retire |
| Sampler (linear, clamp, no mips) | renderer | — |
| CPU bookkeeping | renderer; native streaming admission, browser shared credit | ≤ 64 KiB |
| Worker inputs (neighbour heights) and the tile's own lattice decode | the job's loan; each decode reserves exactly 3·n² + 1 B, charged before it is allocated | ujezd: 4 × 11,908 B + 11,908 B |
| Queue copy | browser: in the page's upload reservation (`chunks × 2 + relief`); native: the per-frame upload debit | ≤ 252,004 B once per page |

The atlas bytes come out of the tile cache's GPU envelope, as the other
renderer allowances do. A page's layers go through its bounded per-frame
upload with its chunks, the page commits only with them, its directory entry
is written when it becomes visible (an R1 replacement takes over its old
page's entry) and is cleared when it retires. Bindings: group 2, 20 (uniform),
21 (array) and 22 (sampler) on the ground hook, mapped water and tram bed
layouts: one sampled texture, one sampler and one uniform per fragment stage.
Pavement's layout reaches the 16-texture limit exactly; the GL translation of
every ground fragment needs at most 14 combined units.

Status: `asphalt_material.relief_skyview_ready` and `.ground_relief` report
the atlas (capacity, extent, uploads, committed and published tiles with each
receipt's kind, edges, shadowers, shade range, mean sky view and enclosed
texels) and pages that became visible without a receipt (`unrelieved`).

## Checks

- `node .codex-attachments/check-post.cjs all` (lane-local) runs rustc metadata
  type checks of all six crates (with sop-physics) and a linked CPU carrier. The carrier runs naga
  validation of every assembled module at 1× and 4× and checks that the WGSL
  and Rust uniform layouts agree. It also checks bloom geometry and bytes,
  Three's Gaussian kernels, day/night/wet bloom, blur gating, nearest-vehicle
  order and keyed de-duplication, and reprojection direction. For ambient
  shading it validates the shading modules at 1× and 4×, checks that the default
  modules contain none of the shading's code, and checks Three's magic-square
  and Simplex noise, the denoise kernel, half-size extents and bytes, and the
  per-frame and constant uniform split. For the mirror it validates asphalt,
  setts, pavement and land with the hook, both without the mirror (no group 2)
  and with it (96 B layout), using the actual ground WGSL. It also checks that a
  ground point reads exactly the texel where the object above it is drawn,
  including at eye height, in third person and overhead. The oblique plane keeps
  objects and clips anything under the street. Half-size extents and bytes, the
  32 MiB cap, the setting values and the wet gate are covered too. More mirror
  checks:
  - The reflected `StoneTransforms` and the camera-relative signal `View` put a
    point exactly where the reflected camera does. The scene's sun and tail
    bytes are kept, and poses staged against another eye are refused.
  - The tree-selection inputs are unchanged by the reflection.
  - The real `source_shaders.rs` assembles and validates every family shader
    (its own test), and the ground group-2 per-stage delta is measured on it.
- The ordinary scenario is
  `node scripts/rust-street-lamp-smoke.mjs --headlights --post`. It selects rain
  through the pause menu on the night route, then drives the original Hatch.
  Every drive picture, including a moving one, must go through the post chain
  with motion blur exactly where Source allows it. The checks cover GPU
  recreation, save and fresh restore. Add `--ao=on` (or `--ao=1|2|3`) to run the
  same route with Custom ambient shading. Every picture must then also have drawn
  the GTAO pass with its half-size target, through capture, GPU recreation and
  fresh restore. Add `--mirror` to run the same wet night drive with Full mirror.
  Every wet picture must then have drawn the reflected pass into its own
  half-size target, and the ground must have read it. A dry picture must draw
  neither. Every picture also checks Lights reflect: under Source's gate the
  staged streaks are drawn for the captured camera, and every light offered is
  accounted for. Outside the gate, and always with Full mirror, none are drawn.
- River model mirror:
  - The carrier checks the gate and plane, the river extents and bytes, the
    cadence (65 ms, 140/180 ms, 0.15 m, 1 m and 0.08 rad with three's
    `angleTo`), and that a hull point reads, on the water, the sink texel where
    the river camera drew it.
  - It validates the verbatim water assembly with the model term and measures
    the per-stage binding delta.
  - `node scripts/rust-water-smoke.mjs` now requires a river picture in every
    street picture of the Vltava (eye, third, rain, after GPU recreation) and
    none from above.
  - `node scripts/rust-boat-smoke.mjs` records each picture's river mirror and
    requires a street picture on the river that reflects boat hulls.
- Car environment atlas: the carrier pins every constant to the Source text
  (`CAR_GLOSS`, `CAR_REFLECT`, `CAR_STRIPS`, `AREA_STEP`, the 25 m reuse,
  `KINDS`, every `BY_DISTRICT` name, `CITY_KM`, the centre and `NEAR_WATER`)
  and the `carStreet` strip formulas. It validates the Hatch-family transform
  on the actual family source (LF and CRLF) and the verbatim Sedan assembly,
  and checks `kindAt`, the packing and its shader decode, the 25 m reuse and
  the capacity rule. Sop-render's own test validates the production near,
  police, Coupe, Sedan and Original Hatch shaders. Every `postShots` picture
  (`rust-street-lamp-smoke.mjs --headlights --post`) checks the shared strips,
  the staged frame against the picture's view and weather, and the kinds.
- Ground relief and sky view:
  - The carrier includes `ground_relief/math.rs` itself and compares it bit
    for bit with values node computes from the actual `shading.ts` noise text
    and three.js `toHalfFloat` (`.codex-attachments/relief-ref`): the lattice,
    `broad`, the shade rounding, `Math.hypot` and the half floats.
  - It validates every consumer's verbatim assembly (asphalt, setts,
    pavement, land with the mirror hook; tram bed and mosaic, Charles setts
    and stone, water), checks bindings 20–22 at group 2, the 7,200 B uniform
    layout, that each relief read is in a fragment stage, that the relief
    replaces the broad term exactly once, and the GL combined units (≤ 14;
    `post-metadata/ground-relief-units.json`).
  - Sop-world's own tests (Root) bake actual Prague tiles: the Old Town TIN
    tile 56_64 (extents, boxes, texels recomputed from the World sampler, roofs
    fully open, the same digest with and without the shell, residency charge)
    and station tile 60_62 (lattice, four edge neighbours, stairwells excluded).
  - `scripts/rust-asphalt-check.mjs` in `rust-route-smoke.mjs`: on the ordinary
    `ujezd_now` foot route, eye, third and overhead pictures, after GPU
    recreation and after resume, the route tile 2_1 must be published with the
    kind, edge neighbours and shadower count read independently from the map
    (lattice, 4, 395), a real shade range and sky view, and no page may become
    visible without its relief.
- The carrier also validates the assembled streak shader (records 48/16 B as in
  Rust). It checks the streak geometry against `streaks.ts` (mirror point,
  width, length, way, skips, cap, and the quad equal to three's instance matrix
  × PlaneGeometry), the gates, and signal flares and crossing glows with their
  linear colours. It checks that `source_ground_lit` is the assembled lambert
  with one lamp read and the `LAMP_MIRROR` term, and that every ground still
  validates.

This does not include device, performance or browser acceptance. The browser
host's Source materials path prepares the cars' strips before its displays and
stages the car frame each material picture; browser post follows once that
path carries the post chain. The shared CPU contract and WGSL support the
1× depth variant a WebGL2/WebGPU browser scene would need. The wet-street
mirror's CPU contract (`source_mirror/frame.rs`) and its ground hook are
backend-neutral as well. The other reflection families listed above remain
separate required capabilities.
