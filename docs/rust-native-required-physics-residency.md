# Required physics residency and upper-wood readiness

The R16 combined bus launch `1796237250836-21744` cleanly refused with
`R1 shared CPU reservation unavailable`. The required 96 MiB Scene charge was
requested after native asset and optional world admission. Streaming already
created the shared physics MapScope before these consumers, so MapScope now
reserves that same Scene credit at construction. State borrows the existing
charge; it does not reserve a second 96 MiB. The 2 MiB owner / 94 MiB shapes /
96 MiB Scene / 768 MiB cache partition and content admission limits are unchanged.
The actual 64 MiB all-map stop preparation credit remains admitted; StopWaiting's
separate graph reservation is not presented as a tile-cache claim.

A cancelled old cook retains its Scene loan until its real completion is
acknowledged. If overlapping storage cannot obtain another charged 96 MiB,
configuration returns an explicit readiness wait. Main resets physics at each
scene replacement, and every redraw calls `synchronize_r1`, which retries
configuration before its existing demand/synchronize calls. With no Scene those
calls do nothing; `begin_r1_fixed` sees false readiness, discards wall debt and
returns before gameplay. After stale acknowledgement, the next configure call
can borrow the original credit. If overlapping admission did obtain a second
charge, State returns to the early loan when it becomes free, releasing the
extra charge. No clock, money, identity, RNG or actor movement changes.

The police route receipt `1796237461421-23096` held on Praha tile 52_60 tree
ordinal 26 after 2,338 real Scene steps. Its swept Hatch overlaps the conservative
crown box, but misses the actual grown Source wood. A broad box alone no longer
asserts upper-wood contact. Only its possible intersections run a triangle/box
separating-axis check against the shared immutable PreparedTrees geometry,
using the same mature rest growth and outline fit. No upper geometry is copied
or installed and no second impulse is added. The full swept three-dimensional
body box and existing safety margins remain. Finite, degenerate and near-bound
cases stay conservative; genuine upper-wood contact still refuses until its
physical consumer is implemented.

Mixed stem/crown junction triangles include the actual grown stem endpoints in
the broad bound. Two nine-bit masks reuse the retained lower-stem vertices,
adding 16 bytes across the two templates. Trunk records are 5,384 bytes; source
geometry stays charged by its existing asset owner. The existing 65,536-unit
preflight work limit includes junction transforms and narrow-phase triangles.
The captured row-26 narrow proof uses 4,398 units and reports no intersection.
This changes a false refusal, not the remaining explicit tree/falling scope.

Focused CPU evidence reuses the already built immutable native dependencies;
no Cargo dependency build, game, GPU or release run was started in this lane:

- Actual row-26 geometry replay: pass; the original broad-box overlap reproduces,
  actual canonical wood does not intersect, and finite/degenerate/near-bound
  checks remain conservative.
- Required early Scene credit with the actual stop-bank credit and otherwise
  full cache: pass, with no second Scene charge.
- Cancelled Scene under full cache: pass through wait, stale acknowledgement,
  same-epoch configure retry, actual source/page admission and the first fixed
  Scene tick. Game elapsed time remains unchanged by the preparation checks.
- Existing reset/shape reservation, cancelled worker loan, foreign-cache/stale
  worker ownership and signed Source crown fit checks: pass.
- Native Main including test declarations: strict metadata/Clippy pass. Final
  combined builds and the real failed gameplay routes remain integration work.

Both failed R16 receipts remain failed and unchanged. Doorstep admission uses
the same Scene partition; its separate exact record accounting must be retained
when this change is integrated with that bank.

## Cold restore and optional source-worker credit, 2 December

R17 police receipt `rust-police-smoke/1796245036597-17672` remains failed.
Its restore had no configured Scene (`epoch=0`, `map_scope=null` in State),
while Streaming already held the required shared map/96 MiB Scene credit.
An additional eager, idle 384 MiB cook reservation left insufficient room for
actual destination collision/coarse preparation: CPU 804,296,834 of 805,306,368
bytes, five ready tiles, five required missing, no pending jobs. Increasing a
cap or accepting missing collision would conceal the dependency cycle.

Streaming now acquires the conservative 384 MiB source-worker credit only for
a configured Scene with missing CPU sources/cooks. Startup/restore placement
can prepare its real search worlds first. After CPU sources are current, the
exclusive idle credit is released; a renderer-only readiness hold does not
retain it. A live or cancelled cook keeps its actual permit through the
existing completion acknowledgement. The required shared 96 MiB Scene credit
remains reserved before optional consumers throughout this sequence.

Required actor demand uses the same complete 8 m support footprint as the
existing actor readiness check, including the three-second prediction. The
ordinary camera/view and prediction rings remain wanted optional work. Restore
and police destination demand use the unchanged Source 150 m search, matching
`native_restore_readiness::ready`. During required CPU preparation, normal
cache reconciliation retires optional demand through its existing physics,
renderer and navigation tickets. Physics demands retain parked, sleeping and
other required support owners. Ordinary view demand resumes when CPU sources
are current. Required collision/coarse readiness, actor authority, actual draws
and source errors are not replaced with synthetic readiness.

Close facades share the source-preparation lane, acquiring their actual 64 MiB
job envelope after required planning. The close consumer's inner worker and
completion retain independent `Arc<TemporaryCpu>` guards. The pool keeps a
weak witness so an escaped inner worker still blocks another source job after
outer-task cancellation. Normal pending-job accounting and that orphan witness
are combined with `max`, not added as two jobs. Retained close output is charged
before its worker guard drops. This coordinates the close publication fix;
it does not introduce another allocator or raise the two shared job slots.

Focused checks reused the immutable Root dependency graph, with no Cargo,
release or GPU run in this lane:

- The failed receipt's actual Praha destination needs six real tiles. The CPU
  preparation/cache coarse-acknowledgement contract completed that search at
  433,831,136 bytes. Adding the former idle 384 MiB would require 836,484,320,
  above the unchanged 805,306,368 cap. After normal search-only retirement,
  actual source cooking and the first fixed Scene tick succeeded; the optional
  64 MiB close credit then fit at 440,760,649 total bytes. These are CPU
  readiness/ownership checks; they do not claim a GPU upload or route pass.
- Required actor/prediction footprint plus exact destination-search demand,
  retained required tickets, cancelled/lent cook credit, and detached optional
  inner-worker exclusivity passed (four focused cases total).
- Native Main including test declarations passed strict metadata/Clippy with
  Rapier enabled and without the feature, against the coordinated close-job
  provider interface. Shared candidate builds and real restore/close routes
  remain Root integration checks.

The 2 MiB owner records, 94 MiB shapes, 96 MiB Scene and 768 MiB cache limits
are unchanged. Fixed pool metadata is included in the existing Streaming CPU
admission charge. Previous failed receipts and frozen binaries are preserved.
