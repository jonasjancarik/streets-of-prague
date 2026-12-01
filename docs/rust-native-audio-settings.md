# Native pause-menu sound controls

The ordinary pause menu already opens the same live Sound Settings panel as F10.
It preserves the menu's pause while the panel is open and restores its actual
previous pause on close. Main owns input clearing, actual sound context gestures,
canonical permission-checked profile operations and the existing Session bindings.

The panel now follows source `settings.ts` mixer range: **0–200%, in five-point
steps**, independently for each admitted bus. Previously the native arrows stopped
at 100%, and pressing Right on a loaded gain above 100% could lower it to 100%.
The display/control position follows the source range's rounded five-point grid;
reading an imported off-step value does not rewrite it. An explicit arrow action
applies the resulting selected percentage through the existing canonical edit.
The shared preferences and actual mixer already support 0–2 gain, so this changes
no DSP, gain recipe, source clock or save schema.

Selection indices are unchanged: Sound 0, Engine 1, Tyres 2, City 3, Weather 4,
Traffic 5, Horns 6, Noise cancellation 7, and actual attached-radio controls 8/9.
Radio capability remains explicit: no owner means no ineffective radio control.
Source has no separate generic “music” bus; music on stations uses the independent
real Radio bus. This slice does not introduce a master-volume replacement or claim
all source settings are exposed: station-selection policy and remaining Trams/Bangs
control admission are separate work. Their saved per-bus values remain intact.

`Panel::set_language(preferences::Lang)` supplies English/Czech text from the same
already cached pause-menu language. Main calls it beside its existing startup and
ordinary Language action setters; no new Snapshot/action/command API is needed.
The setter preserves selection, radio readiness, pending settings and previous
pause. Repeating the same language leaves the cache unchanged. No frame reads
storage or reformats unchanged rows.

Czech uses actual source `cs.ts` mixer names (Motor, Pneumatiky, Doprava kolem vás,
Klaksony a sirény, Město a ptáci, Déšť a vítr, Rádio v autě, Potlačení hluku) and
the existing accent glyphs. Native keyboard, output-error and storage-receipt
wording is translated explicitly in this child. The 14-row, 48-Unicode-scalar
layout is retained. Sound/mute, forced-mute, loading/gesture/error and saved versus
session-only/write-failure outcomes remain distinct; no raw private error/path is
shown to the player.

Focused CPU checks preserve working control identities, sound-toggle/close pause
ownership, 200% boundaries, loaded above-100% and off-step values, radio volume,
Unicode/width/cache behavior and storage/application errors. The actual existing
Session receives a 105% Engine edit, submits it to the real bounded software mixer
queue with no device, stores the canonical mix and reloads that exact setting.
Independent Traffic/Horns values are also retained, and the volume action neither
requests nor changes the audio context clock. This proves parameter submission,
not audible device output. The integration owner still owns ordinary pause →
edit/mute → resume → fresh-launch persistence and actual listening/readability.
No device, GPU, performance measurement or expanded precision corpus was run.

## Installed native checkpoint, 1 December

Root supplies the cached panel language at startup and through the ordinary paused
Language action. Release executable
`44d8edd9e344af443b2d86e1013471ff950738aeeae977193fcfb04c8eb07292`
from `5f3e0597` passes local route receipt
`docs/evidence/rust-playable-route/1796097758082-37324` with
`--fast --audio-range-check --menu-lang=cs --wire-check --cockpit-check --device-loss`.
Ordinary F10/arrow controls reach the 200% cap, step down by five points and store
150% without advancing the paused game. A fresh process reads 150%, then Right
changes it to 155% rather than collapsing it to 100%. Canonical mix storage and
the previous pause state are retained. The complete walking/Physical driving,
streamed tiles, wire views, cockpit, language/save/menu/reload and GPU checks pass.

Czech settings and actual `150 %`/`155 %` glyphs were visually reviewed. The font
previously omitted percent; Root added that glyph while preserving the original
frozen fixture for all preexisting glyphs. The four affected HUD checks, strict
native all-target Clippy and release build pass. This run uses forced mute and
accelerated fixed steps; it does not qualify audible output or performance.

Earlier receipt `1796097405945-37516` remains failed: its stable-view wire assertion
ran while a view switch was requesting additional optional tiles. The observer now
waits, with a bounded deadline, for actual requested collision/coarse work and wire
uploads to converge before a qualification capture. It does not mark unready rows
ready, skip physics or remove the wire assertion. The next receipt
`1796097485975-47924` passes on the unchanged earlier executable; its semantic
settings checks predate the visible percent correction above. Existing failures
and artifacts remain unchanged.
