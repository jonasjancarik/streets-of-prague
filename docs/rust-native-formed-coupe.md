# Authentic formed Coupe

This additive family uses the actual `coupe-street.glb` shell **and trim** through
the original `car.ts::bodyGeometry('coupe', undefined, true, {shell, trim})`.
It does not substitute Sedan coachwork, change physics or manufacture plate text.
The original Hatch, Coupe cabin/SELF fitting and live wheel/door/registration
history remain independently owned by the existing native paths.

Generate the bounded local CPU cache without a browser/GPU:

```powershell
node scripts/rust-generate-formed-coupe.mjs
$env:SOP_FORMED_COUPE_CACHE="$PWD/.codex-attachments/cache/formed-coupe-v1.bin"
./scripts/rust.ps1 test -p sop-world --test formed_coupe --locked --offline '--' --include-ignored --nocapture
```

`models::formed_coupe::PreparedFormedCoupe::decode(cache, cars_glb, coupe_glb)`
authenticates the cache/header/payload and actual source assets, passes all 142
compressed views through the existing bounded meshopt decoder, and validates
canonical door pivots, cabin, mounts, lamp fitting, authored materials and all
attribute/index counts before describing the CPU geometry as complete.
`identity/owns`, `retained_bytes` and `readiness` expose explicit resource ownership.
The source CPU object is retained across GPU recreation; input buffers are borrowed.

The actual source-derived payload is 33,578 vertices × 52 B plus 142,824 indices × 4 B,
**2,317,352 B**, inside the unchanged 16 MiB cache/CPU bounds. Source groups remain
explicit: opaque `[0,140508)`, passenger glass `[140508,141624)`, lamp covers
`[141624,142824)`. Both transparent groups must be supported; feeding this body
to the old single-glazing-group loader would drop the covers. All 56 registration
glyph vertices (tags 5–11, eight each) come from original `registrationFaces` in
the formed trim, fixing the missing geometry responsible for blank preformed
plates. Existing actual registration numbers and the existing atlas must supply
their content; this cache does not invent a registration.

Canonical source Coupe asset: 195,744 B,
SHA256 `6a29aa769b7fea7c302947a6150f52ce84db6b9608943c1d6d4f5556e280ae26`.
All 142 decoded aligned views total 379,500 B,
SHA256 `63e570585c396195b81c967f93dff45830da229be6deee4748791c790f2fab02`.
Complete geometry SHA256
`eb7e283161d5595742b08c2c16d80ff53e6d118b7a8ba0f4efc8865b790a5b79`.
The cache pins actual code/data/generator/Three187 provenance. Public assets and
the existing Sedan cache/loader remain unchanged; generated caches are ignored
working data. Runtime code does not execute JS or depend on local TS files.

The complete source material contract differs from Sedan:

- Opaque `cars-close` is Phong, specular `.065`, shininess 68, DoubleSide.
- Passenger glass is Phong `.22`/45, alpha `.7`, DoubleSide, depth writes off.
- Lamp covers share Phong `.22`/45 but use the actual coach-glass grazing/finish 8
  alpha. They are the only fractional finish 8 vertices; no fabricated material
  stream is required to distinguish the transparent roles.
- Original close-wheel rotation, wheelcoat/specular-strength, CAR_WEAR, snow/wet
  and lamp emissive inputs apply. The Sedan's normalized wheel phase, tyre
  flattening, Physical finishes, gauges and upholstery do not apply.

There are no authored image or instrument dependencies for this Coupe path.
The cache preserves the actual procedural passenger cabin, two source doors,
touring wheels, tapered authored belly pan and genuine trim/lens geometry.
It is **not GPU readiness**. The preformed live bank stays active until the new
complete material family is prepared and ownership checked.

The native cold loader now reads the exact `formed-coupe-v1.bin` sibling beside
the existing near-traffic cache, verifies it against the actual `cars.glb` and
`coupe-street.glb`, and retains its immutable CPU owner across GPU recovery.
Missing/rejected input is a distinct Coupe cache error and leaves the authentic
preformed body available. No new native launch flag or renderer activation is
implied by this preparation. The shared loader example reports the additional
CPU bytes/error; strict native all-target Clippy passes with this connection.

