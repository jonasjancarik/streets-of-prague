# Native lighting and reflections

Native **Enhanced** graphics include the wet paving and local lighting changes. Press **F9** during play to compare the extra indirect lighting without moving the camera. With `--developer-pistol`, use **Shift+F9**. The notice lasts two seconds and distinguishes an enabled effect from one the current camera cannot use. The switch is local to this session.

## Where to look

Start on the west pavement of **Újezd × Vítězná** below Petřín. Look east along Vítězná toward most Legií, then diagonally across the curving tracks. Use the same positions at 14:00 in clear weather and 22:00 in rain. Compare sunlit and shaded plaster in the afternoon, then wet stone, car paint and tram cables at night.

| Option | Effect in first and third person |
| --- | --- |
| `SOP_PROBE_GI=1` | Starts with the extra bounce enabled. F9 switches back to the usual lighting. |
| `SOP_LOCAL_REFLECTIONS=1` | Projects the active car reflection probe onto nearby façades. Choose Ultra or enable the probe in Custom. |
| `SOP_WIRE_GLINTS=1` | Moving vehicle and tram headlights catch the cables. Use traffic or trams after dark. |
| `SOP_WET_GLOSS=1` | Breaks up reflections across wet stone and adds glints from nearby lamps to rain-darkened mosaic. It narrows highlights on rail heads and softens rain streaks. Choose Full mirror for wet streets or pass `--reflections mirror`. |
| `SOP_WET_RAYS=1` | Experimental hardware visibility for wet highlights. Use a native Vulkan adapter with ray queries. Disabled by default, including in Enhanced. |
| `SOP_LAMP_DISTRICTS=1` | Groups the existing arm-lamp colours in 200 m blocks. Warm street lamps get a round amber halo that changes size gradually with distance. Bulb colours are inferred. Pole positions come from the survey. |
| `SOP_OVERHEAD_WINDOWS=1` | Reuses the window atlas on the walls visible between roofs and streets at normal overhead zoom. Independent of the optional detailed models above. |
| `SOP_SKYLINE_HAZE=1` | Retains contrast on distant towers above the street fog in long views. In rain at night the lit clouds brighten upper storeys. |
| `SOP_STREET_CARS=1` | Keeps ordinary vehicles in view through long lenses. A 1.8 m wide car gets about 14 pixels of width at the cutoff, up to 250 m. The existing nearby cars, model detail rules and lamp map stay in place. |
| `SOP_SHADOW_PLANE=1` | Tests a softer sun-shadow edge on angled walls with Ultra soft shadows at street level on Windows and Linux. The normal overhead filter stays in place. |
| `SOP_FRONT_RANGE=tier` | On Ultra, allows hand-modelled façades out to 56 m. The existing limit is 42 m. |
| `SOP_FRONT_RANGE=max` | Lets Ultra use the existing maximum of 54 fronts within 84 m. Other model budgets stay the same. |
| `--ao street` | Runs the existing ambient shading pass on its lightest setting in street cameras. Skips shading overhead and keeps the texture ready for a camera change. |

For a local comparison in PowerShell, use the same release executable, map and models for both settings. Set the environment variables before starting each run. The picture runner also accepts separate executables in `--sets`. Use a matching save profile and fixed quality for performance measurements.

```powershell
$env:SOP_PROBE_GI = '1'
$env:SOP_WIRE_GLINTS = '1'
$env:SOP_LOCAL_REFLECTIONS = '1'
$env:SOP_WET_GLOSS = '1'
$env:SOP_LAMP_DISTRICTS = '1'
$env:SOP_FRONT_RANGE = 'max'
$env:SOP_OVERHEAD_WINDOWS = '1'
$env:SOP_SKYLINE_HAZE = '1'
node scripts/rust-look.mjs --out docs/evidence/ujezd --spots ujezd-vitezna@22,ujezd-wires@22 --weather rain --quality ultra --size 1600x900 --views eye,overhead --life --trams --reflections mirror --ao street
node scripts/rust-look.mjs --out docs/evidence/day --spots ujezd-vitezna@14,ujezd-wires@14 --weather clear --quality ultra --size 1600x900 --views eye,overhead --life --trams --reflections mirror --ao street
```

