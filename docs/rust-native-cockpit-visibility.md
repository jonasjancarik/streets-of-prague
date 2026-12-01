# Native cockpit visibility

This is the renderer half of an explicit native cockpit adaptation. Ordinary
source desktop driving Eye uses Chase; source VR supplies the cabin anchor.
The host must associate the actual fully seated player, prepared cabin and
camera. This does not qualify VR, mirrors or complete interior lighting.

`Renderer::set_original_hatch_cockpit(bool) -> Result<()>` selects only the
original singleton formed Hatch. False always succeeds, including before any
Hatch preparation. True requires its actual ready resources and no city
selection. Clear this flag before a city batch; after the batch clears its old
city selection, the host can enable the original Hatch flag.

`near_city_cars::NearView::cockpit: Option<CityActorId>` selects a city Sedan.
The same view must be supplied to `ControlledMotion::prepare` and the existing
weather-aware aggregate update. `DrivenInput::seated` is supplied by the actual
`ControlledRole::Seated` BodyFrame adapter, separately from occupancy (which can
remain true during timed exit). A foreign ID, entry/exit, overhead/far packet,
missing formed family, mismatched camera/view/source or simultaneous original
selection rejects before GPU writes. Preformed Phong fallback cannot enable it.

Coachwork/dashboard and full opaque/glass cohorts stay retained. Only the
selected body's glass fragments are discarded. The private formed pose stays
160 B: its existing controls.w carries 0/1; shared HatchPose stays 144 B.
An unused coat varying is replaced with the flat glass mask. Shading and its
derivatives execute before discard. No mesh, resource, binding, pipeline, clock
or registration history is created or advanced by a view switch. Other city
glass and city avatars keep their ordinary visibility.

The foreground detailed SELF draw is masked separately from its desired
visibility; clearing cockpit selection never forces an otherwise hidden player
visible. Original Hatch glazing is omitted as one existing draw. Whole scene,
streaming reset, near-bank replacement and GPU recreation clear selection;
ordinary empty/far/overhead city batches also clear it. The host explicitly
clears the original singleton flag on TPV/top/transition frames.

`Renderer::cockpit_visibility() -> CockpitVisibility` is a stack-only serializable
status `{original_hatch: bool, city: Option<CityActorId>, self_hidden: bool}`.
GPU buffer/texture budgets and upload strides are unchanged. Extra fixed CPU
selection fields are included by the existing size-based bank accounting.

CPU checks cover source-pose preservation, selected-only/reordered allocation
free staging, rejected updates preserving published poses, clear-to-zero,
actual controlled-ID/seated/near rejection, both WGSL profiles and ABI limits.
Actual dashboard/TPV/top, E transitions and recreation are host-owned device
acceptance, pending this renderer slice.

The integrated `374e37e5…51abb` device checks now pass those masks for the actual
Hatch and Sedan: route `1796094594226-40316` and Sedan `1796094825071-25472`.
Rendered cockpit, TPV, overhead and pedestrian captures show no stale mask after
exit/view changes; source-compatible saves and actual GPU recreation pass. This
closes this mask integration check, not the remaining interior/model/VR scope
described in the camera notes.
