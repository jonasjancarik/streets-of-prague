# Browser Source world streaming foundation

`rust-host/index.html?world=source&backend=webgpu` selects real prepared Source
terrain/IPR/surface pages. B1 remains the default. This is a connected streaming
foundation, not full native parity.

The host uses the same Core Game, Physical handling, walking, E boarding,
presentation/camera and App Source-save adapters. `finish_prepared_home` prepares
actual foreground assets once, without also loading B1's eager 25-tile world.
`CacheGround` borrows only current complete pages with exact map/tile ownership.
Unknown indexed tiles hold movement and discard time debt. Map absence stays
blocked cell255 with unavailable height; no default floor is fabricated.

An owned cold job carries its full ticket, scene weak owner, source/map owners,
cancellation signal and real prepaid loan through fetch/build. No mutable
WebGame borrow survives tile IO. Retired jobs abort actual fetches and acknowledge
stale completion before another job starts. Failures stay visible in status.
Cold credit transfers through the existing same-cache `finish_reserved` checks.

Normal and facade streams enter a private page in batches of at most4MiB. Only
a complete page becomes drawn/playable. Current/swept player and parked-Hatch
support outranks camera interest. The Mvp convenience World retargets before its
birth tile can retire. Recovery rebuilds current retained pages without changing
Game, clock or Source documents. In this profile XR replaces the ordinary GPU
owner; returning uses normal recovery, keeping one funded set of pages.

Source import first loads its real indexed destination/support, holds input/time,
then commits through the unchanged save rules. Invalid or unsupported saves keep
live state and storage. The existing nine-page bound can explicitly refuse a
widely separated union of old and candidate support; no required actor is cut.

## Resource admission

One cold job reserves384MiB inside the same768MiB CPU envelope: nine slots, one
job. Tile JSON is bounded at512KiB, other tile inputs at2MiB, index/landmark
context at4MiB. Optional HTTP404 absence is distinct from transport failures.
Existing completed World packet/decoder/work guards stay in force.

Shared map/context, actual Model/action/evaluator/traffic allocations, encoded
tunnel assets, portable HUD CPU capacity and a256KiB host/handle allowance are
charged before retaining the first page. Each page additionally charges actual
portable GPU-handle vector growth and map bookkeeping. Actual foreground
buffers/HUD/atlas bytes and a conservative construction overlap are carved from
the same512MiB World-tile GPU admission; pending pages likewise reserve retained
plus construction space before upload, reducing to retained bytes on publication.
These are logical owned-buffer/handle invoices, not RSS or a global renderer cap.

Actual unchanged Source-ground recipe preflight (additional foreground/page
metadata is charged separately):

| Tile | CPU bytes | World GPU bytes | Normal chunks |
| --- | ---: | ---: | ---: |
|2_1|9,613,518|4,287,020|153|
|2_2|12,551,487|5,753,740|156|
|1_1|12,407,785|3,784,248|163|

## Focused checks and pending device run

The real three-tile CPU case passed: boundary ground/cells, unknown/foreign-owner
refusal, loan transfer, walking, actual E entry,134.415m northbound Hatch drive
across2_1 into2_2 with zero collisions, retirement and stale cancellation. Runtime
was0.58s; this is correctness, not a performance receipt. It explicitly models a
completed GPU-page acknowledgement and makes no appearance claim.

Set `SOP_SOURCE_DATA` to genuine `public/data/ujezd_now`, then run:

```powershell
./scripts/rust.ps1 test --manifest-path rust/Cargo.toml -p sop-world --test cache_ground_source actual_source_three_tile_ground_ticket_retirement_and_gameplay -- --ignored --nocapture
```

Affected Core/World/App/Render/Web strict Wasm metadata and JS syntax checks pass.
A preserved historical B1 release-graph codegen attempt built all four shared
crates, then refused Web: that old web-sys lacks ReadableStream reader features
already used by current Root transport. This is not a successful linked Wasm
receipt. Use the normal locked build from `rust-browser-host.md` with current
Cargo features and wasm-bindgen-cli0.2.130; do not copy old generated web glue.

The existing ordinary scenario extension is:

```text
node scripts/rust-browser-smoke.mjs --source-world --source-saves --recovery
node scripts/rust-browser-smoke.mjs --source-world --source-saves --recovery --webgl2
```

It preserves ordinary B1 walk/entry/exit, adds the genuine north boundary drive
and Source save preparation, and reuses pause/recovery/eye/third/overhead views.
This lane made no browser/GPU/performance run; device acceptance remains pending.

Full native Rapier, population/gameplay/transit/responders, standing/land/fence/
rail families, facade/landmark materials, weather/lighting/shadows/audio, wider
saves and XR/mobile/platform/resource/performance qualification remain required.
Flat-lit geometry is not evidence that these native consumers are complete.
Existing B1 receipts are preserved and do not qualify this opt-in profile.


The additive [`materials=source` consumer](rust-browser-source-materials.md)
connects the actual Shell/roof producer and shared Source HDR/material kits.
It has its own explicit limits and pending device gates; the plain foundation
profile and its evidence remain distinct.

## First actual device publication correction

R53 WebGPU receipt1796411189243-30416 failed at cold startup with `Source GPU
admission refused during recovery`. The guard compared aggregate
`Counts.collision_ready`, which intentionally counts every retained payload
including already published Coarse/Fine pages. A successful final upload left
that count unchanged, so the guard falsely rejected a completed page. It now
compares only exact Collision-stage residents awaiting GPU publication. All
resource, owner, stream-completeness and `coarse_ready` checks remain in force.
The existing actual three-tile CPU case covers this count transition; actual
browser qualification belongs to the corrected artifact. The failed R53 receipt
and its additional unclassified HTTP404 console error remain preserved.

