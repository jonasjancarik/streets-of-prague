# Play the native build

From a PowerShell terminal in `C:\Users\janca\projects\streets-of-prague`:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\.codex-attachments\play-native.ps1
```

Choose **Start Game** with Enter. On subsequent launches, choose **Continue** to
restore the autosave. The launcher uses a separate player profile at
`.codex-attachments/native-player-profile`; qualification saves are separate.
To use another profile, append `-SaveDirectory C:\path\to\profile`.

Use WASD or the arrow keys to walk/drive, **E** to enter or exit a nearby vehicle,
**Space** to brake, **F5** to save, **P** to pause and **F1** for help. Close the
window normally to save and quit. Use **1** for third person, **2** for overhead and **3** for eye height. Keep the same profile when relaunching.

The launcher verifies the frozen executable's SHA-256 before running it:
`.codex-attachments/qualified-binaries/746d4e86/sop-native.exe`,
`746d4e86bafa9797826cbe756b5b569e7a0cc2d285c15e2f277eb673b56c97c6`.
It launches the ordinary unmuted native window, with the integrated full content
profile, Physical handling and Rapier R1/R2. Cargo is not needed to play.

This delivery uses the existing checkout's assets. Keep `public/`, including
`public/data/praha_now`, `.codex-attachments/cache`, the R178 bus cache, and the
funicular and stop-bank caches in the preserved `rust-funicular-passenger` and
`rust-bus-stop-residency` worktrees. Exact paths and all launch arguments are in
`.codex-attachments/native-playable-build.json`. The executable alone is not a
standalone distributable.

The R385 preview also requires the staged map at
`.codex-attachments/r312-native/praha_now`. It includes surveyed utility covers
and 17 prepared passage banks. Wider city traversal remains unqualified.
Loading can recur while stationary. Some bright spots on paving
and blurry textures on St Nicholas Church remain visible.

## Controls and closing

In Saved Games, use the D-pad or left stick to select a row and change
actions. A selects the highlighted action. Load and Delete need a second A
within three seconds. B backs out. The [controller and pointer run](evidence/rust-rapier-r2-smoke/1797086130483-31324/saved-controller.json)
checked software input and English and Czech prompts. Physical controllers
and vibration remain unverified.

On exit, the game can finish the current simulation step before saving. During
that wait, Escape cancels the exit. If you see EXIT NOT SAVED, let the game
finish loading, press F5 and wait for SAVED before closing again.

## Save recovery

If a save cannot be read, the start menu may describe it as an earlier version
even when it comes from a newer build. Before replacing an unreadable slot or
clearing an unreadable autosave for New Game, the game keeps the original bytes in
a `recovered-save-*.json` file in the profile. These files stay outside the
Saved Games list. Keep them for a compatible version. Recovery requires hard
links. If the link cannot be made, the operation fails and leaves the slot intact.
Explicitly deleting a slot does not create a recovery file.

## Windows checks on 13 December 2026

R385 passed the [staged wet drive](evidence/rust-rapier-r2-smoke/1797127532433-22160/result.json)
with device recovery, a save, menu reload and a fresh launch. In a separate
unmuted FIFO run, Continue loaded the same rainy street that stalled in
two earlier builds. F5 and Alt+F4 produced valid manual and automatic saves.
The window reported about 13 fps on the test PC.

The earlier [R383 walk by the Vltava](evidence/rust-rapier-r2-smoke/1797126072778-29192/result.json)
showed boat and bridge reflections. Some background sections were still
loading after recovery. One new-game link at the western end of Jiráskův
most left the walker stuck beneath the bridge. The previous manifest is
`.codex-attachments/native-playable-build-r380.json`.

## Earlier Windows checks on 13 December 2026

R380 passed a [wet-road driving and save check](evidence/rust-rapier-r2-smoke/1797122926158-30924/result.json).
The estate backed out, turned, reached 24 km/h and braked. The same paused
scene retained its spray after GPU recovery. The player saved the estate,
exited, walked, saved on foot and reloaded through the menu and a fresh process.

In a separate ordinary window, Continue loaded the on-foot rain save. F5 and
normal close wrote valid Source saves. The window showed about 12–13 fps
on the test PC. Surrounding scenery can still fill in after recovery.

In Graphics, use Left on Quality to open the quality page. Custom offers
Auto or a 2, 3, 4 or 6 GiB streaming target per pool. Required pages may
exceed that target. Available hardware memory still limits both pools.

The previous manifest is `.codex-attachments/native-playable-build-r339.json`.

## Earlier Windows checks on 12 December 2026

R339 passed a [462-step driving and persistence check](evidence/rust-rapier-r2-smoke/1797088014338-27348/result.json).
The estate reversed 1.35 m with steering and braking. The player saved, exited,
re-entered the same vehicle, exited again, walked 0.58 m and saved on foot.
Return and fresh-process restoration passed. The version 1 test record
upgraded to version 2 and preserved unknown dent fields through re-entry.

The R338 [Old Town Square check](evidence/rust-rapier-r2-smoke/1797086856603-7288/result.json)
covered five landmark owners, GPU recovery and fresh restoration on foot.
The paused eye-height captures matched exactly across device replacement in clear weather.

In the earlier R333 [night weather check](evidence/rust-rapier-r2-smoke/1797082152211-17836/result.json),
paused eye-level images matched after uploads finished in Rain and Snow. The
[storm run](evidence/rust-rapier-r2-smoke/1797082327161-32228/result.json)
preserved a lightning flash through recovery. Both runs used a copy of a saved
game with the clock set to 22:00 and were muted. Thunder remains unverified.

An earlier R309 [starter bicycle check](evidence/rust-rapier-r2-smoke/1797063313824-15896/result.json)
covered the walk to the bike, mounting, a short ride, braking and dismount.
The same bike returned to the street. The game saved while mounted and on
foot, then restored the on-foot save in a fresh process. Both street views
used the chase camera while mounted.

Start Game and Continue each saved and closed with one Alt+F4. The tests
preserved a newer autosave byte for byte and left a damaged manual slot
untouched. A separate shutdown during parking preparation completed the pending
step before saving. See .codex-attachments/r339-playable-batch/ under
future-save-1, continue-save-1 and parkexit-save-1. The [ledger](rust-port-status.md) records remaining work,
including wider traversal, vehicle coverage, audio, performance and release checks.
