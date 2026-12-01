# Native carried and dropped bags

The native host now connects the shared Source `Bags.carried` owner to genuine
ordinary E selection, the existing dropped-bag list and retained rendering.
It is a prerequisite for classic Courier admission; this checkpoint does not
claim a live completed Courier job or reviewed bag appearance.

`NativeCycleContacts` uses the same bounded Core list and IDs for cycle drops,
pickup and put-down. E resolves bag/vehicle priority through the existing actual
body selector. Pickup removes the selected real bag before carrying its colour;
put-down requires ready finite ground 0.7 m ahead before clearing carried state.
A reachable vehicle keeps Source priority over put-down. Cycle box transfer while
carrying remains explicitly unavailable; `Car::courier` retains its three colours.

The [authentic picture bank](rust-source-bag-pictures.md) prepares four Ground
and four Foot meshes. One reserved carried instance follows the unscaled actual
walker body, including support/jump and flight harness transforms. It shares the
Source opaque Lambert pipeline and never receives an invented ground-bag ID.
Avatar size adjustment is removed from this child attachment because Source
already bakes SCALE into the bag geometry. The picture hides in an occupied car.
The subsequent [life-size unit repair](rust-native-bag-placement.md) also applies
the established street figure conversion to both carried and ground pictures.
Overhead retains Source enlargement; geometry bytes and real bag state stay intact.

The bank uses 25,920 GPU buffer bytes for eight meshes, 128 real ground poses and
one carried pose. Updates reuse fixed storage; ground updates preserve the
independent carried slot. An unchanged empty carried state performs no upload.
Cold preparation and renderer/scene/generation ownership remain required after
GPU recreation. The carried CPU owner stays with the application.

Diagnostics retain `cycles.contacts.bags` and add `cycles.carried_bag` with
`carried`, `parcel`, `back` and `interaction_ready`. Renderer status adds
`carried_visible` / `carried_colour`; ground colour counts now have four entries.
`capture_draw.carried_bag_draws` and `carried_bag_instances` are separate from
real ground-bag counts.

Four affected native carriers pass (33 cases, including shared fixture cases),
as do four renderer bag checks and strict native/render all-target Clippy. They
cover actual list take/drop ordering, unavailable-ground atomicity, vehicle/bag
priority, retained storage and invalid transforms. These CPU checks do not
qualify real in-game pickup/put-down, appearance, shadows, audio or performance.
The next integrated scenario must exercise the real orange Courier parcel,
ordinary E interactions, view changes and GPU recovery before live acceptance.
