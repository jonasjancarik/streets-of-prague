# Native central-area city ambience

Unmuted `--stream` now prepares the original seven stereo ambience recordings and
the selected area's actual footfall density map in one optional blocking worker.
I/O runs through the native tracked asset source. Whole-bank failure, unqualified
PNG/AAC profiles and native limits remain visible producer errors; they do not
fail world loading or become guessed density/road values. The default Stage 3
path and `--mute` do not load this bank.

Preparation owns the complete density map and prepared loop/filter bank. The
one-time sound context attachment happens when both owners exist, in either
arrival order. No context clock or randomness is consumed during preparation.
Missing devices retain the prepared owner for the existing gesture retry. A
context receives one immutable publication; ordinary player/scene epochs leave
its phases, filters, envelopes and queued targets intact.

After initial native GPU readiness, frames use actual player/occupied-car x/y,
the source strict-half-second render cadence (zero dt while gameplay is paused),
the actual Footfall average and complete ordered nearby graph receipts. Road
noise reads raw road centerlines and highway classes. Missing graphs or an
outside-density sample requiring the unfinished countryside provider suppress
new targets explicitly; they do not claim an empty road or zero countryside.
Cached successful values stay retained. No source initial .5/0 values are marked
ready without a successful query.

Each eligible sound call receives the owned Progress clock, rain/snow, season
curves and qualified shelter. The only current native actor forms are non-heli,
so source aloft is actually zero. Backend running/on guards remain independent
of gameplay pause; muting advances admitted loops, while context hold freezes
them. Status inspection never runs a query or submits audio.

The original bank retains 111,308,400 PCM bytes; the prepared LP table adds
772,040, for 112,080,440 bank/filter bytes without another PCM copy. Újezd density
and retained sample offsets use 18,820 bytes. Reusable nearby-query storage is
reported separately. Context/control/allocator overhead, encoded input, decoder
transients and process RSS are distinct. These costs are separate from tile-cache
CPU and renderer GPU budgets, not hidden within their existing totals.

Page-equivalent native save loading can recreate Sound while retaining the
prepared ambience bank. The host now retains a cloneable prepared owner; both
the PCM bank and 772,040-byte coefficient table are shared immutable allocations.
Attaching to a new context starts its own seven source-ordered offsets and fresh
filter state. An already attached context is left alone. There is no PCM/table
copy, second decode, or per-frame Arc clone after attachment. Two retiring/live
contexts temporarily retain their separate small control/DSP states; the shared
bank/table payload is still counted once. Arc/Vec headers and allocator overhead
remain separate from the reported payload. The four CPU loop tests include a
retiring-old/new-context ownership check and the existing shared City graph and
allocation checks; this does not add a device-lifecycle acceptance claim.

Validation:

- All 51 selected integrated native audio tests and strict all-target native
  Clippy pass; bank/loop, source spatial and allocation tests remain separate.
- `node scripts/rust-audio-clock-smoke.mjs` passes on the actual default device:
  306 ambience and weather calls, ten spatial refreshes, six footfalls, seven
  horn calls, normal entry/exit and overhead/TPV/eye captures. No queue-full,
  invalid, incomplete, attachment or input errors occurred.
- The runner first decodes the actual area's PNG with the source ImageBitmap/
  Canvas options in GPU-disabled Chrome. Unmodified Footfall, TileWorld.around,
  roadNoise and Season methods independently check the native cached values and
  assembled frames. Újezd has no source highway class with a nonzero road-noise
  weight; the source spatial corpus separately includes nonzero real roads.
- Hold/mute/toggle-on while paused, paused cadence, resumed playback and readonly
  status checks pass. Local record:
  `docs/evidence/rust-stage8/audio-clock/1796016458998-44500/`.

This qualifies central-area delivery, not completed countryside/failure fallback,
all shelter/roof inputs, live weather/aircraft, device interruption/destruction,
heard-versus-visible scene parity or native performance. No playback gain or
handling mode was changed. Physical remains the only mode.
