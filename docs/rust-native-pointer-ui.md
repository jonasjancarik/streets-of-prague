# Native published UI pointer input

Native pause, sound, first-person camera, Settings/Graphics, saved games, Source
transfer preview, Help/credits and the Source start/Character picker now accept
ordinary pointer input. Keyboard and controller actions remain the canonical
command path. No second UI, preference, save, character or gameplay state exists.

`Renderer::hud_with_layout` publishes immutable bounds only when the requested
text/physical viewport was accepted or exactly matches its accepted cache. The
fixed32-row `HudLayout` uses the renderer's actual12px columns/20px rows, clips
to the viewport, and counts Czech Unicode glyphs exactly as the HUD does. Failed
or missing publication has no action surface; the previous picture may remain
drawn. Ordinary gameplay `hud` keeps its previous cached path without building
pointer metadata. Input also checks the current renderer publication and extent.

Each panel owns its row-to-item mapping beside its writer. Footer hit spans
come from that panel's actual key hints, including CS/EN text. Numeric sound and
camera rows show explicit `[<] [>]` controls. Hover focuses through the same
selection state, and wheel input navigates the modal selection. A released click
enters `native_key`, so existing pause leases, source validation, save/delete
confirmation, transfer writes, platform file dialogs, browser links and character
dressing remain in charge. A Source Character tile still previews on focus,
selects/arms on its first click and chooses on the second. Its poster hitboxes
are the rectangles emitted by the existing layout and accepted by the existing
portrait renderer, including focus offsets; unavailable pictures expose no stale
poster hits. Text controls remain available.

Main routes modal pointer events before gameplay/camera mouse branches. Winit
`CursorMoved` is already physical pixels and receives no extra DPI multiplication.
Only a matching control on press and release acts. Captures check the actual
saved-list revision, start item identity and Settings page; catalogue/page changes
cannot reinterpret a pressed row. Leaving, focus loss, resize/scale changes,
keyboard/controller actions and missing/rejected layouts clear stale captures.
Releases clear held play inputs. Busy restore/finalization consumes input without
actions. The choosing start screen retains its established unpublished-start UI
ownership. Existing map/photo handlers retain their ownership and cannot expose
hidden pause rows; their remaining overlay controls are separate required work.

Resources: no new GPU resources, shader/layout, Queue upload family, texture or
clock. HUD/portrait buffers retain their existing4MiB/6,362,496B allocations and
guards; changed glyph geometry uses those same buffers. Pointer state is fixed
at <=256B (compile-time bound). The15 portrait rectangles plus flag/padding add
<=320B of host metadata, reported in its existing invoice: total added persistent
host metadata <=576B, within the existing prepared-App allowance. HUD layouts
are fixed stack values. Runtime creates no hitbox Vec/string registry. Status
serializes bounded published text/rectangles only on diagnostic requests.

Focused checks supplied: the existing HUD cases now check actual glyph cells,
viewport clipping and rejected publication; the existing shared Character cases
check pointer preview/armed choice/cancel; Native's pointer case checks same
control/revision, one-shot release and stale-capture withdrawal. Parser and JS
syntax checks are lane evidence; Root's coherent declarations/runtime/device
gates remain authoritative. No performance, OS pointer-delivery, appearance or
full accessibility completion claim comes from input-only hooks.

The existing practical observers opt in through `--pointer-ui`:

```
node scripts/rust-route-smoke.mjs --fast --pointer-ui --start-screen-check
node scripts/rust-save-transfer-smoke.mjs --pointer-ui
```

They use only the ordinary pointer consumer and current published rectangles.
The route covers cancelled clicks, CS/EN, sound edits, Graphics navigation,
numeric camera edits, Help/credits and real catalogue confirmation/back, while
asserting the held game is unchanged. The existing start check clicks genuine
portrait tiles and preserves body/save/dress assertions. The transfer check
clicks the existing preview confirm/cancel controls and retains its actual file
and opaque Source-data checks. Default observers keep their existing paths.

Next owned overlay queue: Source navigation-map/photo toolbar controls, then
the existing transit/fare/Metro dialogs. These stay required; this slice does
not claim a complete replacement for their existing keyboard/controller paths.
