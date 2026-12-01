# Live ordinary traffic preview

The streamed native game can now run ordinary source traffic with retained shared
body geometry and actual native ground readiness. Player handling remains Physical
only. Traffic's lane controller is the source AI behavior, not another selectable
handling mode. This is an incomplete NativeKnownActors preview, not Stage 6 or
complete-city performance qualification.

## Owned player bodies without cycle effects

The host-body identity path is required for a controlled city car even when
`--cycles` is absent. Use the existing
`step_traffic_owned_with_people(..., &host, ...)` to freeze the real controlled
City key and parked original Hatch separately while keeping the **Legacy**
four-wheel admission policy. Then call
`bridge.collide_owned_without_cycles(motion, traffic, &mut host, ground)`.
It uses the same no-effects active and standing algorithms, stamped pending
receipt, individual holds and failure latch as the legacy Game wrapper. It
does not install cycle effects or grant cycle admission. A missing required NPC
rider effect still refuses through the existing no-effects contract.

Do not substitute `step_traffic_owned_with_vehicles` with a false cycle-ready
callback for this no-cycle path. That overload deliberately uses the distinct
source cycle constructor, rider/wardrobe RNG and ejection reserve policy before
its body gate. The additive `NativeTraffic::step_owned_with_people` delegates
the exact old `Readiness::Legacy` algorithm with `Some(actual HostSnapshot)`;
Bridge shares private extraction of the same host snapshot and borrowed-loose
ordering with its Vehicles overload. The population algorithm is not copied.
The focused compatibility check runs existing hatch, Bike and Moto inputs
through old/new Legacy entry points and compares actual RNG draws, full status,
receipts, events, poses and available IDs. Unsupported cycles stay at the same
`UnsupportedProfile` gate without allocating a vehicle ID or constructing a
rider. No new readiness flag or implicit cycle permission is introduced.

`Key::Foreground` continues to mean the original Hatch body, while the actual
controlled Sedan/Taxi retains its leased `Key::City`. Passing `host.game_mut()`
to the legacy `collide` overload would discard this distinction and the parked
body; the legacy overload remains for the real one-car Game profile only.
The focused bridge carrier now goes through the production Access adapter and
checks a genuine cold-adopted Sedan and existing SELF cycle against the retained
original body: exactly one frozen membership per key, actual keyed contact,
one recorded player impact, retained transforms, no new loose actor/lease or
test adapter. This is a CPU ownership check, not new live asset qualification.

From the repository root after a release build:

```powershell
./rust/target/release/sop-native.exe --stream --source-atmosphere --traffic --data public/data/ujezd_now --assets public --facade-cache .codex-attachments/cache/facade-directed-route
node scripts/rust-traffic-smoke.mjs --facade-cache=.codex-attachments/cache/facade-directed-route
```

The native coordinator consumes the real ordered tile graph receipts, existing
source spawn/controller logic and one shared 1,024-slot city identity allocator.
Foreground car/player and traffic circles are frozen before the controller step;
source movement reads current live car state. Population candidates are queried
only when a new sampler is actually needed. An unready or unsupported exact
candidate is retained without rerolling constructor randomness. Active cars keep
moving while that population batch waits.

Ground readiness is per actor. The coordinator checks the current point and eight
surrounding points within 8m before movement. A held car stops, brakes, preserves
its route, controller timers, identity and last actual support, and resumes when
the required data exists. Other ready cars continue. The host also requests
declared map tiles around actual and predicted traffic positions. Missing terrain
beyond the map does not become an invented floor or a silently deleted car.

Eight actual ordinary car body classes are prepared once from `cars.glb`, with
the source far-body part selection, paint masks, PART colors and underside.
The immutable CPU body bank is 995,408 bytes in the measured shipped asset. The
renderer retains static geometry, one 81,920-byte instance buffer and fixed CPU
packing scratch. Visible cars use 80-byte records and at most eight class draws;
there are no per-car GPU bindings or per-frame geometry/pipeline creation.
Visibility uses the actual draw camera and extent, including loading, captures
and GPU recovery. Foreground avatar and formed hatch remain separate detailed
assets. The current traffic bodies have no animated wheels, driver avatars,
dents, local lamps or full car-material fidelity.

The first live run failed when an AI car crossed the edge of the bounded map:
`docs/evidence/rust-traffic-smoke/1796053434427-27572/`. That failure is retained.
The independent readiness-hold repair then passed the live run in
`docs/evidence/rust-traffic-smoke/1796054645445-42596/`, executable SHA256
`577ccc0e45d1d6a63221d8ac38fbe53744f3503e27936ffa119a722ed1b7be75`.
All ten admitted city lifetimes moved; one later held at unavailable terrain while
the others continued. Actual TPV/eye captures submitted three city instances in
three class draws; overhead submitted one. Pause preserved poses/core state, and
actual device destruction/recreation retained IDs, state and body CPU ownership.
The inspected images show distant traffic; the closest natural car was about 74m
away, so this run does not prove a near-player stop or impact interaction.

