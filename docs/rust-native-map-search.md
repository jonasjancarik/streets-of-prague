# Native place search

In the running Native game, N opens the existing map and F opens Find a place.
Type a shipped street/place name; accent-insensitive matching is offline. Arrow
keys or a real result-row click select a result; Enter chooses it. An explicit
Enter with no selected result requests an address lookup. Coordinates and the
existing Google/Mapy coordinate-link forms are parsed locally. On Windows,
explicit Ctrl+V reads Unicode clipboard text only while this panel is focused.
UTF8 typing and IME commits remain cross-platform; other-platform clipboard paste
is explicitly unavailable. Escape returns to the map. Only its existing final
Confirm starts Satnav. There is no teleport, actor assignment or new movement.

This adapts the lookup in Source src/dev.ts to the ordinary Native N map. The
browser's ordinary start/poster-map UI is a different consumer and is not claimed
implemented here. The browser N map's Find a place (F) reuses
`native_map_search/data.rs` unchanged in behaviour (docs/rust-browser-navigation-indicators.md);
its link reader is the one target split: Native keeps `reqwest::Url`, wasm32
reads the page's own `URL`, exactly as Source parseSpot does. Local results retain Source prefix/UTF16-length/original-order
ranking and eight hits. The actual Praha names.json has 9,539 entries/302,724 encoded
bytes and 666,925 retained typed bytes. The Czech/Latin accent mappings cover this
actual catalogue, with Unicode lowercase/combining-mark input handling; this is
not a new locale/collation framework. Names and map projections use the same live
map owner. Result selection must also pass existing Prague outline, indexed
coverage and actual metadata readiness. A named result waiting for real street
metadata retains its actual label; unavailable terrain is never fabricated.

## Explicit online service

The default is Source's existing HTTPS Nominatim search endpoint, fixed six-result
jsonv2/bounded/map-viewbox parameters and Accept-Language: cs. Typing never makes
an online autocomplete request. There is one application-owned pending request,
held through actual completion publication/drop, and at least one second between
starts even across map/Scene resets. Eight bounded session queries are cached.
The reply is limited to 64 KiB, HTTP/1 only, no redirects and a 20-second timeout;
errors leave offline names, coordinates and map controls usable. The visible
search header credits OpenStreetMap contributors/Nominatim.

