# Native collision notifications

`native_car::Step.impacts` retains at most two actual occupied-step notifications,
using the existing source `motion::Impact`/`ImpactKind` data. It allocates nothing.
The host drains `Game::take_native_impacts()` immediately after the successful
tick, while the actual controlled body key and listener still refer to that body,
before `controller_fall`/`quick_exit` can return its lease to loose ownership.

The order and fields follow `src/car.ts`:

- `physicalStep`: an actual `Physical::Landing` above 0.8 m/s produces kind `Car`,
  speed `landing.speed * 2.2`, its genuine contact x/y and the actual body's mass,
  after the existing native damage update.
- `move`: the actual map-collision branch keeps its wall maximum separate from
  landing/rollover aggregates. After all movement substeps it emits one kind
  `Wall` notification at the final car x/y, actual mass and closing speed at
  least 1.2 m/s. Source `impacts.ts` includes buildings and other grid occupancy
  in this kind. It does not use the average dent point as the crash point.

The batch is private, skipped by serde, and cleared before every Game tick's
pause/readiness admission. Draining consumes it, so a second drain, paused/held
tick or restored Game cannot replay a notification. A failed native step never
publishes its local batch. There is no actor allocator, callback registry, clock,
audio inference or replacement movement controller in this boundary.

The existing NativeKnown movement/damage numerics remain unchanged. This does
not admit full source posts/fences/rims/world producers or qualify their absence.
Null-control/rollover aggregate landing has no retained exact contact point and
remains unreported; it is not converted into a guessed event. Only occupied
native steps currently publish these notifications.

Focused checks reuse the existing actual TS Car.move and Physical contact
oracles. They cover Hatch/Bike/Moto wall speed/point/mass, the exact threshold,
real landing before wall, no wall inferred from a preexisting aggregate, and
drain/pause/held/serde reset. Original Physical and native gameplay checks pass.
