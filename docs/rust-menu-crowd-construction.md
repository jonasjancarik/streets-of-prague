# Native Source crowd construction on menu reload

R57b receipt `1796423302408-27132` completed initial 2400-person construction, moving/walking and GPU recovery, then reached only 1253/2400 on menu reload. Its last state had 24 fine pages and one loading 51_63 at generation 800, with 650,720,158 CPU bytes free and no source, cook or admission error. The old constructor required each randomly chosen edge's full region to become playable, generating unrelated full-page work while rebuilding a cold logical room.

Source `people.ts:160` constructs its full room synchronously against the currently loaded walk graph and grid. `add/place` uses that grid's actual indoor/missing-cell decisions. `tiles.ts` returns 255 where no tile is loaded. Source `main.ts:658` constructs Crowd, then attaches `crowd.road` at 662. Missing neighbor pages and a road callback are therefore not cold constructor prerequisites.

The runtime now freezes only the accepted CPU World/full-ticket membership in the existing prepaid 49-ticket owner, alongside the existing fixed topology. Constructor queries outside that membership are solid 255, and road is None. They borrow the actual CPU grid plus existing landmark/furniture overlays, independent of GPU upload state. Later unrelated completions cannot add membership. Foreign/retired tickets still refuse; the existing checked replacement witness remains required. If Graph credit suspends construction, this real cohort stays required until the constructor boundary.

Cold people are logical and held with height=None. No floor is fabricated and no live draw/body is published from those records. The existing initial scatter and live prepare path must reacquire real support/height before drawing or physics eligibility. Constructor completion releases only its query cohort, then starts the separate strict scatter support lifetime. Save/menu publication, old/new namespace ownership, private RNG commit and genuine Hatch-before-Bike order are unchanged. Correct Source indoor decisions may differ from the earlier Native bug; historical evidence is not relabeled.

No new retained fields, heap bank, Scene/body/pair/cache limit or roster reduction is introduced. Membership reuses the already paid49-ticket vector; the borrowed grid adapters are stack-only. The ordinary physical GroundView remains strict.

## Focused checks

Owner checks use a coherent own five-source metadata graph plus Native feature/default and affected test declarations, without Cargo, codegen/game links or GPU. Exact args/logs are ignored under `.codex-attachments/menu-crowd-completion`; metadata is below 150 MiB. Runtime/device execution remains Root-owned.

Warm the existing carriers only:

- `native_crowd_support`: `accepted_constructor_cohort_is_frozen_unknown_solid_and_never_promises_a_floor` (real Ujezd map membership, CPU-ticket/GPU-reset lifetime; explicit tiny payload fixture, not World geometry qualification).
- `native_crowd`: `cold_source_room_needs_no_neighbor_floor_and_cannot_publish_unsupported_people` (all 2400 logical constructors, no height query, stable completion/IDs, no unsupported poses, real support reacquisition).

Reuse `node scripts/rust-source-crowd-smoke.mjs --near-traffic-cache=FILE --binary=FILE`: genuine initial roster, movement/walk, GPU recovery, ordinary save and menu reload/new epoch. The existing scenario and timeout are unchanged; its source manifest now includes the actual constructor/grid files. New combined-device acceptance is open.
