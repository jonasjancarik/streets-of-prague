# Source two-wheel traffic admission checkpoint

Traffic::admit_vehicle adds exact Bike/Moto constructors without changing the existing four-wheel-only admit/spawn APIs. The new readiness callback receives the genuine VehicleKind and optional CourierColour before constructor RNG or CityActorId allocation. A blocked candidate stays owned and retryable; no rerolls or population cuts occur. Heavy/police admission remains unchanged.

The actual Traffic.spawn reference covers 24 constructors: Bike/Moto, courier/no courier, summer/winter/default wardrobe and endpoint palette rolls. It executes the original TypeScript Car/Traffic/figures factories. Rust agrees on paint, courier, all Look fields, position, source route legs, cruise and random draw count. Paint precedes five randomLook draws; courierLook still consumes all five before overriding its shirt/trousers/sleeves. Route RNG follows, cruise is last. The shared Look mapper preserves the existing civilian source tests. Optional rider/box fields are omitted for old ordinary cars; source-flat chassis serialization is unchanged.

Source Traffic retreat applies only when !c.two. All other traffic motion continues through the existing route controller; this does not create FourWheel Physical state for a cycle and does not change selectable Physical handling.

**Native admission remains closed.** A frame mesh alone is insufficient: real rider frame/Look/animation, common capsule/impulse/contact, source ejection with reserved Crowd slots, and courier bag drop must be connected first. This core checkpoint neither activates native cycles nor claims full population qualification. The existing FourWheel-only host keeps its original unsupported-candidate gate.

Checks: traffic unit tests (including unchanged source four-wheel traces/admission boundaries), civilian Crowd tests, original Physical golden and original TwoWheel controller probes; strict core library Clippy. No GPU or performance run.
