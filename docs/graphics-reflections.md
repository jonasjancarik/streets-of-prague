# Native lighting and reflections

These experiments live on `codex/graphics-next`. The usual directional lamps and soft daylight fill are still the defaults. Press **F9** during play to compare the extra indirect lighting without moving the camera. With `--developer-pistol`, use **Shift+F9**. The notice lasts two seconds and distinguishes an enabled effect from one the current camera cannot use. The switch is local to this session.

## Where to look

Start on the west pavement of **Újezd × Vítězná** below Petřín. Look east along Vítězná toward most Legií, then diagonally across the curving tracks. Use the same positions at 14:00 in clear weather and 22:00 in rain. Compare sunlit and shaded plaster in the afternoon, then wet stone, car paint and tram cables at night.

| Option | Effect in first and third person |
| --- | --- |
| `SOP_PROBE_GI=1` | Starts with the extra bounce enabled. F9 switches back to the usual lighting. |
| `SOP_LOCAL_REFLECTIONS=1` | Projects the active car reflection probe onto nearby façades. Choose Ultra or enable the probe in Custom. |
| `SOP_WIRE_GLINTS=1` | Moving vehicle and tram headlights catch the cables. Use traffic or trams after dark. |
| `SOP_WET_GLOSS=1` | Softens the reflection on wet stone. Choose Full mirror for wet streets or pass `--reflections mirror`. |
| `SOP_FRONT_RANGE=tier` | On Ultra, allows hand-modelled façades out to 56 m. The existing limit is 42 m. |
| `SOP_FRONT_RANGE=max` | Lets Ultra use the existing maximum of 54 fronts within 84 m. Other model budgets stay the same. |
| `--ao street` | Runs the existing ambient shading pass on its lightest setting in street cameras. Skips shading overhead and keeps the texture ready for a camera change. |

For a local comparison in PowerShell, use the same release executable, map and models for both settings. Set the environment variables before starting each run. The picture runner also accepts separate executables in `--sets`. Use a matching save profile and fixed quality for performance measurements.

```powershell
$env:SOP_PROBE_GI = '1'
$env:SOP_WIRE_GLINTS = '1'
$env:SOP_LOCAL_REFLECTIONS = '1'
$env:SOP_WET_GLOSS = '1'
$env:SOP_FRONT_RANGE = 'max'
node scripts/rust-look.mjs --out docs/evidence/ujezd --spots ujezd-vitezna@22,ujezd-wires@22 --weather rain --quality ultra --size 1600x900 --views eye,overhead --life --trams --reflections mirror --ao street
node scripts/rust-look.mjs --out docs/evidence/day --spots ujezd-vitezna@14,ujezd-wires@14 --weather clear --quality ultra --size 1600x900 --views eye,overhead --life --trams --reflections mirror --ao street
```

Set `--bin` to the preview executable and `--assets` to the public directory if the worktree has no local game or assets. The scripted test command `{"op":"probe_gi","enabled":true}` uses the session switch. Check `indirect_light.active`, `settings.graphics.car_probe.gpu.projected_walls`, `wires.gpu.glint_beams` and `shared_lighting.post.ambient.drawn` in the status reply. Allow two complete cubemaps to warm up.

## How the effects work

**Daylight.** The game reuses an idle lamp texture. Three 32 × 32 layers sample incident light at different heights. Each probe gathers 36 rays against a coarse grid of coloured walls and a road surface. Direct sun, occlusion and one exchange of reflected light between walls are evaluated before the gather. The stored colour and incoming direction occupy 48 KiB. Nearby updates run in the native worker pool, with the old atlas and its original centre kept together until a matching result arrives. A camera jump, a fresh scene or a mode change can still require a synchronous rebuild.

**Night.** Three samples of the shadowed street-light texture estimate the light returned from the pavement to nearby vertical surfaces. The sample height comes from the existing lamp data. Roofs and upward-facing surfaces skip this contribution. F9 leaves direct lamps and headlights alone. `SOP_LOCAL_LIGHT=lamps` or `off` disables the bounce path, including the preview.

**Car glass and paint.** The game already captures a cubemap one face at a time. This adapts [Arm’s local cubemap projection](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/achieving-high-quality-mobile-vr-games) to two finite surveyed walls. Coincident wall sections cannot crowd out the opposite façade. Each completed cube keeps its own projection during crossfades. The correction fades out past corners and roof lines. A wet, clean car keeps sharper reflections than a dirty one. The probe reuses the ordinary lamp map at night. No new scene capture is required.

**Wet paving and wires.** Rough surfaces use four additional samples of the existing half-resolution ground mirror, aligned to the projected vertical. The filter keeps coverage and colour together. Smooth puddles and overhead views keep a single lookup. The wire shader derives the cable axis from the existing ribbons. Up to four nearby headlight groups contribute, fading near the selection boundary. A change uploads 192 bytes.

**Limits.** The light field approximates outdoor walls and ground. It does not trace arbitrary geometry, interiors or moving occluders. Cables use estimated upward spill. A single ground reflection plane can slip on hills. A two-wall proxy cannot represent every surface at an intersection. The extended front range still uses the existing bounded queue and can add load during travel. These experiments do not require hardware ray tracing.
