# December 19 Rust city integration

Local Windows preview based on the main changes through 7a00574d9. Use the
19 December 13:53:33 UTC Prague survey. Keep earlier data and profiles separate.
This is a city preview. The release and qualification criteria still apply.

## Rebuilding the city inputs

* Use the original survey with scripts/rust-generate-stations.mjs. Its output
  is compiled into the native build. Preserve the matching railGrades.json.
* Run node scripts/rust-survey-lanes.mjs ORIGINAL --stage STAGE against an
  unused directory. Run node scripts/rust-december-crossings.mjs STAGE once
  on that copy before running node scripts/rust-prepare-passages.mjs --all
  --data STAGE --out STAGE. Check for 685 successful passage records.
* Regenerate the city service and stop banks against that same survey.
  The Windows packager checks the new bank hashes, counts and sign catalogue.
  Keep the original RGBA street-setts.webp for the joint mask.

## Still open

* Check station navigation and passenger height on raised platforms. The
  rendered platform surface does not provide a separate collision surface.
* Compare joined rails, tunnel entrances and approaches at Vinohrady and the
  main station. Rail grades and station meshes cover part of the upstream work.
* Reproduce the reported stutter separately. The fixed-step catch-up change
  follows main and has not been shown to fix stalls.
