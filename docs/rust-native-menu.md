# Native pause, save and load menu

Escape or P pauses the game and opens the menu: Resume, Save game, Load game,
Weather, Difficulty, Controller vibration, Language, New game, Return to main
menu and Quit game. Escape/P closes it. Opening clears held movement, pointer
and horn input. Closing restores the pause state from before opening. A
successfully loaded scene becomes the new pause authority instead of inheriting
the old menu's state.

The menu is a slanted panel that comes in from the left edge, like the menu on the
start screen, and leaves the game visible at the right. It appears at once when the
system asks for less motion.

Every settings page has the same frame: the tabs Game, Display, Controls,
Sound and More, a back button on the pages below a tab, a close button, the rows, one
line about the selected row, and the keys. Up/Down select. Left/Right change a
row that shows arrows; Enter opens or chooses. Escape goes back one page. Ctrl+Tab,
Ctrl+Shift+Tab or the controller's shoulder buttons change tab. The mouse works on
all of it, and the sliders drag. A row that can't be used is dim and says why when it is
selected. F1, F10 and F11 still open help, sound and the first-person camera
directly.

Controls shows every key, or every controller button, for what you are doing now.
More leads to credits, feedback and news, privacy and the game version
(`native_controls_help/more.rs`). `node scripts/rust-menu-tour.mjs --out DIR` opens
every page in the game, takes pictures and changes level with the mouse, the
keyboard and a controller. `--life` adds people and traffic, `--levels` leaves
the pictures out and `--quick` takes only the pictures.

## Start screen

The start screen has three pages. Their model is `sop-app/src/start.rs`:

- **Home**: Continue (only with a save), Free roam, Missions (only where line 9 can be
  driven), Graphics, Sound, Language and Quit.
- **Free roam**: Start, Camera, Place, Time, Season, Weather, Character and Back. Left
  and Right on Start or Camera turn through the camera cards; a click on a card picks it.
- **Missions**: Take the cab, Direction, Departure, Season, Weather and Back, with the
  timetable of the chosen duty beside them.

`sop-render/src/hud_poster_menu.rs` places the rows and `hud_slant.rs` the slanted plates
and the three cards. The pictures on the cards are drawn by the poster
(`start_poster.rs`). An upright window has no room for cards and lists the three cameras
in a row of buttons.

The pictures are one street in the game, `public/start/camera-*.webp`. After a big change
to how the city looks, take new ones with `pipeline/camera_cards.py`; the commands are at
the top of the file. `SOP_MENU_PICTURES=DIR` with the ignored tests `menu_pictures` and
`start_page_pictures` of `sop-render` draws every page without starting the game.

## Graphics levels

Display > Graphics level lists Auto, Ultra, High, Medium, Low, Lowest and Custom.
Choosing a level only marks it; nothing changes until Apply. Going from Ultra to
Low is therefore one change instead of three. While a level is being prepared
its row counts up in per cent and Apply becomes Cancel, and the game keeps the old
picture until the new one is ready. Closing the menu lets the change finish.
A choice made before the city can change level waits and starts by itself.

The streets are rebuilt one after another while the new shaders are compiled on
other threads (`antialiasing/ahead.rs`), so the menu stays alive. With traffic,
Ultra to Low takes 10 to 16 seconds on the development PC. The game log says
what a change waited for and how long it took (`graphics level waits`, `graphics
level ready`). Parked cars give up their turn on the shared worker while the game
is paused for a change.

Single settings are under Display > Graphics; changing one makes the level
Custom. The model is `sop-app/src/settings.rs`, the pages are painted by
`sop-render/src/hud_pause.rs`, and `native_graphics_settings/manual.rs` owns the
change of level.

## Saves

Saving is opt-in through `--save-dir`. Save game creates a source timestamped
manual slot. Load game opens the newest-first saved-games panel: Up/Down selects,
Left/Right pages, Enter loads, D deletes, R refreshes and Escape returns to the
pause menu. Load and Delete need a second matching press within three seconds.
The cached English/Czech panels report
disabled saving, preparation, busy/unsettled state, unsupported capture, missing
save, read failure and write failure. It reports success only after the actual
operation. Loading blocks duplicate actions and menu dismissal until its outcome;
a save in progress blocks another profile operation. Physical is the only player
handling mode.

