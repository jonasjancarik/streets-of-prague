# Shared clock and wallet source compatibility

`sop-core::clock` ports the arithmetic and URL settings from `src/clock.ts`.
`sop-core::money` ports the wallet, ticket catalogue and PID ride state machine
from `src/money.ts`. These components have no native application or `Game` wiring.

The host supplies Prague civil time in `PragueTime` (Monday is day zero), plus
`ClockOptions` containing the first decoded URL values and the presence of
`night`. Timezone conversion, the OS clock and localized labels remain host work.
`Clock::advance` uses the source two-remainder weekly wrap. `set_time` deliberately
does not normalize its seconds argument. Day/hour accessors return floating-point
values to preserve source results even when the public `t` is not normalized.

`Wallet::from_money_param` accepts the first decoded money string; `Wallet::new`
accepts an already-parsed nonempty value. Missing/empty, invalid, negative and
nonfinite initial amounts receive the source starting balance. String conversion
handles ECMAScript whitespace, decimal/exponent syntax, unsigned hexadecimal,
octal and binary, infinity and NaN rejection. Power-of-two radix integers retain
guard/sticky bits for nearest-even double conversion, including overflow.

`take_with`, `give_with`, `buy_ticket_with` and `PidRide::buy_with` invoke the supplied
callback synchronously. Its `MoneyEvent` has `kind`, borrowed `what`, and `amount`.
The callback sees and may mutate the updated wallet; a purchase stores its new
ticket after the spend callback. Methods without `_with` discard the notification.
The integration owner must connect callbacks to statistics/audio/UI as needed.
`PidRide` borrows the one shared wallet per boarding/purchase call.

Ticket validity uses source week arithmetic, including backwards time and exact
week jumps. An expiry check clears the held ticket permanently. Boarding with a
valid ticket clears PID ride state; the source unused `ticket` variant remains
representable. Leaving/buying does not reset the old grace countdown.

`ResumeVitals::from_source` applies the three actual resume expressions for money,
health and police heat. It is a projection for live state, not a save migration.
Keep the original `SaveData` authoritative: typed `HeldTicket` carries only
`from`/`minutes`, whereas imported raw ticket objects may contain extra fields.
Preserve those fields until an explicit purchase replaces the ticket or expiry
clears it. Other imported vehicle/progression metadata must also remain raw.

## CPU evidence

Run `node scripts/rust-reference-clock-money.mjs` to regenerate
`rust/tests/fixtures/clock-money.json`. The exporter executes the actual source
class bodies after removing UI imports and injecting deterministic Prague now.
It extracts the three resume assignment expressions directly from `src/main.ts`.
Source SHA-256 hashes are recorded in the fixture. UI formatters are not invoked.
The numeric tags preserve NaN, infinities and negative zero as observations;
they are test-fixture syntax, never the external save format.

The fixture contains 32 clock cases, 264 URL money constructors, 144 wallet/PID
operation steps and seven resume inputs. Four Rust tests compare every numeric
observation exactly, including zero sign, plus callback snapshots and outcomes.
Tests cover malformed URL input, overflow and radix rounding, ±half rounding,
insufficient funds, fractional balances, timer updates, ticket week boundaries,
permanent expiry, grace/dodging/inspection transitions and purchase callback order.
Nonfinite observations describe source component behavior; the save reader still
rejects nonfinite required fields.

Only CPU component tests, Rust lint/format checks and Wasm compilation apply to
this slice. No gameplay scene, GPU test or performance measurement is claimed.
Native timezone acquisition, localized clock/money labels, callbacks wired to
actual consumers, save restoration/capture, HUD/settings and live transit
acceptance remain integration work.
