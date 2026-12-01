# Controlled city Sedan and Van presentation

This is the bounded NativeProfile using the genuine source pre-formed
`bodyGeometry('sedan', undefined, true)` from `cars.glb`, with the existing near
bank's wheels, cabin, glazing, paint and authored hinge tags. It is not the later
`sedan-street.glb` coachwork or a full source material/reflection/damage claim.
The optional formed Sedan family is described in `rust-formed-sedan-forward.md`.
The original formed Hatch
and foreground SELF asset/controller are retained separately.

The host must hold the actual private city cabin owner across entry, seating and
exit. `BodyContext::from_owner(...).extract(...)` retains original Hatch slot 2
and adds `BodyFrame.city_four_wheel: Option<ControlledFourWheel>`. Its copied
inputs are the real CityId, class, cold linear paint, f64 body transform, lamps,
position/heading, actual steering, wheel travel, current four door angles and
Entering/Seated/Exiting role. On-foot/boarding poses continue through the existing
Walker/source actions. The hidden seated Walker uses the controlled body pose
and support, so old mount-point support cannot stall an active Sedan. An
unresident parked Hatch uses only its own validated last genuine transform.

Default Sedan and the genuine base Default Van geometry are admitted here.
Sedan named variants retain their exact
source petrol-family `id == "sedan"` and catalogue name/spec; no variant is
erased or inferred from the mesh. Null is an explicit NativeProfile descriptor,
not a naturally generated Sedan. Core's private genuine-empty-cabin admission
and source-compatible save candidate remain separate host gates.

Van has one actual `TYPES.van` catalogue record and no `VARIANTS.van` entry:
its variant is genuinely null, not an invented model name. Its same-ID packet
uses the existing complete preformed `bodyGeometry('van', undefined, true)` bank,
including actual Van wheel mounts, two door hinges, cabin and glazing. It never
selects Sedan coachwork. `BodyContext` copies the real class; public packet,
controller and history APIs do not change. The original Hatch stays parked in
its own foreground slot across Entering/Seated/Exiting and return.

The existing city SELF path resolves `PreparedNearTraffic::get(actual_class)`
and source `SeatedDrivers.put` from that body's actual cabin layout:
`[layout[9]-.14, layout[3]+.205, -layout[10], layout[5]]` plus actual rigid body
matrix and retained registration/donor-height parity. Van's floor and roof
differ from Sedan's; no Sedan/Hatch anchor, actor or avatar scale is substituted.
Door, steering, travel, lamp, occupancy and seated-role fields remain genuine
copied inputs. No renderer clock, resource, binding or hot allocation is added.
Van NativeCockpit remains unsupported and driving Eye uses the existing chase
policy. Source full materials/environment/damage and far hinges remain separate
gaps; CPU packet/seat checks do not qualify a live Van view.

## Host sequence

1. Retain the actual `Arc<PreparedNearTraffic>` and foreground SELF preparation.
   `Renderer::check_near_city_source(source)` validates the installed model,
   Renderer, device, Scene, sample count/generation and shared registration owner.
   Before cold save commit, `near_city_cars::player::preflight_seat(source,
   driver_seats, class, actual_model)` checks both real donor-height parities
   against the actual cabin. It does not invent a camera or claim a registration.
2. At role transfer, obtain `Renderer::near_city_motion(source, id)?`; if no
   actual visual history exists, use `ControlledMotion::new(source, id, class)`.
   This fixed CPU owner must survive GPU recreation. First wheel/plate state is
   created only at a genuine street-near view, using source position hashing.
3. Each window/capture frame calls `motion.prepare(source, camera, aspect,
   NearView, controlled.driven_input())`. It checks actual body/class/lease and
   model owner before mutation; the returned `DrivenInstance` checks its camera,
   source and view before writes. Source eye distance, strict comparison,
   `max(24, tier_reach)` and 1.15 retention select near/far. Overhead uses the
   retained far body and retains wheel/registration history.
