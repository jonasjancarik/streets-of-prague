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
`.codex-attachments/qualified-binaries/58b0637a/sop-native.exe`,
`58b0637a3175b435795e82cb4afc416699fa83c75fea308e035d7d9c7955a330`.
It launches the ordinary unmuted native window, with the integrated full content
profile, Physical handling and Rapier R1/R2. Cargo is not needed to play.

This delivery uses the existing checkout's assets. Keep `public/`, including
`public/data/praha_now`, `.codex-attachments/cache`, the R178 bus cache, and the
funicular and stop-bank caches in the preserved `rust-funicular-passenger` and
`rust-bus-stop-residency` worktrees. Exact paths and all launch arguments are in
`.codex-attachments/native-playable-build.json`. The executable alone is not a
standalone distributable.

On 12 December 2026, R299 passed a [462-step Windows check](evidence/rust-rapier-r2-smoke/1797031447462-17068/result.json).
The estate reversed 1.43 m with steering and braking. The player saved, exited,
re-entered the same vehicle, exited again, walked 0.58 m and saved on foot.
Return and fresh-process restoration passed. Both processes exited normally.
A separate ordinary FIFO run restored a Foot save at a different location from
the launch link, rendered the street in third person and completed 707 physics
steps. F5 and normal close produced Source-valid manual and automatic saves.
The receipt is in `.codex-attachments/r299-playable-batch/normal-oldlink-1/result.json`.

An earlier attempt to reverse after re-entry ended with net forward motion.
The successful check drove before re-entry. Long routes, all vehicle families,
audio, performance, platform coverage and release readiness remain open.
Use a separate profile for damaged or newer-format saves. This binary predates
the recovery change in the [current ledger](rust-port-status.md).

R262 remains available with its original manifest in
`.codex-attachments/native-playable-build-r262.json`.
