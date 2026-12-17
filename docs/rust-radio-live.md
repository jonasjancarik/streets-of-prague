# Native live radio integration

This work connects the existing source Radio controller, retained speaker/static
DSP and shared Sound/Radio bus to real station bytes. The native application now
installs that owner on the actual Sound context, with R/Shift+R, F10 controls and
remembered car stations. It does not replace a station with noise, a test recording
or an always-unavailable reader.
The [private HTTP evidence](rust-radio-http.md), raw codec/file-timeline failure
records and controlled-endpoint tests remain unchanged. Exact PCM is diagnostic;
the live checkpoint is ordinary entry/tune/volume/pause/mute/save/reload.

## Cancellable Windows resolver

The first prerequisite uses `windows-sys = 0.61.2`, already in the pinned lockfile,
with Windows DNS/Foundation bindings. No dependency version changes. Reqwest's
default system resolver can retain a blocking lookup after its request future
times out; this radio resolver instead uses
[DnsQueryEx](https://learn.microsoft.com/en-us/windows/win32/api/windns/nf-windns-dnsqueryex)
and [DnsCancelQuery](https://learn.microsoft.com/en-us/windows/win32/api/windns/nf-windns-dnscancelquery).
Both request submission and cancellation preserve Windows' asynchronous completion
ownership. A timeout requests cancellation; it does not prove completion or free
the request/result/cancel/hostname storage. Actual completion frees returned DNS
records and releases the OS-owned reference. Synchronous returns consume that
reference without expecting a callback.

One process-wide retained resolver pool admits at most four outstanding queries, reserved as two A/AAAA
pairs before either submission. ASCII names are capped at 253 bytes. Each result
walk visits at most 256 records and retains at most 16 addresses; the combined
request returns at most 32. Query structures and hostname allocations have stable
Arc-owned addresses. Cancellation and callbacks are serialized; an operation's
same-thread inline callback is explicitly distinguished to avoid recursive lock
deadlock. No Tokio blocking DNS job, detached resolver worker or Sound/PCM owner
is retained by a late Windows callback.

Pending cancellation continues to occupy the pool until actual completion. A
full pool refuses new work explicitly. If Windows delays its callback, those
bounded records remain owned; no hard OS-completion deadline or early-free claim
is made. OS DNS allocation, returned record-list allocation and scheduler latency
are separate from the application input/walk limits. Other platforms remain an
explicit live transport gate until they have a cancellable resolver.

Every new radio context shares this host-wide budget, including reloads while
old cancelled queries still await OS completion. Retiring a Sound never resets
that counter. Capacity refusal survives the real reqwest error chain as a native
resource outcome, rather than a source network Error. The repeated-context test
checks production pool sharing and cancelled-ticket retention/refusal/release
without an external DNS or station request.

Four focused mock-Windows CPU tests cover pin/hostname/result retention after
cancellation, full-pool refusal, actual late capacity release, synchronous and
inline query/cancel completion, asymmetric IPv4/IPv6 byte order, record freeing
and dropping a request/runtime before its OS callback. They make no external DNS
or station request. Actual station playback is a later connected receipt.

## Linux and macOS resolver

Live radio and weather share two simultaneous system lookups. Each uses a
short-lived copy of the running executable in resolver mode before host setup.
Only the ASCII hostname crosses stdin. The bounded binary reply retains system
address order and IPv6 scope for up to 16 addresses per family. Dropping the
request or reaching the ten-second lookup limit kills and reaps the helper
before releasing its slot. A failed reap keeps the slot reserved. Real-host
cancellation, resolver behavior and playback still need verification.

## Promoted feed and callback handoff

The live HTTP pool now accepts only exact source station URLs at initial entry.
Redirects stay anonymous HTTPS on port 443, with the existing five-hop/URL/header/
chunk caps and CORS checks. It uses the host resolver described above. Existing owned-loopback behavior
is retained. Source-observed MP3 `text/plain`, `audio/mp3` and octet-stream bodies
are additionally admitted by the live body profile, with actual MPEG decoding
still required. An explicit valid ICY interval uses the existing bounded deframer;
metadata is skipped, never presented as station PCM or interpreted as source UI.
HTTP byte counts include metadata while ring bytes contain audio only.

`DecodedMedia::poll` is a default no-op for existing controlled endpoints. Actual
Voice polls retained connection metadata every 128 requested stereo output frames,
including while its context clock is held. This acknowledges disconnections and
publishes actual PCM-consumed frame counts without advancing PCM or DSP time.
The callback uses local counters and bounded stores at polling boundaries, not a
new atomic increment for every sample. Native Playing can therefore follow real
callback consumption, rather than queued encoded bytes or a first decoded packet.

No arbitrary prebuffer delay is introduced: the persistent MP3 reader's actual
header/frame synchronization and first decoded packet are the minimum input
requirements. Output availability begins with that packet. Network/startup latency
and differences from browser buffering must be measured on the connected build.
The feed preserves progress deadlines and bounded backpressure, without retrying
failed requests or buffering a whole body. Per-network parsing/TLS/OS allocations
remain separate from ring/decoder budgets as in the original HTTP notes.

All 55 focused native radio CPU tests pass with owned-loopback permission,
including the genuine MP3 feed, source/controlled graphs, no-heap callback and
late cancellation tests. New checks cover text/ICY body admission and actual
consumed-frame observation plus held connection retirement. Strict all-target
native Clippy passes. No external station request or device/GPU run was made for
this prerequisite; host policy, workers and user controls still need installation.

## Live owner API

`audio::PreparedLiveRadio::new(&store)` loads the existing source policy and
prepares real bounded rings and four persistent workers. It draws no source RNG
and opens no URL. During the existing App-thread `Sound::open_with_radio` factory,
call `prepared.attach(construction, &store, hidden)`, then bind the returned actual
RadioOwner with `prepared.finish(owner)`. The real reader/DSP enters Voice before
sink publication. Default Sound construction and controlled-endpoint tests remain
available; live readiness is a separate typed attachment.

`LiveRadio::apply(command, &mut sound, &mut store)` uses the qualified source
controller. `SetStreaming` belongs before foreground update and `Update` after it,
as in source Sound.update. Supply actual context running/on/visibility/quiet/volume
facts and the actual occupied car lifetime/remembered station; do not infer them
from gameplay pause. Warm is a later call with actual near-car/near-linger queries;
missing queries mean no Warm call. Next/Prev/Pick/Set are the real user controls.
`remembered(key)` exposes actual source OwnerStation writes for save capture.

`poll` delivers generation-bound actual-consumption Playing observations and real
media failures, retaining undelivered observations on queue Full. Source controls,
worker slots, rings and car-field capacity are reserved before RNG/store/car writes.
There are four generations, two HTTP workers and two decoder workers, with bounded
four-item job queues and retained terminal receipts. No threads are spawned per
station or frame. Current owner lookup is constant-time; bounded older-car lookup
runs on transitions. A failed media generation stays failed; source play requests
cannot revive its old buffered PCM or silently start another GET.

Actual HTTP status/network or admitted-codec decode failure uses the source Error
listener. Native unsupported format, resource refusal and the 15-second progress
deadline are distinct visible native gates: source SetStreaming(false) closes
downloads and ends loading static while preserving on/volume/station intent.
Only an admitted user tune/off/on or policy action clears that gate; no automatic
station substitution/retry is added. Cancellation and underrun are not source
Error. The deadline is native transport policy, not browser timing identity.
Finite raw EOF remains separately unqualified and emits no invented Ended event.

The original 6 MiB application allowance checks ring ownership, two 256 KiB decoder
reserves, the 512 KiB cold global reserve, 128 KiB worker/queue/car metadata allowance
and a separate 512 KiB source-preference reserve. Retained preference payload is
checked from actual vector capacities/raw strings before construction, with room
for all eight listeners. Allocator bookkeeping, cold parse scratch, existing shared
noise/DSP, network parser/TLS/OS allocations and four 1 MiB worker-stack reservations
are separate. The claim is bounded logical payload, not process RSS or a hard bound
on upstream network allocators.

`LiveRadio::retire(self, matching_sound)` drops the actual sink/Voice while its
single-threaded source/media owners remain alive, cancels remaining jobs and returns
sendable `RadioShutdown`. Run its joins on the host worker. It never detaches endless
threads. Ordinary epochs retain source radio context/streams; a source-page-equivalent
load retires/recreates the Sound/radio context while reusing immutable decoded assets.

All 58 focused radio tests pass. The three live-owner tests use only an owned local
MP3 endpoint and the actual Sound/Voice callback: real decoded PCM passes the source
speaker/Radio bus after the loading-static tail, hold freezes clock/output while
retirement still completes, mute advances the context, epoch preserves owner state,
Full precedes RNG/storage/car writes, and failed storage keeps live intent. Strict
all-target app/native Clippy passes. These are CPU/ownership/route checks; actual
station, native device, user controls and save/reload acceptance remain integration work.

The remembered-station worker adapter is documented in
[native saves](rust-native-saves.md#remembered-car-radio-station). Bootstrap an
occupied actor with `resume.remembered_station.source_value()`; use the live
owner's actual `remembered(key)` for subsequent captures. Do not copy the bootstrap
rejected marker into a snapshot or replace an unimplemented backend's raw field.
The global saved intent and the car's remembered station are separate: source
entry can restore a car's station even when the constructor read global radio off.

## Connected native receipt, 30 November

Run `node scripts/rust-route-smoke.mjs --radio-check
--facade-cache=.codex-attachments/cache/facade-directed-route` after building the
release binary. This check uses ordinary walking/timed car entry, the installed
R/Shift+R and F10 handlers, real source station URLs, an isolated profile and the
exclusive game lock. Audio phases advance one fixed step per approximately16ms
of wall time; the silent accelerated correctness mode is deliberately excluded.

The final receipt is local at
`docs/evidence/rust-playable-route/1796069041802-23180`, binary SHA-256
`3561ac00db88406e43225eaebd35e34c42d45ae08e8bdaebcdc73fcdef5c4265`.
Real Vltava PCM reached the actual device callback, produced source Playing and
ended loading static. Next/previous tuning, F10 radio off/on and zero/restored
Radio volume passed. Zero volume closed streaming while the shared context kept
running. Pause froze actual clock/gameplay; master mute advanced the context and
closed streaming. Ordinary exit/reentry preserved the same car station/context.

The occupied save contained the actual source station8. Menu load first wrote
the exact selected source document to auto, retained the GPU and immutable
ambience, recreated Sound/radio context1→2, and restored actual Vltava playback
(32,153 consumed frames, static off). A fresh process resumed the same station
and real playback (15,867 frames, static off). Street/eye captures show readable
station and scrolled F10 Radio controls. An earlier passing Oldies run remains at
`1796068853740-47892`; its menu check established station/context restoration,
while the final run additionally waits for decoded playback after that menu load.

The failed receipt `1796068526920-15584` is preserved. Its real Evropa2 playback,
tuning and F10 off passed, but F10 on was undone on resume: the host had held the
context before applying source Radio.update(false), so an immediate settings
action could write a stale occupied owner. The host now applies that source early
inactive transition with the actual context/on observation, before another action.
The controller and test expectations were not changed to conceal the failure.

The single-car MVP supplies actual source near/linger gap queries. The full
traffic host now uses the existing Source moving/resting queries at 25m and 30m,
resolving current player, loose, Traffic and responder cars by their full IDs.
The unchanged controller applies the 20s warm and 60s lingering-stream lifetimes;
paused observations supply zero elapsed time. No car/lease or spatial snapshot
is copied or retained by this adapter. Full-product warm/retirement playback
remains a device gate; the connected receipt above qualifies the earlier MVP.
The focused full-traffic adapter check is
`node scripts/rust-route-smoke.mjs --radio-traffic-check --binary=PATH
--near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin
--facade-cache=.codex-attachments/cache/facade-directed-route`.
Do not pass `--test-step-budget-ms`: Native requires `--mute` for that option,
which conflicts with this live constructor check. The observer rejects it
before binary IO or acquiring the game lock. Its non-fast fixed stepper issues
one native step per request. The traffic check sends explicit `count:1` to
select the existing structured single-step receipts, including zero-completion
ground and Source-continuation holds. It uses no `--test-render-hz` flag;
that mode also requires `--mute` in the Native runtime validation. Omitted
counts retain the legacy dispatch, and multi-step requests still require mute.
The observer refuses an old binary's uncounted reply. The existing
15s no-completion bound applies; partial Source heads do not count as finished
steps. This scripted correctness path makes no frame-rate claim.
It retains the ordinary audio-enabled constructor
and real output device, sets Radio gain to zero through F10 immediately after
construction and before the first scripted frame,
and checks actual controller Warm/away/owner/linger status. Its default focused
path uses ordinary entry/exit, nearby Warm/linger and pause with the same fullID
and remembered station. It stops on foot without another drive or reload.
Its Újezd constructor is authenticated with the existing actual Source
`streetNear`/`standAtStart` helper, including the selected Original and Foot;
the link target is not treated as the resulting Walker pose. Entry uses the
current real front door and Source capsule/E reach, without a minimum walking
distance or the old MVP spawn literals.
Unchanged 20s/60s controller timing reuses the existing CPU evidence. The explicit
`--radio-retirement-tail` additionally walks on the existing Zborovská/Petřínská
route and checks both completed-time retirements before returning to the car.
No drive or stream/DSP/save replay is appended. Real nearby cars that prevent
the required away interval cause an explicit setup failure; none are removed.
`--self-test-radio-traffic` checks the bounded status/owner/fault observer without
opening a device. Full-traffic device acceptance is still pending.
This is a Windows live integration receipt, not qualification of every station,
all networks, formats, long sessions, other platforms or a performance gain.
Native transport gates and historical finite-file/PCM failures remain separate.

Native policy construction reads `radio-preferences` once before creating the
transport pool or workers. A typed `std::io::ErrorKind::FileTooLarge` from the
64 KiB FileStorage boundary refuses construction visibly; it never becomes a
default policy that widens exclusions. Other caught storage failures and malformed
JSON retain the source default behavior. The shared storage limit and portable
preference loader are unchanged. A real FileStorage test covers exactly 64 KiB,
one byte over, unchanged refused bytes, and an ordinary invalid-UTF8 read failure.
