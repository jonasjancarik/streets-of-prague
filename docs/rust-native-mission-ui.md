# Native taxi conversation and mission card

## Pedestrian Courier presentation

The generic `Prepared::job_text` / `job` path also consumes the scheduler's
private pedestrian Courier recipe. `Plan::briefing()` is authoritative: Taxi and
classic Courier have two actual lines; pedestrian Courier has exactly one. Cold
preparation allocates only those one or two line/row records (no padded second
line). The foot footer immediately says Continue/Pokračovat; one explicit
advance finishes it. Reading/Other keys never finish a conversation, and stale
leases still cannot close a new conversation. No dialog timer was added.

The same Courier family card distinguishes `Plan::pedestrian()`, including in
its cache key. It uses Source's short-walk offer, Meet the sender/recipient goals
and actual Czech translations from `jobs.ts` / `cs.ts`. It keeps Core's actual
step/time/pay/note values and accepts `Failure::HandoffInterrupted` as Source's
interrupted-handoff outcome. This creates no actor, parcel or movement rule.

`Input::handoff: Option<Handoff>` is explicit caller input, initially None in the
two existing Runtime row adapters. Only the actual runtime's eligibility query
may supply `TakeParcel` or `HandOverParcel`; the presentation leaf does no
distance, actor, mode or visibility query. A supplied prompt must match an
active pedestrian pickup/dropoff step, otherwise the row update refuses without
changing the last display. No eligibility input produces no E prompt. Actual E
consumption must resample eligibility at the runtime owner.

Focused CPU checks use a genuine Core foot-contact plan selected on one
controlled graph, not a forged Plan or native-world-readiness assertion. They
cover one explicit acknowledgement, Source EN/CZ text, stale lease protection,
same-family card cache switching, missing/wrong handoff prompt inputs, outcome
text and allocation-free retained reads. Existing Taxi/classic two-line checks
remain unchanged. Root owns actual sender/recipient/parcel/Main integration and
serialized visual/game acceptance; portrait artwork remains a separate gap.

This checkpoint prepares two presentation leaves for the real
`sop_core::taxi_mission` controller. It does not install a mission host, passenger,
movement, reward, save or Main consumer. Portrait artwork, source skyline/dialog
composition and live readability remain integration/presentation gaps.

The reference is `src/portraits.ts` (`Dialog`, not a timer), `src/missions.ts`
(`talk`, `card`, `say`, `mmss`), `src/jobs.ts` (`JOBS.taxi`) and `src/cs.ts`.
Core owns the offer, step, warning and note timers and all mission outcomes.

## Dialog owner

`native_mission_dialog::Prepared::taxi(run, &Plan, Lang)` prepares the two actual
taxi briefing lines, source contact and bounded display rows. Since Core's
`preflight_accept` does not expose a run yet, the production host can retain
`Prepared::taxi_text(&Plan, Lang)` during preflight, then call
`prepared.bind_run(actual_run)` in `begin_dialog`. This binds the real Core run
without rebuilding text or guessing a serial; unbound Prepared cannot play.
Unknown/oversized input returns an error
before changing a live lease. `State::play(prepared)` refuses an active dialog,
then returns a non-cloneable `Lease` bound to this State's Arc identity, checked
generation and actual run. Its first source line is already visible on return.

`State::handle(Key::{E,Enter,Space,Pointer})` advances explicitly. The first
advance displays line two, the second finishes. `Other` is consumed while the
dialog is active without advancing, so Main must not pass it to gameplay.
There is no automatic timeout, simulated acknowledgement or typewriter timer.

`completion(&lease)` returns `Pending`, `Finished` or `Cancelled`; a foreign or
stale lease is an error, never a successful finished conversation. `end(lease)`
cancels a pending source conversation or acknowledges an already finished one.
A stale `end` cannot close a later conversation. Busy/reentrant play refusal is
a native bounded-ownership admission rule, rather than Source's overwritten
unresolved promise. Host cancellation consumes its own actual lease.

`current_line()` exposes the original text, portrait key `driver` and translated
contact. `rows()` borrows 14 cached rows of at most 64 Unicode scalars.
`status().portrait_ready` is explicitly false. Prepared line text keeps the
language selected at preparation, as source `start()` does; `set_language()`
changes the footer translation on the next advance, as source `Dialog.next()`
does. Callers prepare in their current cached canonical language.

