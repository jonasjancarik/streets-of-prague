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
