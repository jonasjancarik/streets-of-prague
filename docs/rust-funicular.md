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
the actual cabin triangles. The selected bay persists for the ride; its point,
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

Petřín platform access remains a separate visible defect. The original ±2.8 m
exits and both mapped platform footway junctions are blocked by the actual static
cell field. Source's nearest-walkable fallback lands about 2 m below the platform;
the accepted eye ray hits a real GroundOverlay triangle 1.0835 m uphill, followed
by GroundBase at 1.1147 m. The original exit policy remains intact pending a real
platform/collision repair; no camera offset or invented landing hides it.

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

Required follow-ons remain shared rail-body contacts/Rapier interoperability,
Source `StopWaiting` crowds using actual shared person/hold/boarding ownership,
the NH ordinary public ride/opening-hour case, and Root's TPV/Eye/top appearance,
audible/device/performance acceptance. This bounded passenger slice closes none
of those gates and does not close Stage 7.
