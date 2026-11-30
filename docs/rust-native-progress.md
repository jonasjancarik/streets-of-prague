# Native clock, wallet and health owners

The native application now owns the shared source `Clock`, `Wallet` and `Health`
through `sop_app::progress::Progress`. Prague civil time initializes the source
clock and season once. Jiff 1.0.3 embeds its timezone database in the native
target; shared simulation and Wasm do not depend on a host timezone library.
The provider explicitly uses `Europe/Prague`, not the machine's local timezone.
See the [Jiff timezone documentation](https://docs.rs/jiff/1.0.3/jiff/tz/struct.TimeZone.html).

`scripts/rust-reference-prague-time.mjs` executes the actual private source
`clock.ts` and `season.ts` helpers with fixed dates and real Intl formatting.
The native test checks all 251 observations, including Prague DST boundaries,
leap dates, weekdays and year boundaries. Season intentionally retains the
source non-leap month table rather than using civil day-of-year.

Native advances these owners once per admitted simulation step. Pause, render
refreshes, status queries and unavailable streamed ground do not advance them.
Source default money is 10,000 Kč and health is 100. The current bitmap HUD shows
weekday/time/money and the source conditional health number; Czech glyphs,
localization, ticket controls and final interface design remain unported.
The source clock starts at current Prague time. The default native scene keeps
its existing fixed lighting; explicit `--stream --source-lighting` uses owned
clock/season/weather inputs in the incomplete base-lighting profile. Full
time-of-day visual parity is not established; see [base lighting](rust-base-lighting.md).

`node scripts/rust-progress-smoke.mjs` checks a real native window: Prague startup,
default money/health, 0.55 admitted simulation seconds, paused steps and
render-only holds. It saves a readable TPV HUD capture under ignored
`docs/evidence/rust-stage9/progress-smoke/`. This is correctness evidence, not
performance qualification. Shared app/render Wasm checking and workspace Clippy
with warnings denied pass. Source-format native saves and on-foot landing
injury/recovery have since been integrated separately; full progression and save
UI remain open. See [native recovery](rust-native-recovery.md).
