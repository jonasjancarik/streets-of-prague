# Private owned-loopback HTTP radio byte feed

This test-only `audio::radio::http` checkpoint uses existing reqwest0.12.24 and
Tokio1.48 dependencies. It feeds the [persistent MP3 worker](rust-radio-mp3.md)
through the existing split encoded producer. It has no Sound/main/default
attachment, station request, source media-event synthesis, DNS, TLS or native
playback readiness. Only caller-owned literal127.0.0.1 HTTP endpoints are admitted.

## API and ownership

`Pool::owned_loopback(&[SocketAddr])` accepts1..4 exact nonzero loopback ports.
`prepare(url, source_origin, EncodedProducer)` validates the request and reserves
one of four non-Clone Job lifetimes. The pool is fixed-size; a fifth returns an
explicit native resource refusal without a request. Source caller scheduling and
complete listener/backend reservation before source Open are still integration
gates. This adapter must not be called as a potentially failing late effect after
an external source write and then claim rollback.

`Job::run(self) -> Receipt` runs synchronously on its reserved dedicated HTTP
worker. It creates one current-thread Tokio runtime and one dedicated reqwest
client, and privately block_on's a future borrowing the encoded producer. On
completion it drops the response/client and the complete runtime before finishing
and retiring the producer. The source worker's three retirement bits, callback
acknowledgement and notice-drain requirements remain unchanged. The HTTP permit
is released after producer drop. No main/callback join is added.

