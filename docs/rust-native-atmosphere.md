# Native source atmosphere profile

`--stream --source-atmosphere` selects `BaseLightingAtmosphereNoPost` and implies
`--source-lighting`. This explicit partial profile uses the source High view
distance of 400 and source `MIST.haze=.06`; it does not select or qualify every
High setting. The existing base-lighting profile remains independently available.

The host samples one source sky frame from its actual progression clock, season,
weather, current view and monotonic elapsed time. Street views show the dome with
the source 300 sky height; overhead hides it and uses the actual camera height.
Each window/capture packet uses that target's physical extent, actual camera and
inverse projection/world matrices. Fog affects the prepared source 3D families;
one output grade follows HDR scene rendering, with the display HUD afterward.

Canonical asset decoding waits for the actual device dimension limit. Its exact
encoded/output hashes and allocation gate are described in
[sky admission](rust-sky-admission.md). The 2760-wide bank is explicitly rejected
under the Portable 2048 cap rather than resized. The immutable decoded atlas is
retained by the application across GPU recreation; a stale renderer generation
cannot discard its sole CPU owner. Source uniforms and texture bindings are
retained rather than rebuilt on view changes.

Named status/profiler resource counters report 304 atmosphere uniform bytes,
17,839,936 atmosphere texture bytes, 17,774,400 canonical CPU bytes and 1,368,848
encoded CPU bytes. Renderer aggregate counters already include GPU allocations;
the named components must not be added to that aggregate a second time. Window
and capture HDR targets are separately owned and accounted for.

The [focused device harness](rust-atmosphere-gpu-check.md) passed on RTX 5060 Ti,
Vulkan driver 621.40, using two fresh devices, two UNORM output formats, forty
background and three full-fog observations per device. The maximum encoded-byte
error was zero against independently executed actual source callbacks. Invalid
owners, readiness, camera, extent, stale resources and replacement calls were
rejected; streaming uploads preserved installed family generations.

The separate 256-seed star probe had 64 exact seed mismatches on each device,
maximum error .00390625 and no threshold classification changes in that sample.
Stars remain unqualified: neither that sample nor the continuous-color tolerance
establishes all directions or source sphere interpolation. Transparent glazing
fog across all families, full scene visuals, lighting effects, lamps, shadows, AO and postFX remain
separate gates. Correctness runs allow overlapping CPU builds and establish no
native performance result; GPU timing qualification remains false.

The selected actual hatch's transparent fog/blend closure now also passes 96
readbacks over six near/partial/full-fog views in both UNORM formats. The maximum
encoded error was one byte; actual pane ordering, cabin underlay and source blend
state are checked independently. See [hatch glazing](rust-hatch-glazing-check.md)
for its bounded coverage and remaining complete-material gates.

Optional `--metrics-out` with GPU diagnostics now submits source-profile timings
using the actual application frame ID. Source samples are serialized separately
from legacy scene/HUD samples, with whole HDR and output-plus-HUD durations. Both
streams share the original 216,000-sample retention cap. The device correctness
check passed ring saturation, skip, tag isolation and exact draining on two fresh
devices. `rust-avatar-smoke.mjs --source-atmosphere --timing` also passed 2,658
sample-to-submitted-frame associations, with no legacy-labelled source sample.
Two additional fresh terminal devices exercised real destruction paths: a
map-after-destroy callback returned an actual mapping error, and destroying an
already submitted source frame produced an unreadable mapped range. Each retired
one failed slot, cleared pending state and emitted no sample or validation error.
Successful slots also passed reuse. This checks the RTX/Vulkan cleanup paths;
the reports retain unqualified performance flags and these diagnostic values
are not a measured city performance baseline.

Reproduce the host correctness checks, one native instance at a time:

```powershell
node scripts/rust-avatar-smoke.mjs --source-atmosphere
node scripts/rust-avatar-smoke.mjs --source-atmosphere --lifecycle
```

The host passed 2,581 actual control steps and 12 captures: walking, jumping,
boarding, driving, exiting, idle phone animation and pause. Overhead, TPV and
eye captures were inspected. The dawn scene remains dark without source lamps;
no exposure adjustment hides that missing family. Resize, minimize/restore,
suspend/resume and full GPU recreation also passed. Evidence is local under
`docs/evidence/rust-stage8/atmosphere-native/`.
