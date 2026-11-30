# Effective source inputs for streamed sound geometry

Streamed tile workers now prepare source footing and passage geometry from the
complete original JSON, before its lossy render/collision DTO discards fields.
This result has its own readiness/error, alongside navigation and rendering.
Its retained allocations count toward the tile CPU budget. No query rebuilds
polygons or retains references into retired tiles.

The native default profile explicitly has bridge preview disabled. A map-wide
`TileSources` owner reads the actual landmark manifest once and retains only
ordered Hus selection evidence: tile membership and the source arithmetic
centroid. Source `make` first selects landmarks by tile, then the first `hus`,
then finds the park whose hole contains that centroid. Unaffected tiles receive
checked evidence. An affected tile reports `effective Hus lawn polygon difference
is not ready`; the unported polygon difference is not silently skipped.

`AssetSource::read_optional` defaults to preserving all errors. The native host
recognizes only a real local NotFound or HTTP 404 as absent. The tracked wrapper
preserves this distinction. A missing optional manifest positively selects the
source empty list. Transport, permission and malformed-manifest failures leave
effective input readiness unknown while collision/coarse rendering continue.
The source browser loader has a broader catch-to-empty policy; native preserves
the failure rather than publishing unsupported hard-ground evidence. Auxiliary
retry within the running map, affected-Hus transformation and enabled bridge
preview profiles remain explicit integration gates.

Manifest admission caps input at 4 MiB, nesting at 32, containers at 65,536,
records/tile references at 4,096 and Hus records at 16. Source order is retained;
noncanonical tile keys, empty/invalid Hus rings and nonfinite coordinates reject.
The shared context is counted once, including its Arc counters; individual tile
sound payloads are charged separately. Read-only native `surface` responses now
report preparation, footing/support and passage results independently. Status,
captures and diagnostic metadata expose retained bytes and named preparation
errors. Passage presence alone does not qualify roofs, shelter or reflections.

## Executed checks

Six actual-source selection/identity cases cover real Centrum/Újezd captures,
the actual Hus `8_8` tile and synthetic matching/nonmatching holes. Two world
tests exercise unknown, malformed and bounded inputs. The real streamed-tile
builder also checks absent-context refusal, qualified preparation, allocation
accounting and shared context identity. A real loopback native asset test proves
404 versus 503 behavior and preserves local path rejection.

The extended native navigation scene compares real Újezd footing and passage
probes with the actual source fixtures, while one graph tile deliberately fails.
All 20 coarse tiles retain independent sound readiness: 2,440,928 sound payload
bytes plus the 48-byte empty-selection context. Travel retires them and return
rebuilds them. In a separate isolated `--source-failure` run, an HTTP 503 leaves
all sound tiles explicitly unready while the same collision/render/navigation
fault and walking/reload checks pass. Unique control ports prevent test processes
from accepting another run's status. These are muted correctness scenes, not
device audio or performance measurements.

Native/world strict Clippy, shared Wasm and focused tests pass. Actual FPV gait
contacts, previous-shelter latch, complete roof/exposure data, passage reflections,
wet/snow audio integration and full Stage 8 acceptance remain open.

Subsequent [native FPV producers](rust-native-footfalls.md) now consume the typed
worker footing and preserve the previous-shelter latch. Complete roof/exposure,
affected transforms and covered-passage acceptance remain gates.