The request URL and the answer rules are shared with the browser's Find a
place: `native_map_search/data.rs` `address_url(endpoint, bbox, query, Reach)`
and `decode_addresses(raw)`, with the `ADDRESS_*` endpoint, attribution,
language, six-row, 64 KiB, 1 MiB-stage and 1000 ms constants. Native's
`request_url` validates its endpoint as before and passes `Reach::Map`
(`bounded=1` over the actual map bbox) explicitly; `Reach::Anywhere`
(`bounded=0`, Source's dev-server mode) exists only as a caller's explicit
choice and is used by no host yet. The builder writes the same keys, order and
form encoding the former `query_pairs_mut` did, appended to a configured
endpoint's own query; the decoder is the former Native one moved unchanged.
Only transport stays per target: reqwest here, the page's CORS `fetch` in the
browser (docs/rust-browser-navigation-indicators.md).

The primary [Nominatim usage policy](https://operations.osmfoundation.org/policies/nominatim/)
requires explicit end-user requests, identifying client/attribution, caching,
provider switching and an aggregate application-wide ceiling of one request per
second. The native process limiter is not proof of that aggregate across all
users. The application developer deliberately retained Source's existing provider;
public deployment capacity/provider compliance remains their responsibility.
No automated live geocoding query is part of qualification.

--geocoding-endpoint=URL switches a compatible provider without rebuilding or
changing a save. Only bounded HTTP(S) URLs without embedded username/password or
fragments are accepted. The client identifies the actual Native Cargo version
as StreetsOfPrague-Native/0.1.0 and the real project contact URL
https://github.com/jonasjancarik/streets-of-prague. It does not substitute that
workspace version for the browser's distinct packaged Git/build version.

## Resource and lifetime contract

All new allocations borrow Navigation's existing GraphBudget; its limit is not
changed. The 32 KiB UI reservation precedes query/preedit, twelve 256-byte display
rows, eight query caches and bounded hit strings. UI_REQUIRED derives the typed
maximum plus the explicit clipboard/coordinate-input transient and asserts it
fits that reservation. The existing 4 MiB prepared-map owner continues to fund its
inline header; this is not a second map or GPU owner.

Names IO holds 2 MiB before its 512 KiB-bounded raw read/scan; the exact typed catalogue
invoice is reserved separately before the second decode. The raw/parse stage
survives in its completion until publication or discard. HTTP holds 1 MiB before
client/raw/decoded work and through its completion. This includes the 64 KiB body
and HTTP/1 transport/transient allowance; HTTP/2 is not enabled. The one-request
Rate owner reserves sizeof(Rate)+the Arc header before allocation. The fixed UI,
actual catalogue and active IO stages are separate real retained GraphMemory
loans. Old/cancelled/new scope overlap remains charged until each actual owner
drops. A resource refusal leaves the prior query/map and Source gameplay intact.

Every issued job carries an opaque scope/map identity, scene epoch and serial.
Editing, closing, resetting or reloading cancels its actual task; stale completion
cannot publish. Device recovery does not advance search or gameplay clocks.
The request permit remains owned through the completion event, so reopening a
map cannot overlap a previous cancelled-but-not-yet-dropped HTTP task. Clipboard
reads use Win32 close/unlock guards, bound GlobalSize/UTF16 before a slice/copy,
and reject oversized/invalid text before mutating the prior query. No background
clipboard monitoring or lane clipboard read is used.

## Focused qualification and ordinary hook

Pure production controller/unit declarations and strict Clippy pass against the
already-owned unchanged Core/World/App API metadata graph; no dependency graph was
copied or rebuilt. This is not a Main/external-target/runtime qualification.
The actual existing Satnav data self-test and JS parsers pass without a device or
network. The combined Root batch must check Main, the new windows-sys features,
all external declarations and execute these exact filters:

- native_map_search::tests::actual_source_names_rank_and_paid_work_cancel_without_publishing_a_stale_epoch
- native_map_search::tests::cached_results_and_request_credit_survive_until_actual_publication
- native_map_search::tests::explicit_provider_and_source_coordinate_links_are_bounded_and_do_not_need_network
  (now also pins the exact shared URL bytes, including the browser observer's
  Újezd request, a configured endpoint's own query, `Reach::Anywhere`, and the
  shared decoder's label/order/whole-answer refusals; not yet executed)
- native_map_search_clipboard::tests::clipboard_decoder_preserves_unicode_and_refuses_invalid_or_oversize
- Existing native_satnav target: actual_praha_map_pending_then_named_pick_and_same_domain_load

The existing scripts/rust-satnav-smoke.mjs gains --map-search, preserving its
ordinary foot seed/save/menu/fresh ownership and original default Satnav route.
It checks actual Narodni→Národní and Karlův most catalogue rows, paused body/clock/
wallet, map recenter/readiness and confirmation-only Satnav publication, then
Source foot save/menu/fresh. It makes no HTTP request. Root runs it with the same
existing --binary, --data, --near-traffic-cache and genuine seed arguments. Search
and map captures use the actual modal view; ordinary Eye/overhead views remain
part of the existing runner. Native device/IME/paste acceptance is still pending;
no form, API message, real clipboard, online lookup or GPU was exercised here.

Remaining Stage 9 work includes actual Native-scene feedback/screenshot attachment,
genuine packaged update notices and the full Source poster-map renderer. Existing
newsletter, credits/source, weather/radio, saves and all gameplay scopes remain.
