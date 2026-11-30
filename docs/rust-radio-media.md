# Private bounded radio media handoff

This dependency-free checkpoint implements a source media-control mirror and
bounded worker/callback storage using explicit injected bytes/PCM. It is included
only under tests by the private audio::radio::media module. It does not attach to
Sound, start a worker/network task, decode anything, request a station, or change
native RadioUnavailable/settings/main behavior. The existing controlled facade
is in [rust-radio-facade-audio.md](rust-radio-facade-audio.md).
The later private [raw MP3 worker checkpoint](rust-radio-mp3.md) adds a split
encoded producer/consumer and persistent decoder without live attachment.

Root has now separately pinned native-only direct Symphonia 0.5.5 with default
features disabled and `mp3` enabled. Cargo added only
`symphonia-bundle-mp3` 0.5.5, registry checksum
`4872dd6bb56bf5eac799e3e957aa1981086c3e613b27e0ac23b176054f7c57ed`;
no existing package version changed. This prepares the next decoder checkpoint.
The media implementation below remains dependency-free and test-only. Fetching
and compiling a codec does not establish live decoding, HTTP or station readiness.
The upstream MPL-2.0 notice/source links are retained in the audio notices;
distribution licence aggregation and platform acceptance remain Stage 9 gates.

## Source controls and admission

Owner::effects(host) implements the existing source Effects interface. A complete
source action reserves its numeric batch and possible new physical generation,
then the host's complete effects, before source RNG, clocks, owner writes or
persistence. The existing safe numeric SPSC queue is reused by widening only
three private method visibilities. Its algorithm/capacity is unchanged. A full
queue/pool refuses the action; the source controller is not partially run.
Provider panic/reentrancy after delivery remains a contract violation, not an
Err receipt or promise to undo already delivered host effects.

There are two logical ordered source streams. Open records construction,
anonymous CORS intent, the original source station URL, captured error/playing
tokens, connection and map insertion before Play. Play synchronously makes the
admitted native mirror unpaused. Sync's paused getter observes that mirror.
Close orders pause -> remove source -> load/cancel -> disconnect -> map removal.
Captured tokens remain bound to their actual source context/open generation;
old closed events cannot alias a replacement. This is control/state and queued
connection metadata, not proof of HTTP/CORS/media-element playback.

Native autoplay/play-promise policy is not implemented. A bare promise rejection
must never become a source media error; future actual paused/play outcomes must
be supplied by the real backend. Likewise source media failure delivery, EOF and
buffering thresholds require their own qualified policy. This checkpoint does
not infer those outcomes from sample arrival, absence or cancellation.

Reader::poll processes retained connection metadata even when there are no
logical audio streams or the audio clock is held. It advances no clock, PCM,
filter or envelope time. This explicit hook is required by a future callback
attachment; hiding it inside peek would strand Close acknowledgements when the
last stream disappeared. poll_with is the CPU observation path used to compare
actual source operation traces; ordinary poll has an empty inlined observer.

## Bounded generation lifetime

Four physical generations cover active and retiring resources. A logical close
sets out-of-band cancellation immediately. A physical slot cannot be reused until
its unique worker has retired, callback route disconnection is acknowledged and
all that generation's pending notices are acknowledged. No main/callback join or
blocking wait is performed. If cleanup lags during rapid retuning, new opens
return an explicit resource refusal before source effects. This does not cut
actors, select another station or change the two-stream source policy.

The main Owner and preflight Lease are non-Send/non-Sync. Reader and the unique
non-Clone Worker port can move to their one consumer/producer threads and are
not Sync. The worker uses only its captured token; retired/cancelled ports cannot
write a future generation. Old routes and peek/consume observations cannot
consume a reused slot's new PCM. Ring heads/tails reset only after both lifetime
acknowledgements, with no bulk PCM clear/copy/drop. Callback teardown is an
explicit terminal acknowledgement; new opens refuse without a live reader.
Owner teardown cancels remaining workers without inventing media events.

Retained is the actual Arc-backed owner of all fixed storage and must remain
alive through sink shutdown. Every callback operation borrows it without cloning
or retiring PCM ownership. Tests drop the control/worker and callback separately
and show the retained owner still owns the storage; final context destruction is
outside the zero-heap callback claim. Sound attachment is deliberately deferred.

## Ring and notice contracts

Each of four slots contains a 131,072-byte encoded ring and 65,536-frame packed
stereo f32 PCM ring (524,288 bytes). Both are safe numeric SPSC storage using
Release publication and Acquire consumption; there is no unsafe memory access.
The original injected worker port owns encoded feed/read and decoded writes.
It can now be consumed into unique encoded-producer, encoded-consumer and
decoded-writer ports. All three retirement bits must be acknowledged before
physical reuse. Explicit EOF/failure/cancel and the worker-only blocking bridge
are described in [the MP3 checkpoint](rust-radio-mp3.md); HTTP is still absent.

Encoded pushes are at most 16 KiB; PCM pushes at most 2,048 frames. Entire input
shape/capacity is checked before consuming or publishing a chunk. PCM admits
only declared 44,100 Hz mono/stereo, finite used values with magnitude <=16;
there is no clipping/resampling. A changed profile is Unsupported. The unused
second mono input is not a sample; admitted mono duplicates the actual first
channel. A missing profile/route stays explicitly unavailable. Sample arrival
never becomes Playing. Encoded read's zero means temporarily empty, never EOF;
the private blocking decoder adapter waits for data/real EOF/cancellation on its
worker, outside the callback.

