# Courier mission integration

The next ordinary family is `JOBS.courier` (`src/jobs.ts:81–119`). This document
records its integration contracts, not live mission admission.

## Shared carried and ground bags

`sop_core::driving::cycle::bags` owns the bounded source ground list plus the
source `Bags.carried` / private parcel overlay (`src/bags.ts`). `Carried::default`
has neither. `carry` changes the carried colour; `carry_parcel` changes only the
overlay. `back()` selects orange while the overlay is on, otherwise the carried
colour. They share the original one list, insertion order, monotonically allocated
bag IDs and graph-budget allocation. Neither is an actor or a collider.

`BagColour::Courier(CourierColour)` retains the three original courier colours;
`BagColour::Parcel` is exactly `#f2a51a`. String serde and `as_str` preserve those
source values. `Car::courier` / `CourierColour` remain the genuine three vehicle
box colours: an orange mission bag does not authorize an unsupported orange
cycle model.

`Bags::near(point, radius)` uses strict distance and first-insertion ties.
`take(id, &mut Carried)` removes the actual same ground object before carrying
its colour. `put_down(&mut Carried, point, heading, height)` performs the genuine
ground drop before clearing carried state. Its lower-level `Carried::put_down`
requires a fallible real drop consumer; refusal keeps the carried object. A
parcel overlay remains visible when an underlying carried bag is put down,
matching source `showBack`. No independent mission bag list or timer is added.

Actual native admission still requires all four Ground and Foot meshes, the real
walker-body attachment, and source ordinary E take/put-down priority. Missing
presentation/drop consumers cannot be replaced by success or an invented ID.
The shared list's existing 128-object bound/lifetime/height rules remain in force.

## Planned classic job boundary

The classic source path chooses pickup 120–500 m away and delivery 350–1200 m
from it using the complete ordered Places/Picker/shared RNG. Its two `goTo`
steps require distance at most 12 m and, if occupied, actual car speed at most
1.2 m/s. Pickup carries orange and delivery clears it; stop/failure performs
the source begun-step cleanup through the same shared owner. Payment is the
source rounded-ten base90 +220/km over distance×1.3, a rounded-ten half-pay bonus,
and the existing timed-spare completion rule. Wallet precedes progress and
Standing (couriers+4, rival taxis−2). These contracts do not authorize a second
mission scheduler, movement owner, boarding rule or reward producer.

Startup pedestrian Eye has a different genuine source branch:
`footCourier.courierWalk` and `handParcel` with real sender/recipient people and
ordinary E exchange. That branch must report unavailable until its actual
route/access/contact inputs and consumers exist. It must not be silently
substituted with classic destinations. Classic acceptance also remains closed
until the real carry/ground/interaction consumers are installed.

## Shared scheduler capability

The existing Core scheduler retains its public legacy Taxi constructor and
fixtures. `enable_classic_courier_after_stop(actual_done)` adds the manual
classic family to that **same** stopped owner; `Plan::family()` identifies the
real recipe. `courier_done()` is distinct from existing `Progress.done` (Taxi),
while failed/earned remain the source shared totals. A genuine completion emits
`CourierDone {paid,courier_rep:4}` after the same synchronous Wallet boundary;
Taxi still emits its original event and retains repeat4 behavior. Courier has
no `again` offer. Its host supplies actual classic-mode proof, Standing, carry
tick and begun-step cleanup; missing consumers are typed Unready.

Ordinary J uses the Source no-needs definition order. Unported Tour/Fetch/Wreck/
Getaway are never skipped to generate another Courier plan: a request selecting
one of them refuses before executing that request. This is an explicit native
admission boundary, not a claim that those source definitions are absent. The
unprompted free-time branch remains separate until its genuine police stars and
complete source done-counter inputs exist; enabling manual Courier does not
fabricate zero stars or reset the existing Taxi auto/repeat clocks.
