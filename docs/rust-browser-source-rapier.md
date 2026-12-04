# Browser Source Original-Hatch Rapier slice

`world=source&physics=rapier` explicitly selects the shared CPU Rapier Scene for the actual Original Hatch. `materials=source` and `actors=detailed` remain independent presentation choices (detailed still requires materials). The default B1 and plain Source constructors retain their previous movement selection. Physical is the sole handling mode.

## One authority and live consumers

The existing CPU implementation moves from Native into `sop-physics`; Native production reexports it and retains scheduling, Source actor collection and application ownership. Pure capacity/contact/driver helpers retain Native include paths, and existing private CPU test carriers include the same canonical source under their test configuration. The Native driver Plan has a transparent host-method wrapper with size/alignment assertions. There is one production solver implementation and one body for the browser Original. Refuse mixed-primary identity guards, 37,312-byte service wrappers and 44,624-byte Refuse wrappers are preserved.

The browser captures authentic physics IR with the actual Source tile producer. Only current/swept Hatch and real Scene support demand select cooked static pages. Camera-only pages retain their IR for later cooking; they do not consume the whole static shape bank. Scene World owners withdraw before corresponding cache charges can retire, including optional camera truncation. No physics geometry comes from render meshes or fabricated floors.

One owned Source job handles build/cook or cached-IR cook. It carries full ticket, weak Source scene, actual physics epoch, cancellation and both context/cold guards. No mutable WebGame borrow crosses IO. A completed build prepares a checked Scene token before the existing cache publication. `finish_prepared_then` commits that token only after actual resident admission and before the residual loan drops. Refusal, stale completion and early errors destroy uncommitted geometry before its loan. Current cancelled builds acknowledge once and requeue; save replacement invalidates old-epoch work.

Before any shared Game prefix, boarding or clock advance, the host requires real Source floor and prepared Scene support. The existing `Game::tick_with_car_step` callback runs the single Rapier step, publishes the actual Car readback and acknowledges its effects. Shared E boarding, walker movement, doors, camera, clock and progression remain in Game/Session. Existing controlled-impact haptics consume the actual shared last-impact result. Browser audio still has its existing door consumer; full collision/furniture audio remains required.

Detailed Hatch rendering now uses existing external wheel rotation, steering and suspension readbacks, plus the same Source controller, doors, driver seat and damage picture. GPU recovery recreates presentation resources while retaining the exact CPU Scene/body/epoch and paused state.

## Saves

The pure Native Source damage codec moves once into `sop_app::persistence::damage`, with a Native reexport. Both hosts use the same read/patch validation, first-eight blow rules and opaque tuple/sibling preservation. Unsupported box and armour remain refused. No Physics/Scene state enters Source saves.

Restore prepares a candidate Session/Game, prepaid replacement Scene with only required cached authentic IR, and current detailed picture before replacing live owners. A failed candidate leaves live state and storage intact. Successful restore increments the CPU Scene epoch; GPU recovery does not. Early capability rejection before Source streaming requests is preserved.

## Resource admission

All physics CPU charges use the existing browser Cache: **768 MiB CPU, 512 MiB World GPU, nine pages, one cold job**. No cap changes. Physics adds no GPU buffers or textures.

* Scene categories: 19 MiB records +125 MiB shapes = **150,994,944 bytes**. Existing shared record/primitive/static guards remain authoritative; this is a conservative category reservation, not RSS.
* Additional browser retained ownership: actual canonical bin model bytes + Assets bytes + `Inputs::heap_capacity_bytes()` + `size_of::<State>()` + nine TileIds + six Arc-header words. Runtime status reports the exact computed charge.
* Canonical bin cold child is prepaid512 KiB before decoding:180,229-byte decoded input,179,184-byte geometry,32,768-byte provenance reservation and owner metadata. It shrinks monotonically to actual retained bytes before Scene allocation.
* Build/cook uses the same prepaid384 MiB Source worker. Cook starts only after producer scratch is released and validates `page.cpu_budget_bytes + Cooked::conversion_bytes +64 MiB <=384 MiB`.
* Cached-IR cooking and reset reserve that computed overlap instead of another blanket worker. A candidate reset prepays a second actual Scene while the old one remains live. Any overlap refusal keeps old owners.
* Each retained page includes actual physics IR in its normal packet charge. Shared metadata includes the bounded job/result/epoch/Arc fields. Escaped jobs retain the Source context charge until their actual data drops.

