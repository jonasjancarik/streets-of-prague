# Source-admitted owned road cars in R2

The existing second dynamic-body slot now admits the exact road-car profiles
already accepted by `CityVehicle::supported_player_four_wheel`: Sedan, SUV,
Estate, Coupe, Pickup and the admitted Taxi, alongside the Default Van.
Unknown profiles, Police bodies, altered specifications and unsupported body
styles cannot enter through this path. Original Hatch and Default Bike keep
their established roles. Physical remains the only handling mode.

Each car uses its actual authored mass, drivetrain, dimensions, axles, wheel
radius, steering/engine/brake intent, road-weather coefficient and toughness.
The shared native suspension/COM/inertia/controller adaptations remain explicit
Rapier tuning, rather than a claim of legacy trajectory identity. The real rear
handbrake overrides rear engine force; front drive and pedal smoothing remain.

One Original and one actual City lease update before the single Scene step.
Their full-ID contact/readback, return/loose/remount and existing near-car wheel
packets reuse the same owners. There is no new simulation clock, body pool,
render bank, save field or resource-cap increase in this slice. An admitted
body cannot change its physical class/specification under the same controller.
Normal damage/state changes retain the body. `owned_four_wheel` diagnostics
report the actual class; `owned_van` remains a Van-only compatibility alias.
Initial admission is for cold Source-restored bodies. An already
legacy-simulated takeover retains the existing legacy owner until its explicit
hot handoff is implemented; legacy physical state is never discarded to force
admission. The existing one-additional-lease scope remains unchanged.

Actual-data preflight follows the existing cold Source restore/factory,
NativePlayerVehicle E/door/cancellation flow, retained near-car bank and
Source-format save/menu/fresh/GPU observer. The existing observer now accepts:

```powershell
node scripts/rust-sedan-smoke.mjs --vehicle=suv --rapier-r2-check `
  --seed-profile=GENUINE_UJEZD_NOON_FOOT_PROFILE --seed-slot=hand:1 `
  --near-traffic-cache=AUTHENTIC_NEAR_CACHE --binary=FROZEN_EXE
```

The same runner supports `sedan`, `estate`, `coupe`, `pickup`, `taxi` and `van`.
Full-Praha runs retain `--startup-stock-check` and a genuine matching map seed.
Only the selected Source car/heading are derived; no NPC vacancy, support,
clock, money or actor pose is fabricated.

All 44 affected `native_physics_main` checks pass. New coverage drives, steers
and brakes each six named representative profiles on the actual controller,
then exercises each alongside Original for 120 shared steps on real Home
terrain with genuine City leases, contacts, wheels and no duplicate proxy.
Foreign class/profile under the same ID refuses before mutation. Existing Van,
Bike, northern collider, cancellation/reset, Source prop and late-clock checks
remain in that carrier. The log is
`.codex-attachments/r2-native-owned-road-classes-20261202.log`.

Shared strict/release/Wasm and ordinary live family lifecycles are pending the
next combined candidate. This is not a full R2 completion claim: Moto, broader
variants/tuning, legacy-driven takeover handoff, nearby traffic dynamic roles,
Police/tram interoperability and default migration remain required. Actual
Source-omitted Original still has an explicit unsupported R2 guard; no inert
replacement is invented. Vehicle appearance, audible output, performance and
platform release gates remain separately recorded.
