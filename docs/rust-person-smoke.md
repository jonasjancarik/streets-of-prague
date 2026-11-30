# Ordinary person/car smoke helper

`scripts/rust-smoke-person.mjs` exports
`perch({ call, step, mark, shot })` for the existing owned native traffic smoke.
It starts no process, renderer, GPU job, data server or evidence directory. The
integration harness retains its existing game lock, isolated save profile,
readiness, logs/captures and cleanup. Root owns adding its selection flag.

Required state: ordinary scripted on-foot play beside the original parked hatch,
Physical handling, actual streamed support, `--crowd` with the installed person
pass, and `s.crowd.person_contacts` status. Do not combine this initial scenario
with the occupied-car impact test. `step(input)` means one actual 1/60-second
native Step. `shot(name, view)` can use the existing idle-settle capture helper.
NPC visibility checks must use the actual camera/frustum; walking round the
hatch does not promise that every civilian stays visible.

The helper reads the serialized hatch dimensions/cabin and current body pose,
checks real native surface/body-stencil samples at its target points, then uses
ordinary movement controls to walk round four clear corners. It approaches the
cabin from the parked side, sends one jump edge while moving onto it, requires
the actual Jump action and a substantial **perch** with carrier key 2, captures
third/eye/overhead, then walks off and requires perch/carrier release. It never
sends Place, Travel, Reset, actor spawn, force, velocity, animation or health
commands. TPV movement is projected into the current body's heading using the
source forward/backward/strafe speeds; view commands are normal player views.

The returned `{ state, receipt }` contains the ordinary walked route, start/end
poses/health, maximum perch, source carrier observation and bounded typed
contact mutations. Marks name each reached point and the perch/release. The
hatch must remain genuinely parked; a real actor displacing it or an unexpected
injury fails with actual state rather than resetting the scene to hide it.
Blocked/unready world samples or bounded control convergence failures likewise
report the actual point for root's live route iteration; no floor is flattened
or substituted.

This helper was syntax-checked only in the feature lane. The integration owner
must run the real owned GPU scene before reporting a playable pass. The first
expected route is the ordinary Zborovská spawn around the existing hatch; all
waypoints are relative to its actual pose rather than fixed player placement.

A later ordinary traffic crossing can use the established Zborovská waiting
point near `(-.7, -160)` reached by walking from this area, then time a run from
the pavement into a genuine approaching traffic body's side. Traffic is
expected to brake/avoid people, so a fast hit is not promised without live
iteration. A qualifying hit must show an actual PlayerKnock, health reduction
and increased `crowd.person_crashes`/PersonCrash producer output in the same
step; an avoided crossing is not injury qualification. No traffic actor may be
placed or impulsed to force it. Root's current first milestone is the bounded
parked-hatch walk/jump/perch/release above.
