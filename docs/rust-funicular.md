# Native funicular passengers

`--funiculars --funicular-model-cache=FILE` admits the actual Source funicular
services on the complete Praha map, with the existing police/inspector and Source
atmosphere dependencies. These are three clock-owned rail cars, with no road-car
factory admission, City driving lease, selectable handling mode or second clock.

The original constructor joins the map's 11 funicular ways into two Petřín paths
(20 points each, mean 490.014335 m) and the NH hotel's 110.311478 m path (3 points).
The fixed model bank contains the original simple and close geometry for Petřín
cars 1 and 2, the hotel's body and separate pitched chassis. Both actual glass
groups, original colour/glow attributes, body scale and grade/pitch conventions
are retained. Generation is CPU-only:

```powershell
node scripts/rust-generate-funicular.mjs .codex-attachments/cache/funicular-new.bin
```

The prepared bank is 1,427,420 bytes, with 28,656 vertices and 68,868 indices. Its
canonical SHA256 is
`13e354c706307386c2b7e36dfb100a282903766f8d6273d0cdab440d8c39ff7d`.
It also binds the actual global index SHA256
`72930072310bf5abf64e0d103c6220e07510b0f34168966f73287c5b1153a1be`.
Global rails are prepared independently because native `MapIndex` does not retain
the index's global rail array. No shared index redesign or live file reads occur.
Cold preparation reserves 16 MiB under the actual stream cache. Retained GPU
geometry and eight fixed material/pose rows remain below 4 MiB; no textures or
unbounded fleet slots are introduced. Renderer identity/generation checks reject
old-device resources; recovery preserves the actual CPU passenger/clock state.

The existing `TransitFrame`/`WorldSteps` loop owns all real-frame wallet, PID,
weather and save timing. Funicular scale selection precedes any R2 fixed-step
carry adapter. The cars' positions come from the same world clock after the
Traffic/tram phase, using real loaded terrain under each car's front and back.
Missing support holds an active ride's fixed-step prefix and requests bounded
route interests; it never creates flat ground or advances a second simulation.

E boards an actual visible open car within its Source station rectangle. E while
moving stays aboard; E at a station uses the Source +2.8 m side, then -2.8 m side,
then the existing nearest-walkable fallback. Boarding, UI, hidden foreground
avatar, camera, contact suppression and stream interests share that same rider.
The existing Inspector distinguishes funicular `onFoot=false` from
`Police.riding=false`/`inVehicle=false`. A funicular does not wait for a ticket
decision: the existing inspector pays on departure. PID purchase, expiry and
wallet rules stay with existing owners. No dedicated funicular engine recording
exists in Source; the actual moving city listener, pause and mute are reused.
Source saves remain v2 Foot/car-null geography and progression; a ride itself is
transient and resets on scene replacement. Existing native street/save-label
coverage is unchanged.

Native standing support intentionally corrects the inherited Source placement
inside the stepped floor/central partition. The authenticated close model's
authored floor boxes supply candidate upward quads. The nearest bay must contain
the entire 0.3 m Walker footprint and an empty 1.75 m standing volume against
the actual cabin triangles. The valid point persists in its bay. If actual world geometry obstructs it, a bounded allocation-free search selects the nearest valid point inside an authenticated floor quad; its point,
floor plane and height use the same car root/pitch as the renderer. Foot support,
camera and detailed-avatar foot placement consume that one temporary floor.
Prepared terrain, roofs and other decks must leave the standing volume clear;
unavailable support holds the existing shared transit frame. Leaving/reset clears
the attachment. PID, Inspector, E, timetable and the single clock are unchanged.
Source saves explicitly retain the car's base anchor, with no rider/floor fields.

The actual-bank CPU probe is `cargo run -p sop-world --example
funicular_floor_probe -- DATA FUNICULAR_BANK`. For the accepted route's boarding
and Petřín poses it finds the nearest lower central bay with respectively 2.133 m
and 2.185 m cabin headroom; the hotel floor has 1.8525 m. The existing model credit
covers 2,163,104 retained bytes including this proof data. This is geometry/CPU
evidence; Root still owns the combined candidate's appearance check.

