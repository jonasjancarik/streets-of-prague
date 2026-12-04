# Native Source sun and moon shadows

The installed Source atmosphere now owns one High 2048 directional depth map.
It uses the actual Source lighting offset, ViewOrigin, nine real terrain samples,
four-metre fit snapping, near/far limits and bias/normal bias. The five comparison
reads implement the default PCF tier; Ultra and lamplight shadow tiers remain
required follow-ons. No new simulation clock, RNG, physics body or source model
is introduced.

Atmosphere group 3 retains bindings 0–11 and adds uniform/depth/comparison sampler
12–14. The hardware census requires 15 bindings, seven fragment uniforms, twelve
sampled textures and nine samplers. A separately cleared one-pixel depth binding
prevents attachment feedback during the caster pass. Browser compilation retains
coherent disabled bindings; browser appearance is not qualified here.

The pass reuses current authoritative geometry, material alpha tests, skeletal
palettes, wheel/dent poses, vegetation wind/fall/flatten matrices and retained
moving furniture. Separate light-frustum selection includes offscreen static
chunks and retained traffic rows. Current coarse/fine parent exclusions and
landmark owner guards remain authoritative. Parachute wings and responder gear
cast; cords, effects, wakes, ordinary lamp meshes/glows/pools and signal heads do
not acquire invented Source casting flags. Source banners cast. Mapped hedge,
railing and chain casters retain their actual policy/alpha tests.

Only direct directional illumination and its specular term receive visibility.
Hemisphere/fill, emissive terms and local lamps retain their existing closures.
Frozen private stone/display/window WGSL bytes stay unchanged: the installed
material adapter adds the receiver prefix separately. Existing failed shader
and runtime receipts are retained.

The Source 24 ms stationary refresh is retained, with a deliberate Native
freshness guard: a changed fit matrix refreshes depth and receiver matrix
together. The exact final player-camera bytes must match the packet. Recovery
creates fresh cleared resources and reuses actual current geometry/poses.

Optional caster interest uses the existing Source cache/demand publisher, capped
to the real 400 m loaded footprint. Required gameplay, collision, restore and
support demands win. Status separately reports expected/current epoch, weak map
identity, clipped map edges, undeclared holes and ready/resident tile counts;
light-frustum membership alone never certifies complete coverage. This does not
establish all-city shadow coverage or final density acceptance.

## Resource invoice

* Retained explicit GPU resources: 16,777,216 B depth + 4 B fallback + 160 B
  receiver/caster uniforms = **16,777,380 B**.
* Admission allowance adds the maximal 160 B Queue uniform staging:
  **16,777,540 B**, carved from the same existing 512 MiB World-tile GPU admission
  alongside the prior pole/banner allowances. This is not a new global renderer
  allocator or a claim that external banks were already globally enforced.
* Compiler-evaluated fixed CPU allowance: **82,640 B** = Maps 656 B + 1,024
  additional eight-byte pipeline-handle slots (8,192 B conservative allowance)
  + retained traffic-tag/range growth 8,256 B + 65,536 B cold generated-shader
  allowance. Native optional-interest Mutex/weak-map metadata is additionally
  charged through its actual `size_of` in the same existing CPU admission.
  There is no new pose stream or copied caster geometry. Driver-private pipeline
  memory remains opaque, as for the existing material kits.
* Banner fixed CPU metadata changes from 20,344 to **20,352 B** for its one extra
  pipeline handle; its existing 8 MiB kit still fits (6,024 B spare). Prior banner
  evidence keeps its original invoice rather than being relabelled.

## Focused evidence and ordinary integration

Lane logs live under `.codex-attachments` (ignored). Connected feature and default
Native strict metadata pass; Render unit and the two affected private carrier
declarations are checked. Twenty-two actual generated shader variants pass Naga
without a device. The actual Ujezd 2_1/2_2 Source case checks the genuine 1150
public stance and nine terrain samples at noon and moon: finite fits, current
camera mismatch refusal, one declared coverage tile/no holes, and respectively
10/8 real opaque chunks inside the light frustum but outside the player frustum.
This is CPU evidence, not GPU appearance or a performance result.

Root's existing complete ordinary scenario is:

```
node scripts/rust-lamp-post-smoke.mjs --shadows --binary=<frozen-native.exe>
```

It uses the real banner-1150 Zborovská route, a fresh actual Source noon save,
ordinary walking/boarding/real collision, genuine outage, pedestrian fallen-pole
views and paused current-pose GPU recovery. Captures wait for current epoch/map
coverage and actual world/actor caster draws. `--banners` retains the prior night
scenario. Root owns serialized device checks, Eye/TPV/overhead review and clean
performance measurements. Muted audio output is not qualified by this run.
