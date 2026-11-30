# Synchronous source movement impact capture

`sop_app::sound::motion_impact` connects an already emitted source Car callback to
an explicitly supplied synchronous listener. It does not move a car, implement a
world, invent collision events, mint actor identities or retain a delivery queue.
No native/main wiring is included.

The actual core seam is
`sop_core::driving::motion::MotionWorld::crash(&Car, Impact)`. Its intrinsic calls
already preserve source order:

- Physical body landing: after source damage/dent handling and before move, speed
  `landing.speed*2.2`, kind Car, actual landing contact and source mass.
- Move: one hardest impact after all substeps, strict-greater post/fence/wall
  selection in that order, final moved/pushed-out position and source mass.
- Rollover: its own landing callback, then the same move callback.

The event's contact is not necessarily the current emitting car's position.
Both can change before movement finishes. The source `main.ts` sound listener
reads the active actor **at its callback**, while `Sound.right` retains the camera
right assigned during the preceding render sound update. A final Game snapshot
or newly calculated camera right is not interchangeable.

## Leaf interface and ownership

`ListenerAtCall` requires an explicit active actor binding and cached ear-right:

- `ActiveListener::MovingEmitter { occupied_key }` reads the borrowed Car.x/y now
  and requires its occupied key to match the supplied emitter key.
- `Snapshot { east, north, occupied }` supplies the actual on-foot/other actor at
  this point in source update order. It rejects a self-car alias; that caller must
  use MovingEmitter so a pre-step self pose cannot accidentally become stale.
- `cached_right=None` is the actual source no-ear-right value. It preserves the
  source horizontal pan fallback. The helper invents no axis or camera query.
  Unavailable camera/actor state is a caller admission gate, not an implicit None.

`capture(emitter, &car, impact, listener)` returns a copied
`CapturedMotionCrash`. It preserves every Impact field without deriving a new
speed, kind, contact or mass. Its other actor is None because these **intrinsic**
Car calls use b=null. Keys are caller-owned nonrecycled object lifetimes; zero is
valid. Addresses, cloned scalar state, models and sorted positions never supply
identity. Existing foreground generation keys and `CityActorId::encoded()` can
provide actual keys when their owners admit the corresponding actor.

The exact `impacts.ts` condition `!(speed >=1.2)` runs first, including NaN/negative
infinity suppression before invalid listener/identity reads. Delivered native
inputs then require finite event fields, positive actual mass and a finite
resolved listener. The helper validates only the selected actor position: an
on-foot listener does not read the emitting car's unused x/y. This is an admitted
finite profile, not universal malformed JavaScript equivalence.

`deliver(..., sink)` captures and invokes the real sink synchronously once. It
returns the sink's result unchanged, including an audio resource rejection. It
does not convert it into MotionError, retry it or move it to the end of the frame.
No sound clock or random generator is sampled by this adapter; `Sound::crash`
owns those source decisions at the actual synchronous invocation.

The host retains listener registration order. This is not a generic event-bus
replacement. Capturing the Car observer after another listener has already changed
the active actor would be a different order. Fixed diagnostic retention can record
owned copies, but must not replace synchronous sound delivery.

## Bounds and live readiness

Capture/delivery is constant work, with a fixed Copy result and no allocation or
deallocation. The intrinsic Physical/rollover+move path emits at most two direct
Car callbacks per update. That is **not** the bound for all source impacts:
`looseFurniture.collide` and `shelterGlass.collide` can emit nested events during
substeps, and body-body collisions have their own contacts, identities and mass.
Those producers require their actual implementations and the same ordered sink.
The audio backend's separate pending/voice limits remain observable audio errors;
they do not gate or roll back already accepted movement.

World preflight remains authoritative. A clean `prepare_live` failure emits no
movement callbacks. A later failure after admission retains earlier synchronous
effects and follows the core fatal/quarantine policy; the caller must not retry
the partially mutated movement. This adapter changes neither rule.

The native `Game::tick_with_options` still has the earlier velocity/grid loop and
`last_impact` aggregate. It must not emit source-qualified events by borrowing this
helper. No production `MotionWorld`/`LiveMotionWorld` adapter is supplied here.
Native activation remains gated on the full real world/movement owner, including
actual collision/prop/layer/support/rim readiness and actor flow. Physical stays
the only handling mode. Main decides when simulation runs; the listener adds no
independent Game pause/dt policy. In particular, the source raw move function can
emit a collision at dt=0 even though a paused normal frame should not call it.

## CPU evidence

`scripts/rust-reference-motion-impact-audio.mjs` runs actual source Car.move,
PhysicalHandling/Car.physicalStep, impacts.ts and the extracted unchanged main
sound listener/sourcePan. Four analytic fixture scenes cover 282 steps and six
actual callbacks: wall movement, raw zero-dt movement, a real eight-metre Physical
drop and a drop meeting a wall in the landing step. Dynamic obstacle registries
are genuinely empty in this fresh source fixture; it does not qualify a streamed
native provider.

The Rust test replays those scenes through the existing core movement API with
the corresponding explicit analytic fixture world. It compares complete callback
order, contacts, mass, speed, current borrowed body pose and moving/on-foot/other
actor listener/pan results. One step emits landing then move; the landing's pose
differs from the final actor pose. All injected sink results reject, yet both
movement callbacks and final source motion still match. Independent tests cover
all six core kinds, identity consistency, threshold-before-invalid ordering,
owned snapshots, no missing-ear-right substitution and 6,144 synchronous deliveries
with zero allocations **and zero frees**. The allocator wrapper is test-only.

```powershell
node scripts/rust-reference-motion-impact-audio.mjs
./scripts/rust.ps1 test -p sop-app sound::motion_impact --locked --offline
```

The reference stores source hashes and fixture definitions in
`rust/tests/fixtures/motion-impact-audio.json`. There are no audio devices, playback,
GPU scenes or performance measurements in these checks.