## Named retained CPU owners

R168's moving Source route reached genuine driving/audio but the existing strict
ledger rejected463,856B of unnamed temporary CPU. Both allocations were already
funded and retained: the captured `shadows.recipe_cpu_bytes` guard is461,728B;
the actual wasm32 Police+arrest wrapper quote is2,128B. A one-off compiler
size diagnostic verified the latter against the same production graph, and was
removed. No allowance, loan, resource, refund, ACK or closed-ledger assertion
is changed.

The host now names each actual current/XR pipeline-recipe guard and each held
failed-shadow candidate CPU guard. The Source owner separately names the
current Police wrapper/arrest loan and any actual retained air-picture loan.
A prepared save-arrival candidate can admit its own Police before publication;
its existing candidate aggregate includes that distinct wrapper guard once.
Cold Law has no such Cache guard; its Wanted lives in the existing Graph loan.
State/View/route payloads and shared asset credits are not charged a second time.

Pipeline/module/layout references are still fields before `_recipe_cpu` and
drop first. Recovery destroys/drops the old BrowserGpu before its loan is
released. Cold creation has no published WebGame yet; recovery and live shadow
preparation hold an exclusive mutable host borrow, so their operation-local
candidate guards cannot be sampled by status until completion. A failed shadow
ACK instead keeps its explicit `shadow_failed` guard, which is now named until
actual GPU teardown. There is no separate retained/retiring BrowserGpu list;
ordinary and XR boxes are the host's actual retained owners.

The unchanged `rust-browser-source-world-check.mjs` lifecycle audit is exported
for focused offline replay. The actual failed receipt still rejects; naming
its captured recipe guard plus the typed wrapper quote closes exactly, while
omitting the wrapper or counting a recipe twice still rejects. This is captured
owner arithmetic, not live producer execution. The next ordinary full-profile
route must witness actual getter values and recovery on the serialized device.

## Live credit status and route preconditions

R171's focused route closed that ledger with0 unnamed bytes. Its later
`capturing_worker_shape_credit` label was stale: the actual Scene loan was
fully returned, borrowed bytes0, no job or completion pending, and Scene and
Traffic had both completed3,183 steps. Traffic prepares the same Scene directly
instead of calling `State::ready`, so a cached credit label could outlive its
owner's hold. Status now derives that hold from the real loan. Successful
complete Traffic preflight clears the prior Physics refusal; every funding,
support and sole-solve guard is unchanged. The existing actual R145 loan case
checks the displayed hold before restoration and its removal after restoration
without another readiness call, while retaining independent collider waits.
Those added status assertions await the combined CPU case; the lane's cold
Physics compilation was interrupted and is not counted as an execution pass.

The failed R171 car was genuinely obstructed: the deliberate audio handbrake
turn faced a wall and the subsequent horn sampling coast caused damage before
the forward-only street route began. The observer now runs that street route
and any requested moving wet-spray witness first, checks/records the genuine
route-start pose and damage, and retains all engine/tyre/horn assertions later.
A stationary engine witness uses bounded ordinary throttle; horn sampling uses
ordinary braking first. Audio reports actual weather/wetness and workload phase.
Earlier Clear audio positives remain separate; this ordering change does not
qualify a wet audio workload or the corrected full route without a new device
run. No pose, velocity, actor, route point or clock is injected, and an actual
obstruction still fails the existing bounded route checks.


### Redundant accepted ground donors

R174b's failed131.25s route had233,978B less than the unchanged318,767,104B
SourceGround cold recipe. Its nine donors included2_2 and1_2, whose genuine
Source inputs were already accepted as required Coarse resident pages. The
source budget remains768MiB. This fix changes ownership priority, not content.

After normal reservation/optional-weather yielding fails, the same exclusive
Source job preflights a sufficient set of current same-map/epoch/source/digest
duplicates. CacheGround readiness is uniform per covered tile and still requires
Coarse/Fine; Collision-only does not qualify. Requested Shell/canonical roofs,
source-ground mode and same-Cache loans are authenticated too. Insufficient
reclaim preserves every donor. The chosen sufficient prefix is consumed with
Arc::try_unwrap, dropping real World before its loan; unexpected ownership
refusal restores the untouched donor. Sole strong and zero Weak ownership are
required: an escaped Weak would otherwise retain the inline Arc allocation.
The synchronous no-active-job boundary admits no intervening upgrade/callback.
No wanted cursor, actor, RNG, clock, cap, geometry or save field changes.

Only an actual refused cold-ground wait triggers the mist proof adapter. It
checks the actual provider already selects an authenticated resident and drops
only that obsolete Traffic Weak handle. The old proof key remains invalid;
accepted key/token/vertices, pending/wait and draw selection remain untouched.
Existing prepare must still complete before freshness changes. No GPU work or
allocation is introduced. Roof/audio already prefer resident/roof-only data.

The existing Native real-cache case executes the exact production donor owner
and tests both failed2_2/1_2 inputs: real368MiB captured/material-relief resident
recipe versus304MiB no-IR donor recipe, matching digests and complete roofs.
It passes unchanged ready/height/revision, Collision/strong/Weak retention,
insufficient all-or-nothing refusal, actual stale Weak invalidation, foreign
Cache/map/epoch refusal, resident skipping and real retirement/republication.
Native refunds are2,025,857B and2,094,537B (64-bit ABI). Native affected strict
and shared Wasm production strict pass; the corrected browser route remains
a serialized device gate. Earlier failed receipts stay failed.
