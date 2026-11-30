# Native pause, save and load menu

The native streamed game now has an in-session pause menu. Escape or P opens it;
Up/Down selects Resume, Save game, Load game, Sound settings or Quit game, and
Enter activates the selection. Escape/P closes it. Opening clears held movement,
pointer and horn input and pauses gameplay. Closing restores the pause state from
before opening. F10 opens the working sound panel over the menu; closing that
panel keeps the menu's pause. A successfully loaded scene becomes the new pause
authority instead of inheriting the old menu's state.

Saving is opt-in through `--save-dir`. This first menu uses the real source slot
`hand:1`: Save game overwrites it, and Load game reads it. It is not yet the
browser's timestamped multi-save list. The cached twelve-row ASCII panel reports
disabled saving, preparation, busy/unsettled state, unsupported capture, missing
save, read failure and write failure. It reports success only after the actual
operation. Loading blocks duplicate actions and menu dismissal until its outcome;
a save in progress blocks another profile operation. Physical is the only player
handling mode.

## Transaction boundary

The host reads and validates the source document on a worker, including V1
migration and supported vehicle/damage preparation. The existing
[lossless save path](rust-native-saves.md) remains authoritative. It builds an
owned fresh Game/Progress candidate against ready actual ground and qualifies
presentation before publication. A worker atomically writes the exact loaded
source document to `auto`; it does not recapture clamped live state or modify
preferences. The host accepts only the matching load serial and installs the raw
baseline with the successful candidate. Missing, unreadable, unsupported or
failed-write outcomes retain the current scene and keep a useful menu notice.

Successful load increments the scene epoch, resets camera/player transition
state and retires the old traffic/motion cohort off-thread, as source browser
load restarts the page. The host-wide CityIds allocator survives so new actors
receive fresh lifetimes. Immutable world/assets and the GPU device remain owned;
loaded car saves use the existing timed entry. This is not whole-city persistence.

## Observed checkpoint, 30 November

Integration commit `bcabe9d1` connects the keyboard, HUD, worker load and atomic
scene replacement. The owned night run is retained locally at
`docs/evidence/rust-traffic-smoke/1796061814124-39508` with binary SHA-256
`caa94ad52d15f3ead0a41d77a07b45daa236150129a97dd98e41c510077c0cf0`.

The actual streamed Prague run passed a missing `hand:1` load without changing
Game/Progress, then save, ordinary movement and same-process load on foot and in
the hatch. Restored positions matched within 1 mm, saved clock and source money
clamp matched, and `auto` equalled `hand:1` byte for byte. Foot load advanced scene
epoch 1 to 2; car load advanced 2 to 3 and completed timed entry. Both kept GPU
generation 1. Menu pause froze Game/Progress under movement input, and nested F10
closed back to the paused menu. The integration owner also checked actual
Escape/P keyboard operation and F10. Screenshots cover the missing-save notice,
foot/car menus and their restored scenes. The automation lives in
`scripts/rust-smoke-menu.mjs`, called by `rust-traffic-smoke.mjs --menu-check`.

This receipt qualifies the supported foot/default-hatch path, not every save
transition or vehicle. Multi-slot listing/deletion, localized Unicode text,
additional vehicle/progression restore, platform profiles/services and the full
Stage 9 release matrix remain open. Earlier failed save/exit records remain
unchanged; later successful receipts do not turn those runs into passes.