Set `--bin` to the preview executable and `--assets` to the public directory if the worktree has no local game or assets. The scripted test command `{"op":"probe_gi","enabled":true}` uses the session switch. Check `indirect_light.active`, `settings.graphics.car_probe.gpu.projected_walls`, `wires.gpu.glint_beams` and `shared_lighting.post.ambient.drawn` in the status reply. Allow two complete cubemaps to warm up.

### Matched GI captures

Run the screenshot tool with `--compare-gi` for one load per viewpoint. It enables the field, hides the interface and checks that the camera and simulation time stay fixed during the switch. It saves the original eye picture plus `-eye-gi-off.png` and `-eye-gi-on.png`. On a trial that supports the reference control it also writes `-eye-gi-reference.png`, using the original street probes in the same process. A requested trial that falls back to those probes fails the comparison.

```powershell
node scripts/rust-look.mjs --out docs/evidence/ujezd-gi --spots ujezd-vitezna@14,ujezd-vitezna@20.5 --views eye --compare-gi --gpu-backend vulkan --quality ultra --size 1600x900 --weather clear --ao street --reflections mirror --life --trams
```

For rain use a different output directory with `--spots ujezd-vitezna@22 --weather rain`. To test the separate ray-query build use its path with `--bin` and set `SOP_SOLARI=1`. The DDGI build uses `SOP_DDGI=1` instead. For each trial set only its own flag. Both builds accept `{"op":"probe_gi","enabled":true,"reference":true}` on the test port. Omitting `reference` restores the trial.

Measure a separate live walk using `scripts/rust-compare.mjs`. Its `--gpu-backend` option applies the same backend to both executables. Both scripts accept `auto`, `dx12` and `vulkan`. The usual default is unchanged. Check the first and last light snapshots in the results before attributing a timing to either implementation.

### Two views along Újezd

For the portrait comparisons, stand on the east side at Mělnická in rain and look north from náměstí Kinských in the morning. The saved views include the camera pitch and vertical angle of view. Override the latter with `--fov` on a walking shot. The game also accepts `--eye-fov` at launch. Both leave the player's saved lens alone. `--no-hud` hides the interface only for scripted PNGs.

```powershell
node scripts/rust-look.mjs --out docs/evidence/melnicka --spots ujezd-melnicka@22 --weather rain --season 319 --quality ultra --size 864x1151 --views eye --life --trams --reflections mirror --ao street --no-hud
node scripts/rust-look.mjs --out docs/evidence/kinskych --spots kinskych-tele@9 --weather cloudy --season 319 --quality ultra --size 864x1151 --views eye --life --trams --reflections mirror --ao street --no-hud
```