The renderer leaf shares the actual near bank's 144 B pose
storage/class range and registration resources, not copy a second cohort or
advance another wheel clock. Camera80 and shared lighting/atmosphere group 3 stay
unchanged. One opaque and one transparent NativeSunHemi pipeline can preserve all
three CPU groups by selecting the actual cover alpha from finish 8 while retaining
the original contiguous transparent index order. New owned GPU payload is
2,317,352 B geometry plus 16 B actual wet/snow/wear, with shared pose/atlas charged
once. Root owns installation, class 4-only suppression, Main/loading and actual
TPV/pedestrian-eye/overhead/E/save/GPU-recreation checks. Other classes and far LOD
remain untouched. NativeCockpit Coupe remains unsupported.

Source environment/probe/carCoat reflections, local lamps, shadows and dent/crack
deformation remain explicit NativeSunHemi gaps. No blank textures or fabricated
radiance are supplied. CPU source integrity checks and compilation do not qualify
visible appearance, performance, browser admission or full source parity.

## Renderer activation

The renderer exposes `install_formed_coupe(Arc<PreparedFormedCoupe>, ReadyFormedCoupe)`
after cold preparation. It checks the source, renderer, actual near bank,
registration and SourceScene owners before changing publication. Existing Sedan
installation/API and its independent replacement flag are preserved. No per-car
pose, registration, clock, resource or binding is added.

`update_city_cars_with_player_and_weather` prepares the Coupe frame from the same
actual camera and weather as the shared near batch. Source wear is the actual
`WEAR.value` default 1 until a live graphics producer supplies a different setting.
Owner/frame, actual controlled packet, all near/far geometry and Sedan staging
preflights finish before the first GPU write. Coupe publishes only a dirty 16 B
weather update; it then borrows the newly published class 4 pose range. The old
no-weather near API rejects before writes if either formed family is installed.

Only a current ready street Coupe publication suppresses that class's original
opaque and glass draws. Missing/cleared resources keep the complete preformed
body; far and overhead retain the original far bank. Source passes check all
owners and the actual camera before timestamps/uniform writes, draw the Coupe
opaque and contiguous passenger/cover glass ranges in the HDR scene, and reset
groups 1/2. Drivers, SELF fitting and the original parked Hatch remain unchanged.

Public diagnostics are `formed_coupe_ready`, `formed_coupe_owns`,
`formed_coupe_instance_count`, `formed_coupe_status`, `retained_formed_coupe_bytes`,
`retained_formed_coupe_buffer_bytes`, `retained_formed_coupe_texture_bytes`,
`retained_formed_coupe_cpu_bytes` and `formed_coupe_source_cpu_bytes`. Status
contains active/instances/samples, NativeSunHemi and source profile plus the
separately shared registration byte line item. `DrawStats.formed_coupe_draws` and
`formed_coupe_instances` report actual submission, with unique instances counted
in the opaque call. Shared `near_city_car_instances` already counts the whole
near cohort and is not incremented again for a replacement.

Global buffer/texture totals now include each installed Sedan and Coupe kit once.
Existing combined getters remain compatible; shared near poses and registration
are excluded from the new kit totals. Immutable source CPU bytes are a separate
shared-Arc line item, not an extra data copy.

`clear_formed_coupe` immediately restores the preformed class 4 fallback.
Near-bank replacement drops both formed families. SourceScene replacement or
deactivation drops both scene-token-owned kits, so no stale material can remain
installed. All-far publication and `begin_streaming` clear formed draw frames and
replacement flags while retaining appropriate cold resources. No failed packet
or invalid owner may partially publish a new cohort. GPU recreation uses the
caller-retained immutable source and prepares fresh owners normally.

Focused CPU checks preserve independent readiness, same-ID registration through
near/far/return, no new pose copies, allocation-free staging, rejection without
changing prior flags/ranges, and full overhead/clear fallback. Root owns Native
loader/Main activation and the actual Coupe ordinary-control/visual/GPU-recovery
scenario. Renderer integration alone does not establish those live results.

## Renderer leaf contract

`Renderer::prepare_formed_coupe(&PreparedFormedCoupe).await` requires the existing
actual near bank, registration and installed SourceScene. It validates complete
source geometry/materials, device limits, HDR blending and actual 1x/4x samples,
then prepares both pipelines under scoped errors/device-loss checks with a
bounded 30-second submission wait. It returns `ReadyFormedCoupe`; this leaf never
installs itself or suppresses the current preformed body.

