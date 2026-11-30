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
