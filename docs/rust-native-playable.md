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
window normally to save and quit. Keep the same profile when relaunching.

The launcher verifies the frozen executable's SHA-256 before running it:
`.codex-attachments/qualified-binaries/6b7b08c0/sop-native.exe`,
`6b7b08c06f6ea34c4341fcc02161a339ba1d8eacddd5208323ae624313f2f856`.
It launches the ordinary unmuted native window, with the integrated full content
profile, Physical handling and Rapier R1/R2. Cargo is not needed to play.

R310 loads the surveyed map from `.codex-attachments/r310-native/praha_now`.
Keep that folder (about 1.15 GB) alongside the executable and banks.
This delivery uses the existing checkout's assets. Keep `public/`, including
`public/data/praha_now`, `.codex-attachments/cache`, the R178 bus cache, and the
funicular and stop-bank caches in the preserved `rust-funicular-passenger` and
`rust-bus-stop-residency` worktrees. Exact paths and all launch arguments are in
`.codex-attachments/native-playable-build.json`. The executable alone is not a
standalone distributable.

## Save recovery

If a save cannot be read, the start menu may describe it as an earlier version
even when it comes from a newer build. Before replacing an unreadable slot or
clearing an unreadable autosave for New Game, R309 keeps the original bytes in
a `recovered-save-*.json` file in the profile. These files stay outside the
Saved Games list. Keep them for a compatible version. Recovery requires hard
links. If the link cannot be made, the operation fails and leaves the slot intact.
Explicitly deleting a slot does not create a recovery file.

## Windows checks on 12 December 2026

R310 passed a [657-step driving and persistence check](evidence/rust-rapier-r2-smoke/1797065833554-5252/result.json).
The estate reversed 1.41 m with steering and braking. The player saved, exited,
re-entered the same vehicle, exited again, walked 0.58 m and saved on foot.
Return and fresh-process restoration passed. The version 1 test record
upgraded to version 2 and preserved unknown dent fields through re-entry.

The earlier R309 [starter bicycle check](evidence/rust-rapier-r2-smoke/1797063313824-15896/result.json)
covered the walk to the bike, mounting, a short ride, braking and dismount.
The same bike returned to the street. The game saved while mounted and on
foot, then restored the on-foot save in a fresh process. Both street views
used the chase camera while mounted.

Two ordinary R310 FIFO runs (1,847 and 661 steps) passed Start Game, F5, normal close and fresh Continue.
They preserved a newer autosave byte for byte and left a damaged manual slot
untouched. See `.codex-attachments/r310-playable-batch/` under `future-save-1`
and `resume-save-1`. The [ledger](rust-port-status.md) records remaining work,
including wider traversal, vehicle coverage, audio, performance and release checks.

The previous manifest is `.codex-attachments/native-playable-build-r309.json`.