At that checkpoint the next exact candidate was an unsupported bike, leaving ten
active cars of 46 requested. Full population, country terrain, signals, parked
city cars, pedestrians, trams, responders and furniture remain open. Full standing
body-contact coverage and near-car detail remain separate work. Missing systems
are explicit in status and cannot count as a speed improvement. Source-global
randomness and full-source population parity are not claimed for interrupted
native readiness. Source saves preserve player progress rather than this running
city; restarting creates a new population as intended by that schema.

The longer daylight run in
`docs/evidence/rust-traffic-smoke/1796056215080-8156/` uses a native manual save
and isolated noon resume, followed by 30 ordinary simulation seconds. All ten
admitted IDs moved; two eventually held at missing map support while neighbors
continued. The nearest natural approach reached 4.14 m. No near-player stop was
observed, and the camera-facing captures do not establish a close visible impact.
Pause and actual GPU recreation again preserve the city state. This is a gameplay
and rendering correctness check, not a performance measurement or full population
acceptance. Add `--noon` to the smoke command to reproduce its controlled clock.

Passing engine/tyre sound now receives the actual Traffic agents at the ordinary
audio update cadence. It uses player position, actual occupied-car velocity and
identity, current street-camera right (none overhead), and the existing nearest-four
voice backend, Traffic bus, ANC, master and compressor. Detached loose cars are
excluded as in the source traffic list. No new audio context or clock is created.
The retained producer snapshot is bounded at 1,024 inputs (49,152 bytes).

`node scripts/rust-traffic-smoke.mjs --facade-cache=.codex-attachments/cache/facade-directed-route --noon --audio`
passed against the actual output in
`docs/evidence/rust-traffic-smoke/1796056499603-19772/`. The shared output clock
advanced, a nearby source reached the passing voices, Traffic gain and master mute
used the real preferences, pause held submissions, and output resumed after actual
GPU recreation. Passing queues reported zero full, invalid or incomplete frames.
Four affected CPU tests also check actual mixed output, spatial/occupied filtering,
pause/mute/gain and steady callback allocations. This does not claim a listening
review, NPC horn coverage or complete audio fidelity.

Actual driver horns are now connected at the controller seam, with retained
pre-movement positions and one consumption per successful controller step. F10
has readable Traffic and Horns controls using the canonical saved preferences.
The ordinary walking lane-wait scenario (`--noon --audio --honk`) passed in
`docs/evidence/rust-traffic-smoke/1796057404056-17100/`: the player walks to
(-1.30,-159.64), approaching traffic waits and emits three real controller horns.
All three reach the shared output; no origin, duplicate, queue or tail errors
occur. This does not inject an event or move an NPC. The later daylight and night
display runs repeat it with close TPV/eye captures of the waiting SUV. Its current
far body lacks the source near wheels, driver and complete car materials.

The native host also connects guarded loose movement, the frozen source hash,
real body contacts, same-lease Traffic-to-loose transfer, current body transforms
and shared instanced rendering. A first 3m/s approach in
`docs/evidence/rust-traffic-smoke/1796057837611-13348/` never reached the source
high-closing threshold; its bounded shunt assertion failed. The 6m/s approach in
`docs/evidence/rust-traffic-smoke/1796057921035-46268/` produced a real 5.313m/s
contact and transferred SUV ID9 generation1 into loose motion. It coasted and
retained its ID/pose through pause and actual GPU recreation. That run still
**failed at exit**: the existing save capture refused its dent state and cancelled
quit. Preserve this failed receipt; damage capture/reload must work before the
full impact scenario passes. The ordinary source driving Eye view intentionally
uses chase, so those driving captures do not claim a VR/cabin view.

The subsequent complete impact/save check passed in
`docs/evidence/rust-traffic-smoke/1796059756274-34452/`, executable SHA256
`4125bc8dec2835f0a72b97c5ffd1106f08c956921a2be20de3a9a384ba21f988`.
The same 5.313m/s contact transferred the SUV, emitted one real shared crash
submission (procedural fallback, no queue errors), and left an actual hatch dent
plus broken-lamp mask1 despite scalar damage0. The native host writes those source
fields to manual `hand:2`, quits cleanly, then starts a fresh process and completes
the source timed entry. Car position, dent geometry and lamp state agree with the
save. The original failed receipts above remain failed. Rendered dent deformation,
complete lamp presentation and recorded crash layers are still separate visual/
audio consumers; saved logical state alone does not qualify them.

Source moving-traffic impacts against standing owned cars are also installed in
the same bridge after its active body pass. Exact source caller/order tests and
actual controller CPU integration cover high/low closing branches, stable leases,
queued hits, terrain holds and the source settling-car membership. Live parked-car
encounters and the remaining actor/prop families still need scene acceptance.