The upper windows, drum and copper dome of Smíchov 612 on the Plaská corner reuse the roof mesh builder. The builder checks the surveyed roof shape and height at this address before adding the detail. See the [view across the tracks](https://commons.wikimedia.org/wiki/File:Ul._%C3%9Ajezd_-_Plask%C3%A1,_05.05.2009_-_panoramio.jpg) and the [view along Plaská](https://commons.wikimedia.org/wiki/File:Plask%C3%A1,_od_%C3%9Ajezdu.jpg). `ujezd-plaska` gives a closer view.

## How the effects work

**Overhead walls.** The top-down camera sees the sides of tall buildings near the edges of the screen. Only walls with a prepared replacement switch from plain survey triangles to the existing façade atlas. The overhead view draws the complete list of wall vertices even when the previous street view still has a partially hidden wall in its index buffer. It reuses the same pattern of lit flats and skips parallax interiors, reflected shopfronts and detailed plaster. Party walls stay bare. No extra wall meshes or textures are requested.

**Daylight.** The game reuses an idle lamp texture. Three 32 × 32 layers sample incident light at different heights. Each probe gathers 36 rays against a coarse grid of coloured walls and a road surface. Direct sun, occlusion and one exchange of reflected light between walls are evaluated before the gather. The stored colour and incoming direction occupy 48 KiB. Nearby updates run in the native worker pool, with the old atlas and its original centre kept together until a matching result arrives. A camera jump, a fresh scene or a mode change can still require a synchronous rebuild.

**Night.** Three samples of the shadowed street-light texture estimate the light returned from the pavement to nearby vertical surfaces. The sample height comes from the existing lamp data. Roofs and upward-facing surfaces skip this contribution. F9 leaves direct lamps and headlights alone. `SOP_LOCAL_LIGHT=lamps` or `off` disables the bounce path, including the preview.

**Car glass and paint.** The game already captures a cubemap one face at a time. This adapts [Arm’s local cubemap projection](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/achieving-high-quality-mobile-vr-games) to two finite surveyed walls. Coincident wall sections cannot crowd out the opposite façade. Each completed cube keeps its own projection during crossfades. The correction fades out past corners and roof lines. A wet, clean car keeps sharper reflections than a dirty one. The probe reuses the ordinary lamp map at night. The three lamps with close shadows can reflect in glass and paint when visible in the shadow atlas. Car profiles without that atlas keep the projected cubemap alone. No new scene capture is required.

**Wet paving.** In street views, Lights and Enhanced Full mirror gather the working vehicle lights, signal lenses, shop windows and lamp heads by direction from the camera. Signal hoods restrict their viewing angle. Surveyed wall segments mask hidden sources and soften the change at corners. Paving, road paint and tram rails share these lights. Each material uses its own height, tilt, water coverage and ripple pattern. The three close shadow maps refine visibility as they move between fixtures. Bicycles and motorcycles keep their fitted lights and road beams at street level. The normal overhead view retains their larger markers and the original streak pass.

Full mirror also draws the street from a camera reflected in a single ground plane. Rough surfaces use four additional samples of that half-resolution image, aligned to the projected vertical. The filter keeps coverage and colour together. The pixel footprint fades fine detail with distance. The normal overhead view and smooth puddles keep a single reflection lookup.

**Wet ray queries.** Set `SOP_WET_RAYS=1` for the process and start with `--gpu-backend vulkan --weather rain --reflections mirror`. In a wet street view after dark, check `shared_lighting.streaks.renderer.surface.ray_queries` in the capture JSON. The shader traces one visibility ray from a wet surface to each contributing light. It estimates the softness of the shadow from the blocker’s outline and the size of the light. The scene uses surveyed wall sections, oriented boxes for nearby traffic and posts, and rounded shapes for people. Where a detailed lamp shadow is available it takes over from the simplified shape. Small gaps, transparency and detailed silhouettes remain approximate. The main mirror and indirect lighting keep their existing rendering paths. Unsupported adapters and neural interop use the usual street visibility checks.

**Wires.** The wire shader derives the cable axis from the existing ribbons. Up to four nearby headlight groups contribute, fading near the selection boundary. A change uploads 192 bytes.

**Soft sun shadows.** The optional filter accounts for the receiving surface’s slope at each depth tap. It uses a fixed ring to estimate the blur radius and the centre depth for narrow objects. It keeps the existing texture and 16 filter taps. Check thin poles and cables at a low sun angle. A single tangent plane is a poor estimate across sharp corners.

**Limits.** The indirect light field approximates outdoor walls and ground. It does not trace arbitrary geometry, interiors or moving occluders. Cables use estimated upward spill. A single ground reflection plane can slip on hills. A two-wall proxy cannot represent every surface at an intersection. The extended front range still uses the existing bounded queue and can add load during travel. Only the optional wet visibility queries require hardware ray tracing.
