# Native weather controls

## Live service adapter, 4 December

The Live row follows real Prague reports without blocking the game thread. Native asks the optional HTTPS SOP_WEATHER_API first (the existing ČHMÚ worker can be used), then the same public Open-Meteo URL as Source; each attempt has the existing four-second timeout. Reports are capped at4096 encoded bytes, parsed by shared sop-app rules, and unknown/invalid replies leave the game forecast active until a genuine report arrives. Asking to follow never fabricates a fresh report or suppresses the forecast while the first request is pending. The selected weather does not consume gameplay RNG. The adapter keeps Source’s ten-minute polling and Core’s45-minute wall-clock freshness policy, gradual change and Mist-to-Cloudy automatic rule. Source saves still contain only kind/fixed; live following ends on restore as before.

One cancellable asynchronous request is keyed by scene epoch and serial. Manual/Changing choices, scene changes and shutdown reject old completions; a replacement cannot accumulate detached transports. Windows reuses the established bounded asynchronous radio DNS pool. The request reserves64KiB from the existing graph budget while running; retained report bytes are bounded, but reqwest/TLS transport internals are not claimed to have a universal hard allocation cap. GPU recovery keeps the same CPU weather state. HTTP completion can select the next kind while paused, but cannot move actors, advance the clock or change the paused picture. Open-Meteo attribution is visible in the Live menu; existing web-service licences and production endpoint availability still need release validation.

R42 all-target feature/default strict checks, native release, shared Wasm and the new freshness case pass. Six focused actual-source/host/loopback HTTP checks pass, including oversize/redirect refusal and cancelled/retired report rejection. The existing ordinary route adds --weather-live alongside --weather-more; it records whether an actual service reply arrived or forecast fallback was used, then switches to fixed Mist and continues the normal weather/save lifecycle. The complete native route1796373291783-28976 now passes with a real Open-Meteo response, selector/manual cancellation, all three views, paused recovery and Source/menu/fresh restore. Appearance review, lightning pictures, audible output, performance and other platforms remain qualified separately. No new standalone gameplay scenario or reference corpus was added.

## Six choices and automatic mode, 4 December

The next integrated candidate connects Storm, Mist and Changing alongside the accepted fixed choices. All use the existing shared Core weather state, lighting/fog/flash, precipitation and audio consumers; no new shader bank or gameplay RNG is introduced. Lightning has a separate host ambient stream, seeded at session creation. Shared tram/bus/funicular/ferry frames preserve their aggregate simulation delta separately from real lightning time. Metro now uses one weather tail after its clock update. Stable paused pictures retain weather and ambient state; an explicit Photo clock change still reaches the shared weekly-clock rules. Source restore preserves kind/fixed and opaque siblings, and resumes automatic Mist as Cloudy as Source does. Dynamic Clear also requires the actual atmosphere/precipitation kit, since its next forecast may rain or snow.

Three focused selector/roof/pause checks and Native all-target feature strict checking pass. Existing route observer --weather-more adds only Storm/Mist/Changing, then uses its normal Source/menu/fresh lifecycle. Actual Source twelve-mode execution and the expanded moving/capture/menu/fresh native route now pass; live service behavior is recorded above. Mist volumes, umbrellas, wipers, spray, local particle lights, all tiers and device/audio/performance remain open. The receipts below describe the earlier accepted baseline and are not relabelled.

## Accepted fixed rain and snow baseline

This slice connects actual Source fixed Clear, Cloudy, Rain and Snow through the
ordinary pause menu. It does not admit Changing, Storm or Mist, live-weather
HTTP, lightning, mist volumes, umbrellas, wipers or spray. Local lamp-map
illumination of particles remains open; particles use the actual Source sky
tint and current HDR grade. No full-weather, full-visual or performance claim is
made. Device/picture qualification is Root-owned.

## Controls and owned state

Pause → Weather uses the existing arrow/Enter controls; Escape returns to the
paused parent menu. Native P keeps its existing pause role. The browser's P
weather-cycle shortcut is not repurposed here. Source English/Czech names come
from weather.ts/settings.ts/cs.ts; unavailable choices are explicitly marked.
The first four pause indices stay unchanged; Weather is4, Quit is5.

The diagnostic adapter calls this SAME selector: `pause_menu` toggle/down/
activate, then `weather_settings` up/down/activate/close. There is no direct
kind, condition, particle, clock or seed injection command. A selection calls
actual Core `Weather.set(kind,false)`, with Source cloud-first/25-second change,
wetting/drying, settling/melting and clearing rules. It does not tick the game.
Clear does not instantly dry roads or remove settled snow.