4. Filter the actual city ID from NPC/loose lists and driver roles, then call
   `Renderer::update_city_cars_with_player(camera, aspect, view, others,
   Some(&packet))` once. The existing 1024 total capacity includes this actor.
   Duplicate identities, wrong owners/cameras and overflow reject before writes.
   No driver donor may be submitted for this SELF ID. Latest motion is also
   retained in the same-ID bank history for return to the ordinary cohort.
   If exit/cancel happens during GPU absence or before the new bank has drawn,
   retain CPU motion together with the actual gameplay scene epoch/returned
   lease. `restore_near_city_motion(source, &motion)` acknowledges restoring only
   that history into the checked bank; it does not append an actor, invent a
   pose, change drawable counts/camera, write GPU data or allocate resources.
   Release the pending CPU handoff only after success, then include the genuine
   loose pose once. Never carry it into a different gameplay epoch or lease.
5. Use `ForegroundPoses::update_detailed_with_city_body(..., VisualInput,
   CityBodyVisual {source, packet})`. SELF remains controller `(0,0)` and its
   existing wardrobe. The exact source cabin mapping is
   `[layout[9]-.14, layout[3]+.205, -layout[10], layout[5]]`, fitted with actual
   `car-drivers.glb` heights and this registration's parity. The existing source
   `getin` end pose and `AvatarSeat` hold provide seated SELF, without a Hatch
   seat or NPC appearance substitution. Old ordinary/cycle calls stay available;
   an active city Sedan cannot silently use their Hatch seating path.

There are no added static GPU buffers, textures, pipelines or bindings. The
existing 144-byte near pose contains the actual doors, Physical steering/travel,
negative sprung registration, level and shift. CPU motion/picture storage is
fixed size (`ControlledMotion::retained_bytes()`), shares immutable owner tokens,
and creates no per-frame resources. Changed frames and actual seat fitting at
full 1024 actor capacity are allocation checked. GPU resource totals remain the
existing near/far banks and original Hatch/SELF, counted once each.

`native_controlled_view::State` owns at most one inline `(epoch, ControlledMotion)`
and one inline `DrivenInstance`. Before a game lease transfer, call
`can_adopt(nonzero_epoch)`; `adopt(epoch, motion)` refuses replacement before
touching prior state. Root calls `prepare(Inputs {epoch, source, body,
returned_id, renderer, camera, aspect, view})` only while the GPU bank is ready.
Missing body plus missing return clears a stale drawable packet, but retains
motion pending a real return. Only the exact returned ID from the private
Motion/Bridge lease/pose, in the same epoch, permits history restore and CPU
release. Contradictory/foreign IDs and epochs reject before mutation. GPU absence
skips prepare and retains the pair; reset is only for whole-scene replacement.
Hot `id`, `epoch`, `packet`, `retained_bytes` accessors avoid diagnostic JSON;
`status()` deliberately allocates JSON only for diagnostics. Its `packet_ready`
is prepared picture state, not proof of an actual draw. Real draw receipts remain
separate. Helper CPU tests cover actual-cache motion, cold adoption refusal,
foreign phase/ID/class and explicit return planning; device restore execution
remains an integration-owned check.

Returned loose bodies supply the readonly native `wheel_picture` through the
matching renderer `WheelPicture {steering, travel, doors, physical}` in each
`near_city_cars::Instance`. Actual Physical snapshots use their current steering
and travel with the existing sprung pose branch; ordinary nonphysical traffic
keeps source AI steering and neutral travel. Both consume actual current door
angles, without renderer-side easing or clocks. None retains the old traffic
behavior. All fields preflight before aggregate writes; malformed data preserves
the previous published pose. GPU streams remain 144 bytes per close instance;
the optional CPU picture adds only bounded per-instance host staging, reported
by the existing capacity-times-`size_of::<Instance>()` diagnostic. Far geometry
still has its explicitly unsupported hinge/occupant detail.

Actual collision dents/seat deformation, full coachwork/reflections and source
overhead SELF occupant detail/animated far-body door hinges remain explicit
presentation gaps. Driving Eye
keeps the existing native chase policy. Integration acceptance is ordinary real
Sedan E/entry, a short Physical drive, exit/remount/save/reload/GPU recreation and
readable TPV, pedestrian Eye and normal overhead, with the original Hatch still
parked. CPU tests and readiness do not replace those root-owned device views.
