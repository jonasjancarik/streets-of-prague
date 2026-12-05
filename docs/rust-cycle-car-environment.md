# Bike and Moto environment material

Source `car.ts`/`webgpu/vehicles.ts` apply the shared car weather and environment coating to Bike/Moto body and wheel geometry. `cycleCranks.ts` instead owns a Lambert material: crank and pedal geometry keeps that material here.

The Source cycle shader now reads the existing renderer's single car-environment owner (group 2, bindings 8–10). Native packs the actual full-ID/f64 cycle location through the same `CarAreas` cache used by the other cars. This includes NPC, loose and controlled SELF bodies; lamps remain in the low eight bits, area in the existing spare bits. The public packet stays 80 bytes, with no geometry, pose-clock, control, physics or texture duplication. Main, wet reflection, sun and local lamp shadow draws borrow that same owner. Replacing it invalidates a prepared cycle bank; GPU recovery prepares the normal bank again.

Only the old/new readiness token headers add retained storage: 16 bytes on the native target, prepaid in the existing Streaming CPU admission. The shared atlas, uniform, upload and GPU bank limits are unchanged. Existing Source lighting supplies the lamp contribution and weather frame; Lambert cranks do not bind the environment.

Focused declaration checks passed against the private coherent e4d97985 + pure-area split graph: Render, Native feature/default, Main unit tests, Render unit tests and the existing `native_cycle_view` fixture. No Cargo, codegen, linked game, GPU or visual acceptance was run in this lane. Arguments and logs are under `.codex-attachments/vehicle-environment/` in the feature worktree.

Warm checks for the integration owner:

- Render `every_production_car_family_reads_the_environment_and_validates`
- Render `both_cycle_and_crank_shaders_validate_for_legacy_and_both_source_profiles`
- Render `source_area_preserves_real_lamps_wheel_packets_and_lambert_cranks`
- Native `--test native_cycle_view five_real_mounted_and_three_civilian_roles_share_existing_eight_person_owner`

The existing ordinary cycle/rider route now checks `cycles.environment_ready` whenever its shared environment frame is staged and the cycle bank is ready. Existing overhead/Eye/third-person, contact, weather and paused GPU-recovery views remain the practical carrier; this change adds no encounter or observer framework. Device acceptance remains open until that route runs on the combined executable.

Remaining required consumers are Bus/Minibus, heavy/service families and formed Sedan's lamp coating. This bounded return does not claim their material completion.