Parent uses `Frame::new(camera, aspect, formed_sedan::Weather, wear)` from the same
actual batch camera/weather and source WEAR setting. `ready.prepare_frame(renderer,
source, &frame)` preflights owners **before any shared near publication/writes**.
After all family preflights, `upload_frame(renderer, source, &frame)` updates only
the dirty 16 B weather uniform and returns actual upload bytes. It retains the
frame's camera for `check_camera(renderer, &camera80)` before parent uniforms and
timestamp reservation. Parent must also call `check(renderer, source)` then.

`draw(pass, &current_near_bank, glazing)` borrows that bank's actual pose binding
and published class 4 range; it never retains an extra pose-buffer binding.
`instance_count(&current_near_bank)` is owner checked and zero until a frame is
uploaded. `DrawCounts.instances` describes each submitted draw, so parent counts
unique Coupe instances only in the opaque call; each call also reports actual
draws/triangles. Parent binds camera group 0/shared group 3 and resets family groups 1/2 after
each call. Opaque is `[0,140508)`; the single glazing draw preserves the original
passenger/covers triangle order `[140508,142824)` and respective material alpha.

The only shared near-bank change is retaining its already-created pose layout
handle and exposing a private read-only layout/bind/published-range seam. Existing
Source/Sedan draw routing, motion, allocations and cohorts are unchanged. Parent
activation must remain atomic: suppress only current ready Coupe source draws,
keep driver/SELF extraction, and clear/drop this kit before near/scene replacement.
Unready, far and overhead paths retain the genuine original source bodies.

`buffer_bytes`/`retained_gpu_bytes` report 2,317,368 B; `texture_bytes` is zero.
The existing registration atlas has a separate `shared_registration_bytes` line
item and is already charged to Hatch. Shared 147,456 B near pose storage is already
charged to near traffic. The leaf has no heap staging or copied instance cohort;
its `retained_cpu_bytes` is its actual object size. Atomic old+new geometry/frame
payload is 4,634,736 B, excluding shared resources and opaque driver allocations.
Caller-owned CPU cache/assets/source can overlap cold preparation; actual decoded
source retained CPU is 2,394,540 B, cache 2,326,882 B and the dropped decoder output
379,500 B. These are logical payload counts, not a process RSS guarantee.

## Connected native checkpoint, 1 December

The native loader automatically reads the exact `formed-coupe-v1.bin` sibling of
the near-traffic cache with the real `cars.glb` and `coupe-street.glb` inputs.
Startup installs the ready kit after the near bank and SourceScene; failure keeps
the existing source body and exposes the error. GPU recreation retains the CPU
source and prepares a fresh kit. Actual shared weather drives both formed families.

Frozen executable `7e41986c…699c1c`, built from `31fe3c84adc7dcd690f98cfd1f48891c4fe984f2`,
passes `docs/evidence/rust-coupe-smoke/1796111608423-16188` with
`--vehicle=coupe --formed-check`: cold quick seat, ordinary timed exit/walk,
entry cancellation and same-ID remount, Physical throttle/steering, Source saves,
pause, menu/fresh reload and GPU destruction/recovery. The scenario advances
2,288 fixed steps, 36.133 simulated seconds, in 0.698 control-command seconds,
with no readiness retries and two clean processes. This is accelerated correctness
evidence, not a frame-time or audio measurement.

All 15 captures were reviewed, including actual pedestrian-eye front/rear plates,
TPV, normal overhead, cabin/SELF, driven, reloaded and recreated-device views.
Both plates read the same actual registration `3A43542`; the old preformed-body
blank-plate observation remains an accurate earlier receipt. Street captures
report two formed draws, one genuine instance, matching class-4 range, four samples,
2,317,368 owned GPU bytes and no CPU/GPU error. Overhead uses the original far body.
Unsupported Coupe cockpit Eye still uses the established chase policy.

The affected Sedan/cockpit lifecycle also passes on the same executable at
`rust-sedan-smoke/1796111066236-23532` (all 12 views reviewed). Local probes,
headlamps, dents, shadows and reflections retain their separately documented gates;
this checkpoint does not close Stage 8 or the overall port.
