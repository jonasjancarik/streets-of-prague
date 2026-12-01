Real Újezd tile 2_1, data built 2026-11-25T01:06:14Z; compact index/tile metadata
and unchanged compressed height/IPR payloads. Regenerate from local map data with
`node rust/tests/extract-fixture.mjs`. Golden values use the reference TypeScript
height decoder and tile binary validator; IPR positions follow `src/tileWorker.ts`.
SHA-256 hashes and source revision are in `golden.json`.

Datový podklad © [IPR Praha](https://geoportalpraha.cz/data-a-sluzby/clanky-a-projekty/3D-model),
CC BY. Terrain attribution: [IPR Praha](https://geoportalpraha.cz/), CC BY 4.0;
see the repository README credits and `pipeline/ipr_buildings.py`,
`pipeline/ipr_terrain.py` for processing provenance. These are test fixtures,
not a distribution of the full map. Heights retain labels; material bytes remain
in the IPR payload. Stage 1 renders the height lattice and source triangle colours;
terrace/step/TIN topology and facade materials are later stages.

The cold parking-input check retains the complete original tile2_2 JSON as
2_2.parking-source.json.gz (149,850 decoded bytes, SHA-256 cb71ddd0922872b2de9b33c6f55fca3259cfc76a1657fca29c98e197b6821517)
and its original index as parking-index.json. It checks ordered15lots,15sections,
6rails, empty drives/passages, bounded parsing and owner retirement. These raw
fields do not certify parked-car placements or complete obstacle inputs.
