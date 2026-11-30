# Source crash audio: control and recording checkpoint

This checkpoint prepares source crash recipes and individually ready recordings.
It adds no `Sound::crash` facade, audible DSP, collision producer or native host
call. The existing `Game.last_impact` aggregate cannot supply the source event's
kind, contact, mass, ordering or object lifetimes and must not be used as one.
Physical remains the only handling mode.

## Source contract

`audio::crash::Input` copies the actual `impacts.ts` event at Sound's synchronous
listener invocation. Its `a`/optional `b` are caller-owned nonrecycled lifetime
keys, including valid key zero. `Listener` supplies the actual active actor
position, occupied lifetime and cached camera ear-right at that invocation.
Landing events can precede actor movement; wall/body events occur elsewhere in
the source movement sequence. An end-of-tick actor snapshot is not interchangeable.

`impacts.ts` delivers only speed >=1.2 when listeners exist, synchronously in
registration order, and reuses one event object. `source_emits` exposes this gate
separately from directly calling `Sound.crash`. The actual-source fixture shows
copied values [1.2,15] versus retained aliases [15,15]. This module introduces no
replacement event bus or independently inferred collisions/damage/default mass.

`Control::inspect` checks source running/on/distance before the single clock read,
then quiet/cooldown, both-key attenuation and writes, end pruning and the source
six-voice cap. Source voice suppression retains both-key writes. Own-car events
bypass that source cap. Duplicate keys attenuate twice. Exact .3/1 second and 1.5x
speed comparisons are preserved. Playing is not another crash admission gate.
`begin_epoch` is a no-op: source context tails and cooldowns belong to actual actor
lifetimes, not ordinary scene epochs.

Ready returns a transactional `Pending`. Dropping it rolls back native resource
failure. Its fixed `recipe` draws the original selection first, then either uses
that recording or generates the exact missing-selected-recording recipe; it does
not choose among ready recordings. `commit(end)` records admission. A future
transport must reserve a full numeric queue packet **before recipe RNG**, publish
the complete recipe and then commit. That transport is not present here.

The admitted native input profile is finite positive mass, nonnegative finite
speed and finite spatial/context values with a monotonic context clock. This is
not universal equivalence for malformed/nonfinite direct JavaScript calls.

## Explicit bounds and ownership

Native capacities are 16 active crash events, 128 parts/event, and 512 recent
identities. Event/identity exhaustion returns `Error` and is not source
`Suppressed`. A planned four-event transport queue is separate from these caps
and is not implemented yet. Source's six non-own voices is not an actor limit.
Recent entries can be evicted at age >=1 second because neither source predicate
can observe them again under the admitted monotonic clock. Failed resource
admission leaves the control state unchanged.

Current x64 sizes: `Control` 16,656 bytes, `Recipe` 9,256 bytes, `Part` 72 bytes.
The control transaction copies fixed state on the stack. Tests admit 1,024 events
with zero allocations **and zero frees** during inspect/recipe/commit/epoch work.
These are CPU resource checks, not frame-time or device performance measurements.

The recording bank retains one immutable `OnceLock` per source name behind a
shared owner. Empty and partially ready banks are valid source states. Preparation
does not draw random values or read the context clock. It can run off-thread.
Publication is exclusive, one-time, checked before ownership transfer, and
existing views retain published PCM. Views borrow slices without cloning PCM.
Final shared-owner destruction is a context teardown operation; this checkpoint
has no callback bank owner to destroy or transfer.

Limits: 256 KiB encoded input/clip, 2 MiB cumulative encoded bank, four seconds
raw decode/clip, eight MiB retained PCM bank. `AssetSource::read` completes before
the encoded size check; its I/O allocation policy is the caller/source's boundary.
After that check, owned encoded input is <=256 KiB. The explicit mono PCM vector
is <=705,600 bytes; conversion to `Arc<[f32]>` can temporarily retain a second
copy, <=1,411,200 PCM bytes total for the prepared clip. The decoder is dropped
before that conversion. Existing bank PCM and a concurrently prepared clip add
to those totals. Decoder/container workspace is separate from these owned-PCM
caps; no hard process-RSS claim is made. Repeat/incompatible assets are errors,
not context replacement or silent eviction. Future callback attachment must keep
the bank owner alive through actual sink shutdown and avoid PCM copies/drops.

## Qualified current mono AAC assets

The existing bounded ISO-BMFF parser is reused with visibility restricted to
`crate::audio`. Every current clip uses movie/media timescales 44,100, one positive
1x edit, media time/priming 1,024 samples, and the following exact edited lengths.
Decode runs with gapless=false, then explicitly trims the verified edit. Unsupported
rates/channels/edits, fractional conversions, ambiguous tracks and truncation are
errors. This does not relax the generic loader or duplicate its old trim behavior.

| Clip | Edited mono frames | Tail trim | Encoded bytes |
| --- | ---: | ---: | ---: |
| crash-car-1 | 106722 | 798 | 30689 |
| crash-car-2 | 128772 | 252 | 36399 |
| crash-car-3 | 80262 | 634 | 23459 |
| crash-mid | 102312 | 88 | 29343 |
| crash-heavy | 93491 | 717 | 27039 |
| crash-metal | 114660 | 28 | 32858 |
| crash-plastic | 44100 | 956 | 13231 |
| bump-1 | 16318 | 66 | 5590 |
| bump-2 | 17640 | 792 | 6060 |
| bump-3 | 18963 | 493 | 6265 |
| bump-door | 22931 | 621 | 7422 |
| body-1 | 23814 | 762 | 7701 |
| body-2 | 13454 | 882 | 4882 |

Complete current corpus: 230,938 encoded bytes, 3,133,756 retained PCM bytes.
Actual source calibrations remain unchanged. Recording provenance/licences remain
in `public/audio/SOURCES.md`; no new recordings are introduced.

## CPU evidence and remaining gate

`scripts/rust-reference-crash-audio.mjs` extracts actual `crashMix`, `playCrash`,
`Sound.crash`, the main sound listener and `impacts.ts`; it does not reproduce
their formulas in a second JavaScript oracle. It records 234 source recipes
covering 13 kinds, exact PICK boundaries ±epsilon, complete/empty/selected-missing
readiness, source AudioParam Float32 playback-rate rounding, part order, all RNG
draw counts and end times. Another 28 source calls cover gates, clock reads,
duplicate keys, cooldown writes before the cap and own-car bypass. The generated
fixture stores source/asset hashes and sparse decoded PCM. Raw/full PCM and local
comparison reports stay in `.codex-attachments/audio-crash`.

All 13 native decoded clips match Chrome frame counts/channels/rate. Across full
PCM, maximum absolute loudness delta was 0.000001285 LU, maximum normalized error
0.000003382 and maximum absolute sample error 0.00003088. Loudness is K-weighted
max400ms/50ms hop; clips shorter than400ms use their available full duration.
These results qualify recording preparation, not audible crash DSP.

```powershell
node scripts/rust-reference-crash-audio.mjs
$env:SOP_CRASH_PROBE_DIR = Join-Path $PWD '.codex-attachments/audio-crash'
./scripts/rust.ps1 test -p sop-native audio::crash --locked --offline
node scripts/rust-crash-recording-audio-levels.mjs
```

The next checkpoint must qualify retained recorded **and procedural** parts,
source two-times waveshaper up/down filtering, whole shared Bangs/duck/compressor
callback PCM, queue/resource behavior and hold/mute/tail lifetime. An approximate
clipper, missing-selected omission or recording-only path cannot admit a facade.
Actual ordered native collision producers remain integration-owned and unavailable
until their event data and listener-time ordering are implemented.
