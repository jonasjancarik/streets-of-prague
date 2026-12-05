# Source crash audio: control and recording checkpoint

This module prepares source crash recipes and individually ready recordings.
The [retained DSP and Sound facade](rust-crash-dsp-audio.md) are now qualified by
CPU source comparisons. NativeKnownActors body contacts now supply real ordered
events through the [native contact adapter](rust-traffic-audio.md#native-body-contacts);
the full source motion-world listener remains a separate admission gate.
The existing `Game.last_impact` aggregate cannot supply the source event's
kind, contact, mass, ordering or object lifetimes and must not be used as one.
Physical remains the only handling mode.

## Runnable common-car recording attachment

The existing audio worker prepares Mid, Car1/2/3 and Bump1/2/3 independently,
covering all source selections for the admitted native car contacts. The seven
generic clip indices remain unchanged. Immutable recording metadata rides with
Clip 5; constructor attachment publishes the actual ready records before the
Voice/sink can start. There are no new context, clock or RNG draws, no choice
among ready alternatives, and no callback PCM/refcount work. A missing selected
name still follows the existing source procedural fallback.

The old generic Car2 decode yielded 130,048 mono samples at 44.1 kHz. The existing
qualified MP4 edit reader derives 1,024 priming and 252 trailing samples for the
actual source timeline of 128,772 frames. Car2 now takes that qualified decode
path once, sharing the same immutable mono allocation with Clip 5 and the crash bank.
The legacy generic stereo representation duplicates this genuinely mono asset;
the crash source itself uses the original mono PCM. Other generic recordings,
including the door, keep their existing path. Each additional common recording
is decoded once with the already qualified source decoder; no new codec/SRC or
precision corpus is introduced.

Readiness reports requested/ready name masks, per-name failure, common-car
completion, accepted encoded sizes, logical crash PCM and its generic alias.
Do not double-charge the shared Car2 mono allocation. The current seven files
accept 137,805 encoded bytes and 1,883,956 logical mono bytes. Of those, 515,088
bytes alias Clip 5 and 1,368,868 are additional unique PCM. The actual combined
generic and crash bank has 12,654,904 unique PCM bytes. Metadata/Arc headers and decoder scratch are
separate. Overlapping contexts/device retries share these immutable PCM owners.

Admission retains the existing 256 KiB encoded/four-second mono 44.1 kHz profile per
recording, 2 MiB encoded/8 MiB logical crash-bank bounds, plus 64 MiB combined unique
generic/crash PCM. Preparation is sequential and failures remain independent.
AssetSource's existing read limits govern input allocation before the decoder
can reject an oversized response; these are not hard process/network heap caps.
Decoder/input scratch is transient, with no additional bulk mono copy at Arc
publication. The callback retains only its existing fixed event/part budgets.

Three actual-asset/Voice tests verify shared Car2 ownership, all seven ready,
missing-Car2 fallback while six other names are ready, constructor RNG invariance,
audibility, hold/mute/epoch behavior and zero callback heap/PCM-owner destruction.
At the unchanged source gains, the 5.313 m/s Car2 case's first 100 ms measures
-25.60 dBFS RMS and -13.66 dBFS peak. These are offline measurements, not a live
device/loudness judgment. Native impact acceptance remains serialized at root.

The pure Source control now lives in `crash/control.rs` and the recording names, levels and qualified frame counts in `crash/names.rs`. These are verbatim moves; the browser compiles them and `recipe.rs`, `dsp.rs` and `shaper.rs` unchanged. See [browser foreground audio](rust-browser-host.md#browser-foreground-audio-5-december).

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
transport reserves a full numeric queue packet **before recipe RNG**, publishes
the complete recipe and then commits; its implementation is described in the DSP
notes linked above.

The admitted native input profile is finite positive mass, nonnegative finite
speed and finite spatial/context values with a monotonic context clock. This is
not universal equivalence for malformed/nonfinite direct JavaScript calls.

## Explicit bounds and ownership

Native capacities are 16 active crash events, 128 parts/event, and 512 recent
identities. Event/identity exhaustion returns `Error` and is not source
`Suppressed`. Four pending crash publications share the existing mixer queue;
that bound is separate from these caps. Source's six non-own voices is not an actor limit.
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
Final shared-owner destruction is a context teardown operation; the retained DSP
borrows its immutable bank and keeps its shared context owner through sink shutdown.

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

Retained recorded **and procedural** parts, the true two-times waveshaper and
whole shared callback are covered by the DSP notes. Actual ordered native
collision producers are now connected for the bounded native car-contact profile
below; complete actor and per-pair listener-time coverage remain separate.

## Recorded native impact checkpoint, 30 November

The owned streamed Prague impact run at
`docs/evidence/rust-traffic-smoke/1796063276092-12248` passed with binary SHA-256
`79b52a20bd3060d5d8f16670c51d4c645469c30d6cfc87cb38c779eab747a0d2`.
The real 5.313047870092081 m/s hatch/SUV contact reached the existing shared Sound
callback with actual contact point and 2,100 kg mass. Source selection chose Mid:
`recorded: true`, nine parts. All seven common-car recordings were ready; totals
show one queued recorded event, zero procedural submissions, zero invalid inputs
and zero mixer/pending/slot-full errors. This closes the earlier live missing-bank
gap without changing source selection, gain or procedural fallback policy.

The same run saved the actual dent and broken-lamp mask to `hand:2`, quit cleanly,
and completed fresh-process timed entry with saved position/damage restored.
Its native pause and GPU-recovery checks also passed. This is connected event,
recording-readiness and lifecycle evidence, not a hardware loudness/performance
measurement or complete collision/audio parity. Earlier procedural-only and
failed save/exit receipts remain unchanged.
