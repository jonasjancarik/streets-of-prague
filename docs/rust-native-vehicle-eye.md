# Native vehicle eye camera

`NativeCockpit` adds an interior desktop view for a fully seated player in the
original Hatch or an admitted default-body petrol Sedan. It is an explicit native
view policy. Ordinary TypeScript desktop Eye intentionally follows a car from
outside; that behavior is not a source parity bug (`src/main.ts:3606`).

The position reuses the actual source VR driver-eye anchor (`src/car.ts:3082`):

```text
pelvis = cabinLayout[3] + .205
localEye = [cabinLayout[9] - .06, min(pelvis + .74, cabinLayout[5] - .1), -cabinLayout[10]]
eye = actualBodyMatrix * localEye
```

The prepared Hatch/Sedan cabin layout supplies these values. They are not inferred
from nominal vehicle dimensions, the player's head bone or a ground-height guess.
The genuine rigid BodyFrame transform includes Physical suspension/origin and
tilt. Neither camera extraction nor asset availability creates Physics.

Source VR places its rig at this anchor (`src/main.ts:4134`, `src/vr.ts:215`) and
leaves the driver out (`src/car.ts:3080`). The native helper adds body-relative look
and up, including roll/pitch; source VR itself uses a world-up heading rig and
headset orientation. Native neutral pitch is **−8 degrees**, added to the existing
orbit pitch and clamped to ±60 degrees. This bias is a native dashboard-framing
choice, not a TypeScript constant. Source vehicle look limits are ±60 degrees
(`src/streetView.ts`, `lookAround`). Yaw is wrapped, with positive yaw looking left.
FOV is 55 degrees. Near is .055 m, reusing the source close-wall near distance
(`src/main.ts:3771`) for the nearby dashboard rather than claiming source VR optics.

## Root integration

The child module is deliberately not installed in Main by this commit:

```rust,ignore
// After actual owned-body presentation readiness and BodyFrame extraction:
match native_vehicle_eye::frame(&game, actual_prepared_cabin, actual_body_transform) {
    Ok(frame) => {
        camera = frame.camera;
        // Apply frame.visibility only to the actual controlled body/SELF.
    }
    Err(Error::Inactive | Error::Unready) => { /* existing chase/transition */ }
    Err(error) => { /* diagnostic; retain last valid camera, no invented pose */ }
}
```

Select `Cabin::Hatch(&PreparedHatch)` with the original Hatch BodyFrame transform,
or `Cabin::Sedan(&PreparedFormedSedan)` with that actual controlled City's transform.
`Cabin::Unavailable` explicitly reports missing prepared assets. The helper also
requires Eye, `game.driving`, no active GetIn play, and a matching supported chassis.
Entering and all OutOpen/OutRise frames keep the existing chase path; seated state
is not inferred from a render model or City ID. On-foot Eye and overhead are unchanged.

Do not run NativeFollow's look/recentre update in the same frame as an accepted
cockpit frame. The helper reads existing orbit inputs and has no clock, smoothing,
recentre state, ground callback or collision sweep. Returning to chase uses the
host's existing camera reset/transition policy. Support-unavailable preflight keeps
the previous coherent presentation, as it does for other owned-body extraction.

The visibility policy requires hiding SELF and its own donor/driver while seated,
so the camera cannot see inside a rendered head. Keep actual coachwork, cabin,
dashboard and other actors. Omit **only the controlled body's glazing**: source VR
also omits it because tint/reflections obscure the view (`src/main.ts:4125`). An
owned City Sedan's key is not the permanent original-Hatch key. Restore normal
SELF/glass rendering immediately outside cockpit mode; never suppress other cars'
windows or the parked original Hatch. These renderer/Main consumers and actual
interior readiness remain Root's integration work.

## Focused checks and limits

The CPU carrier uses the real formed Hatch and existing source-produced formed
Sedan cache. It checks each layout's actual eye anchor, dashboard projection at
16:9, a genuine Physical slope pose, look wrapping, pause/no extra clock, no
per-frame allocation, transition/unsupported-body refusal and malformed input.
The Sedan test needs `SOP_FORMED_SEDAN_CACHE` and is explicit/ignored by default;
it never generates a replacement artifact. No GPU or new source corpus is used.

Each call scans at most 57 cabin scalars and does fixed-size matrix/vector work.
Nonfinite/out-of-bounds layouts, non-rigid/reflected transforms, invalid look and
unsupported bodies refuse. Position stays double precision; no retained allocation
or asynchronous ownership is introduced. Existing damage/interior visibility,
mirrors, photo mode, other vehicle cabins and full source camera parity are not
qualified by this helper. Root must review TPV, actual cockpit/driver-eye and normal
overhead through ordinary entry, driving/look, exit and GPU recovery before calling
the view installed and visually accepted.

## Installed native checkpoint, 1 December

Binary `374e37e5a73e2f36e3bba71b9eb8426d79420b7225f26a1ea2f55a7322a51abb`
from `4a660f3f` passes actual original-Hatch route receipt `1796094594226-40316`
and owned-Sedan receipt `1796094825071-25472`. Source-local anchors, actual
body/camera association, SELF/own-glass masks, ordinary E transitions, return to
TPV/overhead, exact saves/reload and GPU recovery pass. Cockpit, pedestrian,
normal-overhead and ordinary downward-look captures were reviewed. These are
muted fixed-step correctness checks, not audio/FPS or complete-interior acceptance.

The fixed source VR seat point reveals authored interior constraints: the Sedan
wheel rim and visor occlude much of its gauge panel even on a downward glance;
its instrument texture is upright and connected. The Hatch's inner headliner is
only about 47 mm above that source eye. Actual geometry/ray checks confirm these
are present surfaces, not missing draws or flipped normals. A common forward lean
would reduce Hatch clearance and put Sedan gauges beyond the current look framing;
none was added. Per-body interior refinement and full instrument readability stay
open, along with mirrors, VR head tracking and other cabins. Source geometry and
the source VR anchor remain intact.
