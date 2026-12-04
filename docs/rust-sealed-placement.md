# Sealed Source placement queries

Source mission callbacks and Refuse run after the sole R2 solve, before its
contact receipts are consumed. The ordinary pre-solve placement API correctly
rejects that pending state. Post-solve callbacks now use a separate borrowed
`SealedPlacement` capability authenticated by the exact Scene epoch and solved
sequence. Main captures it through the existing bridge-owned Physics RefCell.
The ordinary pending guard and Source constructor/search rules remain unchanged.

The capability queries current accepted Scene geometry without installing,
stepping, acknowledging or consuming anything. Both APIs share the same actual
canonical chassis, current body-relative collider transform, whole-region ticket
checks and shallow-underbody support predicate. Sealed queries additionally
cover current peer linear/angular sweeps for the remaining tick. PlayerAir uses
its authenticated physical hull rather than treating its query-only cylinder
as an empty sensor. Other nonphysical sensors remain excluded.

There is no persistent owner, actor, shape, clock, table or budget increase.
Both capability records are borrowed stack values. Missing geometry remains
unready; callers retain their existing resource, constructor and phase ownership.
The API does not certify Ground, pictures, identity capacity or unpublished
Source actors; hosts still own those prerequisites and real-car clearance.

## Focused evidence

Against immutable R51 source5d9573c2 dependencies, production Native strict
metadata and the actual Home Source2_1 Scene check pass. Source's unchanged
`mission_car::place` search finds clear supported geography near
[-2.956854,-189.656854]; the earlier proposed point has real ground penetration
and is rejected. No geometry, height or0.01m ordinary support tolerance changed.

The same one-step Scene verifies occupied geometry, actual peer sweeps, missing
neighbor geometry, repeated read-only queries, wrong epoch/sequence and reuse
after acknowledgement. Its step, body/collider counts, pending contacts and
readbacks remain unchanged by querying. A second real solve rejects the first
stamp. Local source/args/logs and the failed point receipts remain in the owned
worktree's ignored `.codex-attachments`; no GPU/game or release build ran here.

Root qualifies the existing Wreck/Fetch fallback in its next combined gameplay
candidate. Refuse consumes this same API; its staged actual constructor and
one-tick physical birth policy remain a separate in-progress feature.
