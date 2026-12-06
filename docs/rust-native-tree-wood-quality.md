# Source street-tree wood detail

Native standing trees now consume the cached `Effective.street.tree_wood` from
the existing Source `graphicsCustom.street` choice. `lowest`/`low` use 0.5,
`medium` uses 0.75, and `high`/`ultra`/`max` use 1. This is one consumer of the
Source street tier, not a new preference or a tree-only slider. Whole StreetTier,
presets and Auto remain gated by their other required consumers.

`scripts/rust-generate-standing-tree-wood.mjs` runs the actual pinned three r187
`streetTreeGeometry(5,9,3,detail)` and `(9,13,3,detail)` constructors. The separate
authenticated bank contains exactly four additional tessellations. Its descriptor
records normalized Source/generator hashes and ordered bounds/ranges. The old
`standing-trees-v1` asset, decoder, ten kinds, Source placements, 128-byte poses,
RNG, wind attributes and physical geometry remain unchanged. High uses that
original geometry. No tree, foliage card, actor or collision population is cut.

The common retained draw selects the kind4/5 vertex/index bank before drawing
the same accepted instance ranges. Main, sun, wet-street Mirror and cube-probe
passes therefore agree. Existing Source lamp-caster exclusion is preserved.
Changing wood detail alone does not rebuild or upload poses; cached status still
records the newly accepted value. No shader, pipeline, texture or image policy
is added.

## Ownership and bounds

Additional GPU geometry is 5,166 × 108 + 12,732 × 4 = **608,856 bytes**.
Retained standing GPU allocation becomes **15,289,640 bytes**, below its unchanged
16 MiB guard. Complete cold upload becomes **5,502,868 bytes**, below the already
paid maximum once-per-render Queue allowance **8,388,672 bytes**. The static
standing carve in the SAME 512 MiB World ledger grows by the real 608,856 bytes;
no quota is raised. Recovery prepares one replacement after actual old-Gpu drop,
and the existing candidate/current/Queue ownership remains in force.

The canonical full new source is 155,634 encoded bytes, 610,235 raw bytes, and
608,856 retained decoded vertex/index bytes. Native prepays `COLD_BYTES` before
the new constructor runs: encoded + bounded raw + decoded + exact typed
PreparedWood/metadata/Vec/decoder/PaidWood/Arc headers + a 64 KiB codec-work bound.
The pinned flate2/miniz decoder has one boxed 32 KiB dictionary plus bounded
Huffman state; the authenticated gzip has no optional header. Metadata uses
borrowed strings and a fixed four-element array, with no flatten/owned map.
The worker owns the loan across cancellation, including detached blocking work.
Only after its decoder/raw/metadata temporaries drop does the SAME loan shrink
to actual retained capacities, encoded bytes, PaidWood and both Arc headers.

App and Gpu retain a paired geometry/loan owner. LoadedMvp prepays the exact
retained amount in the incoming Cache before publishing it or releasing the old
loan; failed publication drops only its own reservations. A late Ready event is
generation/suspend checked before adopting the geometry, and any needed current
Cache rebind is paid before adoption. Retained Renderer asset identity is checked.
An outstanding old task keeps its own old Cache until its real completion/drop.
Fixed Native and Renderer header deltas are included in existing admission.

## Focused validation and ordinary route

Source regeneration exactly reproduces the new bank; raw SHA-256 is
`c40e970956e32164a2754acaffe45572a3c2d9b5954a021a9f461dcb9a642be3`.
Nine owned Rust parsers, both Node parsers and source/invoice review pass.
Cargo typing, runtime tests, global cold fit and actual device appearance remain
pending the integration owner's combined gates. No performance gain is claimed.

Existing affected checks:

- World: `authenticated_source_wood_preserves_original_physical_bank`.
- Render: `actual_standing_lod_reuse_and_weak_retirement`, extended to prove all
  three wood values retain exact pose bytes/ranges and do not rebuild selection.
- App: `custom_from_is_source_json_stringify`, extended for all six Source street
  keys and opaque members.
- Existing `scripts/rust-standing-variants-smoke.mjs --tree-wood=low` (or `medium`,
  `high`) seeds only real Source preferences in its own profile, then follows the
  same ordinary Source shrub route, Eye/TPV/top, contact and paused GPU recovery.
  It asserts the accepted wood input and actual SAME-Cache retained owner. This
  is a controlled preference input, not a new gameplay API or completed tier UI.
