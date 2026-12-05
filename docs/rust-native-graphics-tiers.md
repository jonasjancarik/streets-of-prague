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


Cold Source shadow resources are now an admitted renderer request (`shadow_quality::Quality`):
Sun 512/1024/2048/4096, Source Custom 8192, blur, every-frame versus the existing
24ms cadence, lamp 1024/2048 and Source lamp level 0–3. The actual device limit
clamps the sun size as `graphics.ts` does. Explicit `--lamp-shadows` remains a
one-run override; absent that option the actual Source row supplies the level.
High remains 2048/2048, radius1, level2, 24ms and the unchanged High shader path.

The shared atmosphere's retained getters now derive actual allocated map sizes.
Lamp texel snapping, blur and split-near viewports use that same admitted size.
Sun texels/blur use the actual texture width. Existing 80B sun and 480B lamp
uniforms, all group layouts/bindings, geometry, Source parents, bodies, clocks,
shadow caster coverage and atlas count are unchanged. The cache's checked 512MiB
World-tile carve uses the selected family's exact invoice; it is not an enforced
all-renderer/driver memory budget. Texture bytes are 1/4/16/64/256MiB for the five
sun sizes; low/high/open/near lamp maps total 20.5MiB at1024 or82MiB at2048.
The already-admitted posed atlas and camera/buffer/Queue terms remain charged.

Native Ultra installs the actual `src/webgpu/shadows.ts` filter: the pinned Three
IGN/Vogel math, five raw-depth searches within1.3m, .06/.25m blocker thresholds,
.036 penumbra, 1.6m maximum and five/ten comparison taps. The directional matrix
supplies the same metres-per-texel; its .5–1400 camera supplies1399.5m depth.
Every fragment receives its actual `@builtin(position)` (including reflected
viewports), so its noise is not reconstructed from the main camera. A bounded
cold declaration adapter preserves the frozen files and the existing helper API.
Only Ultra includes that filter; lower tiers do not carry its search code.
Browser Ultra is an explicit secondary admission gate, not a claimed GL2 port.

The additional adapter allowance is512KiB in existing CPU admission: input<=128KiB,
<=32 position declarations, <=64 fragment entries, fixed129 edit slots and bounded
inserted strings, one exact-capacity output and optional line-ending normalization.
No per-frame parsing, extra texture, sampler, GPU uniform, clock or actor is added.
Preparation errors follow the existing shader-validation scopes and cannot publish
a substitute filter. The existing actual-family Naga case covers both paths and
real typed facade/road/landmark assemblies; compiler/device execution remains Root.

Cold start and renderer-only recovery read the same accepted request. Live filter
swap remains explicitly unready. An unrelated Glow/AO edit cannot quietly select
an old Custom's different resource/filter request: the old admitted resource input
stays, with an explicit pending-resource note and opaque preference preserved.
No bound texture is mutated and no current material kit is discarded. Whole
presets remain gated; this cold family is not whole Low/Medium/Ultra acceptance.

Existing ordinary scenario extension, no new route/capture/time quotas:

```
node scripts/rust-water-smoke.mjs --settings-check --shadow-tier=ultra
```

This selects only the authentic tier's shadow fields in a Source Custom over
unchanged High context. The same pool/bridge walk, actual Eye/TPV/top pictures,
water controls and paused renderer recovery verify the requested/allocated
sizes, compiled filter, lamp level and cadence. Other `--shadow-tier` rows use
that same scenario. Actual image/coverage/performance qualification is Root's
serialized device gate. The full preset, same-device live filter transaction,
remaining material/presentation consumers, density, Auto and browser tiers stay
required.


Same-device Native shadow controls now use the existing Settings > Graphics row
(Enter opens Shadows; full presets remain pending). The six actual HUD rows use
the shared keyboard/controller/pointer commands and Source CS/EN labels. Source
`graphics`/`graphicsCustom` are written only after accepted resource publication;
unknown Custom siblings remain intact. A stored Custom that would also change
other unprepared consumers is refused without writing. Launch lamp-level
options remain fixed. Browser live changes remain explicitly unsupported.

The compatible transaction retains the exact atmosphere layout/token, shared
lighting owner, buffers, sampler objects, caster camera bindings, posed atlas and
all material pipelines. Only changed sun/low/high/open/near textures and the two
complete group-3 bind groups are candidates. All receivers, reflection/alpha
passes and casters fetch those current binds at draw time; they do not retain a
private copied atmosphere bind. No `install_atmosphere` call or material-kit
invalidation occurs. A filter specialization change still refuses (old preference
and ready kits retained); same-filter blur, cadence, map sizes and lamp levels
are live. A successful publication invalidates the old fit and lamp input so
that the next real picture recomputes coverage, width and texel snapping.

The previous fixed shadow carve is now a reservation in the SAME World cache's
GPU ledger. All page admission paths (including pending uploads and replacement)
subtract that reservation. Other existing family carves remain unchanged, and
World pages plus shadow current/candidate/Queue stay inside the same512MiB
World-family envelope. This does not claim an all-driver/global renderer cap.
The current family prepays its selected allowance before cold allocation. A live
candidate reserves actual changed texture bytes, or the positive retained delta
if larger, before allocation. Clearing new attachments has no CPU texture/Queue
pixel upload; the existing current family already covers bounded uniform Queue
staging. Both error scopes pop LIFO before the bounded acknowledgement. That
submission also acknowledges all earlier draw work before old handles retire.
Only after a checked device/atmosphere/request witness does an infallible publish
drop old texture/bind handles and transfer the positive delta from the SAME loan
without any drop/re-reserve gap. Cancellation drops only its own acknowledged
candidate. An acknowledged validation/allocation refusal keeps the old ready renderer. An
expired/failed Queue wait is typed separately: its candidate credit stays charged
through actual old-device destruction/retirement, then the existing recovery path
recreates the accepted request. The paused Game/CPU Scene is retained. Such work
cannot escape its loan through a later scene/cache replacement.

