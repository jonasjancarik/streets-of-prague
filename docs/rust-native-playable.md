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
`.codex-attachments/qualified-binaries/d68fccbe/sop-native.exe`,
`d68fccbe9dcaa443fc558cd88075b05030723e9a06223ed42f101cbd9e77b863`.
It launches the ordinary unmuted native window, with the integrated full content
profile, Physical handling and Rapier R1/R2. Cargo is not needed to play.

This delivery uses the existing checkout's assets. Keep `public/`, including
`public/data/praha_now`, `.codex-attachments/cache`, the R178 bus cache, and the
funicular and stop-bank caches in the preserved `rust-funicular-passenger` and
`rust-bus-stop-residency` worktrees. Exact paths and all launch arguments are in
`.codex-attachments/native-playable-build.json`. The executable alone is not a
standalone distributable.

On 9 December 2026, the optimized full-content check passed ordinary Start,
Return/Continue, fresh-process Continue, map-picked New and live New. It exercised
0.624 m of walking, timed Hatch entry, 3.374 m of Physical driving, steering,
braking, exit and a Source-compatible manual save. Reload checks verified exact
intended position and logical progress; all three owned processes exited cleanly.
Top-down, third-person and pedestrian-eye views were reviewed. A separate ordinary
unmuted launch passed Enter, F5 and normal window close, with 2,050 observed real
ticks, a manual slot and a Source-compatible exit autosave.

The earlier map-New coverage failure is fixed. A separate full-content parked
estate drive, GPU recovery and manual Source save passed; its save also restores
in a fresh native process with the intended position, clock, variant and progress.

Qualification covers short routes. Wider traversal, every vehicle interaction,
complete presentation/audio/services, other platforms, performance and release
gates remain open. A special scripted diagnostic reset still stalls during scene
retirement/readiness; its failed receipt is preserved. Full native parity remains
unfinished; browser work is deferred. No content, geometry, runtime guard or
resource limit was cut.

Evidence: [current ledger](rust-port-status.md),
[focused gameplay receipt](evidence/rust-rapier-praha-smoke/1796854146746-29376/result.json),
[estate restoration](evidence/rust-rapier-r2-smoke/1796853197758-38508/result.json)
and `.codex-attachments/r262-playable-batch/normal-launch-1/result.json`.
The previous optimized binary and launcher manifest remain preserved.