## Mission card adapter

`native_mission_hud::State::rows(Input { lang, snapshot, plan, me, target, busy,
note })` returns eight cached rows, each at most 64 scalars. Supply the actual
current Core snapshot and matching borrowed Plan. `target` must be the actual
host step's `at()` result: a pickup passenger can move, so this leaf deliberately
does not infer its target from the fixed Plan endpoint.

The offer includes dispatch, source offer text, expected pay (base plus half
bonus), J accept, K another and `ceil(offer_left)`. An active fare shows the
actual briefing/pickup/dropoff objective, floored `mm:ss`, source rounded target
distance, current pay, the strict `away > 1` grace warning and actual J
give-up/confirmation state. Only the caller's busy state suppresses the idle
work prompt. Missing Plan, malformed snapshot or incomplete note input refuses
presentation, without mutating the last successfully displayed rows.

Retain the latest `Note::from_event(&event)` returned for `NoWork`, `GaveUp`,
`Failed(reason)` or `Done { paid, .. }`. Banner events are deliberately ignored,
so there is no duplicate outcome or guessed reason. Feed this note back until
the Core snapshot's `note_left` becomes zero. This leaf has no second timer.
The host remains responsible for banner presentation and clearing notes on
scene replacement.

English/Czech labels are the actual source translations. The five source taxi
destination-name translations are retained; actual Czech map names otherwise
pass through. Native bitmap text uses plain spaces for currency grouping,
ASCII quotes/dashes for typographic punctuation, and normal word wrapping. The
original dialog text remains available unchanged. There are no new gameplay
rules or new language/profile writes. Native rows do not reproduce the source
HTML offer progress bar, colors, portrait/skyline or touch/gamepad layout.

## Bounds and checks

Preparation admits at most 128 Unicode scalars per place name, no control
characters, and the complete accepted text must fit its rows; it never silently
truncates a mission briefing. Dialog owns one or two prepared 14-row buffers (256
bytes per row), the matching bounded full-text strings, and one context Arc/lease. Full
text construction is cold/preflight work. Ordinary reads, non-advancing keys
and acknowledgement/footer changes use retained storage. A finished dialog's
bounded prepared text is retired on replacement/context drop.

The HUD owns two eight-row buffers (256 bytes per row), a 2,048-byte retained
formatting buffer and a fixed-size cache key. Numeric/time/name normalization
and cache comparison do not allocate; formatting happens only when displayed
facts change. Monetary input is finite with magnitude below 1e12, timer magnitude
at most 1e9 seconds, and actual positions are finite within the existing Core
10-million-metre bound. Unsupported input is an explicit native resource/input
refusal, not an empty or fabricated mission.

Focused CPU check:

```powershell
$env:CARGO_TARGET_DIR=Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS='2'
$a=@('test','-p','sop-native','--test','native_mission_ui','--locked','--offline','--','--test-threads=2')
& ./scripts/rust.ps1 @a
$a=@('clippy','-p','sop-native','--test','native_mission_ui','--locked','--offline','--','-D','warnings')
& ./scripts/rust.ps1 @a
```

Five focused tests pass: actual Core-generated offer plan, source two-line
advancement, stale/foreign/cancelled ownership, Czech/English text and row bounds,
all actual failure reasons, source timer/rounding thresholds, explicit moving
target, and 100 unchanged cached frame/dialog reads with zero allocations.
The source `2.55.toFixed(1)` boundary remains `2.5`, rather than fitting a
decimal approximation. A CPU-only Node 24.22.3 probe also executes the original
`portraits.ts` Dialog class with a stub DOM and source `cs.ts`; its play/other/E/
Enter/cancel trace and source Intl/rounding checks pass. Local evidence is in
`.codex-attachments/mission-ui-{source*,tests-final.log,clippy-final.log}`. This is control
and text evidence, not browser/native image, portrait or live mission acceptance.

Root must add the two module declarations and connect the actual mission Host,
event-thread dialog inputs, source busy/clock precedence and HUD overlay. The
next observable check is an actual taxi offer, explicit two-line briefing, actual
passenger objective/timer, J warning/outcome, and readable English/Czech text
through normal controls. No game, GPU, playback or performance run was made in
this lane.