Exact current allowance is `50,974,996 + sun²*4 + lampMaps(lampSize)` bytes:
High2048/2048 is153,735,444B;1024/1024 is76,665,108B. Replacing both between these
sizes has179,425,556B current+new-texture peak before residual candidate refund,
beside actual page allocations. Larger edits may honestly refuse available
headroom. The fixed ledger heap is24B on64-bit (AtomicUsize plus Arc header);
Native additionally charges three actual TemporaryGpu records (current, retained
failed candidate and active candidate) in its existing CPU admission. Prepared
plus retired renderer handles are compile-bounded below16KiB in the already paid
512KiB cold host allowance. No per-frame manager, clock, material update, texture
mutation or new Scene/physics owner is added.

The existing `--settings-check` water walk now edits both map sizes/cadence/lamp
level, verifies Source writes and unchanged physical scene/device generation,
exercises explicit filter refusal, retains the accepted maps through its already
scheduled paused GPU destruction/recovery, then restores the original shadow
fields. It uses the original route, deadline and ten-picture quota. Existing F11
settings checking opens/backtracks the new page without writing. Root executes
compiler/declarations, actual shader checks and device acceptance; lane evidence
is Rust parsing, script syntax/source checks and whitespace only. Focused cases:
`same_cache_gpu_replacement_counts_pending_pages_and_transfers_without_gap`,
`shadow_controls_use_source_chips_actual_owner_and_localized_bounded_rows`, and
`shadow_custom_preview_is_read_only_and_commit_keeps_opaque_source_members`.
Whole preset/material/population/geometry/Auto/filter/browser gates remain open.


The first connected ground/material consumer uses the existing
`sop_app::ground_controls::from_effective` adapter once at admission/change.
Native retains the resulting World `Controls` beside its accepted Effective;
two actual records (current/candidate, expected48B on64-bit) are included in the
existing CPU admission. No second preset table or per-frame JSON/validation is
introduced. Capture, reflected and presented material packets use the same
accepted controls; cold preparation and GPU recovery use the same look/relief
values before their initial buffers are prepared.

This bounded family connects actual stone/masonry/finish grime and ground GRIT
to Source look, and non-stone facade plaster grain plus the existing static
kerb/rail surface gradients to closeRelief. Actual stone/masonry normal amplitude
`.41` is intentionally independent of closeRelief (webgpu/buildings.ts), while
rendered non-stone walls use `.16 * closeRelief`. Room detail and paint BARE stay
independent: WindowUniform.parameters.z retains room detail in bit0 and stores
look-disabled in bit1, a float integer in0..3. High keeps its exact existing0/1
bytes. The installed shader decodes the real room bit; Finish grime tests look,
not the unrelated closeRelief flag. parameters.w remains actual seasonal paint
BARE, roof_weather.x remains snow, and masonry/shop texture bindings11/12 are
unchanged. No atmosphere/material layout, texture, sampler or pipeline count is
added. Frozen shader files are unchanged; bounded installed adapters select the
existing flags. AsphaltFrame.control.y remains actual view/scan detail, z is
look and w closeRelief. Its existing24B Input consumes padding for the two flags;
the48B GPU frame and its ordinary Queue upload stay unchanged. Sports-ground
viewport height in eye.w is a separate owner and remains reserved.

Settings > Graphics uses Enter for the existing Shadows page and Right for the
new six-row Surfaces page. Only the supported relief edit is live, through the
same keyboard/controller/published-HUD pointer commands and canonical Source
`graphics`/`graphicsCustom` writes. An old Custom requiring other changed
consumers refuses without writing. Source look, streetDetail and spacing values
remain visible with explicit gates. In particular this is not global look or
whole quality acceptance: weather/sky/vehicle look consumers, real close
kerb/step/rail dry sheen and complete tread material, street hedge/grass/litter,
and spacing's real prepared-ground replacement remain required. Ground relief
and sky view continue at all tiers, and no collision, floor, Source parent,
mesh, density, page or support owner is changed by a material setting.

The existing water/settings route toggles the accepted relief, verifies Source
writes and unchanged unrelated fields/device/physical scene, retains it through
the already scheduled paused GPU recovery, and restores it using actual controls.
It retains the existing route/deadline/ten captures. F11 graphics checking opens
and returns from the Surfaces page without an edit. Pointer footer parsing also
recognizes the actual rendered Czech VLEVO/VPRAVO/NAHORU key labels. Focused
existing shader validation includes all installed facade and asphalt/land/tram
assemblies; two small record cases verify unchanged frame size/weather/phase,
room bit and BARE. Rust parsing, script syntax/source checks are lane evidence;
Root owns declarations, actual Naga/GL translation and serialized device/visual
acceptance. No performance gain or full preset/browser completion is claimed.
