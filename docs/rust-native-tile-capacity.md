# Native retained-tile capacity backpressure

The unchanged `e2b66591` Western replay
`docs/evidence/rust-rapier-praha-smoke/1796174912541-3152` remains failed,
with a clean native exit. The complete Home+West65,990,496-byte shape owner
installed and the upgrade published. Seven optional render tiles were retired
for staging. Two genuine reload completions,50_60 generation28 and50_62
generation29, were then rejected by the existing768MiB CPU limit. At the final
recorded status, staging had cleared and inclusive cache use was402,492,582B,
but the tiles remained Failed,18/25 were coarse-ready and two required tiles
were missing. The old receipt does not contain their exact rejected packet sizes.
This is a host retry/backpressure defect, not permission to change source inputs,
colliders, required support, content, deadlines or residency limits.

Cache now records a typed `CpuRejection` only when an actual successful build
cannot be retained: measured needed bytes, inclusive used bytes, actual temporary
bytes and the unchanged limit. Existing `finish(bool)`, manual retry, data/error
strings and source failure behavior stay compatible. Even a source error whose
text happens to be `CPU residency budget exhausted` is not a capacity rejection.
Impossible single packets remain explicit terminal errors.

Native requeues only this typed, potentially fitting outcome. Before requests
marks the same exact ticket Loading, it must reserve the measured retained size
inside the same cache and shared two-job limit. Insufficient unchanged pressure
leaves it queued without IO/build work. For a captured job the existing384MiB
worker envelope plus measured publication overlap is still required; that
conservative path has not been weakened. Ordinary measured retries retain their
permit through fetch/build, completion/event, cancellation and stale destruction.
They use the existing reserved-tile event envelope and the actual map scope.

`Cache::finish_reserved` authenticates cache identity and exact ticket before
publication. Success establishes the actual resident charge and transfers that
amount from the live permit in one exclusive synchronous operation. A foreign,
stale or unexpectedly larger payload is destroyed before permit release. A grown
output gets a new measured refusal, rather than escaping its reserved size. Old
R1 worker/input publication still counts its original conservative overlap.
No CPU, GPU, per-tile, worker, shape or Scene allowance was increased.

The native coordinator charges fixed added rejection metadata, eight recent
attempt records, two bounded envelopes and its shared charge owner against the
existing cache budget using actual Rust sizes. A retry worker/event retains the
same metadata-charge Arc, including after its old Streaming owner drops. Payload
and permit destruction precede release of that last scope. The bounded recent
records preserve the original rejection and actual headroom at admission even
when recovery has cleared the active rows. Normal source owners, render pages,
optional-cohort restoration and collision/coarse readiness remain authoritative.

`physics.io.cpu_admission` exposes attempts, fixed metadata reserved bytes,
current headroom, up to eight real recent ticket/rejection/headroom records, and
current queued/loading/blocked rows. A typed capacity wait is shown here rather
than masquerading as a Source/data error in `tile_errors`. It never reports a
missing World or GPU page ready. Genuine data errors remain in `tile_errors`.
The profiling publication marker is now `reserved_tile_result`, since the same
envelope can publish an R1 capture or an ordinary measured retry.

Three focused CPU cases cover real capacity release/reservation/transfer,
stale and foreign destruction while charged, changed output size and semantic
non-retry. Strict affected World lib/tests and Native-bin default/feature checks pass. Root must replay
the complete ordinary Western observer on the next immutable combined binary;
no lane game/GPU run or successful Western traversal is claimed by this patch.
The preserved failure is not reclassified as passed.
