# Source TreeEscape and retained trunk identity

The standalone tree_escape module ports actual begin/hit/end, seeking and
distanceToCarBody. It installs no native registry or movement hooks. Source
ordinary Physical returns through physicalStep BEFORE TreeEscape begin/end;
fresh Physical cars never create or advance this controller. Existing escape
state can filter Physical collideGrid passively. Non-Physical player movement,
including Bike/Moto, owns begin/end around the same Car.move.

Trunk is an immutable budgeted Arc object with pointer identity. Equal geometry
from a new tile build is a distinct source object. All owned cells of one trunk
must share one handle. Source stampTrunks uses the raster-cell center and adds
the half-cell diagonal to radius; the rendered stem center is not a substitute.
Each object reserves one retained point and its actual inner/Arc-header bytes
from shared GraphBudget. Retiring a world entry cannot release memory still held
by ignored/tree/touched. The final actual drop releases it. World cell-map backing
storage and tile/frame leases remain separately budgeted producer responsibilities.
TreeEscape holds at most its three source references, with no registry/table.

Body::from_car reads current owned geometry and actual Support level, pinned to
source samples[0] across all 87 ordinary profiles plus Bike/Moto. It never looks
up a rectangle by nominal class. The rotated rectangle distance is exact source
math. Begin clears ignored at nonzero level or strict distance >radius+.15, clears
attempt on idle/direction change and resets touched. Hit preserves first contact
unless the incumbent tree is touched later. End uses cumulative .45 m displacement,
strict >.45 s contact gap and >=1 s hold; contact adoption precedes moved-reset.
Brief missed contacts still accumulate time. Ignored clears on begin, not end.
The actual controller direction is -1/0/1; malformed inputs fail without a partial
state mutation. Snapshot/ignored/seeking are read-only and retain real identities.

The next shared slice must keep transient optional TreeEscape on Car (source saves
omit it), with actual player role and callback presence. CollideGrid captures
ignored/seeking once, then evaluates raw occupancy -> ignored trunk identity ->
Physical rim open. Only surviving outline hits call trunkAt then hit before
gradient samples. Gradient/push-out probes never hit. Source overlaps/walls delete
unique ownership: raw blocking cells without a unique trunk stay solid. TreeFalls
can free raw cells without deleting trunkCells, making raw-clear short-circuit
essential. Source view.trunkAt uses exact level 0; nonzero/undefined level is known
none. Missing native tile/producer data is Unready, never inferred absence.
The integration owner supplies actual raster cells, source object aliasing, tree
fall changes, levels, tile replacement and prepared lifetimes. No ordinary Physical
unstuck controller, another handling mode or unsupported family is introduced.

The source exporter runs actual TreeEscape, actual distanceToCarBody, unchanged
AST stampTrunks with actual Geo/Grid, and actual Car.update in Physical-only mode.
Its bounded complete corpus contains 89 sample rectangles, 2,136 distances, 32
direct traces / 1,852 steps and 18 centered/off-center Car traces / 5,040 frames /
6,732 observed hooks. Replaying those actual hooks qualifies helper state/caller
arguments; it does not qualify native collision movement. All 1,680 ordinary
Physical frames have no TreeEscape/begin/end. These particular Car routes do not
activate hold; direct actual-class traces cover hold/gap/identity/reverse/clearance
boundaries explicitly. Every reference/state field matches with zero observed
numeric error. Actual source overlap/alias ownership cases are retained.

Budget tests cover retired data until final drop, distinct equal shapes, aliases
and clean limit/invalid rejection. A scoped allocator test runs 10,000 prepared
begin/hit/end/filter steps with zero heap allocations. Loading, object admission,
world mapping, native providers and rendering are outside that count. Fixture
inflation is capped at 16 MiB. Existing Physical/MVP data remains unchanged. No
native registry/admission, GPU measurement or Stage 5 completion is claimed.
