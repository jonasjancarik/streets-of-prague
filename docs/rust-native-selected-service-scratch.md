# Native global service scratch and metadata progress

R159b's real all-service case retained100,406,403B of134,217,728B Graph.
Its32MiB metadata worker left256,893B for the separately authenticated MapIndex
pin, so admission correctly refused. The failed receipt remains unchanged.

The Native global role implementation already retains complete real coarse
rows and at most48 full selected rows in each role picture. Its old shared
`Packets` scratch still reserved1024 full `AvatarDrawPacket` tuples. Native
Medical/Fire/Refuse now compose their retained role pictures directly; this
scratch is reused/cleared, with its old full push path used by browser and
historical callers. Those1024 constructors and semantics remain available.

Native Main now uses the48-row constructor only when the actual global selector
belongs to the current canonical MapIndex, FigureKit model and Graph budget.
The scratch retains the current DriveGraph identity. Before that selector is
ready, Source allocates an empty pending scratch and passes empty full claims:
every real role figure uses its genuine coarse representation. Police receives
the same pending/accepted selection. No unselected full packet is published.

Global selection validates unique full IDs and selected count plus foreground
at most48 before admission. Reserved role priority occupies those same keys;
it creates no extra scratch rows. Existing selection/held-picture ordering is
unchanged. Refused candidate allocation keeps the previous scratch and accepted
role picture. New credit is reserved before allocating candidate rows, and old
rows drop before their old Graph loan. No payload credit is shrunk or relabelled.

The exact retained saving is
`(1024-48)*sizeof((CityActorId,AvatarDrawPacket))`; no body, actor, coarse-row,
GPU pose-bank, metadata worker, MapIndex pin or global budget is cut.

Focused existing Native filters:

- `native_service_packets::source_room_tests::actual_global_selected_room_funds_overlap_and_preserves_pending_on_refusal`
- `navigation::fire_budget_tests::actual_all_services_metadata_query_and_birth_credit_coexist` (ignored real-data case; now constructs the same Source scratch from the actual CycleView selector)
- Existing global priority/foreground and actual role-picture recovery cases.

Parser/source checks are local. Rust execution, whole all-service progress and
ordinary device acceptance remain Root checks; this document claims no pass.