`Progress.weather` remains the only conditions owner. Existing actual
`play_options` supplies wet/cover/1-cleared/driven to the Source Physical and
TwoWheel multiplier. R2's separate checked tire consumer must be integrated
before claiming R2 weather; its earlier dry-only version explicitly refuses wet
or settled-snow inputs. No solver or vehicle spec changes occur in this slice.

Source saves store only `weather.kind` and `weather.fixed`. Worker preparation
caches those validated values and rejects unsupported modes without rewriting
raw data. Common Foot/Hatch/cycle/owned-four-wheel application begins/settles
the actual saved kind at the loaded weekly clock, then restores fixed mode.
Exact selected-load auto writes remain unchanged. A subsequent actual capture
patches only the two owned paths, preserving opaque weather siblings and UTF16.
Transient wetness, cover and particle phase are not a new save schema.

## Picture, exposure and lifetimes

Source weather.ts and webgpu/weather.ts provide world-stable wrapped seeds,
1.5 spread, wind, 9m/s rain and 1.1m/s swaying snow, streak lengths, near-eye fade,
flake size and soft alpha. Native uses a separate cold deterministic cosmetic
distribution in the same seed ranges; it never consumes gameplay RNG or claims
identity with a browser Math.random stream. GPU recreation retains visual phase
and recreates the same distribution. There are13000 rain seeds and10000 snow
seeds; actual street pictures use3500/2500. At most two alpha-blended,
depth-tested/no-depth-write draws follow opaque actors/Metro and precede the
existing grade/HUD. No render geometry, support, colliders or IR is modified.

The SAME accepted unscaled host dt drives the cosmetic phase and existing sky/
ground-ripple animation. Settings/map/ordinary pause freeze it; Source Photo
continues it while kit gameplay is paused. Metro uses its accepted unscaled dt
and actual shared clock/ground receipt. There is no new scheduled clock, Date
read, gameplay RNG or asynchronous producer. Weekly Clock.t is not substituted
for ripple/particle phase; renderer's old explicit asphalt constructor remains
compatible through an additive checked visual-time override.

Street exposure preserves Source36×36 cells,2m steps,72m span,8m snap and four
rows per picture preparation. It samples actual terrain plus every applicable
positive deck and the complete Source3×3 roof-owner cohort. Missing required
owners/nonfinite support leaves precipitation visually pending rather than
inventing an open roof/zero floor or holding gameplay. Actual cached passage
audio and snow footsteps use that same qualified roof/top provider. The old
permanently-unavailable roof/exposure closures are removed.

Only a fully sampled square publishes. A teleport invalidates the old square;
ordinary movement may retain the valid old square while the next completes,
as Source does. Exact Weak World identities invalidate on retirement or
same-ticket replacement; no hidden strong World/MapIndex pin or owner cycle is
introduced. The existing49-resident window bounds retained Weak allocation
headers, conservatively included in the reported CPU bound. Source Ground is
still unavailable outside the native known-map coverage.

The bank owns368192B GPU buffers and one5184B Rgba8Unorm exposure texture.
Both enter existing Renderer aggregate buffer/texture diagnostics and share its
actual device/sample owner. CPU owns paired5184B exposure arrays, bounded
cached rows and Weak headers; actual capacities are reported. Source pipelines
are cold; frames perform no I/O, allocation, seed generation or GPU resource
rebuild. Exposure publishes at most5184B per complete changed square; coherent
frame input is192B. There are no new external assets or packaging flags.

## Qualification command and remaining limits

```powershell
node scripts/rust-route-smoke.mjs --fast --fast-control-batch=6 --weather-check --device-loss --menu-lang=cs --seed-profile=<genuine-noon-profile> --facade-cache=<directed-cache> --binary=<candidate>
```

The opt-in observer reuses the ordinary dry streamed route, then real pause
selection, gradual rain/snow, TPV/pedestrian Eye/normal top pictures, mute and
Weather bus controls, GPU recovery, manual save, in-session load and fresh
resume. Frozen conditions are expected across GPU recreation; a Source load
settles conditions from its saved kind. It records source-clock immutability
while paused, actual finite exposure, submitted source counts and explicit
visual review. The fast muted run does not qualify audible output or FPS.
`selectWeather({call,step,shot},kind)` is exported for the same R2 route observer.

