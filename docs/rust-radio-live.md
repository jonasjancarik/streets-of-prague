# Native live radio integration

This work connects the existing source Radio controller, retained speaker/static
DSP and shared Sound/Radio bus to real station bytes. It does not replace a station
with noise, a test recording or an always-unavailable reader. Native main/device
activation remains integration-owned until the worker/coordinator is installed.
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

One resolver admits at most four outstanding queries, reserved as two A/AAAA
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

Four focused mock-Windows CPU tests cover pin/hostname/result retention after
cancellation, full-pool refusal, actual late capacity release, synchronous and
inline query/cancel completion, asymmetric IPv4/IPv6 byte order, record freeing
and dropping a request/runtime before its OS callback. They make no external DNS
or station request. Actual station playback is a later connected receipt.

## Promoted feed and callback handoff

The live HTTP pool now accepts only exact source station URLs at initial entry.
Redirects stay anonymous HTTPS on port 443, with the existing five-hop/URL/header/
chunk caps and CORS checks. It uses the cancellable Windows resolver; other
platforms explicitly refuse live construction. Existing owned-loopback behavior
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
