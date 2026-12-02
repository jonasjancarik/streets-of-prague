# Observed native device-loss recovery

Renderer creation now installs one actual wgpu loss callback bound to that exact
device and renderer owner. Its live observation is an allocation-free atomic
read; bounded reason/message snapshots are cold diagnostics. An idle destroyed
device can report QueueEmpty, so polling and an actual callback observation are
both necessary. Empty error scopes do not prove liveness.

Native checks the signal before redraw streaming uploads and before test commands
that can refresh/capture. Observed loss retires the GPU generation and invokes the
existing asynchronous initialization path. It retains CPU world chunks, player,
Physical state, progress, canonical sky input, audio context and save ownership.
The new generation reinstalls streamed GPU resources before normal readiness.

An actual-device test exposed an additional race: surface validation can arrive
before the pending-work loss callback. Lost/Validation surface faults now perform
a fault-only drain bounded to five seconds before checking the real signal again.
Validation without an observed device loss remains fatal; legitimate surface-only
Lost retains its existing reinitialization behavior. Normal frames use a
nonblocking poll. No gameplay pause/save reset or invented loss reason is added.

The opt-in scripted loopback adapter adds `gpu_destroy`, which calls this app's
actual `Device::destroy`. Ordinary interactive commands cannot invoke it. Its
receipt says destruction was requested; later graphics status reports callback
reason, generation and surface-fault drains. It does not fabricate observation.

The final serialized actual native session exercised three destructions: walking,
driving and repeated driving. Each advanced exactly one GPU generation, observed
Destroyed and returned to a ready foreground/atmosphere and twenty coarse tiles.
Two exercised the bounded surface-fault drain. CPU world accounting stayed
194,129,014 bytes; complete CPU game/progress state and existing save bytes
matched before/after each loss. Ordinary timed entry and Physical throttle still
worked. The session shut down normally and performed its ordinary final save.

Records and captures:
`docs/evidence/rust-stage9/device-loss/1796036960989-47084/`.
The earlier passing two-loss record is `1796036697969-13372`; the first failed
driving race remains recorded at `1796036465401-13308`. Recovered TPV, normal
overhead and eye-height captures were inspected. They retain the current coarse
world/material and camera limitations; they do not establish presentation parity.

This proves the injected Destroyed callback/recovery route on the recorded
Windows/Vulkan target. Arbitrary hardware/driver loss during every builder,
mid-frame bundle or asynchronous map, the platform matrix and complete-scene
performance remain acceptance work. This is a correctness session, not a timing
measurement. Source save compatibility still has the separately recorded live
state limits in [native saves](rust-native-saves.md).

```text
scripts/rust.ps1 build -p sop-native --release --locked --offline
node scripts/rust-device-loss-smoke.mjs
```

## Western R1 upload race, 2 December

The failed immutable `77ac0e18`/`256165ab` run is preserved at
`docs/evidence/rust-rapier-praha-smoke/1796169414258-45196`. It captured the cold
views and advanced 48 steps, then panicked while mapping `spatial world vertices`
after ordinary `gpu_destroy`. The destroyed renderer was still installed while
its real callback was pending; streamed upload could borrow that invalid owner.
This receipt does not qualify western traversal.

Explicit destruction now detaches the actual renderer synchronously before
calling `Device::destroy`, advances its GPU generation once, and starts the
existing reconstruction. A single retained old-device observer polls for the
real callback; `graphics.retired_callback_pending` reports that interval. No
callback is manufactured. CPU Game/progress, source tickets and Rapier Scene are
retained. Worker-event entry and visual refresh also retire observed loss before
using a renderer.

Normal and facade page uploads use a fallible mapped-at-creation copy with the
same bytes, usage and alignment padding. A failed buffer mapping returns a typed
error; neither a partial chunk nor its upload index is published. An observed
loss during an R1 candidate upload retains its CPU candidate and permit for the
new renderer. Non-loss failures remain concrete errors/source refusals. The
same-owner GPU reservation is released even when the first failed allocation
created no page. This adds no simulation step, geometry change or budget cap.

CPU ownership/padding checks and affected compilation cover the repair. Root's
unchanged device-loss western scenario remains the required device acceptance;
no new live/GPU result is claimed here.

The next `47f5abdf` attempt `1796171689826-47628` no longer panics, and reaches
real bin contact and natural sleep, but the second destruction refuses because
the first real callback remains pending. Earlier `1796170730836-47620` also
recreated graphics with that callback pending; it does not prove observation.
The frozen receipts remain failed. The complete standing/Photo route separately
passes recovery at `1796171275117-296`.

The pinned wgpu-core 30.0.2 completion path obtains its Queue through a weak
reference; dropping the final Queue before pending submissions complete leaves
the destroyed device unable to establish an empty queue and dispatch Destroyed.
The native retirement slot now retains exactly the old Queue alongside its
generation and actual loss observer, releasing both only after the callback.
It retains no old renderer, publishes no synthetic signal and changes no
physics state. The practical observer also waits for the pending slot to clear
and explicitly checks the first callback reason. This follow-up awaits the next
compatible shared build and actual recovery run.

The compatible Satnav/recovery candidate `e2b66591` (source `070b5c63`) now
passes both genuine Destroyed callbacks, generations1 and2, without a pending
retirement slot in the western run `1796172797252-31940`. CPU/Scene/prop sleep
retention, full western collider admission and ordinary car travel all pass.
The run later fails on a separate genuine standing-tree obstruction in the
WalkingWay approach, so it does not qualify whole western traversal. Native
exits normally. The same executable passes actual paused Satnav recovery
(`1796173243804-5788`) and the affected paid Metro recovery/arrival/save route
(`1796172920406-42176`). No broader device/platform or performance claim follows.
