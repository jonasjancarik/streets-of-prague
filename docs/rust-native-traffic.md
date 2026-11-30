# Live ordinary traffic preview

The streamed native game can now run ordinary source traffic with retained shared
body geometry and actual native ground readiness. Player handling remains Physical
only. Traffic's lane controller is the source AI behavior, not another selectable
handling mode. This is an incomplete NativeKnownActors preview, not Stage 6 or
complete-city performance qualification.

From the repository root after a release build:

```powershell
./rust/target/release/sop-native.exe --stream --source-atmosphere --traffic --data public/data/ujezd_now --assets public --facade-cache .codex-attachments/cache/facade-directed-route
node scripts/rust-traffic-smoke.mjs --facade-cache=.codex-attachments/cache/facade-directed-route
```

The native coordinator consumes the real ordered tile graph receipts, existing
source spawn/controller logic and one shared 1,024-slot city identity allocator.
Foregound car/player and traffic circles are frozen before the controller step;
source movement reads current live car state. Population candidates are queried
only when a new sampler is actually needed. An unready or unsupported exact
candidate is retained without rerolling constructor randomness. Active cars keep
moving while that population batch waits.

Ground readiness is per actor. The coordinator checks the current point and eight
surrounding points within 8m before movement. A held car stops, brakes, preserves
its route, controller timers, identity and last actual support, and resumes when
the required data exists. Other ready cars continue. The host also requests
declared map tiles around actual and predicted traffic positions. Missing terrain
beyond the map does not become an invented floor or a silently deleted car.

Eight actual ordinary car body classes are prepared once from `cars.glb`, with
the source far-body part selection, paint masks, PART colors and underside.
The immutable CPU body bank is 995,408 bytes in the measured shipped asset. The
renderer retains static geometry, one 81,920-byte instance buffer and fixed CPU
packing scratch. Visible cars use 80-byte records and at most eight class draws;
there are no per-car GPU bindings or per-frame geometry/pipeline creation.
Visibility uses the actual draw camera and extent, including loading, captures
and GPU recovery. Foreground avatar and formed hatch remain separate detailed
assets. The current traffic bodies have no animated wheels, driver avatars,
dents, local lamps or full car-material fidelity.

The first live run failed when an AI car crossed the edge of the bounded map:
`docs/evidence/rust-traffic-smoke/1796053434427-27572/`. That failure is retained.
The independent readiness-hold repair then passed the live run in
`docs/evidence/rust-traffic-smoke/1796054645445-42596/`, executable SHA256
`577ccc0e45d1d6a63221d8ac38fbe53744f3503e27936ffa119a722ed1b7be75`.
All ten admitted city lifetimes moved; one later held at unavailable terrain while
the others continued. Actual TPV/eye captures submitted three city instances in
three class draws; overhead submitted one. Pause preserved poses/core state, and
actual device destruction/recreation retained IDs, state and body CPU ownership.
The inspected images show distant traffic; the closest natural car was about 74m
away, so this run does not prove a near-player stop or impact interaction.

At that checkpoint the next exact candidate was an unsupported bike, leaving ten
active cars of 46 requested. Full population, country terrain, signals, parked
city cars, pedestrians, trams, responders and furniture remain open. Traffic audio
and traffic/free-body impact integration remain separate work. Missing systems
are explicit in status and cannot count as a speed improvement. Source-global
randomness and full-source population parity are not claimed for interrupted
native readiness. Source saves preserve player progress rather than this running
city; restarting creates a new population as intended by that schema.
