# Native mission dialog portraits

Accept an ordinary job with J and continue its briefing with E, Enter, Space or
its actual dialog panel. Native now presents the eight authored `portraits.ts`
speakers (Courier, driver, paramedic-f, conductor, foreman, mechanic, barmaid,
bouncer), over the original Hradčany skyline. These are illustrated mission
speakers, separate from the character picker's fourteen avatar portraits.
Source line text, translated names/footer, job actions, timing, wallet, actor
ownership and Source-format saves remain authoritative. There is no portrait
state in a save. Text and actions remain usable when artwork is pending/refused.

The responsive bottom frame follows the original 210×200/110×110 paper frame,
skyline crop, bottom-anchored portrait and400ms opacity. Text uses Native's
existing Czech-capable HUD glyphs. Default HUD placement is unchanged; dialog
text uses the same prepaid vertex bank with an explicit placement and actual
panel hit rectangle. Browser's equivalent portrait adapter remains required;
this return connects Native only and does not claim whole-platform completion.

A request is authenticated against the actual dialog owner/generation/run/line,
scene epoch and Renderer identity. Advancing hides the old image immediately.
One bounded worker runs at a time; late/stale results drop their real payload
before refund. Same-dialog device recovery preserves cached text/layout and
fade age, rereads/authenticates the fixed source pixels, then waits for actual
GPU upload acknowledgement. Other dialogs/epochs cannot inherit that receipt.
Pause covers the portrait with its normal menu while uploads may finish; it
does not advance the mission/game clock. Ordinary menu/reset ownership stays
in the existing runtime. The initial LoadedMvp Cache handoff additionally
checks paid retained owners; it cannot orphan a private worker/queued copy.
The optional scheduling intent uses the existing actor wait with a checked
revision and actual Cache-admission identity. Same-sized independent requests
invalidate it; cancellation cannot clear another owner or refund a live bank.

The fixed catalogue checks each exact encoded length/SHA256, still-image alpha
contract and authored dimensions before image allocation. The opaque skyline
reserves its full RGBA output before RGB decode, then expands backward inside
that allocation after decoder scratch has dropped. Existing alpha portraits
retain the two-ring straight-alpha colour bleed. The actual nine-asset allocator
case measures21,213,231B decoder/output peak for the skyline (+399,458B encoded),
with all eight speaker peaks≤6,121,748B. A32MiB Source Cache CPU loan covers one
image's preparation and stays owned through its upload ACK; no decoder is run
per frame. Unknown bytes/dimensions refuse before publication.

Mission images have their own textures/bind group over the existing quad WGSL
and per-output OETF pipelines:17,088,904B textures +8,192B instances =17,097,096B.
Actual aligned Queue rows are reserved separately before every upload (skyline
14,745,600B; maximum real speaker2,539,520B), and a bounded recurring quad write
holds8,192B until actual ACK. Typed retained host/Arc/callback/String/instance
headers are prepaid before allocation. Resource handles/pixels drop before
loans. A final bank-drop queue fence also covers its last submitted draw, without
per-frame callback churn. Queue callbacks retain bank credits after cancellation or
old-device destruction; no future ACK or hypothetical old-resource refund is
used for admission. Refusal leaves text usable and reports the real wait/error.

Checks use the existing Render `portraits` integration target and production
Native/shared-Wasm Clippy, not a game launch. The existing ordinary classic
Courier observer adds `--mission-portraits`: wait for actual line/speaker GPU
ACK and submitted Source draw, inspect top/eye captures, pause/recover the GPU
on the first actual briefing line, then normal quit with unchanged Source counters/money and no saved portrait
fields. Existing Courier travel/save/resume evidence is reused; this art-only
option does not replay or qualify that full journey. No actor, goal, money or pose is injected. Run only on a leased GPU:

```powershell
node scripts/rust-courier-smoke.mjs --binary=EXE --near-traffic-cache=BANK --seed-profile=GENUINE_FOOT_PROFILE --mission-portraits
```

Actual device fit, crop/readability at top/eye height and paused recovery remain
qualification gates until that existing scenario is executed on the combined
candidate. CPU checks do not establish GPU fit or frame-time improvement.

## Open Eye output diagnosis