Focused CPU checks cover complete-vs-missing exposure publication, pending
choices/Czech row bounds, source weather input/counts, Naga, lossless fixed4
restore/new capture and existing affected save checks. Initial sandbox-only
hard-link refusals in two unchanged transfer tests are retained in the log;
the actual filesystem rerun passes. No new PCM/render precision corpus is used.

The feature includes the concrete Main wiring. `scripts/patches/rust-weather-main.patch`
is a review-only copy of that hunk, not an additional patch to apply after the commit.
Focused results:46 save tests,2 exposure/UI tests,2 precipitation/Naga tests,
1 direct unsupported-apply atomic-refusal test and1 localized pause test pass.
Earlier affected Native/Render all-target strict and shared Wasm checks pass;
the final merged weather/tire build and actual pictures were Root integration gates.

## Combined native acceptance, 2 December

Frozen `eccde8a5` / Rust source `c92472d5` passes the combined R2 weather and
mapped-bin scenario `docs/evidence/rust-rapier-r2-smoke/1796181458359-35104`
(observer `c6419765`). Actual pause-menu Rain accumulates3,000 fixed steps;
its driven grip multiplier changes0.89748→0.85905 along the real street.
Snow accumulates4,080 steps and changes0.72944→0.69751. The exact pre-weather
Source Conditions feed the same four retained wheels; lateral stiffness stays1.
After ordinary exit, the parked Source multiplier remains1. There is no
handling-parity or automatic performance-gain claim.

The same candidate completes a real bin hit, ordinary clearance/sleep, exit and
remount, paused genuine Destroyed callback with CPU Scene/body/wheels retained,
Source F5/menu reconstruction and a fresh process. Both processes exit zero.
Native/Render all-target strict Clippy, release and shared Wasm checks pass as
one build batch. The correctness commands cover340.5 simulated seconds in47.09
command seconds (about7.2×), with fixed1/60s. This is not a frame-time benchmark.

Root reviewed seven current selected menu/rain-top/snow-top/Eye/bin/recovery/
fresh views and three unchanged same-binary rain/snow/contact TPV views from
the preceding run. Street Eye shows ready flakes; recovery/fresh images show
`EXPOSURE PREPARING`, so ready precipitation after those transitions is still
an explicit visual check. The next combined candidate waits for actual exposure
before street capture and checks that paused GPU recovery retains cosmetic
phase. Kind-only Source loads intentionally re-settle wetness/cover/clearing;
those transient fields are not added to saves.

Earlier `1796180980363-34924` remains failed at the final observer turn: overhead
orbit does not rotate a walker. The observer now selects Eye before ordinary
body turning; no Rust rebuild or pose change was needed. No audible output,
hardware input, broad scene appearance, Changing/Storm/Mist or full Stage8
acceptance is claimed by this bounded pass.

The newer combined `8bff9076` run `1796191678905-39476` passes actual bin
detachment and admits both real mature stems, then fails a preparing-exposure
capture; it remains failed. Status can still describe the previous camera's
complete mask until capture resolves the new camera. The observer now pauses
that street picture, retains any explicitly preparing frame under a distinct
name and waits for its actual mask, with four bounded attempts and prior-pause
restoration. It never accepts a pending mask or overwrites the failed receipt.
This is an observer-only correction on the same frozen binary, awaiting replay.

## Default Source mist banks

The Source WeatherFx sheets are now connected to the existing native precipitation packet, camera, accepted visual time, current sky haze and retained noise/lamp maps. One alpha draw places the seven world-anchored layers from0.2 to7.5m above the current view ground. Thin rain/snow/storm haze uses the Source3–7-sheet policy with preserved optical weight. Mist draws before rain/snow, tests the actual opaque depth and leaves it unchanged; pause and renderer recreation reuse existing weather ownership.

The fixed retained addition is48 uniform bytes, with48 queue-upload bytes per prepared frame. No texture, actor, terrain approximation, random stream or clock is added. Existing diagnostics expose actual mist draws/sheets, and upload forecasts include both weather writes. Local ray-marched mist volumes, higher lamp-light/shadow tiers, quality-tier selection, complete appearance and performance qualification remain required. Native device views are pending the combined candidate; the historical Pixel5 sheet cost is not a native performance result.

Focused development checks: actual mist WGSL passes the existing Naga carrier; connected App, Render and Native strict metadata pass while reusing unchanged Core/World metadata. The first Native check missed the reused transitive search directory; that failed log is preserved beside the repaired result. The existing precipitation test now covers the Source clear/rain/snow/storm/mist sheet counts and missing-origin refusal; execution and final all-target/release/device checks belong to the combined candidate.
