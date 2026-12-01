# Native life-size bag placement adaptation

This leaf deliberately corrects a known visible Source legacy-art mismatch.
It is **not** a claim of literal Source bag pixels. No Source TypeScript, bag
asset bytes, geometry dimensions, gameplay colours/IDs, clocks or carry state
change. Root owns the actual presentation proof, both consumers and GPU checks.

The failed Courier record `1796128282049-44856` shows a Foot orange box covering
the player's head. The carried root in `presentation::carried_bag_instance` is
faithful to the original hierarchy: Source `people.ts` creates an unscaled
`walker.body`; `main.ts` attaches `bags.back` directly to it. `boxGeometry` already
contains its Foot offset/lean and SCALE 1.35. Only the detailed Rocketbox person
gets the original +π/2 rig turn. Adding that turn or another attachment offset to
the box would be wrong.

Source `main.ts` sets FIGURE_SIZE to 1 at street height. Figures' own material
clamps enlarged geometry to that value; `bags.ts` uses an ordinary Lambert
material and misses that correction. Meanwhile the detailed avatar is genuinely
life-size and ignores the enlarged figure scale. This is the Source mismatch,
preserved by the literal native bag transform, rather than a corrupted cache.

CPU decoding the actual `female-adult-01.glb` (capture choice 0) and applying its
bind-world skin matrices gives head maxY 1.73877149 m; left clavicle Y 1.40280256 m.
The authentic Foot bag is Y 1.51327348..2.13276005 m. It starts above the shoulders
and reaches roughly 39 cm above the donor's head. These are asset bind-space
diagnostics, not exact animated-frame bounds or a substitute for picture review.

## Explicit Source-unit conversion

The new helper exports:

```rust
pub const BAG_SCALE: f64 = 1. / 1.35;
pub const fn scale(actual_life_size: bool) -> f64;
pub fn source_unit_matrix(body: glam::DMat4, actual_life_size: bool)
    -> Result<glam::DMat4, Error>;
pub fn source_unit_matrix_f32(body: [[f32; 4]; 4], actual_life_size: bool)
    -> Result<[[f32; 4]; 4], Error>;
```

The boolean is Root's **actual** street/life-size picture proof, not merely a
requested view or permission to invent readiness. True uses exactly Source
FIGURE_SIZE 1 / legacy SCALE 1.35. False preserves literal Source enlargement for
overhead or the unqualified/simple fallback. There is no fitted scale or local
translation. The helper validates an original proper rigid root, multiplies its
three basis columns by the selected uniform factor, and keeps translation and
rotation intact. Already scaled, mirrored, sheared, nonfinite or perspective
inputs refuse rather than double-applying the adaptation.

Apply the **same proof/factor to both Ground and Foot consumers in a view**.
Do not size only the carried bag: putting it down or picking it up would then
change one real object's dimensions. The Ground root remains the actual
T(terrain/sink)*Ry(heading); the Foot root remains the actual walker body including
support/jump/flight. Sink/terrain offsets are translations and are not scaled.
Within the adapted mode the original body edges become the factory's physical
0.44 m depth and 0.36 m height. Both poses preserve the same edge lengths. The
adapted Foot bounds are Y 1.12094332..1.57982226 m, spanning the shoulders while
leaving the upper head above the box. Overhead keeps the original enlarged bank.
The renderer must separately admit these two known uniform scales and apply
correct normal handling; this helper does not create renderer readiness.

The immutable bank remains SHA-256
`2b9cb3d36a3a65f9d39589d30f69c978f5d430d139ea407560c3d58e7d349a0a`.
Its Source preparation/attribution stays in [the asset note](rust-source-bag-pictures.md).

## Ground picture framing is separate

Projecting all 48 actual Ground vertices with that receipt's published model and
camera gives screen X 279.62..680.33 and Y 603.96..1021.09 on a 960×640 image.
The Eye origin is only about 0.4 m horizontally from the bag: Source Eye moves
0.30 m forward while ordinary putdown places it 0.70 m forward. Its pitch is
−37.24°. The bottom clipping is therefore expected framing. The observer should
use an ordinary backstep and aim at the actual bag, not move the mesh or terrain.

Focused CPU checks use the actual prepared Ground/Foot meshes and native
AvatarSource decode of the real donor. They verify physical edge agreement,
unchanged roots/overhead matrices, bad/double-scale refusal and the head/shoulder
bound above. All 3 pass, along with strict component Clippy, formatting and
whitespace checks. No GPU/game or Root build is run by this lane. The original
failed visual receipt remains a failure; new visual acceptance awaits Root's views.

Root now applies the helper to both actual Foot and Ground consumers using the
same street/life-size readiness proof. Renderer validation admits only proper
uniform 1 or 1/1.35 units, preserving Ground Y-only rotation and positive winding.
Four affected renderer checks, 20 native carrier cases and strict native/render
all-target checks pass; shared app/render Wasm compilation also passes. The next
owned-game capture must judge the repaired back, full ground Eye and normal
overhead views before appearance acceptance.

Frozen `4f19fbbf` (source `5abdbc4f`) now supplies those actual views in
`rust-courier-smoke/1796130250927-27236`. All four parcel captures were reviewed:
carried TPV/top and ground Eye/top. The head remains visible above the carried
box; the complete ground picture is readable at real standing eye height.
Normal overhead retains the enlarged Source picture. This accepts the bounded
parcel appearance repair, not full material/shadow parity or the whole job.
The overall receipt stays failed: its later photo backstep made the car's Source
capsule nearer than the bag, so E began boarding rather than pickup. The observer
now walks back to its actual drop position before E; selection rules are intact.