Actual authored passages now supply the Petřín platform and lower-station track openings. The validated f64 original-parent cuts feed rigid capture, visible geometry, the walking raster and roof lookup atomically; hidden raw roofs cannot remain clearance obstacles. Missing/refused banks retain coarse geometry. The original ±2.8 m/nearest policy stays unchanged. Ordinary appearance/walkout acceptance remains with Root; failed receipts remain failed.

The ordinary demo uses the unchanged Praha Foot seed and genuine walking route
to Újezd's southern platform `[-4441.987885196978,2558.2000007986417]` (548.85 m in
the original graph/static-grid preflight). The opposite side is blocked. All
station tiles contain real TIN data; streamed/dynamic support still needs the
ordinary native run. `scripts/rust-funicular-smoke.mjs` accepts the usual frozen
`--binary`, `--near-traffic-cache`, `--seed-profile`/`--seed-slot`, and the new
`--funicular-model-cache`. It walks, waits for a real car, boards, buys a PID ticket,
checks pause/device recovery, holds Shift, refuses moving exit, alights at Petřín,
then checks Source save/menu/fresh reload. Root owns serialized game/GPU execution;
`--self-test` launches no game/device.

An inherited Source limitation remains explicit: Petřín's middle station is at
243.060058 m while its mirrored cable position is 246.954277 m. Car 1 pauses there
but its original `stop` detection remains null. The complete endpoint demo works
for either car; this port does not silently change its timetable or station rules.

Required follow-ons remain ordinary R2 funicular device/contact acceptance, full tram Rapier interoperability,
Source `StopWaiting` crowds using actual shared person/hold/boarding ownership,
the NH ordinary public ride/opening-hour case, and Root's TPV/Eye/top appearance,
audible/device/performance acceptance. This bounded passenger slice closes none
of those gates and does not close Stage 7.

R2 uses four authenticated kinematic pieces: both Petřín bodies, the scaled hotel body and its separate pitched frame. Model bounds/scale and root/pitch come from the same Prepared helper used by rendering. The real retained arrest prefix has already advanced Clock; preparation predicts exactly that target, and the original late funicular phase commits only its poses once. Mutable rider/Inspector/arrest events retain their live authority. Display never commits a held future state. Actual service opening/closing repositions are reseeded at the Source endpoint rather than swept through the map; genuine destination support remains required.

The active passenger/Walker contributes the local envelope while Original and already-admitted road/police/prop supports remain retained. Rail-only proxy slots total70; existing road/dynamic tables stay66, road32/police16/people17/Walker admissions and host2278 contacts remain unchanged. The solver-only2325-pair reservation derives from at most50 dynamic cars versus22 kinematic people/Walker/rail. On the lane base, R2 records are1,866,689 bytes and actual Prague aggregate2,086,868/2,097,152 bytes. The separately integrated finite-police phase adds1,344 bytes, for joint2,088,212 (8,940 spare); Root repeats the one joint production invoice after merging. No cap increase or actor eviction is used.

Actual Rapier rail contacts feed the existing late controlled jolt/shake/cycle-throw phase, without a second physical impulse. Source funicular contact does not produce tram crash damage/dent/audio. Legacy cars use the same collideBodies kernel with actual variable-width circles. Traffic receives genuine pre-step rail circles; civilians, officers, Inspector and SELF use Source pushOut and its3m height gate/SELF1m/s knock threshold. The active rider is excluded; PID/Inspector ownership remains unchanged. Finite-police dependency f4ac7e24 supplies the shared external_free officer footprint predicate, also required by the funicular external-person call at integration.

The existing observer accepts --rapier-r2 (adds both required Rapier flags), retains the actual Inspector dependency, and checks same-epoch actual body readback on the same548m/ticket/ride/alight/save flow. --station-passages composes the existing walkout and requires the real49_62 plus51_62 banks. Lane CPU proof covers9,165 actual route ticks with zero unavailable standing volumes, all four authenticated primitive parts, solver receipt/acknowledgement and epoch retirement. No lane device/game/release run was performed. NH ordinary/opening-hour device coverage, bounded funicular waiting crowds, full tram R2 interoperability and broader population/device/performance scopes remain explicit follow-ons.
