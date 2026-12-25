# Native tests and screenshots

## Focused Rust checks

Choose the crate that owns the test. For a library use a filtered command
such as `cargo test --locked --release -p sop-physics --lib wheel` in
`rust/` when release dependencies are warm. On Windows,
`./scripts/rust.ps1` from the checkout root accepts the same arguments as
`cargo` and selects the local toolchain.

For a unit test in the native binary, from the checkout root run

```sh
node scripts/rust-worktree.mjs test-native-fast native_parking_registry
```

Replace the example with one or more test filters. After any fixture options,
arguments go to Rust's test harness. Check the count. A typo can select zero
tests. Omitting all filters runs all enabled tests in the binary.

Simple name filters for known vehicle light, parking, bridge and tram tests
trigger asset checks before the build queue. For other selections specify
`--fixtures=traffic,parking` before the filters. To repeat a known-good fixture
set across builds, record it once and use the same record for both runs.

```sh
node scripts/rust-test-assets.mjs --fixtures traffic,parking --record docs/evidence/inputs.json
node scripts/rust-worktree.mjs test-native-fast --expect=docs/evidence/inputs.json native_vehicle_lights native_parking_job
```

Check the paths printed by the verifier. `traffic` loads `cars.glb` from
`SOP_NATIVE_PUBLIC_ROOT`, while `parking` uses `SOP_NATIVE_PUBLIC`.
`ujezd`, `bridge` and `survey` read `SOP_TEST_UJEZD_DATA`, `SOP_SOURCE_DATA`
and `SOP_SURVEY_DATA` respectively. `tram` checks the hardcoded checkout
Prague index. A record checks selected inputs and sample tiles. Inspect
the actual loader for failures beyond those inputs.

- The first build still compiles the harness. Reuse the same target directory
  within the worktree. Sharing it across worktrees can link stale project code.
  Filtering reduces test execution but still compiles the selected target.
- These settings keep dependencies optimized and reduce optimization for
  `sop-native` only for this command. Run the relevant tests under normal
  release settings for final verification. Use a regular release game for
  screenshots and performance measurements.
- Reproduce a failure on the baseline with the same data before changing
  assertions. Record any fixture differences from live play.

## Batch native screenshots

Check the executable and assets before starting. `rust-look.mjs` may fall
back to the main checkout's release game if the worktree has no staged
binary. Use `--bin`, `--assets` and `--map` for explicit inputs. The map
directory contains `praha_now` and its banks. Check for per-build `public`
or `praha_now` folders beside binaries supplied in `--sets`.

After `node scripts/rust-worktree.mjs build` on Windows, this captures both
views in one load from the checkout root.

```sh
node scripts/rust-look.mjs --bin .night/sop-native.exe --out docs/evidence/borivojova --spots borivojova@14 --views eye,overhead --quality high --life
```

- Use `scripts/rust-look-spots.json` or `--at latitude,longitude,heading`
  with compass degrees. For street activity use `--life` and check that
  expected parked cars and traffic are present. Add `--trams` if relevant.
- For a day/night comparison use `--spots borivojova@14,borivojova@22`.
  Adding `--sets before=path/to/baseline.exe,after` uses that baseline and
  the selected `--bin` for the candidate. Two hours by two builds use all
  four allowed loads. More camera views in each load cost no extra launch.
  A `--tour` file can visit several places in one load.
- Consecutive runs can start as soon as the shared game queue, memory
  and reserved quiet periods permit. Benchmarks have priority. There is
  no fixed cooldown. The script checks the map and enabled model banks
  before joining the queue.
- Inspect warnings, missing tiles and the reported detailed fronts at street
  level. Exit code 3 flags incomplete fronts. Exclude incomplete views from
  comparisons. The expected wall count depends on the scene. The overhead
  capture skips the close-front wait. For streaming or LOD issues also
  observe an approach in motion.
- This runner uses scripted steps and a 20 Hz test render setting. Use the
  live native benchmark for frame times.
