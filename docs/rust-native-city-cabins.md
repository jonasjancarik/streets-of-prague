# Native empty city-cabin ownership

The first admitted cabin family is actual Sedan/Default source profiles whose
variant ID is `sedan`, preserving the complete exact variant name and Physical
fields. Diesel/electric/emergency bodies, passengers and occupied theft remain
unavailable. A null variant is an explicit NativeProfile save/restore case;
natural source constructors refit to named variants and are never rewritten.

`CityVehicle::from_restored_four_wheel` validates the complete fresh body,
profile/doors, support and bounded #RRGGBB paint before charging the existing
body budget or allocating an ID. Saved scalar damage and validated dents/lamp
state stay on the actual Car. Runtime suspension/rollover/bridge/fatal state,
velocity and visual clocks are not admitted as save state.

Cabin vacancy is private provenance. Only the genuine restored-player producer
currently creates it; Traffic spawn and detach keep unknown occupancy even when
the body is loose or has no cycle rider Look. Splitting/joining a CityVehicle
preserves the original lease, paint, budget and provenance without allocation.
The provenance is retained privately while SELF owns the cabin, and follows the
same body back to loose ownership after a real player exit. No public vacancy
setter, driver deletion or fake Crowd evacuation exists. Actual tile parked-car
production remains a separate missing integration input.

`Game::take_seat()` is the common source transition used by existing timed seated
and internal quick paths. Hosts may use it only after admitting the real body,
owner, support and SELF resources. `interaction_plan_for_car` borrows a candidate
before ownership transfer and runs the same existing reach/door/level algorithm;
it never clones a Game, selects a different body or certifies resources.

The cold native adoption helper now uses the SAME real take_control/return-slot
primitive and Game::take_seat, setting phase Seated and retaining the qualified
SELF Look separately from NPC rider state. It requires the genuine original
Hatch cached pose, validates real target support/Physical readiness, and returns
the entire transfer unchanged on refusal. Four-wheel render refresh does not run
cycle lean/ride clocks, and four-wheel impacts cannot invoke cycle SELF ejection.

Timed entering/exiting reconciliation and same-slot return order follow in the
next small slice. Admission is not enabled by these CPU prerequisites alone. The planned
ordinary scenario starts from a genuine source-compatible named Sedan save,
quick cold seat, timed E exit, walking around it, timed E remount, a short Physical
drive, save/menu restore and GPU recovery. Default-launch parked Sedan admission
requires its actual parked producer. Existing source GetIn/interaction fixtures
remain the transition oracle; unknown occupancy, lease/budget and cancellation
checks protect this new host boundary.
