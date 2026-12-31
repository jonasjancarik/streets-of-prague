//! Optional, bounded GPU timing. Readback is asynchronous; a full ring skips a
//! sample instead of waiting. CPU submission and GPU pass time are distinct.
use crate::source_scene::SourceProfile;
use serde::Serialize;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use web_time::Instant;

#[derive(Clone, Debug, Default, Serialize)]
pub struct DrawStats {
    pub street_temporal_passes: u64,
    pub car_probe_passes:u64,pub car_probe_facade_draws:u64,pub car_probe_triangles:u64,
    pub ironwork_draws:u64,pub ironwork_instances:u64,
    pub rubbish_draws:u64,pub rubbish_instances:u64,
    pub fitting_draws:u64,pub fitting_instances:u64,
    pub zizkov_near:bool,pub zizkov_far_draws:u64,pub zizkov_light_draws:u64,
    pub castle_view_draws:u64,pub castle_light_draws:u64,
    pub car_shade_draws:u64,
    pub car_shade_instances:u64,
    pub road_sign_draws:u64,
    pub road_sign_triangles:u64,
    pub kerb_stone_draws:u64,pub kerb_stone_triangles:u64,pub kerb_stone_fallback_draws:u64,
    pub granite_tread_draws:u64,pub granite_tread_triangles:u64,pub granite_tread_fallback_draws:u64,pub surface_standard_draws:u64,
    pub street_grass_culled:u64,
    pub street_grass_draws:u64,pub street_litter_draws:u64,
    pub charles_stone_draws:u64,
    pub charles_stone_triangles:u64,
    pub charles_stone_fallback_draws:u64,
    pub river_mirror_stone_draws:u64,
    pub charles_setts_draws:u64,
    pub charles_setts_triangles:u64,
    pub roof_surface_draws:u64,
    pub roof_surface_triangles:u64,
    pub roof_clutter_draws:u64,
    pub roof_clutter_triangles:u64,
    pub flat_equipment_draws: u64,
    pub flat_equipment_triangles: u64,
    pub flat_equipment_fallback_draws: u64,
    pub sun_shadow_flat_equipment_draws: u64,
    /// Source post: passes encoded (bloom, GTAO), output through post (0/1), motion blur
    /// active (0/1), ambient shading (GTAO + denoise) drawn (0/1).
    pub post_passes:u64,pub post_output:u64,pub post_motion_blur:u64,pub post_ambient:u64,
    /// Source wet-street mirror: passes (0/1), facade/wall draws and all mirrored triangles, facade
    /// chunks it culled by its own reflected camera, and Source ground material
    /// binds that read a drawn mirror this frame.
    pub mirror_passes:u64,pub mirror_facade_draws:u64,pub mirror_triangles:u64,pub mirror_culled:u64,pub ground_mirror_binds:u64,
    /// Of those: facade draws through the reflected StoneTransforms (typed kits);
    /// signal heads, lamp glow quads (DoubleSide) and two-wheelers mirrored.
    pub mirror_typed_facade_draws:u64,pub mirror_signal_heads:u64,pub mirror_lamp_glows:u64,pub mirror_cycle_instances:u64,
    /// Source river model mirror (renderRiverMirror): picture drawn this frame (0/1),
    /// last picture reused by the cadence (0/1), its boat, ferry/pier and parapet
    /// lamp draws and triangles; bridge slab (surface.ts l.slab, BridgeSlab
    /// role) chunks drawn and culled by the river camera's own frustum.
    pub river_mirror_passes:u64,pub river_mirror_reused:u64,pub river_mirror_boat_draws:u64,pub river_mirror_ferry_draws:u64,pub river_mirror_arch_draws:u64,pub river_mirror_statue_draws:u64,pub river_mirror_lamp_draws:u64,pub river_mirror_triangles:u64,
    pub river_mirror_slab_draws:u64,pub river_mirror_slab_culled:u64,
    pub chimney_draws:u64,pub chimney_puffs:u64,
    pub spray_draws:u64,pub spray_drops:u64,
    pub skid_draws:u64,pub skid_pieces:u64,
    /// Source "Lights reflect" (streaks.ts): draws and streak quads drawn.
    pub streak_draws:u64,pub streaks:u64,
    pub light_fx_draws:u64,pub light_fx_beams:u64,pub light_fx_searchlights:u64,pub light_fx_glints:u64,
    pub sun_shadow_passes:u64,pub sun_shadow_world_draws:u64,pub sun_shadow_close_draws:u64,pub sun_shadow_landmark_draws:u64,pub sun_shadow_actor_draws:u64,pub sun_shadow_vegetation_draws:u64,pub sun_shadow_triangles:u64,
    pub charles_statue_draws:u64,
    pub charles_nepomuk_draws:u64,
    pub charles_nepomuk_fallback_draws:u64,
    pub charles_cutwater_draws:u64,
    pub charles_statue_triangles:u64,
    pub charles_statue_culled:u64,
    pub charles_arch_draws:u64,pub charles_arch_triangles:u64,pub charles_arch_culled:u64,
    pub landmark_draws:u64,pub landmark_triangles:u64,pub landmark_culled:u64,
    pub stop_shelter_draws:u64,pub stop_shelter_fallback_draws:u64,pub shelter_crumb_draws:u64,pub shelter_crumbs:u64,
    pub fire_engine_instances:u64,
    pub fire_person_instances:u64,
    pub ambulance_instances:u64,pub medical_person_instances:u64,
    pub refuse_person_instances:u64,
    pub refuse_bin_draws:u64,pub refuse_bin_instances:u64,
    pub ferry_draws:u64,pub ferry_parts:u64,pub ferry_glass_draws:u64,pub ferry_wake_draws:u64,
    pub boat_draws:u64,pub boat_parts:u64,pub boat_glass_draws:u64,pub boat_wake_draws:u64,
    pub funicular_draws:u64,pub funicular_parts:u64,pub funicular_glass_draws:u64,
    pub street_lamp_cable_segments:u64,
    pub street_lamp_draws:u64, pub street_banner_draws:u64, pub street_banner_instances:u64,pub street_lamp_models:u64,pub street_lamp_post_actors:u64,pub street_lamp_close:u64,pub street_lamp_glows:u64,pub street_lamp_map_passes:u64,
    pub underground_ground_base_draws:u64,
    pub rain_draws:u64,pub rain_instances:u64,pub snow_draws:u64,pub snow_instances:u64,
    pub umbrella_draws:u64,pub umbrella_instances:u64,
    pub mist_draws:u64,pub mist_sheets:u64,
    pub local_mist_draws:u64,pub local_mist_banks:u64,
    pub navigation_route_draws: u64,
    pub steer_guide_draws:u64,
    pub navigation_indicator_draws: u64,
    pub navigation_map_draws:u64,
    pub metro_ride_draws:u64,
    pub metro_train_instances:u64,
    pub metro_ride_triangles:u64,
    pub land_use_draws:u64,
    pub water_ground_kept_draws:u64,pub water_ground_boundary_draws:u64,pub water_source_depth_draws:u64,pub water_source_base_draws:u64,
    pub mapped_water_draws:u64,pub mapped_water_open_draws:u64,pub mapped_water_quiet_draws:u64,pub mapped_water_shore_draws:u64,pub mapped_water_weir_draws:u64,pub mapped_water_foam_draws:u64,pub mapped_water_indices:u64,
    pub static_tram_held_factor:f32,pub static_tram_held_min_pixels:f32,
    pub static_tram_draws:u64,pub static_tram_paint_draws:u64,pub static_tram_double_draws:u64,pub static_tram_top_only_draws:u64,pub static_tram_rail_draws:u64,pub static_tram_deck_draws:u64,pub static_tram_indices:u64,
    pub mapped_fence_draws:u64,
    pub mapped_fence_vertices:u64,
    pub mapped_fence_fallback_draws:u64,
    pub close_fence_draws:u64,
    pub hedge_skin_draws:u64,
    pub hedge_leaf_draws:u64,
    pub land_use_base_draws:u64,
    pub standing_tree_draws:u64,
    pub standing_tree_triangles: u64,
    /// Only shadow-eligible instance rows, counted on actual map refreshes.
    pub sun_shadow_tree_instances: u64,
    pub sun_shadow_tree_triangles: u64,
    pub sun_shadow_tree_culled_instances: u64,
    pub sun_shadow_tree_culled_triangles: u64,
    pub standing_tree_instances:u64,
    pub standing_tree_pictures:u64,
    pub standing_tree_culled_pictures:u64,
    pub standing_tree_culled_triangles:u64,
    pub world_encode_ms: f64,
    pub world_stream_reuses: u64,
    #[cfg(not(target_arch="wasm32"))]
    pub world_draws_merged: u64,
    pub sun_shadow_stream_reuses: u64,
    pub sun_shadow_encode_ms: f64,
    pub actors_encode_ms: f64,
    pub hud_encode_ms: f64,
    pub total_cpu_ms: f64,
    pub encode_ms: f64,
    pub submit_ms: f64,
    /// Encoder finalization within submit_ms, before flushing poses or submitting.
    #[cfg(not(target_arch="wasm32"))]
    pub encoder_finish_ms: f64,
    /// Disjoint CPU intervals within submit_ms. The remainder includes
    /// queue completion callbacks and advancing the submitted pictures.
    #[cfg(not(target_arch="wasm32"))]
    pub car_probe_upload_ms: f64,
    #[cfg(not(target_arch="wasm32"))]
    pub pose_upload_ms: f64,
    #[cfg(not(target_arch="wasm32"))]
    /// Overlaps later recording. Only the wait contributes to submit time.
    pub city_finish_ms: f64,
    pub city_wait_ms: f64,
    pub queue_submit_ms: f64,
    pub upload_bytes: u64,
    pub upload_calls: u64,
    pub world_draws: u64,
    pub street_wear_draws:u64,pub street_wear_triangles:u64,
    pub wall_shade_draws:u64,pub wall_shade_triangles:u64,
    pub funicular_bed_draws:u64,pub funicular_bed_triangles:u64,
    pub court_surface_draws:u64,
    pub court_surface_triangles:u64,
    pub shed_draws:u64,pub shed_triangles:u64,
    pub lane_paint_draws:u64,pub lane_paint_triangles:u64,pub parking_paint_draws:u64,pub parking_paint_triangles:u64,pub arrow_paint_draws:u64,pub arrow_paint_triangles:u64,
    pub zebra_draws:u64,pub zebra_triangles:u64,pub tactile_draws:u64,pub tactile_triangles:u64,
    pub court_paint_draws:u64,
    pub court_paint_triangles:u64,
    pub utility_draws:u64,pub utility_triangles:u64,
    pub world_asphalt_draws:u64,
    pub world_setts_draws:u64,
    pub world_setts_fallback_draws:u64,
    pub world_pavement_draws:u64,
    pub world_pavement_fallback_draws:u64,
    pub world_asphalt_fallback_draws:u64,
    pub foot_shade_encode_ms:f64,
    pub foot_shade_draws:u64,
    pub foot_shade_triangles:u64,
    pub foot_shade_culled:u64,
    pub world_stone_draws: u64,
    pub world_stone_fallback_draws: u64,
    pub world_display_draws: u64,
    pub world_display_fallback_draws: u64,
    pub world_shell_draws:u64,
    pub world_shell_fallback_draws:u64,
    pub world_atlas_draws: u64,
    pub world_shop_sign_draws: u64,
    pub world_shop_sign_fallback_draws: u64,
    pub world_paint_draws: u64,
    pub world_paint_fallback_draws: u64,
    pub world_metal_draws: u64,
    pub world_metal_fallback_draws: u64,
    pub world_finish_draws: u64,
    pub world_finish_fallback_draws: u64,
    pub world_masonry_draws: u64,
    pub world_masonry_fallback_draws:u64,
    pub world_atlas_fallback_draws: u64,
    pub world_chunks: u64,
    pub world_culled: u64,
    pub world_chunk_tests_saved: u64,
    pub street_occluded: u64,
    pub street_occluded_triangles: u64,
    pub street_sweep_ms: Option<f64>,
    pub world_hidden: u64,
    pub actor_draws: u64,
    pub cafe_menus: u64,
    pub cafe_cups: u64,
    pub market_counters: u64,
    pub fire_particle_instances:u64,
    pub frontage_board_draws:u64,
    pub city_car_draws: u64,
    pub city_car_instances: u64,
    pub near_city_car_draws: u64,
    pub near_city_car_instances: u64,
    pub formed_sedan_draws: u64,
    pub formed_sedan_instances: u64,
    pub formed_coupe_draws: u64,
    pub formed_coupe_instances: u64,
    pub near_city_driver_draws: u64,
    pub near_city_driver_instances: u64,
    pub city_cycle_draws: u64,
    pub city_cycle_instances: u64,
    pub cycle_wheel_draws:u64,
    pub cycle_wheel_instances:u64,
    pub cycle_crank_draws: u64,
    pub cycle_crank_instances: u64,
    pub simple_person_draws: u64,
    pub simple_person_instances: u64,
    #[cfg(not(target_arch="wasm32"))]
    pub figure_candidates: u64,
    #[cfg(not(target_arch="wasm32"))]
    pub figure_visible: u64,
    #[cfg(not(target_arch="wasm32"))]
    pub figure_packed: u64,
    pub ground_bag_draws: u64,
    pub ground_bag_instances: u64,
    pub carried_bag_draws: u64,
    pub carried_bag_instances: u64,
    pub furniture_fixed_draws:u64,
    pub furniture_fixed_instances:u64,
    pub furniture_paving_draws:u64,
    pub furniture_paving_instances:u64,
    pub furniture_bin_draws: u64,
    pub furniture_bench_draws:u64,
    pub furniture_bench_instances:u64,
    pub furniture_bin_instances: u64,
    pub signal_head_draws: u64,
    pub signal_head_instances: u64,
    pub signal_lamp_instances: u64,
    pub stop_sign_draws: u64,
    pub stop_sign_transparent_draws: u64,
    pub stop_sign_instances: u64,
    pub stop_sign_printed_instances: u64,
    pub metro_marker_draws: u64,
    pub metro_marker_transparent_draws: u64,
    pub metro_marker_instances: u64,
    pub metro_marker_detailed_instances: u64,
    pub tram_wire_draws: u64,
    pub tram_wire_pole_actors:u64,
    pub tram_wire_tiles: u64,
    pub tram_wire_culled: u64,
    pub tram_wire_triangles: u64,
    pub city_avatar_draws: u64,
    pub city_avatar_instances: u64,
    pub background_draws: u64,
    pub hud_draws: u64,
    pub minimap_draws: u64,
    pub triangles: u64,
}
#[derive(Clone, Debug, Serialize)]
pub struct GpuSample {
    pub frame: u64,
    pub scene_ms: f64,
    pub hud_ms: Option<f64>,
    pub readback_latency_ms: f64,
}
/// The second source pass includes grade/output and HUD, never HUD alone.
#[derive(Clone, Debug, Serialize)]
pub struct SourceGpuSample {
    pub frame: u64,
    pub profile: SourceProfile,
    pub hdr_scene_ms: f64,
    pub output_hud_ms: f64,
    #[serde(flatten)]
    pub timeline: Option<SourceGpuTimeline>,
    pub readback_latency_ms: f64,
}
/// Only the commands in the Source encoder. Queue writes, surface waits and
/// CPU work before submission are deliberately outside these GPU intervals.
#[derive(Clone, Debug, Serialize)]
pub struct SourceGpuTimeline {
    pub encoder_ms: f64,
    pub lamps_probe_sun_ms: f64,
    pub mirrors_ms: f64,
    pub river_ms: f64,
    pub probe_ms: f64,
    pub wet_street_ms: f64,
    pub sun_ms: f64,
    pub between_passes_ms: f64,
    #[serde(skip_serializing_if="Option::is_none")]
    pub world_ms: Option<f64>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub umbrellas_ms: Option<f64>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub spray_ms: Option<f64>,
}
#[repr(u32)]
pub(crate) enum SourceMarker { Start = 4, River, Probe, Street, Sun }
const SCENE_QUERIES: u32 = SourceMarker::Sun as u32 + 1;
fn source_timeline(v: &[u64; 9], period: f64, detail: Option<[u64;4]>) -> Option<SourceGpuTimeline> {
    // Keep 0..4 compatible with the original pass-only timer.
    let [hdr, hdr_end, output, end, start, river, probe, street, sun] = *v;
    let ms = |ticks: u64| ticks as f64 * period / 1_000_000.;
    if hdr > hdr_end || output > end || !period.is_finite() || period <= 0. {
        return None;
    }
    // Subranges are part of HDR, never additive to its duration.
    // Never use stale slots from a different sample or coerce reversed
    // device timestamps to a zero cost.
    let detail = detail.filter(|&[a,b,c,d]| hdr<=a && a<=b && b<=c && c<=d && d<=hdr_end);
    let lamps = river.checked_sub(start)?;
    let river = probe.checked_sub(river)?;
    let probe = street.checked_sub(probe)?;
    let street = sun.checked_sub(street)?;
    let sun = hdr.checked_sub(sun)?;
    Some(SourceGpuTimeline {
        world_ms: detail.map(|[a,..]|ms(a-hdr)),
        umbrellas_ms: detail.map(|[a,b,..]|ms(b-a)),
        spray_ms: detail.map(|[_,_,c,d]|ms(d-c)),
        encoder_ms: ms(end.checked_sub(start)?),
        lamps_probe_sun_ms: ms(lamps + probe + sun),
        mirrors_ms: ms(river + street),
        river_ms: ms(river),
        probe_ms: ms(probe),
        wet_street_ms: ms(street),
        sun_ms: ms(sun),
        between_passes_ms: ms(output.checked_sub(hdr_end)?),
    })
}
/// Availability is device instrumentation, not performance qualification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SourceGpuTimingStatus {
    pub available: bool,
    pub pending: u64,
    pub sampled: u64,
    pub skipped: u64,
    pub errors: u64,
    pub mapping_errors: u64,
    pub unreadable_errors: u64,
    /// Lost capacity in the shared ring, including failed legacy slots.
    pub retired_slots: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SampleKind {
    Legacy { hud: bool },
    Source { profile: SourceProfile },
}
impl SampleKind {
    fn source(self) -> bool {
        matches!(self, Self::Source { .. })
    }
    fn second_pass(self) -> bool {
        match self {
            Self::Legacy { hud } => hud,
            Self::Source { .. } => true,
        }
    }
}
#[derive(Clone, Copy)]
struct Pending {
    frame: u64,
    kind: SampleKind,
    submitted: Instant,
}
struct Slot {
    query: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    ready: Receiver<Result<(), wgpu::BufferAsyncError>>,
    send: mpsc::Sender<Result<(), wgpu::BufferAsyncError>>,
    pending: Option<Pending>,
    retired: bool,
}
pub struct GpuTimer {
    slots: Vec<Slot>,
    period: f64,
    pub skipped: u64,
    pub errors: u64,
    pub sampled: u64,
    source_status: SourceGpuTimingStatus,
    encoder_timestamps: bool,
    pass_timestamps: bool,
}
impl GpuTimer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let period = queue.get_timestamp_period() as f64;
        let pass_timestamps = device.features().contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES);
        let count = SCENE_QUERIES + if pass_timestamps { 4 } else { 0 };
        if !period.is_finite() || period <= 0. {
            return None;
        }
        let slots = (0..16)
            .map(|_| {
                let (send, ready) = mpsc::channel();
                Slot {
                    query: device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("frame pass timestamps"),
                        ty: wgpu::QueryType::Timestamp,
                        count,
                    }),
                    resolve: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("timestamp resolve"),
                        size: u64::from(count)*8,
                        usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                        mapped_at_creation: false,
                    }),
                    read: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("asynchronous timestamp readback"),
                        size: u64::from(count)*8,
                        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    }),
                    ready,
                    send,
                    pending: None,
                    retired: false,
                }
            })
            .collect();
        Some(Self {
            slots,
            period,
            pass_timestamps,
            encoder_timestamps: device.features().contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS),
            skipped: 0,
            errors: 0,
            sampled: 0,
            source_status: SourceGpuTimingStatus {
                available: true,
                ..Default::default()
            },
        })
    }
    pub fn acquire(&mut self) -> Option<usize> {
        let at = self
            .slots
            .iter()
            .position(|s| !s.retired && s.pending.is_none());
        if at.is_none() {
            self.skipped += 1;
        }
        at
    }
    pub fn acquire_source(&mut self) -> Option<usize> {
        let at = self.acquire();
        if at.is_none() {
            self.source_status.skipped += 1;
        }
        at
    }
    pub fn source_status(&self) -> SourceGpuTimingStatus {
        SourceGpuTimingStatus {
            retired_slots: self.slots.iter().filter(|s| s.retired).count() as u64,
            pending: self
                .slots
                .iter()
                .filter(|s| s.pending.is_some_and(|p| p.kind.source()))
                .count() as u64,
            ..self.source_status
        }
    }
    pub fn writes(&self, index: usize, hud: bool) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.slots[index].query,
            beginning_of_pass_write_index: Some(if hud { 2 } else { 0 }),
            end_of_pass_write_index: Some(if hud { 3 } else { 1 }),
        }
    }
    pub fn resolve(&self, index: usize, encoder: &mut wgpu::CommandEncoder, hud: bool) {
        self.resolve_count(index, encoder, if hud { 4 } else { 2 });
    }
    pub(crate) fn source_marker(&self, index: usize, encoder: &mut wgpu::CommandEncoder, marker: SourceMarker) {
        if self.encoder_timestamps {
            encoder.write_timestamp(&self.slots[index].query, marker as u32);
        }
    }
    pub(crate) fn weather_marker(&self, index: usize, pass: &mut wgpu::RenderPass<'_>, offset: u32) {
        if self.pass_timestamps { pass.write_timestamp(&self.slots[index].query, SCENE_QUERIES + offset); }
    }
    pub fn resolve_source(&self, index: usize, encoder: &mut wgpu::CommandEncoder) {
        self.resolve_count(index, encoder, if self.pass_timestamps { SCENE_QUERIES + 4 } else if self.encoder_timestamps { SCENE_QUERIES } else { 4 });
    }
    fn resolve_count(&self, index: usize, encoder: &mut wgpu::CommandEncoder, count: u32) {
        let s = &self.slots[index];
        encoder.resolve_query_set(&s.query, 0..count, &s.resolve, 0);
        encoder.copy_buffer_to_buffer(&s.resolve, 0, &s.read, 0, (count * 8) as u64);
    }
    pub fn map(&mut self, index: usize, frame: u64, hud: bool) {
        self.map_kind(index, frame, SampleKind::Legacy { hud });
    }
    pub fn map_source(&mut self, index: usize, frame: u64, profile: SourceProfile) {
        self.map_kind(index, frame, SampleKind::Source { profile });
    }
    fn map_kind(&mut self, index: usize, frame: u64, kind: SampleKind) {
        let s = &mut self.slots[index];
        s.pending = Some(Pending {
            frame,
            kind,
            submitted: Instant::now(),
        });
        let send = s.send.clone();
        s.read.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = send.send(result);
        });
    }
    pub fn collect(&mut self) -> Vec<GpuSample> {
        self.collect_matching(false, |p, scene_ms, hud_ms, readback_latency_ms, _| {
            GpuSample {
                frame: p.frame,
                scene_ms,
                hud_ms,
                readback_latency_ms,
            }
        })
    }
    pub fn collect_source(&mut self) -> Vec<SourceGpuSample> {
        self.collect_matching(true, |p, hdr_scene_ms, output_ms, readback_latency_ms, timeline| {
            let SampleKind::Source { profile } = p.kind else {
                unreachable!("source-only collector")
            };
            SourceGpuSample {
                frame: p.frame,
                profile,
                hdr_scene_ms,
                timeline,
                output_hud_ms: output_ms.expect("source always timestamps both passes"),
                readback_latency_ms,
            }
        })
    }
    fn collect_matching<T>(
        &mut self,
        source: bool,
        sample: impl Fn(Pending, f64, Option<f64>, f64, Option<SourceGpuTimeline>) -> T,
    ) -> Vec<T> {
        let mut samples = Vec::new();
        for s in &mut self.slots {
            let Some(pending) = s.pending else {
                continue;
            };
            if pending.kind.source() != source {
                continue;
            }
            match s.ready.try_recv() {
                Ok(Ok(())) => {
                    let Ok(data) = s.read.get_mapped_range(..) else {
                        self.errors += 1;
                        if source {
                            self.source_status.errors += 1;
                            self.source_status.unreadable_errors += 1;
                        }
                        // The buffer may already be destroyed, or the API's map
                        // context may have recorded a range before access failed.
                        // Calling unmap here can itself panic/emit validation.
                        // Retire bounded capacity until explicit timer recreation.
                        s.retired = true;
                        s.pending = None;
                        continue;
                    };
                    let bytes = data.as_chunks::<8>().0;
                    let values: [u64; 9] = std::array::from_fn(|i| u64::from_le_bytes(bytes[i]));
                    if let Some((scene_ms, hud_ms)) =
                        durations(&values, self.period, pending.kind.second_pass())
                    {
                        samples.push(sample(
                            pending,
                            scene_ms,
                            hud_ms,
                            pending.submitted.elapsed().as_secs_f64() * 1000.,
                            if source && self.encoder_timestamps {
                                source_timeline(&values, self.period, self.pass_timestamps.then(||
                                    std::array::from_fn(|i|u64::from_le_bytes(bytes[i+SCENE_QUERIES as usize]))))
                            } else { None },
                        ));
                        self.sampled += 1;
                        if source {
                            self.source_status.sampled += 1;
                        }
                    } else {
                        self.errors += 1;
                        if source {
                            self.source_status.errors += 1;
                        }
                    }
                    drop(data);
                    s.read.unmap();
                    s.pending = None;
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    self.errors += 1;
                    if source {
                        self.source_status.errors += 1;
                        self.source_status.mapping_errors += 1;
                    }
                    s.retired = true;
                    s.pending = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        samples
    }
}
fn durations(v: &[u64], period: f64, hud: bool) -> Option<(f64, Option<f64>)> {
    if v.len() < if hud { 4 } else { 2 } || !period.is_finite() || period <= 0. {
        return None;
    }
    let scene = v[1].checked_sub(v[0])? as f64 * period / 1_000_000.;
    let hud = if hud {
        Some(v[3].checked_sub(v[2])? as f64 * period / 1_000_000.)
    } else {
        None
    };
    (scene.is_finite() && hud.is_none_or(f64::is_finite)).then_some((scene, hud))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_commands_cover_lamps_mirrors_hdr_intermediate_and_output_once() {
        let n = 1_u64 << 60;
        let mut v = [14, 30, 34, 36, 0, 3, 5, 8, 10].map(|i| n + i);
        let t = source_timeline(&v, 1_000_000., Some([n+18,n+19,n+22,n+25])).unwrap();
        assert_eq!((t.world_ms,t.umbrellas_ms,t.spray_ms),(Some(4.),Some(1.),Some(3.)));
        for ranges in [None, Some([n+18,n+17,n+22,n+25]),Some([n+18,n+19,n+22,n+31])] {
            let incomplete = source_timeline(&v,1.,ranges).unwrap();
            assert!(incomplete.spray_ms.is_none() && incomplete.umbrellas_ms.is_none());
        }
        assert_eq!(t.encoder_ms, 36.);
        assert_eq!(t.lamps_probe_sun_ms + t.mirrors_ms + 16. + t.between_passes_ms + 2., t.encoder_ms);
        assert_eq!((t.river_ms,t.probe_ms,t.wet_street_ms,t.sun_ms),(2.,3.,2.,4.));
        assert_eq!((t.lamps_probe_sun_ms,t.mirrors_ms),(10.,4.));
        for i in 5..=8 {
            let mut bad = v;
            bad[i] = bad[i-1] - 1;
            assert!(source_timeline(&bad, 1., None).is_none());
        }
        v[5] = n + 15;
        assert!(source_timeline(&v, 1.,None).is_none());
        assert!(durations(&v, 1., true).is_some());
    }
    #[test]
    fn timestamp_units_and_invalid_order() {
        assert_eq!(
            durations(&[100, 120, 130, 140], 1_000_000., true),
            Some((20., Some(10.)))
        );
        let n = 1_u64 << 60;
        assert_eq!(durations(&[n, n + 25], 2., false), Some((0.00005, None)));
        assert!(durations(&[2, 1], 1., false).is_none());
        assert!(durations(&[1, 2], 0., false).is_none());
        assert!(durations(&[1, 2, 4, 3], 1., true).is_none());
        assert!(durations(&[1, 2, 3], 1., true).is_none());
        assert!(durations(&[0, u64::MAX], f64::MAX, false).is_none());
        assert!(durations(&[1, 2], f64::NAN, false).is_none());
    }
    #[test]
    fn source_samples_keep_profile_frame_and_output_pass_semantics() {
        assert!(!SampleKind::Legacy { hud: false }.source());
        assert!(!SampleKind::Legacy { hud: true }.source());
        assert!(!SampleKind::Legacy { hud: false }.second_pass());
        for profile in [
            SourceProfile::BaseLightingNoPost,
            SourceProfile::BaseLightingAtmosphereNoPost,
        ] {
            let kind = SampleKind::Source { profile };
            assert!(kind.source() && kind.second_pass());
            let (hdr, output) =
                durations(&[100, 120, 150, 157], 1_000_000., kind.second_pass()).unwrap();
            let sample = SourceGpuSample {
                frame: u64::MAX,
                profile,
                hdr_scene_ms: hdr,
                timeline: None,
                output_hud_ms: output.unwrap(),
                readback_latency_ms: 3.,
            };
            let value = serde_json::to_value(sample).unwrap();
            assert_eq!(value["frame"], u64::MAX);
            assert_eq!(value["profile"], format!("{profile:?}"));
            assert_eq!(value["hdr_scene_ms"], 20.);
            assert_eq!(value["output_hud_ms"], 7.);
            assert!(value.get("hud_ms").is_none() && value.get("scene_ms").is_none());
        }
        let legacy = serde_json::to_value(GpuSample {
            frame: 9,
            scene_ms: 20.,
            hud_ms: Some(7.),
            readback_latency_ms: 3.,
        })
        .unwrap();
        assert_eq!(legacy["hud_ms"], 7.);
        assert!(legacy.get("output_hud_ms").is_none());
        assert_eq!(
            SourceGpuTimingStatus::default(),
            SourceGpuTimingStatus {
                available: false,
                pending: 0,
                sampled: 0,
                skipped: 0,
                errors: 0,
                mapping_errors: 0,
                unreadable_errors: 0,
                retired_slots: 0,
            }
        );
    }
}
