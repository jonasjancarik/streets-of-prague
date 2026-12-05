# Native Source graphics: Water and immutable preset inputs

This connected slice finishes the actual Water control through existing Source
preferences, the shared Graphics page, Native keyboard/controller/pointer input,
the prepared mapped-water owner, normal/capture frames and device recovery.
Whole graphics preset readiness remains open below; it is not unlocked as a
no-op selection.

Source `graphics.ts` sets `WATER = look && graphics.water`. Its water preference
is independent: the stored nonempty `water` key is on only for `on`, otherwise
off; absent follows every tier except Lowest. Custom's `look` is read once with
its other held graphics settings. Native now caches that actual Source value,
keeps opaque `graphicsCustom` siblings untouched, and writes the independent
on/off key through the existing caught memory-first preference owner. It does
not edit a game save or its current map/actors.

The host exposes the row only with its genuine current prepared water owner.
A late readiness refusal keeps the previous setting and writes nothing. Once
ready, boolean changes need no allocation or asynchronous operation: the next
same-camera Source packet carries them through the existing water upload. The
Source slope and reflected-shine functions return zero while off; base colour,
ground/depth pair, shore/weir geometry, current ownership, support and collision
stay intact. River bank interest/mirror work follows the effective setting, as
Source does. The original effect's math remains unchanged when enabled.

`WaterFrame` grows64→80B with one explicit16B settings vector; no bank/street/cut
field is repurposed. Same G2 binding/count, target formats, textures, samplers and
draws. Actual binding size, buffer getter and Queue accounting use80B. Incremental
current16B + candidate16B + Queue16B =48B is prepaid from the same512MiB World-tile
GPU envelope; no cap increase or global-renderer-budget claim. The actual CPU
input grows16B, and the prepared owner adds one small atomic queued-state marker
inside its existing metadata allowance/getter. There is no new effect registry,
clock, decoded image copy or frame uploader. Recovery reads the same retained
preference; status distinguishes wanted from actually queued input (None on a
fresh device until an upload). Device error scopes keep their existing LIFO.

`sop_app::persistence::graphics::Effective` is the Source admission/change input,
derived from the existing17-field `LEVELS` plus Source extras and street budgets.
All five actual `src/graphics.ts` rows were compared exactly with that table in
the lane's small Source-data proof. `effective()` is for admission/change only;
renderers must retain its accepted value rather than parsing preferences each
frame. Unsupported stored Custom values produce an explicit refusal and remain
opaque on disk. No World→App dependency is introduced.

Ground/sky owner contract: plain by-value `look:bool`, `close_relief:bool`,
`street_detail:bool`, `ground_fine:f64`, `ground_flat:f64`. Lowest is
`false,false,false,4,8`; Low `true,false,false,4,8`; Medium
`true,false,true,2,8`; High/Ultra `true,true,true,2,8`. World owns its family request
type/recipe guards; Native adapts Effective to it. World does not own presets or
preference schema.

The existing ordinary water observer has `--settings-check`:

```
node scripts/rust-water-smoke.mjs --settings-check
```

It uses the same real pool/bridge route, Source noon save, actual water banks,
rain and existing GPU recreation. The pointer opens the real Graphics page,
turns Water off, checks the Source file and queued input, retains off through
device recovery, then restores it on. Two extra Eye captures fit the existing
10-capture quota unchanged. The ordinary geometry, support, owner, Base/depth,
mirror and cleanup assertions remain. Default/weir observer paths are unchanged.
Device execution, visual review and serialized performance remain Root gates.

Focused existing cases are extended for Source tier values, water persistence /
opaque Custom preservation, row capability and actual WGSL80B frame/effect gates.
Rust parser, JS syntax and actual Source-table checks are lane evidence;
declarations, CPU test execution and actual device acceptance are pending Root.

Required next consumers before whole preset readiness: variable directional
512/1024/2048/4096 maps and Ultra's authentic soft filter; lamp1024/2048 resources
and tier controls; simple people shadows; all street detail/LOD budgets and
population factors; surface/roof/clutter/weather/look switches, DPR/MSAA,
view/anisotropy/full-vs-half texture policy; the separate Ground/sky relief
family. Auto adaptation and full Custom remain required too. Native currently
uses the High shadow/material baseline; this descriptor and Water completion
are not a claim that those remaining switches already apply.


The next connected tier consumers retain one admitted `Effective` in the Native
settings owner. Startup and successful Custom changes decode it once. Unsupported
opaque Custom fields retain the previous admitted controls with an explicit
`source_input_error`; they are not rewritten. Rendering reads an immutable
reference. `whole_preset_ready` stays false while the families listed above remain.

Every Native near-car path (ordinary, capture, controlled owner and return) now
receives that row's actual car reach, as does cycle selection. The same cycle
owner receives the actual avatar reach. Existing Source hysteresis, driven minimum
reach, full identities, far pictures, rigid bodies and admission capacities remain
with their existing owners. This does not claim that all detailed-person budgets
or population factors are connected.

The river owner also uses the actual Source tier: Medium uses the existing 256px
extent and 180ms reuse ceiling, versus High's 320px and 140ms. It never reuses a
picture whose extent disagrees with the current drawing buffer/tier. Capture and
recovery read the same request; the existing maximum-size sink and textures are
unchanged. No additional GPU resource, upload, texture, sampler or clock is added.

CPU admission explicitly includes two `size_of::<Effective>()` records (retained
request plus the admission-time candidate) and one static error reference. Those
bytes are carved from the existing CPU envelope, not a new limit. The ordinary
`--settings-check` extension verifies the cached request remains unchanged while
Water changes and through its existing paused GPU recovery. Rust parsing, script
syntax and source wiring checks are focused lane evidence; declarations, actual
execution, visibility and performance remain the coherent Root gates.
