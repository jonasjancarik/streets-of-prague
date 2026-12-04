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

## Checks

- `node .codex-attachments/check-post.cjs all` (lane-local) runs rustc metadata
  type checks of all five crates and a linked CPU carrier. The carrier runs naga
  validation of every assembled module at 1× and 4× and checks that the WGSL
  and Rust uniform layouts agree. It also checks bloom geometry and bytes,
  Three's Gaussian kernels, day/night/wet bloom, blur gating, nearest-vehicle
  order and keyed de-duplication, and reprojection direction. For ambient
  shading it validates the shading modules at 1× and 4×, checks that the default
  modules contain none of the shading's code, and checks Three's magic-square
  and Simplex noise, the denoise kernel, half-size extents and bytes, and the
  per-frame and constant uniform split.
- The ordinary scenario is
  `node scripts/rust-street-lamp-smoke.mjs --headlights --post`. It selects rain
  through the pause menu on the night route, then drives the original Hatch.
  Every drive picture, including a moving one, must go through the post chain
  with motion blur exactly where Source allows it. The checks cover GPU
  recreation, save and fresh restore. Add `--ao=on` (or `--ao=1|2|3`) to run the
  same route with Custom ambient shading. Every picture must then also have drawn
  the GTAO pass with its half-size target, through capture, GPU recreation and
  fresh restore.

This does not include device, performance or browser acceptance. The browser host
still uses the legacy direct draw, which has no Source HDR scene, so browser post
follows once that path exists. The shared CPU contract and WGSL support the
1× depth variant a WebGL2/WebGPU browser scene would need. Reflections and
mirrors remain separate required capabilities; ambient shading is no substitute
for them.