Worker notices are Profile, PcmAvailable, End and Failure diagnostics, separate
from source MediaEvent. Four fixed SPSC notice queues each hold four records:
16 overall, with an explicit per-worker sublimit. A checked global sequence
preserves publication order across workers. The main reader waits for the next
exact sequence, peeks without consuming, prepares/commits any separately
qualified source delivery, then acknowledges. Full keeps the undelivered notice
pending; no partly delivered source effect is replayed. Stale notices retire
explicitly. Profile metadata is stored before its notice is published. After a
sequence ticket is claimed there is no fallible operation, callback or early
cancel return that could leave an unpublished ticket. Exhaustion is explicit.

Cancellation is out-of-band and works even with all queues/rings full. An
already admitted in-flight copy may finish before its worker observes cancel;
the old generation remains retained until worker retirement, and paused/closed
routes prevent its data from being consumed as a new source. Empty PCM does not
freeze source time or the other stream. No decoder retry/reconnect is invented.

The independent ICY utility accepts only an explicitly supplied metaint of
1..1,048,576. Absent metaint passes raw bytes through. It handles arbitrary
chunk splits, skips at most 4,080 metadata bytes per block without allocating or
interpreting station strings, and checks output space before state mutation.
Truncated metadata is a utility result, not a source error/event. It reads no
HTTP headers and does not request ICY metadata or guess a playlist/HLS format.

## Exact application budget and evidence

Four encoded plus four PCM rings total 2,621,440 payload bytes. On this x64
build, the conservative complete budget with split ports is 2,812,144 bytes under a checked
3,145,728-byte cap. The remaining 190,704 includes shared/index/control and
notice storage, strong/weak Arc headers, all fixed handles, four simultaneous
leases, local command copies, maximum PCM/ICY scratch for four workers and cold
shared-construction copies. Notice payload is included separately from the two
large ring kinds. The guard's potential outer Arc wrapper is budgeted too.
Allocator bookkeeping, OS/TLS/socket storage and future decoder scratch are
explicitly outside this application layout/stack budget. No universal RSS limit
or performance improvement is claimed.

Nine focused tests cover 41 actual source actions from the first four logs in
radio-audio-control.json, comparing both low-level media operations and collapsed
Open/Play/Close order, logical stream order, paused state, URLs and captured
listeners. Other cases cover byte/sample exactness, ring wrapping, full input
refusal, 200,000 exact concurrently transferred frames, global multiworker notice
order, delayed callback release, generation exhaustion, full-ring cancellation,
stale notices/reuse, mono/invalid profiles, every ICY split and truncated input.
A 1,024-cycle source-action/injected-worker/callback audit records zero heap
allocations/deallocations and unchanged ownership; data alone leaves loading
static active. No device, playback, GPU or station-network run occurs.

All 141 native CPU tests, strict all-target native Clippy and rustfmt pass with
locked offline dependencies. The existing local HTTP test ran with loopback
permission; it did not contact a station. No shared app, Sound/facade, native
main/settings, Cargo manifest/lockfile or source product TS file changed.

## Reviewed next dependency/decoder boundary

Current native reqwest already provides streaming/rustls support. Assets::read
is unsuitable: it buffers a complete body and sets a total 30-second timeout.
Real radio needs bounded streaming with separately qualified header/redirect/
connect/read-stall policy, no whole-body download and no total live-body timeout.
Browser origin/CORS restrictions remain a distinct gate; native HTTP success
alone cannot establish browser Web Audio availability.

Root separately landed the native-only manifest addition:

```toml
symphonia = { version = "=0.5.5", default-features = false, features = ["mp3"] }
```

The [pinned bundle manifest](https://raw.githubusercontent.com/pdeljanov/Symphonia/v0.5.5/symphonia-bundle-mp3/Cargo.toml)
adds symphonia-bundle-mp3 0.5.5 (MPL-2.0); its four dependencies are already
locked/cached. The root prerequisite fetched the one new bundle and generated
its real lock checksum/linkage without any existing version upgrade. Rodio's
iterator hides packet errors and skips decode errors without a retry bound, so
the planned worker uses direct Symphonia APIs. The
[pinned guide](https://github.com/pdeljanov/Symphonia/blob/v0.5.5/GETTING_STARTED.md)
supports an unseekable ReadOnlySource over a bounded worker-side byte adapter.

The [pinned demuxer](https://raw.githubusercontent.com/pdeljanov/Symphonia/v0.5.5/symphonia-bundle-mp3/src/demuxer.rs)
can scan junk and skip embedded tags; a worker must bound source reads/probing
and account for work inside each call. Persistent Layer III state is required;
independent frame decoders would lose its bit reservoir. The
[pinned decoder](https://raw.githubusercontent.com/pdeljanov/Symphonia/v0.5.5/symphonia-bundle-mp3/src/decoder.rs)
has 1,152-frame output and rejects signal-spec changes. First admission remains
44.1 kHz mono/stereo MP3 only, with explicit metadata/probe/packet/error limits,
cancellation wakeups, measured worker scratch and offline nonzero PCM fixtures.
The existing tram sinc profile cannot silently become a 48 kHz stereo streaming
resampler. Headers/decoded data/EOF/failure are not automatically source Playing
or error events. That policy needs separate media-lifecycle evidence; the
[HTML media algorithm](https://html.spec.whatwg.org/multipage/media.html) distinguishes
unpaused, buffered, playing, rejected play promises and errors. No such native
policy, real decoder readiness or station availability is claimed here.
