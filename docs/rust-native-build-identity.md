# Native identity and published web version

In a streamed Native city, F1 → W → U opens the build identity panel. Its pointer
footer uses the same actions. Opening it makes no request. R explicitly checks
the existing `https://play.streetsofprague.com/version.json`; B explicitly opens
the published web game through the existing fixed-link launcher. W returns to
Web services, and F1/Esc/P restores the prior pause state. A failed launch leaves
the fixed URL visible.

This adapts `src/update.ts`'s version document and fifteen-minute interval. It
reports whether the published **web** build differs; it does not announce or
download a Native update. Source starts its check automatically, whereas Native
requires R. A check has one epoch/serial owner, cancellation on panel departure,
a 16 KiB response bound, a 12-second outer timeout and the existing Graph budget
loans (64 KiB retained UI state, 1 MiB request). Failure leaves offline play
available. Only `game` is required, so older Source documents remain compatible;
optional build/map metadata is typed and bounded. No save schema changes.

Cargo's Native build script records the source actually being compiled. It
embeds a bounded `sop-native-build/1` record, exposed by `--build-identity`,
`--version`, the panel and existing status/capture JSON. Source commit and dirty
state are self-reported build provenance, not reproducible-build verification.
Builds without Git or a stamp explicitly report unknown identity. Runtime never
reads the current checkout to infer an executable's source.

The Windows packager reads the exact supplied executable without running it.
It carries the authenticated canonical embedded record into the manifest,
checks a supplied source-commit claim against that record, and rechecks the
record during package verification. It keeps `sourceCommitVerified: false`.
Unstamped older binaries remain identified by their actual SHA-256; packaging
does not substitute the packager's checkout identity. Multiple, truncated or
noncanonical records refuse packaging. Corresponding-source archive, exact
linked-content review, legal review and release completion remain separate work.

Focused checks: `node --test scripts/rust-package-windows.test.mjs` passed
33 tests with 11 unavailable real-bank cases skipped. Its first sandbox run
could not create three local junction fixtures (EPERM); the same complete suite
then passed with workspace-local junction permission. Parser/type checks and
the affected Native tests are recorded in the return manifest. No live version
request, browser launch, Native executable or device test is claimed here.
The existing `scripts/rust-controls-help-check.mjs` now includes the ordinary
offline identity panel in its current language/pause/capture route. Its device
execution remains for Root's shared candidate; it makes no R/B request.
