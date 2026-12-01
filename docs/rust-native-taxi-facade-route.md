# Small authentic façade bundle for the completed Praha Taxi route

Observable goal: preserve the qualified start street, add actual source façade
detail around the real pickup, and replace representative coarse street walls
around the Karlovo dropoff for TPV and pedestrian eye review. This is four small
tile caches, not a fully detailed map or continuous façade coverage of the fare.
The normal-overhead/coarse-roof policy and unselected geometry remain unchanged.

Selection uses the actual successful receipt
`docs/evidence/rust-taxi-smoke/1796125081930-42948`, including the recorded native
pickup/dropoff body points. Its eight stored `taxi-directions*.json` files are
authenticated against the receipt; those full paths cover pickup only. Delivery
summaries and the actual terminal/capture coordinates select the endpoint. The
tool never fabricates a saved delivery polyline or new buildings/placements.

The original52_61 cache is copied byte-for-byte, SHA
`2256fa50bbf449c14787353e5d3fa4fc3bf8889aa9b3eafde65f0c9bb8bed047`.
The added source sites are:

| Tile | Actual selection point | Scope |
|---|---|---|
|51_62|(-4373.754129012653,2443.9683868738866)|Real pickup/cargo boundary|
|55_59|(-3322.0885337654313,1882.7321339345506)|Karlovo dropoff street|
|55_60|Same real dropoff point|North neighbor,47.94m to tile boundary|

The closest east neighbor56_59 was actually exported first. It selected zero
complete groups under the84m/budget/group policy, so it remains coarse and is
recorded as an unaccepted probe. No empty cache is installed as detail readiness.
That attempt is preserved beneath `attempts/`; only accepted files enter `tiles/`.

Each new tile uses the existing actual Source IPR/facade/sky/TIN pipeline,
24 source groups maximum and15.875MiB payload allowance, leaving metadata space
inside16MiB per encoded tile. Whole-parent integrity, source TIN constraints,
all material kinds and fallbacks remain unchanged. No Source guard is relaxed.
The bundle manifest pins the actual result, binary, map index, stored directions,
selection points, tool hashes and every cache's source/data/input provenance.

Prepare into a **fresh** local working directory; existing caches are refused as
output. `--plan-only` inspects selection/authentication without exporting:

```powershell
node scripts/rust-prepare-taxi-facades.mjs --receipt=docs/evidence/rust-taxi-smoke/1796125081930-42948 --data=public/data/praha_now --base-cache=.codex-attachments/cache/praha-facade-start-tin-v2 --out=.codex-attachments/cache/praha-taxi-facades-new
node scripts/check-rust-taxi-facades.mjs --data=public/data/praha_now --cache=.codex-attachments/cache/praha-taxi-facades-new
```

Final local artifact from this checkpoint:
`C:/Users/janca/projects/streets-of-prague/.claude/worktrees/rust-presentation/.codex-attachments/cache/praha-taxi-facades-v3`.
Its four loadable files total54052020B:

Root retains a hash-checked copy at
`.codex-attachments/cache/praha-taxi-facades-v3`, including the identical
`route-manifest.json` (`c1d92fdf96f095380f703c28c8a2a8e45a8ef3fa58c524f113c647cb6f53c942`).

|Tile|Bytes|Groups|Original parents|Primary triangles|SHA256|
|---|---:|---:|---:|---:|---|
|52_61|16776848|20|41|77609|`2256fa50bbf449c14787353e5d3fa4fc3bf8889aa9b3eafde65f0c9bb8bed047`|
|51_62|10483140|24|67|48461|`6ba708a2de3d03105ea822be1173689272ac21efe291ffd08b14502f6a2ff8b2`|
|55_59|13971504|24|79|64622|`eff8b1c6e4f0d0cf2fbbc1da263dad74cd8b25f715f5f0123890a7232045a04a`|
|55_60|12820528|24|68|59304|`1aa3792e137b94d908bd4066a3c91807048f4cc79fc054a36820a303bd26e179`|

`route-manifest.json` SHA256 is
`c1d92fdf96f095380f703c28c8a2a8e45a8ef3fa58c524f113c647cb6f53c942`.
All data stays ignored working output. Copy the four `tiles/*.facades.bin` files
and manifest into a fresh Root cache, or use this directory directly. Attempts
are diagnostic data and are not needed by the runtime. Old start and failed
preparation directories remain untouched.

The actual bundle/input/TIN authentication checker passes, including unchanged
base-cache bytes. The existing native CPU `facade_route_check` accepts all four
files' map/IPR/complete-parent geometry and existing stone/fallback application.
Its per-tile reports are retained locally as `native-cpu-checks.json`; decoded
cache owners total70713852B. This is not a complete world/streaming/GPU memory
or preparation-peak claim. Syntax and real-receipt selection/error checks pass.
No numerical corpus, game, browser, GPU or performance run was added.

Root's next scenario is the same ordinary genuine Praha fare, adding
`--facade-cache=<this-directory>` to the qualified observer. Review actual
`taxi-fare-completed-third`, `pedestrian-eye-empty-taxi`, fresh TPV/eye and normal
top at Karlovo, plus start and GPU recreation. Pickup detail can be reviewed
after real cargo admission if a practical additional capture is needed. Native
cache/error/draw counters must agree with the images; this CPU preparation does
not itself qualify visible materials, every façade family, or performance.

## Connected route checkpoint, 1 December

The frozen `3bef140a` executable completes the same genuine Praha fare with this
bundle at `docs/evidence/rust-taxi-smoke/1796126110942-27632`. It retains the exact
135 Kč outcome and progression across F5, menu/fresh reload and GPU recovery;
both owned processes exit cleanly. The run advances 21,249 unchanged fixed steps,
including 352.15 unpaused simulated seconds in 25.79 seconds of step-command
time, with no readiness yields. This is accelerated correctness, not FPS.

Eight relevant captures were reviewed: cold TPV, completed TPV/top, pedestrian
eye beside the empty Taxi, fresh TPV/selected Eye/top, and GPU-recreated TPV.
The genuine foot-eye view and normal overhead remain readable; the selected
occupied Eye view retains the documented chase fallback. Detailed windows,
wall bases and window boxes now appear along the Karlovo street and survive
fresh load/GPU recreation. Completion and foot-eye captures submit 11 and 16
atlas draws respectively, with no facade errors. Their actual retained owners
include the two destination tiles (24 groups / 79 and 68 parents); after GPU
recreation those two tiles submit 10 atlas draws.

The nearest east facade is still coarse, matching the zero-group probe. This
does not qualify continuous route coverage, a full nearby-person eye view,
every material family, audio, performance or any complete stage. The other nine
captures are retained but are not claimed as reviewed in this checkpoint.
