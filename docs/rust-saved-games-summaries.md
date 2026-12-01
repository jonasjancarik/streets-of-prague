# Native saved-game summaries

The existing Saved Games catalog worker now supplies cached, read-only labels to
the existing 14-row panel. No Main, renderer, file-format or load-transaction change
is needed. Opening/refreshing the list formats the catalog; frames reuse its strings.
Five slots per page, selection identities, newest-first order, keyboard commands and
the source three-second Load/Delete confirmation remain unchanged.

The primary two lines follow `src/save.ts::describe`: saved street (null means
“Somewhere in Prague”), on-foot state, simulation HH:MM, rounded Kč and saved age.
The native width-limited age labels abbreviate minutes/hours/days but use the source
rounded-minute and hour/day thresholds. Ages are sampled on catalog refresh, rather
than being recomputed on frames. Czech uses the canonical profile `lang` prefix rule;
absent/unreadable language uses the host's existing English default. Reads do not
write preferences. Kč grouping uses English commas or Czech plain spaces, avoiding
unsupported nonbreaking-space glyphs. Extreme amounts use compact scientific text.

The selected slot's headers additionally show its actual saved vehicle type/variant,
Prague-local absolute saved date/time, health and ticket time at the **saved game
clock**. Absolute time uses the existing pinned Jiff Europe/Prague database, including
DST; unsupported date ranges/timezone availability say “Date unavailable”, never
label host UTC as Prague time. Health/ticket are native read-only additions to the
source menu description. Weekly ticket wrap/expiry is calculated without calling
mutating Wallet methods or creating transit, grace, dodging or ticket-purchase state.
The [pause/saved-menu language slice](rust-native-menu.md#menu-language) also
localizes their static controls. This is not complete game UI localization.

Only validated same-area saves receive summaries. Foreign-area saves remain omitted;
unreadable/future-format entries remain visibly unopenable with Delete available.
Summary vehicle labels do not qualify native restoration: a source-valid unsupported
vehicle still reaches the existing explicit unsupported-load result. No summary
changes source bytes, opaque fields, manual slots, auto saves or current gameplay.

Text is bounded by Unicode scalars, never truncated in a UTF-8 byte sequence. The
five cached fields have caps of 40/46/96/96 scalars plus a bounded date; each final
panel row is at most 48 scalars. Display strings over 4096 encoded bytes or containing
unpaired UTF-16 surrogates get explicit display fallbacks. Raw source text stays
authoritative. Controls and nonbreaking spaces become plain display spaces;
truncation uses a bitmap-safe trailing period. Existing catalog limits (128 manual
entries, 32 MiB admitted raw payload, bounded directory/key scan) remain unchanged.
This adds bounded summary text, not another retained copy of each save document.

CPU validation covers Prague's real 2026 spring DST transition, source rounding and
weekly ticket expiry, exact variant/street display, canonical language reads, opaque
and oversized Unicode text, immutable files/preferences, cached row reuse and exact
selected-slot actions. Existing unreadable/foreign/resource and load atomicity cases
remain exercised. No GPU or game run was performed for this slice.

Observable acceptance is the ordinary Escape → Saved Games flow: read meaningful
existing foot/Sedan entries, select the same slot, confirm Load, and observe the
existing exact-auto-before-scene-commit transaction. Device readability remains the
integration owner's check.
