# Source TreeEscape and retained trunk identity

The tree_escape module ports actual begin/hit/end, seeking and distanceToCarBody.
The shared full-live collision path now owns identity filtering/hit; it installs
no native registry. Source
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

Transient optional TreeEscape now belongs to Car (source saves omit it), with
actual player role and callback presence. CollideGrid captures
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

LiveMotionWorld replaces host-owned at_without_rim_live/outline_hit_live with
required raw_at_live and borrowed trunk_at_live, plus has_trunks. These report
actual callback presence; None means ready with no unique owner. Missing data is
Err(Unready), never a callback absence/empty map. The host prepares the full
movement/push-out footprint before mutation. Unexpected errors after admission
use the existing fatal Car gate, including after Physics/transient-state removal;
the caller cannot retry a partially advanced actor. Clean preflight errors leave
body and tree references untouched. Full APIs still refuse TwoWheel because its
complete live aftermath/provider contract is not admitted. Ordinary Physical
never creates, begins or ends TreeEscape. The existing partial adapters refuse
an owned tree state rather than silently ignore its filter; their older
non-Physical begin/end producer boundary remains explicitly partial.

update_player_in_world implies source Player. move_body_in_world now requires
Role::Player or Role::Other immediately after world. This is a real source mode
input, not inferred from render IDs or chassis. Other roles never consume the
retained escape and never apply player touch-driving damage reduction. Source
police/loose behavior is covered without adding their absent actor controllers.
The source outline iterator captures only copied pose/dimensions, so hit can
mutate Car-owned TreeEscape without a per-call Vec or a duplicate movement loop.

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

The separate trunk-motion oracle runs actual Car.move/collideGrid with actual
Grid over source stampTrunks data and actual retained TreeEscape states. All 228
cases / 61,690 ordered queries match body, impact, dents, full tree state and
per-query touched identity with zero observed numeric error. They include 1,440
trunk queries and 552 rim queries; fresh/retained/ignored/equal-shape identities,
absent callbacks, player/loose/police roles, player-only touch damage, upper and
undefined levels, freed raw cells with stale owners, ownerless overlaps/walls,
and clear/air/high/low rims. The query observations prove hit occurs before
gradient probes only and never on raw-clear, ignored or rim-open probes. This
qualifies shared collision ownership, not the absent native raster producer.
Both fixture inflations are capped at 16 MiB. A scoped allocator check covers
10,000 prepared full Car.move steps for each ignored/seeking state (20,000 total)
with zero allocations; loading/admission/registry/rim rendering are excluded.
