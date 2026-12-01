# Native first-person camera settings

`native_first_person_settings::Panel` is the cached two-row English/Czech camera
panel. The host opens it with F11, exclusively consumes its arrow keys, pauses
and clears gameplay input, and closes it with F11 or Escape. Normal close returns
the previous pause value; whole-scene replacement uses `dismiss()` instead. The
pause footer advertises F11 without changing indexed pause actions.

The existing `native_audio_preferences::Session` is the single preference owner:
`first_person()` returns the canonical `FirstPersonPrefs`, and
`apply_first_person(FirstPersonEdit)` returns `Result<Persistence, Error>`. It uses
the existing `Preferences::edit(PreferenceEdit::FirstPerson(..))`, preserving
motion/VR values and writing only `firstPersonOptions` in the same observed
profile store. Memory changes before the caught write, so failed persistence
retains the chosen value for this run and exposes the actual storage diagnostic.
No audio context, audio automation, game clock or save data changes are involved.
Nonfinite caller edits refuse atomically before memory/storage changes.

Source `settings.ts` supplies FOV 45–80 in steps of 1 and sensitivity 25–200 in
steps of 5. The panel represents the same range positions (including snapping an
imported sensitivity to its range step for display), without normalizing on read.
Labels `Field of view` / `Zorné pole` and `Look sensitivity` /
`Citlivost rozhlížení` are from `cs.ts`; native pause/status/keyboard explanations
are explicitly native text. The degree sign lacks a native bitmap glyph, so the
panel spells out `degrees` / `stupňů`. Ten retained rows stay within 48 Unicode
cells, using existing Czech glyphs. Both unchanged and dirty rows reuse cold
UTF-8 buffers with no allocation.

Host adapter:

```rust,ignore
panel.set_language(cached_language);
match panel.input(key, session.first_person()) {
    Action::Edit(edit) => last_camera_receipt = Some(session.apply_first_person(edit)?),
    Action::Ignored | Action::Consumed => {},
}
let lines = panel.rows(Snapshot {
    prefs: session.first_person(), profile: session.profile_mode(),
    last: last_camera_receipt,
});
```

Main owns actual FOV application after the on-foot Eye frame and scales real mouse
deltas only for on-foot Eye. Driving chase, third person, overhead and scripted
absolute orbit commands keep their own semantics. Motion/VR controls are not
advertised by this slice. This is partial native localization, not a complete
settings or Source camera acceptance claim.

CPU validation uses the actual native preference owner and canonical source
parser/encoder: load/edit/reload, preservation of motion/VR and unrelated keys,
failed-write memory/persisted distinction, disabled-profile behavior, nonfinite
refusal, prior-pause ownership, range steps, Czech glyph/width and retained-buffer
allocation checks. No device/game/GPU run was performed for this leaf; Root owns
ordinary F11 and actual camera/mouse acceptance.

## Connected native controls

Main now installs the panel on F11, with the same actions available to the
opt-in native scenario runner. It pauses gameplay, clears held play/mouse input,
and restores the prior pause state when closed. Other modals keep exclusive
input; language changes, scene replacement and hospital recovery use the same
panel owner. The pause footer advertises F11 in English and Czech.

The actual on-foot Eye frame takes the canonical saved FOV, and real mouse
movement scales its look delta by the saved sensitivity. Third person, overhead,
driving and absolute scripted orbit retain their existing semantics. Status and
capture expose the actual preference values and storage receipt. Strict native
all-target Clippy and shared App/Render Wasm checks pass. The release executable
and integrated settings/reload route still require their device run; no OS mouse
injection, audio or performance qualification is claimed here.

## Playable-route observer

Root may run the existing owned-child route with:

```powershell
node scripts/rust-route-smoke.mjs --fast --first-person-check --device-loss --binary=ABSOLUTE_QUALIFIED_EXE --facade-cache=ABSOLUTE_CACHE
```

`--first-person-check` adds installed F11 actions after the ordinary timed Hatch
exit. It checks both range endpoints and real step sizes, held gameplay/audio
clock, actual on-foot Eye FOV, unchanged Third/overhead lenses, prior-pause
ownership, and the canonical profile file. It leaves FOV 60 / sensitivity 125 for
the existing F5/manual-slot, same-process menu load and fresh-process resume
checks. With `--device-loss`, it also recreates the GPU while F11 owns pause.
Capture receipts include the actual settings and camera, and the result records
the persisted preference object. Real operating-system mouse input is explicitly
not injected or qualified; scripted absolute orbit retains its existing meaning.
This observer has only been syntax/CPU checked in the leaf worktree. Root owns
the serialized game run and normal-size English/Czech readability review.

## Connected device check, 1 December

Frozen `ec8f2c7c` (source `bfaf3df9`) passes the fast actual route at
`docs/evidence/rust-playable-route/1796133551096-48008`, using the prepared
Újezd facade cache and Czech menus. Ordinary walking, timed Hatch entry/exit
and streamed Physical driving precede the F11 check. Both ranges/steps, held
clock/body, prior pause and GPU recreation while the panel is open pass.
On-foot Eye uses FOV60; third person and overhead retain FOV55. The canonical
profile retains FOV60/sensitivity125 through F5, menu load and fresh process.
Both child processes exit with code zero.

Eight selected captures were reviewed: cold TPV/overhead, Czech F11, actual Eye,
menu/fresh Eye, Czech pause footer and resumed TPV. The text is readable at the
normal 960×640 capture size. This does not claim injected OS mouse events or
complete camera/accessibility/presentation parity. The 212.67 simulated seconds
take 16.02 seconds of command time (about13×); audio and FPS remain unqualified.
The earlier `1796133348425-36140` recovery failure is preserved. Its optional
facade readiness improved coarse→fine; the repaired observer retains exact
game/progress/tickets/resources while permitting only that improvement.