New game and Return to main menu require a second matching press within three
seconds. Changing the selection, closing the menu or an unavailable operation
cancels confirmation. Return captures the current Source-format game into
`auto` through the ordinary save writer. Only that launch's successful write
acknowledgement can replace the live scene with the real held start screen,
which reads the saved card and offers Continue. A failed save keeps the paused
game and previous save. Return preserves manual slots and preferences; New game
removes only `auto`. Both use the same funded scene-candidate publication and
actor retirement path, keeping the existing map and device.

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
The source-page-equivalent load also retires the actual Sound/radio context and
joins its cancelled workers off-thread, then creates the replacement from shared
decoded clips, ambience filters/PCM and tram recordings. Car station bootstrap
comes from the selected source document. Ordinary scene epochs retain the same
context. The [live radio receipt](rust-radio-live.md#connected-native-receipt-30-november)
checks real station playback after both menu and process reload.

## Initial hand:1 checkpoint, 30 November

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
transition or vehicle. Localized Unicode text,
additional vehicle/progression restore, platform profiles/services and the full
Stage 9 release matrix remain open. Earlier failed save/exit records remain
unchanged; later successful receipts do not turn those runs into passes.

## Installed multi-slot catalog

`saves::catalog::read(root, area)` runs on the listing worker. It uses the shared source
`list_saves` validator, migration, same-area filter and newest-first ordering.
Unreadable manual entries stay visible and deletable. The reply contains only
slot/clock/money/foot-or-car summaries plus an explicit Read/Resource issue for
an incomplete scan. It never presents a storage failure as an empty success.
`catalog::remove` accepts only an exact manual slot and uses canonical FileStorage
removal; it cannot delete `auto` or preferences and does not touch live state.

One bounded FileStorage key snapshot replaces repeated directory scans: at most
16,384 directory entries, 4,096 keys and 1 MiB of decoded key bytes. The source
listing scans up to 4,096 manual values one at a time within 32 MiB aggregate raw JSON. Other-area
and unreadable values still consume those work/resource budgets. Refusal retains
processed entries, continues past individual read and size errors and marks the list incomplete. A key-snapshot
failure returns no entries with an explicit issue. These are enumeration/input
bounds, not a process-heap guarantee: lossless decoding scratch and a just-read
value up to FileStorage's existing 16 MiB cap are separate transient costs.

The catalog keeps an in-memory SHA-256 digest for each listed manual slot.
Load checks the exact bytes it will decode. Delete rereads the slot and refuses
a changed file before removing it. Refresh the list after an external edit.
The host serializes its own writes. A separate process can still race the
final filesystem removal after that check.
Raw SaveData owners are released on the worker after summarization. No catalog
read or formatting is scheduled per simulation/render frame.

The connected `native_saved_games::Panel` consumes that bounded
catalog beneath the pause menu. It has five entries
per page in fourteen cached Unicode rows, Up/Down selection, Left/Right paging,
Enter to load, D to delete, R to refresh and Escape to return. Load and Delete
require a second matching press on the same slot within three seconds, following
source `settings.ts`'s confirmation policy. Unreadable entries cannot load but
can be deleted. Unchanged catalog refresh retains confirmation; changed contents
or selection clear it. An incomplete heading remains visible even while another
notice is shown. UI time is injected independently of the frozen game clock.

The host receives typed Refresh/Load/Delete/Back actions and owns their actual
worker operations, pause/input routing and transaction receipts. Busy snapshots
prevent conflicting actions. The panel neither performs file I/O nor invents
successful outcomes. Its [source-based summaries](rust-saved-games-summaries.md)
show streets, relative age and selected vehicle/date/condition using the bounded
Czech-capable bitmap HUD. Full Unicode shaping/font coverage remains open. Actual
multi-slot integration now lives in `44d7e4bc`; the hand:1 receipt above is unchanged.

## Menu language

`native_pause_menu::language::read(&actual_profile_store)` reads only the existing
`lang` key. Like source `i18n.ts`, a case-insensitive `cs` prefix selects Czech;
empty, missing, other or failed reads retain the current native English fallback.
The host sets `Menu::set_language(Lang)` and `Panel::set_language(Lang)` once after
its real startup preference read. These calls change only cached labels. Repeating
the same language does not rebuild rows or alter selection, pause ownership,
operations or pending confirmation. A changed language clears a saved-slot
confirmation, matching source settings-list relabeling.

Catalogs carry an optional actual worker-read language, including empty and
unreadable-only successful scans. A failed scan carries no replacement language,
so it cannot unexpectedly change the host's cached choice. The summary formatter
uses the same reader. No frame reads storage and no language preference is written;
this adds no new language setting or input command. English keeps its existing
labels. Czech keeps accents using the already implemented Czech bitmap glyphs;
there is no transliteration or new font asset. A future live language setting must
also refresh the catalog's worker-formatted summary text; startup already uses the
same stored choice for both.

### Ordinary language choice

The prepared pause footer offers `L ČEŠTINA` from English and `L ENGLISH` from
Czech. `Key::Language` returns the new typed `Action::Language`, without changing
any of the five indexed menu items, selection, gameplay clock or pause ownership.
Loading continues to block it. Command delivery itself never writes a preference
or invents success. The integration owner supplies the shared command/KeyL hook.

The host computes `language::next(current)`, updates the existing Menu/Panel
cached language and attempts **only** the canonical `lang` key (`en`/`cs`) when
its real profile/read-only policy permits. This follows source `i18n.ts::setLang`:
runtime language remains changed even when storage fails. The host then calls
`Menu::report_language(language::Receipt::{Stored,SessionOnly,WriteFailed})`.
The bounded receipt appears in the existing subtitle; it does not overwrite the
actual save/load notice. No helper here changes unrelated preferences, saves,
gameplay, sound or a profile permission policy.

After the choice the catalog worker must use
`catalog::read_with_language(root, area, current)` instead of rereading persisted
intent. This API never reads `lang`; both summaries and controls use the explicit
session choice, including an empty or failed catalog. Legacy `catalog::read` still
uses the original canonical stored-language/default rule. Thus a refused Czech
preference write cannot unexpectedly relabel the still-running UI in English.

Focused component tests retain all indexed actions/return-pause behavior and the
48-scalar footer/receipt bounds. A real FileStorage size refusal leaves stored
English, the source save and unrelated sound preference unchanged while the
explicit catalog remains Czech. Component test/lint checks run independently;
Main intentionally needs its new action match arm before whole-bin validation.
Actual ordinary-controls persistence/reload and picture receipts remain with the
integration owner.

Source `cs.ts` supplies Pokračovat (Continue), Uložit hru, Uložené hry, Načíst,
Zvuk and pěšky. Native-only pause/quit, bounded host errors, incomplete-list and
keyboard hints use the explicit Czech strings in `native_ui_language.rs`; they
do not replace source browser error semantics or claim a browser pause-menu port.
Both panels retain 48 Unicode scalars per row. The focused CPU checks retain exact
slot/action delivery, unavailable gates, pause restoration and cached reuse in
both languages. Actual integrated picture/device acceptance is recorded separately.

The ordinary paused `L` language action is connected in `4a660f3f` and verified by
route receipt `1796094594226-40316`, binary `374e37e5…51abb`. It changes English to
Czech without advancing gameplay, stores only the canonical `lang` string, formats
the catalog using that same current language and retains Czech after process
reload. The actual choice, gameplay and saved-menu captures were reviewed at
960×640. Disabled/unwritable profiles retain the selected language for the run
with an explicit receipt; focused file-refusal tests cover unchanged saves and
unrelated sound preferences. This is not complete product localization.

The owned night run `docs/evidence/rust-traffic-smoke/1796063820726-12324`
used binary SHA-256
`52e87cd4e7b02871a9345e5fe070c9f8bbfe19b174db5dfa877995a5721c6049`.
It passed an empty catalog without changing gameplay, two distinct timestamped
foot/driving saves, first-press confirmation without loading, confirmed exact-auto
loads and selected manual deletion. The other manual save and exact loaded auto
remained untouched. Foot and car loads advanced scene epochs 1→2 and 2→3 while
GPU generation stayed 1. The live civilian cohort is retired and recreated on
load through the retained host identity pool; GPU recovery remains independent.
Visual review found that the first selection marker used an unsupported HUD
glyph. `2528d329` replaces it with the visible dash used by the pause menu;
its updated capture is tracked with the following integrated scene check.

The accelerated night run
`docs/evidence/rust-traffic-smoke/1796065153741-28056` repeated the foot/car
load and deletion flow and visually verified the dash selection marker and
confirmation text. Binary SHA-256:
`59135ea5d438b7e43ba6605b0e4e9e80c3416d0b91203cf1f4d62b54660e258a`.
It also retained the civilian across pause/device recovery. This silent check
does not replace the earlier live audio/context receipts.
