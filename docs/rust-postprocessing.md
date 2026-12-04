# Native Source postprocessing

The native atmosphere profile (`--stream --source-atmosphere`) now finishes the
picture as `src/webgpu/post.ts` does on High and Ultra, on the retained linear
HDR scene:

1. **Motion blur** while driving and seen from the street (third person or
   cockpit, not overhead). Each pixel is reprojected from the scene's depth by
   the camera's travel during a 16 ms shutter (eight taps, longest smear 4.5% of
   the picture's height). The player's vehicle stays sharp. The four nearest other
   vehicles under way within 60 m are smeared by their motion relative to the
   camera, so a car keeping pace stays sharp. It starts at about 20 km/h and is at
   full strength by about 60 km/h. Turning the camera does not blur.
2. **Ambient shading** (Source GTAO and denoise, Custom only, off by default) is
   not implemented. A frame that asks for it fails explicitly.
3. **Bloom** as in Three's BloomNode. A quarter-size high pass reads the
   motion-blurred picture, followed by five halving separable Gaussian mips and a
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
| `PostState.ao_level` | Custom ambient shading 0–3 (refused above 0) |

`native_post_main::PostState` is the typed contract for the settings owner. That
owner persists the motion-blur preference and sets `tier_glow` from the graphics
tier.

## Resources

The bloom targets belong to the scene target. They are prepared with it at
startup, on resize and after GPU recovery, and with each capture target. They use
Rgba16Float: bright, plus horizontal and vertical textures per mip. That is
1.13 MB at 960×640, about 3.8 MB at 1920×1080 and about 15 MB at 3840×2160, with
an explicit 32 MiB cap. Retained buffers are a 560 B frame uniform and 2,560 B of
blur kernels. When post is installed, the scene depth is created sampleable and
read as sample 0 of the 4× depth. Status reports these under
`shared_lighting.post`, `capture_post_texture_bytes` and `capture_draw.post_*`.

## Checks

- `node .codex-attachments/check-post.cjs all` (lane-local) runs rustc metadata
  type checks of all five crates and a linked CPU carrier. The carrier runs naga
  validation of every assembled module at 1× and 4× and checks that the WGSL
  and Rust uniform layouts agree. It also checks bloom geometry and bytes,
  Three's Gaussian kernels, day/night/wet bloom, blur gating, nearest-vehicle
  order, reprojection direction and the ambient-shading refusal.
- The ordinary scenario is
  `node scripts/rust-street-lamp-smoke.mjs --headlights --post`. It selects rain
  through the pause menu on the night route, then drives the original Hatch.
  Every drive picture, including a moving one, must go through the post chain
  with motion blur exactly where Source allows it. The checks cover GPU
  recreation, save and fresh restore.

This does not include device, performance or browser acceptance. The browser host
still uses the legacy direct draw, which has no Source HDR scene, so browser post
follows once that path exists. Scene ambient shading, reflections and mirrors
remain separate required capabilities.
