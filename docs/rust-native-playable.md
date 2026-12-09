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
`.codex-attachments/qualified-binaries/0c5092b4/sop-native.exe`,
`0c5092b4ee7ad80ea8325a9c65a29e3f81f380d040bd9b0cf1cffcb419552707`.
It launches the ordinary unmuted native window, with the integrated full content
profile, Physical handling and Rapier R1/R2. Cargo is not needed to play.

This delivery uses the existing checkout's assets. Keep `public/`, including
`public/data/praha_now`, `.codex-attachments/cache`, the R178 bus cache, and the
funicular and stop-bank caches in the preserved `rust-funicular-passenger` and
`rust-bus-stop-residency` worktrees. Exact paths and all launch arguments are in
`.codex-attachments/native-playable-build.json`. The executable alone is not a
standalone distributable.

On 9 December 2026, the focused all-content check passed ordinary Start,
Return/Continue, fresh-process Continue, linked New and live New. It exercised
0.624 m of walking, timed Hatch entry, 3.123 m of Physical driving, steering,
braking, exit and a Source-compatible manual save. Reload checks verified exact
intended position and logical progress; all three owned processes exited cleanly.
Top-down, third-person and pedestrian-eye views were reviewed. A separate ordinary
unmuted launch passed Enter, F5 and normal window close, with 521 observed real
ticks, a manual slot and a Source-compatible exit autosave.

Qualification covers this linked starting area and short route. A separate New
test that relocates the start about 500 m north fails a genuine tram contact-shade
coverage check; that failed receipt is preserved. Wider map traversal, performance,
audible output, other platforms and the full port remain unfinished. No content,
geometry, runtime guard or resource limit was cut to obtain this milestone.

Evidence: [current ledger](rust-port-status.md),
[focused gameplay receipt](evidence/rust-rapier-praha-smoke/1796831784007-44552/result.json)
and `.codex-attachments/r254-playable-batch/normal-launch-2/result.json`.