Dropping only Response would signal an internally spawned Hyper task; that is
not a cleanup acknowledgement. Runtime Drop stops and drops its async tasks
before the producer can release its retirement bit. The producer is an older
outer owner, so the same order holds during unwind. Tests register a retained
pending-task destructor and assert its drop occurs while bit1 is still unset,
both after an actual response and during injected unwind. They then verify bit1
and the permit are released. The unwind case confirms no connection was made.
Tokio's shutdown_timeout/background APIs are deliberately unused: they may leak
unfinished tasks. Only literal loopback is admitted, so no blocking DNS resolver
job or TLS handshake is part of this proof. Runtime Drop can generally wait for
blocking jobs; promotion must preserve this restriction or qualify that lifetime
separately. The shutdown guarantee is from the pinned
[Tokio Runtime contract](https://docs.rs/tokio/1.48.0/tokio/runtime/struct.Runtime.html#shutdown).

## Requests, redirects and response profile

Raw/canonical URLs and source Origin are each <=2048 UTF8 bytes. Credentials,
fragments and invalid/opaque origins refuse. The initial same-origin case is
Unsupported(Credentials): actual anonymous HTML audio sends same-origin cookies,
which this native adapter cannot invent. Every target must match an exact owned
port before it is requested. No hostname, external redirect, proxy, TLS or
automatic station allowlist is created.

The dedicated client uses HTTP1 only, manual redirects, retries never, no proxy,
no referer, and zero idle pooled connections. There is no total-body timeout and
no reqwest read_timeout. Requests send GET, Range bytes=0-, Accept */*,
Accept-Encoding identity and the explicit serialized Origin. They send no
cookies, Authorization or icy-metadata request and do not impersonate a browser
User-Agent. Referer/browser fetch-metadata headers are not reproduced; localhost
success is not evidence of a station accepting native request headers.

Manual301/302/303/307/308 redirects preserve GET, validate each response CORS and
the next owned target before requesting, retain at most six bounded URLs, reject
loops and stop after five hops. Intermediate Hyper connection cleanup may
overlap, but there are at most six attempts/job (24 per four-job pool); every
such task belongs to that job's runtime and must retire before producer ack.
Different-origin redirects taint subsequent
Origin to null, matching the actual controlled Chrome trace. Relative URLs
resolve against the prior request; no body is drained to follow a redirect.

Post-parse admission is <=32 header fields, <=16 KiB summed header names/values,
and <=2048 bytes per value. ACAO must be one '*' or exactly the current request
Origin; duplicate/list values refuse. Status200 or consistent206 starting at
byte0, HTTP1.0/1.1, audio/mpeg MIME (bounded opaque parameters), no content coding
except identity and no transfer coding except ordinary chunked are admitted.
206 range length is checked against Content-Length and the received body even
when chunked. Other statuses are precise HttpStatus receipts. Unsupported MIME
is a native profile refusal: Chrome also played the controlled text/plain MP3.

icy-metaint must be absent in this first source-qualified raw HTTP profile.
Presence returns Unsupported(Icy); there is no guessing interval or silently
enabling a deframer. The existing standalone ICY utility remains separate pending
controlled source media qualification. Playlists/HLS, auth, cookies, browser
credentials/referrer policy, general redirects, range resume, caching, DNS/TLS
and actual external availability remain unavailable.

## Streaming, cancellation and outcomes

The adapter retains at most one reqwest Bytes body chunk. It checks length
<=1 MiB before publishing and slices it into <=16 KiB ring writes. Entire writes
are preflighted; Full retains the exact chunk/cursor and publishes no partial
slice. Another body chunk is never requested until that one is fully copied.
It yields after8 slices/128 KiB and after64 empty chunks. Total streamed bytes
use a checked u64 counter; there is no whole-body Vec or finite-body download
cap. The existing encoded/PCM rings and pending decoder packet are unchanged.

Connect timeout is3s, each pending header15s with a60s chain deadline, and each
actual pending network body read15s. Cancellation is checked every<=10ms while
waiting on a pinned send/chunk future; that future is preserved rather than
restarted at each cancellation tick. Timers do not run during an encoded Full
wait. The full-ring test waits beyond its shortened network deadline and proves
the job remains pending until explicit cancel. Source hold may legitimately keep
bounded rings full indefinitely; no invented overflow/drop/EOF is introduced.

Receipt distinguishes Eof, Cancelled, Network(Header/Body), HttpStatus,
Unsupported(reason), Limit(reason) and local Stall(Header/Body), plus bytes,
redirect count and observed max chunk. Actual drained HTTP body finishes the
port Eof; actual network/status failure finishes TransportFailure. Local
refusal/limit/stall finishes Cancelled with the separate precise receipt.
Captured-generation outcomes are diagnostic, not current-station readiness.
No outcome invokes source Playing/Error/Ended or stops loading static. Output
arrival and first decoded packet do not establish playback. The decoder still
reports EofBoundaryUnknown rather than qualified file-timeline/Ended semantics.

## Memory: explicit adapter limits versus upstream parsing

Four jobs per pool, six <=2048-byte URL records/job, bounded source Origin and
accepted <=16 KiB headers keep adapter metadata bounded (a conservative64 KiB
layout allowance). At most one accepted <=1 MiB Bytes chunk/job is retained,
with a <=16 KiB borrowed ring slice and fixed counters; no second application
body buffer is created. The slice shares Bytes storage until accepted. This
composes with the separately budgeted6 MiB media/decoder boundary; it does not
make that older subtotal an HTTP/TLS/OS cap.

Reqwest does not expose Hyper's HTTP1 parser max-buffer/max-header setters.
Pinned Hyper1.13 defaults to100 fields and a417,792-byte adaptive read strategy;
Bytes backing capacity and parser buffers can be larger than an admitted slice
and exist before post-parse rejection. Therefore the admission limits above are
not hard pre-parser or whole-network heap caps. This remains a promotion gate
if a hard application-selected parser bound is required. No global4 MiB/job
guarantee is inferred from observing a small fixture.

Actual requested allocations on the dedicated current-thread runtime, including
its connection tasks, were measured with the existing transparent test meter:

| Owned test | Peak live requested bytes | Cumulative requests | Largest body chunk |
| --- | ---: | ---: | ---: |
|80,666-byte real MP3 |284,951 |322,011 |32,768 |
|4 MiB streamed body, initially full ring |1,366,399 |5,450,707 |417,792 |
|256 KiB response header refused post-parse |880,944 |1,353,946 |0 |

Net retained delta after each complete run was -28 bytes because the validated
request URL was allocated before the metered scope and freed inside it. This is
an accounting delta, not negative heap or a leak/whole-process RSS measurement.
Server, decoder, OS socket/thread-stack storage and allocator bookkeeping are
outside these HTTP-thread figures. Four simultaneous jobs and adversarial TLS/
DNS/HTTP2/other profiles are not qualified by multiplying these measurements.

## Actual controlled Chrome reference and tests

`scripts/rust-reference-radio-http.mjs` serves only owned localhost endpoints,
uses the existing BSD-licensed WPT MP3 and pinned Chrome158.0.8127.89, disables
GPU and forces fake audio input/output plus mute. It routes no external request
and never uses a native game or real audio device. The compact committed fixture
is `rust/tests/fixtures/radio-http-chrome.json`; full request/event/time traces
are ignored local evidence under .codex-attachments/radio-http-reference.

Observed anonymous cross-origin requests omit cookies and send Origin, Range0,
Accept */* and identity encoding. Same-origin requests contain the test cookie.
A cross-origin redirect taints Origin to null. Missing ACAO and403 produce real
media error4; text/plain MP3 still plays.8,192 initial bytes plus2s starvation
do not produce Playing until more data arrives. Finite MP3 produces actual
Ended; holding AudioContext freezes media.currentTime and context.currentTime
with exact zero deltas. Noactivation also plays in this fresh headless fake/
muted-output configuration, even in a separate strict-policy diagnostic. This
is recorded honestly; production autoplay denial/policy remains unqualified.

Ten new CPU tests cover real fixed/chunked/206 bodies, premature EOF, header/
CORS/MIME/ICY/encoding refusals, redirect Origin taint, owned scope,4-job bound,
pending header/body cancellation, full-ring cancellation without false stall,
runtime cleanup/unwind, parser allocation windows and a complete HTTP→persistent
MP3→callback path. The latter returns all222,336 nonzero mono samples bit-exact
against the independently Chrome-qualified raw decoder, while source loading
static remains active. There is no implicit successful-media event.

All160 native CPU tests, the final11-test HTTP filter (including the existing
asset HTTP test), strict all-target native Clippy, rustfmt, Node syntax and diff
checks passed. The browser oracle ran only with the explicit fake-output and
GPU-disabled flags. Local logs are radio-http-{focused,all-tests,clippy}.log
under .codex-attachments; request/event traces remain local working evidence.

Primary API references are the cached pinned
[reqwest ClientBuilder](https://docs.rs/reqwest/0.12.24/reqwest/struct.ClientBuilder.html),
[streaming Response](https://docs.rs/reqwest/0.12.24/reqwest/struct.Response.html#method.chunk)
and [HTML media algorithm](https://html.spec.whatwg.org/multipage/media.html).
The Chromium fake-output switch is defined in
[media_switches.cc](https://chromium.googlesource.com/chromium/src/+/HEAD/media/base/media_switches.cc).
