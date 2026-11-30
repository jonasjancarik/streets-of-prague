# Source worker road enumeration

The bounded MVP stores road geometry in a sorted BTreeMap. That lookup alone
cannot reproduce the source `Object.keys(d.roads)` draw order, which matters to
raw antialiasing composition even when every road is painted black.

`sop_world::road_order::RoadOrder::decode_json` retains that order from original
or effective worker JSON before it enters a sorted lookup. Duplicate road names
keep their first insertion position; canonical array-index names are enumerated
numerically first, and ordinary names retain insertion order. The special
2^32-1 key remains an ordinary string. Geometry values are skipped, not reparsed
or replaced. `ordered` borrows the separately prepared typed geometry and refuses
changed/missing classes. It does not certify that geometry or its source revision.

Required object shape, 64 MiB decoded input, 128 unique names, 4,096 members and
128 UTF-8 bytes per accepted key bound the parser. Missing/null/array roads and
exhausted limits fail explicitly. Decompression/input ownership stays with the
caller; reserializing a sorted map is not a valid original-order producer.

The oracle executes the actual unchanged enumeration call from treeInstances.
All 274 cases match, covering every distinct road-key sequence in the three
installed maps plus duplicate, integer-index, Unicode, empty and special names.
The largest observed map sequence has eight names. Real-map fixtures retain
source metadata hashes while projecting only the names; they do not qualify
their geometry. Strict Clippy and shared Wasm compilation pass.

This closes the name-order helper gate for the tree/furniture land recipes.
The integration owner still needs to bind the same source bytes/revision to all
effective worker inputs, terrain/deck providers and publication. No native
world readiness, source override selection or complete city acceptance follows
from this order receipt alone.
