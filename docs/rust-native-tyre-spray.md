# Native Source tyre spray

This connects `src/spray.ts` and `src/webgpu/glows.ts` to actual Native vehicle
pictures. Device appearance and performance acceptance remain pending Main's
combined candidate. This is no all-weather or all-vehicle appearance claim.

The recipe keeps all 4096 drops, 0.7s life, rate5, speed4 threshold, wet
`wet*(.5+.5*rain)` threshold `.05`, reverse rear-wheel selection, narrow Moto
emission, Bike exclusion, fractional per-car debt and oldest-slot overwrite.
Each drop has the same seven Float32 values and five visual random draws.
The Native cosmetic xorshift stream intentionally replaces browser Math.random;
it never consumes gameplay/session randomness and survives paused GPU recovery.
Source has no spray-specific audio. No body, actor, save field or vehicle mover
is introduced.

The existing vehicle-light picture visitor is fieldless: it supplies actual
full vehicle keys, selected support height and loose/driven role. The effect
resolves the current authoritative Car for velocity/dimensions, excluding owned
Original aliases. Controlled/loose/traffic/police/fire/medical families retain
Source ordering and current picture order within a family. Moto uses the same
cycle picture reader. Missing pictures are not manufactured. Source's square
interest is exactly the existing lamp view radius+2 (Source viewRadius adds15,
the lamp radius adds25). The current actual Metro cut excludes above-cut cars;
broader Native cutaway behavior remains with its existing material/view owners.
Trams, boats and ferries are not invented spray emitters.

The only time input is accepted fixed-step `weather.time`. The recipe consumes
its difference when actual current pictures are composed, as Source's per-frame
picture update does; repeated paused/capture composition emits nothing. Living
car debt retains full generation-qualified keys, prunes only vanished owners,
and uses the existing 2048-picture envelope with explicit refusal. The map/scene
epoch resets the ring; GPU recreation retains ring/time/debt/RNG. Weak map
ownership does not pin tile geometry or actors.

The renderer uses one procedural six-vertex quad draw before mist/rain, the
Source ballistic path, size/fade/alpha, no depth writes, existing shared Source
atmosphere fog and the existing display-to-scene inverse used by weather.
No texture, public FramePacket field or atmosphere binding is added. The same
actual final camera is checked before flush. Latest CPU ring/frame staging is
bounded; accelerated steps cannot enqueue unbounded Queue writes. Ring changes
alternate two GPU slots; frame-only changes use the current ring. One flush
occurs immediately before actual rendering. No partial/unflushed bank draws.
Preparation pops validation then OOM before awaiting, preserving LIFO scopes.

## Resource invoice

Compiler layouts are recorded in the ignored lane
`.codex-attachments/metadata/layout-invoice.log`; its deliberate array-length
diagnostics are size observations, not a passing compilation receipt.

| Admission | Bytes |
|---|---:|
| Native ring, car debt/emitter capacities, state/weak-map/error room | 329168 |
| Optional Native State metadata charged in existing Streaming allowance | 184 |
| Renderer latest ring/metadata/weak-map and bounded cold shader assembly | 246472 |
| Added prepaid CPU total | 575824 |
| Retained two GPU ring/frame slots | 229568 |
| Maximum once-per-render Queue ring+frame staging | 114784 |
| GPU family allowance carved from existing World-tile512MiB envelope | 344352 |

The seven-float Drop is asserted28B; the frame is96B. Native allocations reserve
the existing Cache CPU permit before allocation and check exact capacities.
The renderer's128KiB shader child allowance bounds both assembled strings;
actual observed combined Source-prefix/module construction is44870B. The
512MiB envelope remains a World-tile admission envelope, not a claim that every
external renderer/driver allocation is globally capped. Scene/shape/actor/lamp
kit caps are unchanged.

## Focused evidence and ordinary check

The actual producer's two CPU cases pass: wet boundary, reverse/Moto/Bike,
4096 global overwrite cap, expiry, paused ring, vanished debt and duplicate
candidate refusal. Actual assembled Source WGSL passes Naga. Current owned
Core/World/App/Render/Native strict metadata and Native default strict metadata
pass. No Source dependency graph was copied or borrowed mutably during R49.
The earlier stale private Core graph/Bike accessor diagnostics and the missing
manual compiler environment receipt remain local records, separately corrected.

`node scripts/rust-rapier-r2-smoke.mjs --spray` extends the existing real Praha
ordinary R2/weather route. `--spray` implies its existing weather check and uses
the genuine mapped approx60m east segment at cruise5.5m/s, retaining ordinary
collision/support and control bounds; the old3.5m/s cruise cannot reach Source's
4m/s emission threshold. It observes live emission, pauses that same moving
body/ring for TPV/Eye/top, recreates GPU and compares unchanged Source
time/hash/identity/game/progress, then continues the existing rain/snow flow.
All device views, all-class visibility and performance remain unqualified until
Main executes/reviews its serialized compatible batch. An occupied Eye can be
body-occluded; it must not be reported as a clear rear-spray view.

Next queue: short actual Source preflight for remaining presentation consumers
(including chimney smoke and existing rigid wiper handling), then a complete
missing family. No new reference corpus or per-helper release is required.
