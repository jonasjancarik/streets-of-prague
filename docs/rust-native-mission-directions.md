# Read-only native mission directions

`native_mission_route::query(&Navigation, &Coverage, Driver, [x, y]) -> Reply`
uses the installed native `DriveGraph` and existing Core `routing::find_way`.
The host derives `Driver` from the actual occupied car and returns the reply as
`drive_route` alongside normal status for `{op:"drive_route",x,y}`. It declares
the new child module; this slice does not edit Main or the shared command enum.
`navigation.status().revision` identifies the same immutable query snapshot.

The tagged reply is `ready`, `missing`, `outside`, `no_route` or `error`, always
with `revision`. Ready adds `from:[x,y,h]`, `goal:[x,y]`, `reached`, endpoint
`gap`, `length`, `points`, cumulative `stations`, `levels`, `turns` and ordered
`edges:{id,serial,speed,bridge,tunnel,level}`. Partial Source routes retain
`reached:false` and their real gap. They are not usable pickup directions merely
because a polyline exists. Outside means a requested endpoint or authored route
point is outside actual map coverage; no collision-ready corridor is promised.

Source candidate order and duplicate references are preserved through the actual
30m start and 200m destination `Navigation::near` callbacks. A missing receipt or
provider error is latched and discards any provisional Source result, including
no-route, because the Source callback itself cannot return `Result`. Querying
does not demand tiles, move an actor, advance time, draw RNG or retain a separate
route cache. Revision changes fail before publication.

Bounds are 8,192 path points, 1,024 edges, 16,384 candidate references per callback,
256KiB aggregate label bytes and 2MiB serialized reply bytes. Core search is capped
at 8,192 nodes, 16,384 heap entries, 4MiB scratch, 1,024 route-plan entries and
4,096 transitions, charged through the existing graph budget. Its existing
reservation formula permits 10,490,368 logical bytes with the current 16,384
edge-point cap; no graph allowance is increased. Callback reference vectors are
separately bounded to 128KiB and the nearby tile arena to 4,096 entries. The
actual `DriveWay` and its leases survive only until response serialization; a
counting writer enforces the output cap without an encoded-byte allocation.
The bounded reply is held inline rather than adding heap indirection just to
shrink its stack representation.

Focused CPU checks use the existing executed Source routing fixture and actual
native tile receipts to cover source order/geometry, missing and disconnected
graphs, explicit outside/no-route/invalid inputs, output bounds and lease release:

```powershell
./scripts/rust.ps1 test -p sop-native --test native_mission_route --locked --offline
./scripts/rust.ps1 clippy -p sop-native --test native_mission_route --locked --offline -- -D warnings
```

This is directions and test-driver support, not runtime autopilot, live fare
qualification or a new movement owner. The first observable use is an ordinary
Physical drive into the unchanged Source 110m pickup visibility region. The
existing offer/brief/give-up observer cannot spawn a waiting passenger by staying
120–450m away at the starting Taxi. Full pickup, delivery and payment remain a
subsequent practical checkpoint.