Actual Wasm allocator/linear-memory and full joint material/detailed/physics device acceptance remain integration gates; no memory/performance gain is claimed.

## GL2 material submission repair

The linked R56 GL2 failure1796420080432-15372 reached `native_stone` after the corrected mip uniform, then hit its remaining browser-blocking Wait. The actual live startup list was inspected: lighting/atmosphere, plaster mips, stone/display/windows, asphalt/pavement/setts and their mirror helper, tunnels, canopy, Source scene/target and final acknowledgement. Stone was the remaining direct Wait in that path. It now reuses `gpu_ready::wait`: Native keeps the same bounded blocking wait; Wasm waits for actual Queue acknowledgement with nonblocking GL polling/device-loss/deadline guards. Both error scopes pop LIFO before awaiting; all old/candidate resource loans remain held by their existing owners. Other Native diagnostic/family-only Wait sites were not relabeled browser-ready. Browser host errors include the actual anyhow chain. The old device receipt stays failed; no lane GL2 retry is claimed.

## Focused evidence and ordinary scenario

Own metadata only: coherent Core/World/App/Physics/Render/Native feature strict passes; the real portable CPU adapter passes strict metadata against the actual shared Scene. World atomic handoff and canonical physics test declarations are checked. Native default and final test results are recorded in the lane evidence. No Cargo, codegen/link, GPU, browser-device or performance run was done in this lane. First actual Wasm Rapier dependency/build/bindgen gate belongs to integration; Native metadata is not a Wasm result.

The existing scenario extends without a new framework:

```powershell
node scripts/rust-browser-smoke.mjs --source-world --rapier --source-saves --recovery --settings
# Subsequent compatible joint presentation gate:
node scripts/rust-browser-smoke.mjs --source-world --rapier --materials --detailed --source-saves --recovery --settings
```

It uses ordinary walk/E/drive across2_1→2_2/exit, Source save/reload and paused GPU recreation. Assertions bind one actual Original body/epoch across streaming, one Scene step per fixed Game step, a new Scene only on successful Source reload, and unchanged CPU owner through pause/GPU recovery. Both browser backends need actual linked acceptance; no lane device result is claimed.

## Required follow-ons

This opt-in Original road profile does not close browser Rapier/gameplay parity. All other admitted road classes, genuine city/people/transit/service participants, Source interactions and their presentation/audio consumers, full density, detailed character looks, mobile/XR/device/performance and full content remain required. Native scheduling and accepted previous evidence remain unchanged. No omitted family is declared ready by this profile.

### R57 browser Scene construction

The first linked browser Rapier run (`1796422772558-16968`, Wasm SHA256
`a3fbe896925939b692c78cc863873623031727b19c8fc81b99dcadb5c37b51a5`)
failed before initialization at the first stack store in `rapier::boxed_scene`.
The artifact reserves 399,584 stack bytes in that function, in addition to
426,624 in its enclosing preparation and 160 in `State::new`. Its initial
stack pointer is 1,048,576. The failed receipt remains failed.

Browser preparation now calls shared `Scene::new_boxed`: the same validated
Scene fields and complete footprint arrays are initialized directly in its
already prepaid heap allocation. Field guards clean up partial initialization
on unwind; an exhaustive Scene pattern makes omitted/new fields a compile
error. Footprint elements are written individually without a whole-array
stack temporary. Native `Scene::new`, field layout, all capacities, source
ownership, retained charges and solver behavior remain unchanged. No stack
size or budget increase is used. Linked Wasm stack inspection and the ordinary
browser route remain the integration/device gate; metadata alone is not that
gate. Focused constructor ownership/unwind cases are `heap::tests`.
