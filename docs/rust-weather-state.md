# Source season and weather state

`sop_core::season` samples the actual source leaf, turn, blossom, festive, fresh,
dry, cold and four-season share rules. Day input is checked, with civil Prague
date initialization still supplied by the existing host provider. Date/season
text parsing and localized labels remain UI work.

`sop_core::weather` owns actual source kind/fixed/live state, conditions, scheduled
changes, the separate seeded weather stream, cloud-before-rain/storm/snow,
wetting/drying, settling/melting, traffic clearing, clock-jump detection,
live-follow expiry, cycling and real-time lightning/flicker. Shader globals and
network reports are external consumers/producers. Lightning ambient randomness
is an explicit callback, distinct from the weather and session seeded streams.
Preview deliberately consumes the weather stream, as the source does.

Input admission bounds clock to its actual week and individual game/real deltas
to 3,600 seconds. Invalid inputs and failed ambient draws preserve state. Daily
clearing performs at most 1,440 source minute steps; ordinary updates allocate
no payloads. Native time-scale/renderer/device qualification is separate.

The current native profile now constructs and updates a real source fixed-clear
owner, matching the existing supported presentation/save profile. Its wetness,
snow cover and clearing values feed audio readiness. Native guards automatic,
live and other-weather admission until their ambient randomness, services and
visual effects are wired. The fixed-clear profile never requests a lightning
draw or live wall-clock value. Its private seed 11 is a reproducible preparation
input, not a claim about source random startup weather. Fresh saves capture the
actual owner's kind/fixed fields; supported resumes call source instant set.

`scripts/rust-reference-weather.mjs` executes actual Season/Weather classes with
observed shader writes and injected clock/random inputs. 370 season observations
and 23 traces/1,650 operations compare constructors, all six kinds, transitions,
seasonal rolling, week wrap, clock jumps, snow clearing/thaw, live expiry, fixed
choices, preview and lightning. The bounded compressed fixture retains every
operation; the core tests also check transactional invalid/budget refusals.
Native progression and source-save regressions pass; strict native/core Clippy
and shared app/render Wasm pass. This does not qualify weather rendering,
precipitation geometry, live services or weather audio.
