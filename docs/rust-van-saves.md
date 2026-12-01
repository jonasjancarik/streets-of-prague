# Genuine base Van saves

This additive native save slice admits the actual source `van` base profile:
`FourWheelClass::Van`, default body style, `variant:null`. The source has no
`VARIANTS.van`: `src/car.ts` supplies its real base dimensions/specification and
the existing Core catalogue has exactly that unnamed Van record. No named model,
drivetrain, constructor RNG or Sedan/Hatch substitution is invented. Any non-null
Van variant is a native refusal. A missing JSON `variant` is rejected by the
unchanged source-compatible SaveData validator; optional fields remain optional.

`saves::four_wheel::{Descriptor,Restored,profile}` and
`Session::snapshot_owned_four_wheel` retain their existing APIs. Capture uses the
actual driving role, class, logical type, variant, paint, damage and lamp/blow
state. Thus timed entry still saves the Walker/car:null; occupied exit still saves
the real body. The source Van constructor/capture expression produces exactly
`type,paint,variant,damage,broken,blows` initially. Its undefined `ram` is omitted,
not replaced with false. A narrow Van-only postprocess removes that optional field
after damage patching; existing Hatch/Sedan capture output is unchanged. Opaque
siblings, stable blow metadata and logical raw radio numbers survive same-body
capture; actual radio-owner writes still override only their real car lifetime.

`Resume::owned_four_wheel_class()` returns the actual prepared class, enabling
class-specific cold body/cabin preflight. Existing Resume/Restored/load interfaces
remain compatible. Preparation constructs the genuine catalogue Van, uses its
actual geometry/support and delegates exact fresh-body validation to the shared
player factory. It retains the original fresh Hatch separately. No actor ID,
vacancy, return permit, renderer readiness or live owner is created by save parsing.
Scene/player/presentation integration belongs to their existing owners.

Current cold Van admission refuses nonempty blows/deformation, ram, boxes,
unsupported profiles/paint/body state and unavailable ground before returning a
candidate for auto-write or lease adoption. Capture still preserves real newly
damaged Van state; an unsupported restore is explicit and never silently repairs
or drops it. The exact loaded/migrated document remains authoritative, including
unknown UTF-16 metadata, progression and rejected-but-finite radio values. The
existing exact auto-write must succeed before the host installs the complete
scene. Storage/read-only failures retain the previous auto and manual slot.

Focused CPU evidence checks actual source Car construction/main.capture and
save.ts upgrade acceptance, both v1/v2 preparation, exact null/optional fields,
class/body mismatch, raw radio/metadata, original-Hatch retention, missing/wrong
variant, unsupported geometry/ground and denied/quota-limited writes. The source
probe uses existing local data-URI models only; it creates no broad reference
corpus or product TypeScript edits. Native save regressions retain the old Sedan,
cycle and damaged Hatch paths. No live Van controls, GPU, performance, network or
device acceptance is claimed here; Root performs ordinary timed lifecycle,
Physical driving, menu/fresh reload and GPU recovery after full integration.
