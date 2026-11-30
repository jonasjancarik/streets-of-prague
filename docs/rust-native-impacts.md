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

Main now drains the genuine batch before controller fall/exit and supplies the
actual permanent body key and occupied listener to `native_audio::Events::crashes`.
Its bounded64-record history reports real source point/speed/mass/kind and actual
backend delivery. Seven audio checks include genuine wall batches, owned City
identity through body replacement, no replay and real offline queue submission.

The first normal-speed device receipt `1796080777128-41732`, binary
`05b60bf03efea93917be5d9c87475c74c107417a15c949c72ab507ec4386b0a0`,
fails during unmuted startup with a main-thread stack overflow before GPU setup.
Its failed logs and cleanup remain intact; it provides no wall-audio device
acceptance. The measured main/event/audio/Rodio call frames reach1,014,504B
before surrounding event-loop/system frames against a1MiB PE stack reserve.
The private device-voice publication fix and its live rerun are tracked separately;
no stack-reserve increase, mute workaround or DSP change qualifies this failure.


The native audio boundary consumes this owned batch through
`Events::crashes(impacts, actual_car_key, PassingListener, sound.as_mut())`.
The host calls it immediately after tick and before controller fall/exit, using
that body's real current lifetime key and listener. It maps each original
ImpactKind directly to the existing crash backend, preserving point, closing
speed, mass and order. It reads no replacement Game body or aggregate impact.
The backend keeps its existing source hold/distance/cooldown and sample/procedural
rules; this adapter adds no DSP or retry queue.

The shared audio sequence stamps a fixed-capacity 64-record diagnostic history
under `audio_events.crashes` (where the host installs Events.status), including
actual body key, listener and backend delivery. Missing audio records
`no_device`, without later replay. Scene reset clears pending history; the
cumulative observed counter remains diagnostic. Zero body keys refuse before
mutation. A second Game drain is empty. Focused CPU checks exercise genuine
Hatch/Bike/Moto map-collision batches, real city identity retained across body
replacement, bounded history/reset and the existing offline crash backend.
