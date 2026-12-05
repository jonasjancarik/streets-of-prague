# Native Source Look

The existing Surfaces row now requests the genuine Source `look` input. It
chooses Custom and writes `graphicsCustom.look` only after all applicable
current Source owners are prepared. A busy restore, missing kit, unresolved
shade support or incompatible stored Custom keeps the old value and writes
nothing. Keyboard, controller and ordinary pointer use the same command.
Whole presets remain gated: this is not global preset/content completion.

## Connected consumers

- Source `DIRT`: existing stone/display/ground shader controls and the facade
  Look bit. Masonry and infill now use Look for grime independently of close
  relief. Paint BARE season, room-detail bit, weather and UVs stay independent.
- `LEAVES`: actual `webgpu/trees.ts` five-leaf layout, small-leaf gradients,
  TUFT_RIM and CROWN. Existing frozen tree shader/vertex/picture buffers stay;
  its installed adapter adds three varyings (13 locations, 38 components).
  Look switches fine leaves only; crown/rim, foliage/count/grid stay.
- `WEAR`: one canonical existing Coupe CAR_WEAR formula now also serves
  Original/near/cycle/far/formed Sedan/Bus/heavy/medical/fire cars at their real
  geometry coordinates. Existing tram/funicular/ferry/boat/air/furniture/
  signal/lamp/metro/stop/wire wear follows the same flag. Genuine funicular
  frame wear uses Source defaults (streaks .3, mottle .15; foot/grime/dust 0).
- Source `sky.curve`, grade, `look && water`, selected mirror/streak effects
  and `wantStrips(look)` consume the same cached request/frame. Independent
  Water and Reflections preferences remain stored. Existing reflection kits
  stay prepared while Look is off, so re-enabling does not drop live owners.
- `CAR_SHADE`: genuine Source UNDER (.5 shade, .4/.6 extents, .12 sides,
  1500 rows), one batched depth-tested soft layer, Source custom blending,
  no fog/texture/shadow/reflection membership. Physical ground placement uses
  the existing canonical four-height/YZX calculation once at accepted picture
  preparation; nonphysical rows reuse their prepared transform. It is not a
  body transform or COM-height approximation and never advances a vehicle.

The immutable 128-byte SharedLight uses only its audited former `sun.w`
padding: 0 means Look on, 1 off. No G3 binding/texture is added. Storage/Uint
road pose ABI is unchanged. Actual new varying requirements are checked:
near/cycles/Coupe 13; formed Sedan 16; Bus/heavy 11; medical/fire 12; trees 13.
Far traffic uses its own fragment; ordinary world pixels do not execute car
wear. Frozen installed shader sources remain unchanged.

## Ownership and invoices

UNDER CPU current/candidate recipes are bounded by 1500 and charged by actual
capacities in the existing Native vehicle-picture 2MiB guard/whole lamp 8MiB
invoice. Renderer CPU is `2*1500*64 + sizeof(Ready) + 3*WGSL.len()`; fine leaves
charge three literal/adapter copies, and car wear prepays `3*(18*WGSL.len()+16384)` bytes (133338 with LF source)
for both concrete profile/family variants plus bounded adapter text. No new actor bank.
The existing complete lamp-family regression still measures the whole sum.

UNDER GPU retained buffers are 192204 bytes. Its maximum pending Queue is
96016 bytes, for **288220 bytes** prepaid through the SAME Cache TemporaryGpu
region before allocation; World-tile GPU admission remains 512MiB. This is
not a claim that every external renderer bank is globally capped. The kit
has one camera/16-byte DIG input and existing lighting. Its CPU/current/
candidate buffers and real retained getter are included, with no free loan.

Current/candidate picture swaps are validated before publication. Exact full
keys dedup using the existing paid ordinal scratch, independently of local
lamp-radius filtering. UNKNOWN physical ground holds the previous accepted
shade recipes. Authenticated held population prefixes retain those recipes
without re-reading retired IDs; only camera projection changes. Actual new
scene epoch clears them. GPU recovery preserves CPU/map/body/accepted request,
rebuilds the same kit under its retained credit and reuploads the current
picture. Queue writes occur once immediately before the actual render pass,
never per accelerated fixed step. Preparation scopes pop LIFO before waiting;
a failed/unacknowledged prepare retires the device while its loan stays held.

The current gather includes actual admitted foreground, ordinary/far/formed,
Bus/heavy and service picture owners. The separately owned logical-parking
feature appends its already prepared dormant-only rows through
`native_car_shade::accepted_ground`; promoted rows remain Motion's. The exact
integration call is `self.parking.visit_accepted_ground(&mut |id,car,ground,h|
accepted_ground(out,Key::City(id),car,ground,h))?` before `out.finish_shades()`.
No placeholder parking module is introduced. Parking owner supplies this
adapter with its coherent feature; the existing admitted profile is runnable.

## Focused acceptance

The existing assembled Naga family case covers actual fine leaves and all
new car consumers, including soft-shadows and current GL texture transport
through the existing road gate. Existing preference cases check opaque
siblings, preview/read-only behavior, independent Water and gated presets.
The existing heavy-light ownership case checks accepted/unchanged/held shade
publication; the unchanged whole lamp invoice checks the real enlarged owner.
Lane Rust/Node parser and diff/source checks pass; coherent declarations,
Naga, actual invoice/runtime and device checks remain Root's combined gates.

Ordinary existing route extension:

```
node scripts/rust-rapier-praha-smoke.mjs --look-check --binary=PATH --seed-profile=PATH --seed-slot=NAME
```

This reuses the real saved-Foot startup/60 fixed steps, actual published
pointer rectangles, Look off/on Source writes, same paused body/clock/keys,
Eye/TPV/top, actual shade draw counts and one same-state GPU recovery. It
restores Look afterward. It injects no pose/preference/render state.
Full native/browser quality/content, daylight appearance and performance
remain required; this route does not claim their completion.