The R174b two-line Courier run produced readable authored art/text and a real
paused GPU recreation, but its recovered Eye PNG has a black World. Top/TPV
show Prague. Money/job/reputation counters stay exact; the mission receipt
sequence advances with ordinary live updates and dialog commands. The original
failed receipt remains failed. This is bounded art/counter evidence, not complete
Eye/recovery appearance acceptance.

Native test captures can now append `capture_primary_hdr` to the same sidecar
JSON: four texels and a complete finite/range scan of the actual resolved
`Rgba16Float` primary image that post reads. When Glow drew this frame, its
existing bright and completed-glow images are scanned too. Images are copied
after that capture's scene submission, before another
camera/frame can be accepted; post never modifies this input. The existing
camera, frame, Scene/physics and body records identify the same capture. Renderer,
Source-scene generation, target and sample-count checks precede every copy.
Each sample keeps exact half bits, explicit finite flags and optional decoded
values; infinity/NaN is not clamped or silently serialized as an ordinary value.

At 960×640 the World sample pixels are [240,160], [480,160], [720,160] and
[480,213], below the normal top-left HUD and away from the top-right minimap
and bottom dialog. World and output coordinates are both recorded if resolution
differs. This adds no rendering or recurring gameplay work. Native alone requests
COPY_SRC when the adapter supports it; browser/WebGL2 target usage is unchanged.
Photo/feedback stays on its existing clean path. A missing Cache, format support
or actual diagnostic loan produces `capture_primary_hdr_omission` and keeps the PNG.

The extra readback uses the actual checked 256-aligned image rows: at960×640
primary4,915,200 B plus two240×160 bloom images327,680 B each =5,570,560 B.
It is appended to the existing PNG buffer and uses its one map callback. The
SAME Cache prepays all actual GPU readback bytes and their mapped CPU image,
typed Plan/Snapshot/scan workspace/loan/Arc/callback headers plus the8,192-byte
streaming JSON writer (see `native_capture_hdr::CPU_FIXED_BYTES`). Admission
precedes allocation; insufficient credit truthfully omits the diagnostic and
preserves the PNG. The scan visits texels only (not aligned padding), reports
finite min/max, nonfinite pixel/channel counts and the first bad pixel's exact
half bits/coordinate. JSON stays bounded; images are not serialized into it.
No second JSON tree or whole-record serialization Vec is introduced. Caller
and callback retain the real loans through mapping and file serialization. Map
success proves copy completion; aborted/error/drop paths keep the loan behind
one actual Queue-completion fence. No future ACK is used as admission credit.

The existing Courier runner has a smaller diagnostic mode: genuine Foot seed,
ordinary walking/entry into its real Original Hatch, Eye Glow on/off/restored
through ordinary paused Settings plus TPV captures, quit.
It accepts no job and does not replay a drive/save/recovery lifecycle:

```powershell
node scripts/rust-courier-smoke.mjs --binary=EXE --near-traffic-cache=BANK --seed-profile=GENUINE_FOOT_PROFILE --eye-capture-check
```

This mode checks capture ownership/schema, not visible-world success. Compare
the raw samples to the actual PNG before choosing a camera, scene-input or post
correction. The existing `--mission-portraits` mode also records the samples on
its already required captures. Root serializes device runs; no new run is implied
by the source/CPU checks.

R176's full scan established that the Eye image already contains3,866 nonfinite
RGB pixels before bloom; the same pixels remain when Glow is off. Bloom spreads
those values through the complete picture. The first bad pixel[17,0] meets the
Original Hatch's opaque roof at roughly0.137m, not its hidden glazing or SELF.
The existing complete formed-Hatch fixture's two asset hashes match the actual
public GLBs. On that tiny footprint, absolute world coordinates near−4,198m
round multiple neighboring positions to the same f32 components. Source car
wear's derivative cross product can become zero before its normalization.

The correction is local to that producer: use each material's existing shading
normal only when the geometric derivative's squared length is zero or nonfinite,
then apply the existing camera-side orientation. Finite nonzero derivatives keep
the original Source computation. All eight car-wear closures pass the already
computed normal, including far/near, Original, Coupe/Sedan and service families.
There is no new varying, vertex ABI, binding, target, Queue write or gameplay
state. The existing cold shader-text quote follows the actual included WGSL
length; budgets remain unchanged. Glow remains enabled. Native full-scan/device
acceptance of the correction is still required; this is not a performance claim.
