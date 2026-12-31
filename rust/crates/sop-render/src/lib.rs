//! GPU resources and draw submission only; no filesystem, windows or simulation.
pub(crate) fn camera_layout_entries()->[wgpu::BindGroupLayoutEntry;1]{
    [wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }]
}
pub mod pipeline_builds;
pub mod graphics_mode;
use crate::pipeline_builds::PipelineBuild as _;
pub mod render_resolution;
mod roof_fittings;
#[cfg(not(target_arch = "wasm32"))]
pub mod source_capture;
use anyhow::{Context, Result};
use sop_core::Camera;
use sop_world::{Mesh, Vertex};
use wgpu::util::DeviceExt;
pub mod actors;
pub mod atmosphere;
pub mod avatar;
pub use avatar::city as city_avatars;
pub mod building_plaster_base;
pub mod building_plaster_mips;
pub mod building_stone_frame;
pub mod building_stone_material;
mod canonical_hash;
mod cockpit_visibility;
pub use cockpit_visibility::CockpitVisibility;
pub mod formed_coupe;
pub mod formed_sedan;
pub mod furniture_bins;
pub mod furniture_benches;
pub mod frontage_boards;
pub mod hatch;
mod hud;
#[cfg(not(target_arch="wasm32"))]
pub use hud::touch as street_touch;
#[cfg(not(target_arch="wasm32"))]
pub mod loading_hud;
pub mod minimap;
pub mod navigation_indicators;
pub mod navigation_map;
pub mod navigation_route;
pub mod portraits;
pub mod mission_portraits;
pub mod start_poster;
mod mission_portraits_gpu;
pub use mission_portraits_gpu::CPU_BYTES as MISSION_PORTRAITS_CPU_BYTES;
mod portraits_gpu;
mod native_formed_sedan;
mod native_formed_coupe;
pub use native_formed_coupe::Status as FormedCoupeStatus;
pub use hud::{Line9Sheet,DepartureBadges,JobTone,RideGuide,Feedback as HudFeedback,PLACEMENT_CPU_BYTES as HUD_PLACEMENT_CPU_BYTES,HudPlacement,HudLayout, Mark as MenuMark, split_mark as split_menu_mark, HudRejection, HudStatus};
pub mod light_models;
pub mod lighting;
pub mod eye_relative;
pub mod material_closure;
pub mod shared_atmosphere;
pub mod street_lamps;
pub mod sun_shadows;
pub mod shadow_quality;
pub mod texture_filtering;
pub mod texture_resolution;
pub mod antialiasing;
#[cfg(not(target_arch="wasm32"))]
pub mod manual_quality;
pub mod lamp_shadows;
pub mod shared_lighting;
pub mod sky_admission;
pub mod sky_composition;
pub mod sky_textures;
mod frame_uniform;
pub mod source_scene;
#[cfg(windows)]
#[allow(dead_code, reason="shared interop module also contains the worker side")]
mod nr_share;
#[cfg(windows)]
pub mod dlss_nr;
#[cfg(not(target_arch = "wasm32"))]
mod solstice;
#[cfg(not(target_arch = "wasm32"))]
mod street_taa;
pub mod source_host;
pub mod source_viewpoint;
pub mod source_material_assets;
mod gpu_ready;
mod road_pose;
mod portable_depth;
#[cfg(windows)]
mod city_finish;
pub mod source_post;
/// Keep backend and indirect-dispatch validation in every native profile.
/// On DX12 shader debug data also forces FXC/DXC to skip optimization.
#[cfg(not(target_arch="wasm32"))]
pub fn native_device_flags(debug_shaders: bool) -> wgpu::InstanceFlags {
    let mut flags = wgpu::InstanceFlags::debugging();
    flags.set(wgpu::InstanceFlags::DEBUG, debug_shaders);
    flags
}
#[cfg(test)]
mod test_device;
#[cfg(test)]
mod fxc_check;
pub mod source_mirror;
pub mod source_river_mirror;
pub mod source_streaks;
pub mod light_fx;
/// Source car environment atlas (reflections.ts strips, car paint/glass gloss).
pub mod car_environment;
pub mod hero_sky;
#[cfg(not(target_arch="wasm32"))]
pub mod car_probe;
mod shelter_chips;
mod source_shaders;
pub mod source_wear;
use actors::{Actor, Pose};
pub mod canopy;
pub mod capabilities;
pub mod city_cars;
pub mod city_cycles;
pub mod ground_bags;
pub mod ground_relief;
mod native_wires;
mod signal_head_wiring;
pub mod signal_heads;
pub mod simple_people;
mod sphere_frustum;
pub use sphere_frustum::SphereFrustum;
pub mod stop_signs;
pub mod road_signs;
mod metro_prepare;
pub mod metro_markers;
pub mod metro_ride;
mod srgb_mip;
pub mod tram_service;
pub mod bus_service;
pub mod heavy_road;
pub mod refuse_bins;
pub mod ambulance_service;
pub mod fire_service;
pub mod fire_gear;
pub mod fire_particles;
pub mod funicular;
pub mod ferry_service;
pub mod police_air;
pub mod river_boats;
pub mod tram_wires;
pub use city_cars::near as near_city_cars;
pub use city_cars::near::police as police_cars;
pub use city_cars::near::drivers as near_city_drivers;
pub use native_wires::{ReadyNativeWires, WireStatus};
pub mod device_loss;
mod buffer_upload;
pub mod diagnostics;
pub mod display_textures;
pub mod facade_atlas;
pub mod close_facades;
mod facade_tables;
pub mod grade;
pub mod masonry_mask;
pub mod shop_signs;
mod block_textures;
pub mod native_display;
pub mod native_masonry;
mod facade_materials;
pub mod native_metals;
pub mod native_finish;
pub mod foot_shade;
mod projection_pages;
pub mod car_shade;
pub mod native_asphalt;
pub mod pavement_assets;
pub mod native_pavement;
pub mod native_passages;
pub mod native_landmarks;
pub mod charles_arches;
pub mod charles_programs;
pub mod charles_statues;
pub mod charles_stone;
pub mod native_setts;
pub mod standing_trees;
pub mod land_use;
pub mod mapped_fences;
pub mod street_vegetation;
pub mod street_ironwork;
pub mod castle_horizon;
pub mod surface_sheen;
pub mod static_tram;
pub mod mapped_water;
pub mod precipitation;
pub mod umbrellas;
pub mod spray;
pub mod skids;
pub mod chimney_smoke;
mod mist_sheets;
pub mod local_mist;
mod renderer_owner;
pub use renderer_owner::RendererOwner;
pub mod native_paint;
pub mod native_shop_signs;
pub mod native_stone;
pub mod native_windows;
mod pages;
#[cfg(not(target_arch="wasm32"))]
mod street_visibility;
pub use pages::{OverheadHistory,PreparedTileReplacement,SOURCE_VIEW_PAGE_CPU_BYTES};
#[cfg(not(target_arch="wasm32"))]
pub use pages::{PageRetirement,RetiredTile,PreparedTileFallback,TILE_FALLBACK_CPU_BYTES};
pub mod tunnel_materials;
use capabilities::{Capabilities, Profile};
use diagnostics::{DrawStats, GpuSample, GpuTimer, SourceGpuSample, SourceGpuTimingStatus};
use std::sync::Mutex;
use web_time::Instant;

pub struct Renderer {
    #[cfg(windows)]
    dlss_nr: Option<Box<Mutex<dlss_nr::Session>>>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter: wgpu::Adapter,
    pub capabilities: Capabilities,
    pipeline: wgpu::RenderPipeline,
    double_sided_pipeline: Option<wgpu::RenderPipeline>,
    camera: wgpu::Buffer,
    bind: wgpu::BindGroup,
    vertices: Vec<(wgpu::Buffer, u32)>,
    pub vertex_count: u32,
    pub format: wgpu::TextureFormat,
    camera_layout: wgpu::BindGroupLayout,
    actor_pipeline: Option<wgpu::RenderPipeline>,
    actor_layout: Option<wgpu::BindGroupLayout>,
    actors: Vec<Actor>,
    avatar_visible: bool,
    hud: Option<Hud>,
    loading_hud_owner: std::sync::Weak<()>,
    minimap: Option<minimap::Gpu>,
    navigation_map: Option<navigation_map::Gpu>,
    navigation_route: Option<navigation_route::Gpu>,
    /// Native-only Source blinkers kit, explicitly prepared by a funded host.
    navigation_indicators: Option<navigation_indicators::Kit>,
    /// Source picker portraits, only while the native start screen holds.
    portraits: Option<portraits_gpu::Gpu>,
    mission_portraits: Option<Box<mission_portraits_gpu::Gpu>>,
    start_poster: Option<Box<start_poster::Bank>>,
    #[cfg(windows)]
    city_finish: city_finish::Lane,
    profiling: bool,
    timer: Mutex<Option<GpuTimer>>,
    uploads: Mutex<(u64, u64)>,
    pub preparation_ms: Vec<(&'static str, f64)>,
    diagnostic_repeat: u32,
    pages: std::collections::BTreeMap<sop_world::streaming::Ticket, pages::Page>,
    frontage_boards:Option<frontage_boards::Bank>,
    #[cfg(not(target_arch="wasm32"))]
    street_visibility: Option<Box<street_visibility::State>>,
    world_view: (bool, bool),
    from_stairs: bool,
    ground_picture_street: bool,
    ground_depth_view: bool,
    tunnel_materials: Option<tunnel_materials::TunnelMaterials>,
    canopy: Option<canopy::Canopy>,
    hatch: Option<hatch::ReadyHatch>,
    original_hatch_visible: bool,
    hatch_owner: std::sync::Arc<()>,
    detailed_avatar: Option<avatar::ReadyAvatar>,
    first_person_avatar: bool,
    detailed_avatar_visible: bool,
    original_hatch_cockpit: bool,
    furniture_bins: Option<furniture_bins::ReadyBins>,
    furniture_benches: Option<furniture_benches::ReadyBenches>,
    signal_heads: Option<signal_heads::ReadySignalHeads>,
    lighting_owner: std::sync::Arc<()>,
    device_loss: device_loss::DeviceLossState,
    image_state:texture_resolution::ImageState,
    shared_lighting: Option<shared_lighting::ReadyLighting>,
    shared_atmosphere: Option<shared_atmosphere::ReadyAtmosphere>,
    shadow_quality: shadow_quality::Quality,
    shadow_inputs: shadow_quality::Inputs,
    texture_filtering: texture_filtering::Filtering,
    texture_filtering_revision:u64,
    street_lamps:Option<street_lamps::Ready>,
    source_generation: u64,
    source_scene: Option<source_scene::ReadySourceScene>,
    source_post: Option<source_post::ReadyPost>,
    /// Source ground wet-mirror hook (group 2 of the ground materials).
    ground_mirror: Option<source_mirror::GroundMirror>,
    /// Source ground relief/sky-view atlas (group 2 bindings 20..22 of every
    /// Source ground material); prepared before the ground hook.
    ground_relief: Option<ground_relief::Atlas>,
    /// Source "Full mirror" owner (reflected camera); targets own textures.
    source_mirror: Option<source_mirror::ReadyMirror>,
    /// Source river model mirror owner (river camera, attachments); the
    /// mapped water owns the sink it resolves into.
    source_river: Option<source_river_mirror::ReadyRiver>,
    /// Source "Lights reflect" streak bank (streaks.ts, the default).
    source_streaks: Option<source_streaks::Ready>,
    light_fx:Option<light_fx::Ready>,
    /// Source car environment (strips + 16 B frame) shared by every car family.
    car_environment: Option<car_environment::CarEnvironment>,
    #[cfg(not(target_arch="wasm32"))]
    car_probe:Option<Box<car_probe::Ready>>,
    #[cfg(not(target_arch="wasm32"))]
    car_probe_failed:Option<car_probe::Reservation>,
    shelter_chips:Option<shelter_chips::Ready>,
    native_stone: Option<native_stone::ReadyNativeStone>,
    native_display: Option<native_display::ReadyNativeDisplay>,
    native_windows: Option<native_windows::ReadyNativeWindow>,
    native_masonry: Option<native_masonry::ReadyNativeMasonry>,
    native_metals: Option<native_metals::ReadyNativeMetals>,
    native_finish: Option<native_finish::ReadyNativeFinish>,
    foot_shade: Option<foot_shade::Ready>,
    car_shade:Option<car_shade::Ready>,
    native_asphalt: Option<native_asphalt::Ready>,
    native_pavement:Option<native_pavement::Ready>,
    native_passages:Option<native_passages::Ready>,
    native_landmarks:Option<native_landmarks::Ready>,
    charles_arches:Option<charles_arches::Ready>,
    charles_statues:Option<charles_statues::Ready>,
    charles_stone:Option<charles_stone::Ready>,
    native_setts:Option<native_setts::Ready>,
    standing_trees:Option<standing_trees::Ready>,
    land_use:Option<land_use::Ready>,
    mapped_fences:Option<mapped_fences::Ready>,
    street_vegetation:Option<street_vegetation::Ready>,
    street_ironwork:Option<street_ironwork::Ready>,
    castle_horizon:Option<castle_horizon::Ready>,
    static_tram:Option<static_tram::Ready>,
    mapped_water:Option<mapped_water::Ready>,
    precipitation:Option<precipitation::Ready>,
    umbrellas:Option<umbrellas::Ready>,
    spray:Option<spray::Ready>,
    chimney_smoke:Option<chimney_smoke::Ready>,
    native_paint: Option<native_paint::ReadyNativePaint>,
    native_shop_signs: Option<native_shop_signs::ReadyNativeShopSigns>,
    city_cars: Option<city_cars::CityCars>,
    city_avatars: Option<city_avatars::ReadyCityAvatars>,
    #[cfg(not(target_arch="wasm32"))]
    avatar_immutable:Option<avatar::immutable::Pool>,
    police_people: [Option<city_avatars::ReadyCityAvatars>; 2],
    fire_people:[Option<city_avatars::ReadyCityAvatars>;2],
    medical_people: [Option<city_avatars::ReadyCityAvatars>;2],
    refuse_people: [Option<city_avatars::ReadyCityAvatars>;2],
    near_city_cars: Option<near_city_cars::ReadyNearCityCars>,
    police_cars: Option<police_cars::ReadyPoliceCars>,
    formed_sedan: Option<native_formed_sedan::Installed>,
    formed_coupe: Option<native_formed_coupe::Installed>,
    near_city_drivers: Option<near_city_drivers::ReadyNearCityDrivers>,
    city_cycles: Option<city_cycles::ReadyCityCycles>,
    simple_people: Option<simple_people::ReadySimplePeople>,
    ground_bags: Option<ground_bags::ReadyGroundBags>,
    stop_signs: Option<stop_signs::ReadyStopSigns>,
    road_signs:Option<road_signs::Ready>,
    metro_markers: Option<metro_markers::ReadyMetroMarkers>,
    metro_ride: Option<metro_ride::ReadyMetroRide>,
    tram_service: Option<tram_service::ReadyTrams>,
    funicular:Option<funicular::Ready>,
    ferry_service:Option<ferry_service::Ready>,
    police_air:Option<police_air::Ready>,
    river_boats:Option<river_boats::Ready>,
    bus_service:Option<bus_service::ReadyBuses>,
    heavy_road:Option<heavy_road::ReadyHeavyRoad>,
    refuse_bins:Option<refuse_bins::ReadyBins>,
    fire_service:Option<fire_service::ReadyFireEngines>,
    fire_gear:Option<fire_gear::ReadyGear>,
    fire_particles:Option<fire_particles::ReadyParticles>,
    ambulance_service:Option<ambulance_service::ReadyAmbulances>,
    native_wires: Option<native_wires::ReadyNativeWires>,
}
crate::antialiasing::visit::fields!(Renderer; navigation_route, navigation_indicators, furniture_bins, furniture_benches, signal_heads, street_lamps, source_scene, source_streaks, light_fx, native_stone, native_display, native_windows, native_masonry, native_metals, native_finish, foot_shade, car_shade, native_asphalt, native_pavement, native_passages, native_landmarks, charles_arches, charles_statues, charles_stone, native_setts, standing_trees, land_use, mapped_fences, street_vegetation, street_ironwork, castle_horizon, static_tram, mapped_water, precipitation, umbrellas, spray, chimney_smoke, native_paint, native_shop_signs, city_avatars, police_people, fire_people, medical_people, refuse_people, near_city_cars, police_cars, formed_sedan, formed_coupe, near_city_drivers, city_cycles, simple_people, ground_bags, stop_signs, road_signs, metro_markers, metro_ride, tram_service, funicular, ferry_service, police_air, river_boats, bus_service, heavy_road, refuse_bins, fire_service, fire_gear, fire_particles, ambulance_service, native_wires);

/// Shared camera prefix remains compatible with the world/actor shaders.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    pub view_projection: [[f32; 4]; 4],
    pub eye: [f32; 4],
}
impl CameraUniform {
    pub fn new(camera: Camera, aspect: f32) -> Self {
        Self {
            view_projection: camera.matrix(aspect),
            eye: [
                camera.eye[0] as f32,
                camera.eye[1] as f32,
                camera.eye[2] as f32,
                1.,
            ],
        }
    }
}
struct Hud {
    fonts: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    count: u32,
    state: hud::State,
}
impl Hud {
    fn draw_controls_behind_dialogue(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) -> u64 {
        let first = self.state.foreground_end(self.count);
        if first == self.count { return 0; }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.fonts, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(first..self.count, 0..1);
        1
    }
}
fn world_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    double_sided: bool,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("mesh"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let shader = crate::portable_depth::create(device, wgpu::ShaderModuleDescriptor {
        label: Some("mesh.wgsl"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/mesh.wgsl").into()),
    });
    device.build_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if double_sided { "double-sided coloured mesh" } else { "coloured mesh" }), layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
        })] },
        fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some(if double_sided { "fs_double_sided" } else { "fs_main" }), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
        primitive: wgpu::PrimitiveState { cull_mode: if double_sided { None } else { Some(wgpu::Face::Back) }, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
        multisample: Default::default(), multiview_mask: None, cache: None,
    })
}
impl Renderer {
    fn record_upload(&self, bytes: u64, calls: u64) {
        if self.profiling && calls != 0 {
            let mut uploads = self.uploads.lock().unwrap();
            uploads.0 += bytes;
            uploads.1 += calls;
        }
    }

    // Setup only compiles pipelines. The loading page continues drawing
    // with this renderer's kit until the worker reclaims it for play.
    pub(crate) fn has_scene_hud(&self) -> bool {
        self.hud.is_some() || self.loading_hud_owner.strong_count() != 0
    }

    pub async fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        mesh: &Mesh,
        profile: Profile,
    ) -> Result<Self> {
        Self::new_configured(instance,surface,mesh,profile,None,false).await
    }
    /// Captured Source cold request; no asset/target allocation precedes its
    /// real adapter/format/descriptor admission. Default Native API is unchanged.
    pub async fn new_with_shadow_quality(instance:&wgpu::Instance,surface:Option<&wgpu::Surface<'_>>,mesh:&Mesh,profile:Profile,q:shadow_quality::Quality)->Result<Self>{
        q.validate()?;
        Self::new_configured(instance,surface,mesh,profile,Some(q),false).await
    }
    async fn new_configured(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        mesh: &Mesh,
        profile: Profile,
        shadows:Option<shadow_quality::Quality>,
        _neural:bool,
    ) -> Result<Self> {
        anyhow::ensure!(
            mesh.double_sided.is_empty() && mesh.visibility.is_empty() && mesh.materials.is_empty(),
            "resident mesh has streamed material ranges; install it through prepared spatial pages"
        );
        let started = Instant::now();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                force_fallback_adapter: false,
                ..Default::default()
            })
            .await
            .context("no compatible GPU adapter")?;
        let adapter_ready = Instant::now();
        tracing::info!(info=?adapter.get_info(), "GPU adapter");
        let capabilities = Capabilities::inspect(&adapter, profile);
        tracing::info!(
            ?capabilities,
            enabled_features=?capabilities.enabled_features(),
            "GPU capability profile"
        );
        let mut descriptor=if let Some(q)=shadows{
            let flags=adapter.get_texture_format_features(wgpu::TextureFormat::Depth32Float);
            anyhow::ensure!(flags.allowed_usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING),"Source shadow depth attachment/read format unsupported");
            capabilities.device_descriptor_for_shadows(q)?
        }else{capabilities.device_descriptor()};
        if profile==Profile::PortableSourceRoad{
            if !road_pose::Mode::storage_available(&adapter.limits())||!adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::VERTEX_STORAGE){
                road_pose::validate_adapter(&adapter)?;
                descriptor.required_limits.max_storage_buffers_per_shader_stage=0;
                descriptor.required_limits.max_storage_buffer_binding_size=0;
            }
            anyhow::ensure!(descriptor.required_limits.check_limits(&adapter.limits()),"Source road GPU transport/binding limits unavailable");
        }
        source_streaks::rays::configure(&adapter, profile, _neural, &mut descriptor);
        #[cfg(all(windows,feature="nr-direct"))]
        use dlss_wgpu::neural_rendering::open_nr_device as open_neural;
        #[cfg(all(windows,not(feature="nr-direct")))]
        use nr_share::open_device as open_neural;
        #[cfg(windows)]
        let interop = _neural.then(|| open_neural(&adapter, &descriptor))
            .and_then(|result| result.map_err(|error| {
                tracing::warn!(?error, "NR device unavailable, using regular renderer");
            }).ok());
        #[cfg(not(windows))]
        let interop = None;
        let (device, queue) = match interop {
            Some(pair) => pair,
            None => adapter.request_device(&descriptor).await.context("GPU device creation")?,
        };
        let device_ready = Instant::now();
        device.on_uncaptured_error(std::sync::Arc::new(|error| {
            tracing::error!(%error, "uncaptured GPU error");
        }));
        let lighting_owner = std::sync::Arc::new(());
        let device_loss =
            device_loss::DeviceLossState::install_at_creation(&device, &lighting_owner);
        let format = surface
            .map(|s| {
                s.get_capabilities(&adapter)
                    .formats
                    .into_iter()
                    .find(|f| f.is_srgb())
                    .unwrap_or(wgpu::TextureFormat::Bgra8UnormSrgb)
            })
            .unwrap_or(wgpu::TextureFormat::Rgba8UnormSrgb);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let camera = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera"),
            contents: bytemuck::bytes_of(&CameraUniform {
                view_projection: [[0.; 4]; 4],
                eye: [0.; 4],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera layout"),
            entries: &camera_layout_entries(),
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let pipeline = world_pipeline(&device, &layout, format, false);
        let map_features = adapter.get_texture_format_features(wgpu::TextureFormat::R8Unorm);
        let minimap = (map_features.allowed_usages.contains(
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        ) && map_features.flags.contains(
            wgpu::TextureFormatFeatureFlags::BLENDABLE
                | wgpu::TextureFormatFeatureFlags::FILTERABLE,
        ))
        .then(|| minimap::Gpu::new(&device, format));
        #[cfg(not(target_arch="wasm32"))]
        let probe_supported=car_probe::validate_adapter(&adapter).is_ok();
        let car_environment =
            car_environment::CarEnvironment::stand_in(&device, &queue, &lighting_owner,
                #[cfg(not(target_arch="wasm32"))]probe_supported,
            );
        if let Some(error) = scope.pop().await {
            anyhow::bail!("mesh pipeline validation: {error}");
        }
        let pipeline_ready = Instant::now();
        let vertex_count = u32::try_from(mesh.vertices.len()).context("too many vertices")?;
        // Bound individual uploads even when a preloaded scene exceeds portable limits.
        let chunk_vertices = ((device.limits().max_buffer_size.min(64 * 1024 * 1024) as usize
            / std::mem::size_of::<Vertex>())
            / 3)
            * 3;
        anyhow::ensure!(
            chunk_vertices > 0,
            "GPU buffer limit cannot hold one triangle"
        );
        let vertices = mesh
            .vertices
            .chunks(chunk_vertices)
            .map(|vertices| {
                (
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("retained terrain and IPR batch"),
                        contents: bytemuck::cast_slice(vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                    vertices.len() as u32,
                )
            })
            .collect();
        Ok(Self {
            #[cfg(windows)]
            dlss_nr: None,
            device,
            queue,
            adapter,
            capabilities,
            pipeline,
            double_sided_pipeline: None,
            #[cfg(not(target_arch="wasm32"))]
            street_visibility: None,
            world_view: (false, false),
            from_stairs: false,
            ground_picture_street: false,
            ground_depth_view: false,
            tunnel_materials: None,
            canopy: None,
            hatch: None,
            original_hatch_visible: true,
            detailed_avatar: None,
            first_person_avatar: false,
            detailed_avatar_visible: false,
            original_hatch_cockpit: false,
            furniture_bins: None,
            furniture_benches: None,
            signal_heads: None,
            city_avatars: None,
            #[cfg(not(target_arch="wasm32"))]
            avatar_immutable:None,
            police_people: [None, None],
            medical_people: [None,None],
            refuse_people: [None,None],
            fire_people:[None,None],
            near_city_cars: None,
            police_cars: None,
            formed_sedan: None,
            formed_coupe: None,
            near_city_drivers: None,
            city_cycles: None,
            simple_people: None,
            ground_bags: None,
            stop_signs: None,road_signs:None,
            metro_markers: None,
            metro_ride: None,
            tram_service: None,
            funicular:None,
            ferry_service:None,
            police_air:None,
            river_boats:None,
            bus_service:None,
            heavy_road:None,
            refuse_bins:None,
            ambulance_service:None,
            fire_service:None,
            fire_gear:None,
            fire_particles:None,
            native_wires: None,
            lighting_owner,
            device_loss,
            image_state:Default::default(),
            shared_lighting: None,
            shared_atmosphere: None,
            shadow_quality: Default::default(),
            shadow_inputs: Default::default(),
            texture_filtering: Default::default(),
            texture_filtering_revision:0,
            street_lamps:None,
            source_generation: 0,
            source_scene: None,
            source_post: None,
            ground_mirror: None,
            ground_relief: None,
            source_mirror: None,
            source_river: None,
            source_streaks: None,
            light_fx:None,
            car_environment: Some(car_environment),
            #[cfg(not(target_arch="wasm32"))]
            car_probe:None,
            #[cfg(not(target_arch="wasm32"))]
            car_probe_failed:None,
            shelter_chips:None,
            native_stone: None,
            native_display: None,
            native_windows: None,
            native_masonry: None,
            native_metals: None,
            native_finish: None,
            foot_shade: None,
            car_shade:None,
            native_asphalt: None,
            native_pavement:None,
            native_passages:None,
            native_landmarks:None,
            charles_arches:None,
            charles_statues:None,
            charles_stone:None,
            native_setts:None,
            standing_trees:None,land_use:None,mapped_fences:None,street_vegetation:None,street_ironwork:None,castle_horizon:None,static_tram:None,mapped_water:None,precipitation:None,umbrellas:None,spray:None,chimney_smoke:None,
            native_paint: None,
            native_shop_signs: None,
            city_cars: None,
            hatch_owner: std::sync::Arc::new(()),
            camera,
            bind,
            vertices,
            vertex_count,
            format,
            camera_layout: layout,
            actor_pipeline: None,
            actor_layout: None,
            actors: Vec::new(),
            avatar_visible: true,
            hud: None,
            loading_hud_owner: std::sync::Weak::new(),
            minimap,
            navigation_map: None,
            portraits: None,
            mission_portraits: None,
            start_poster: None,
            navigation_route: None,
            navigation_indicators: None,
            #[cfg(windows)]
            city_finish: Default::default(),
            profiling: false,
            timer: Mutex::new(None),
            uploads: Mutex::new((0, 0)),
            diagnostic_repeat: 1,
            pages: Default::default(),
            frontage_boards:None,
            preparation_ms: vec![
                ("adapter", (adapter_ready - started).as_secs_f64() * 1000.),
                (
                    "device",
                    (device_ready - adapter_ready).as_secs_f64() * 1000.,
                ),
                (
                    "world_pipeline_cpu",
                    (pipeline_ready - device_ready).as_secs_f64() * 1000.,
                ),
                (
                    "world_upload_cpu",
                    pipeline_ready.elapsed().as_secs_f64() * 1000.,
                ),
            ],
        })
    }
    pub async fn prepare_stone_plaster(
        &self,
        base: &building_plaster_base::CanonicalPlasterBase,
    ) -> Result<building_plaster_mips::ReadyPlaster> {
        building_plaster_mips::prepare(
            &self.device,
            &self.queue,
            &self.lighting_owner,
            &self.device_loss,
            self.picture(base.rgba_upload(),[building_plaster_base::WIDTH;2],true)?,
            self.adapter
                .get_texture_format_features(building_plaster_mips::FORMAT),
            self.adapter.get_downlevel_capabilities().flags,
        )
        .await
    }
    pub fn check_stone_plaster(&self, ready: &building_plaster_mips::ReadyPlaster) -> Result<()> {
        ready.check_owner(&self.lighting_owner)
    }
    /// Optional native source material. Prepare after atmosphere installation,
    /// before SourceScene activation; failure leaves the FlatLit path available.
    pub async fn prepare_native_stone(
        &mut self,
        base: &building_plaster_base::CanonicalPlasterBase,
        initial: &native_stone::NativeStoneFrame,
    ) -> Result<()> {
        self.prepare_native_stone_with_samples(base, initial, 1)
            .await
    }
    pub async fn prepare_native_stone_with_samples(
        &mut self,
        base: &building_plaster_base::CanonicalPlasterBase,
        initial: &native_stone::NativeStoneFrame,
        samples: u32,
    ) -> Result<()> {
        source_scene::validate_multisample_formats(
            self.adapter
                .get_texture_format_features(source_scene::SCENE_FORMAT),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            samples,
        )?;
        let generation = self.next_source_generation()?;
        anyhow::ensure!(self.native_stone.is_none(), "native stone already prepared");
        let atmosphere = self
            .shared_atmosphere
            .as_ref()
            .context("native stone requires installed atmosphere")?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("native stone requires installed lighting")?;
        atmosphere.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        let started = Instant::now();
        let plaster = self.prepare_stone_plaster(base).await?;
        let ready = native_stone::ReadyNativeStone::prepare_with_samples_shadow_and_filtering(
            &self.adapter,
            &self.device,
            &self.queue,
            &self.lighting_owner,
            &self.device_loss,
            &self.camera_layout,
            &atmosphere.layout,
            &atmosphere.token,
            plaster,
            initial,
            samples,
            self.shadow_quality(),
            self.texture_filtering,
        )
        .await?;
        self.native_stone = Some(ready);
        self.source_generation = generation;
        self.preparation_ms.push((
            "native_stone_material_cpu",
            started.elapsed().as_secs_f64() * 1000.,
        ));
        Ok(())
    }
    pub fn native_stone_ready(&self) -> bool {
        self.native_stone.is_some()
    }
    pub fn native_stone_samples(&self) -> Option<u32> {
        self.native_stone.as_ref().map(|s| s.sample_count())
    }
    /// Material uniforms+plaster only; tile geometry is already in buffer totals.
    pub fn retained_native_stone_bytes(&self) -> u64 {
        self.retained_native_stone_buffer_bytes() + self.retained_native_stone_texture_bytes()
    }
    pub fn retained_native_stone_buffer_bytes(&self) -> u64 {
        self.native_stone
            .as_ref()
            .map_or(0, |_| native_stone::UNIFORM_BYTES)
    }
    pub fn retained_native_stone_texture_bytes(&self) -> u64 {
        self.native_stone
            .as_ref()
            .map_or(0, |r|r.texture_bytes())
    }
    pub fn device_loss(&self) -> &device_loss::DeviceLossState {
        &self.device_loss
    }
    pub fn poll_device_loss(&self) -> Result<()> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)
    }
    /// Prepare every streamed world material variant before the host signals
    /// readiness. No tile upload or draw creates pipelines.
    pub async fn prepare_streaming(&mut self) -> Result<()> {
        let started = Instant::now();
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.double_sided_pipeline = Some(world_pipeline(
            &self.device,
            &self.camera_layout,
            self.format,
            true,
        ));
        if let Some(error) = scope.pop().await {
            anyhow::bail!("streamed world pipeline validation: {error}");
        }
        self.preparation_ms.push((
            "streamed_world_pipeline_cpu",
            started.elapsed().as_secs_f64() * 1000.,
        ));
        Ok(())
    }
    /// Retain a complete bounded world through the same typed spatial pages as
    /// streamed tiles. The host owns this ticket for the resident world's life.
    pub async fn prepare_resident_world(
        &mut self,
        mesh: &Mesh,
        ticket: sop_world::streaming::Ticket,
        max_bytes: usize,
    ) -> Result<()> {
        let chunks = sop_world::chunks::partition(mesh, 64.)?;
        let mut bytes = 0usize;
        for chunk in &chunks {
            bytes = bytes
                .checked_add(chunk.bytes())
                .context("resident world byte overflow")?;
            anyhow::ensure!(
                bytes <= max_bytes,
                "resident world exceeds retained GPU budget"
            );
        }
        self.prepare_streaming().await?;
        self.begin_streaming();
        for chunk in &chunks {
            self.upload_chunk(ticket, chunk)?;
        }
        self.commit_tile(ticket);
        Ok(())
    }
    /// Readiness-only preparation. Assets remain host-owned; decoded CPU mip
    /// chains are dropped once their shared textures/bindings are installed.
    pub async fn prepare_tunnel_finishes(
        &mut self,
        wall_webp: &[u8],
        soffit_webp: &[u8],
    ) -> Result<()> {
        let generation = self.next_source_generation()?;
        anyhow::ensure!(
            self.tunnel_materials.is_none(),
            "tunnel finishes already prepared"
        );
        let started = Instant::now();
        tunnel_materials::validate_capabilities(
            self.adapter
                .get_texture_format_features(tunnel_materials::TEXTURE_FORMAT),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let max_dimension = self.device.limits().max_texture_dimension_2d;
        let chains = [
            tunnel_materials::TextureChain::decode_webp(wall_webp, max_dimension)?,
            tunnel_materials::TextureChain::decode_webp(soffit_webp, max_dimension)?,
        ];
        let pictures=[self.picture(&chains[0].levels[0].rgba,[chains[0].levels[0].width,chains[0].levels[0].height],true)?,self.picture(&chains[1].levels[0].rgba,[chains[1].levels[0].width,chains[1].levels[0].height],true)?];
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let materials = tunnel_materials::TunnelMaterials::new(
            &self.device,
            &self.queue,
            &self.camera_layout,
            self.format,
            &chains,
            self.texture_filtering,
            pictures,
        );
        if let Some(error) = scope.pop().await {
            anyhow::bail!("tunnel material preparation: {error}");
        }
        self.tunnel_materials = Some(materials);
        self.source_generation = generation;
        self.preparation_ms.push((
            "tunnel_textures_and_pipelines_cpu",
            started.elapsed().as_secs_f64() * 1000.,
        ));
        Ok(())
    }
    pub fn retained_tunnel_texture_bytes(&self) -> u64 {
        self.tunnel_materials
            .as_ref()
            .map_or(0, |m| m.texture_bytes())
    }
    /// Transient decoded RGBA mip payload at preparation; not retained CPU bytes
    /// or a claim about peak process/decoder allocation.
    pub fn tunnel_preparation_chain_bytes(&self) -> u64 {
        self.tunnel_materials
            .as_ref()
            .map_or(0, |m| m.preparation_chain_bytes)
    }
    /// One browser actor publication, including Uint texture row capacity.
    /// The caller must wait for actual Queue completion before reusing this
    /// allowance. Shared Coupe poses are counted only by the near-car owner;
    /// ground/carried bags occupy disjoint ranges of their single buffer.
    /// Immutable geometry, VAT and material images have no recurring writer.
    pub fn actor_queue_bytes(&self)->u64{
        self.actors.iter().map(|a|a.pose.size()).sum::<u64>()
        +self.hatch.as_ref().map_or(0,hatch::ReadyHatch::queue_bytes)
        +self.detailed_avatar.as_ref().map_or(0,avatar::ReadyAvatar::queue_bytes)
        +self.city_cars.as_ref().map_or(0,city_cars::CityCars::queue_bytes)
        +self.near_city_cars.as_ref().map_or(0,near_city_cars::ReadyNearCityCars::queue_bytes)
        +self.formed_sedan.as_ref().map_or(0,|s|s.ready.queue_bytes())
        +self.formed_coupe.as_ref().map_or(0,|s|s.ready.queue_bytes())
        +self.city_cycles.as_ref().map_or(0,city_cycles::ReadyCityCycles::queue_bytes)
        +self.simple_people.as_ref().map_or(0,simple_people::ReadySimplePeople::queue_bytes)
        +self.ground_bags.as_ref().map_or(0,ground_bags::ReadyGroundBags::queue_bytes)
        +self.near_city_drivers.as_ref().map_or(0,near_city_drivers::ReadyNearCityDrivers::queue_bytes)
        +self.city_avatars.as_ref().map_or(0,city_avatars::ReadyCityAvatars::queue_bytes)
        +self.police_people.iter().flatten().map(city_avatars::ReadyCityAvatars::queue_bytes).sum::<u64>()
        +self.police_cars.as_ref().map_or(0,police_cars::ReadyPoliceCars::queue_bytes)
        +self.police_air.as_ref().map_or(0,police_air::Ready::queue_bytes)
        +self.bus_service.as_ref().map_or(0,bus_service::ReadyBuses::queue_bytes)
    }
    pub async fn prepare_foreground(
        &mut self,
        avatar: &sop_world::models::Model,
        car: &sop_world::models::Model,
    ) -> Result<()> {
        let generation = self.next_source_generation()?;
        anyhow::ensure!(
            self.hatch.is_none() && self.detailed_avatar.is_none(),
            "cannot reprepare generic foreground while detailed foreground is active"
        );
        let started = Instant::now();
        avatar.validate_action_atlas(self.device.limits().max_texture_dimension_2d)?;
        if car.baked_actions().is_some() {
            car.validate_action_atlas(self.device.limits().max_texture_dimension_2d)?;
        }
        anyhow::ensure!(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba32Float)
                .allowed_usages
                .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST),
            "required avatar float frame textures unavailable"
        );
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("actor"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("actor"),
                bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
                immediate_size: 0,
            });
        let shader = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("actor.wgsl"),
                source: wgpu::ShaderSource::Wgsl(
                    include_str!("../../../shaders/actor.wgsl").into(),
                ),
            },self.shadow_quality());
        self.actor_pipeline = Some(self.device.build_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("foreground"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(Actor::layout())],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            },
        ));
        let pipeline_ready = Instant::now();
        self.actors = vec![
            Actor::new(&self.device, &self.queue, &layout, avatar),
            Actor::new(&self.device, &self.queue, &layout, car),
        ];
        self.actor_layout = Some(layout);
        self.source_generation = generation;
        let pipeline=self.create_hud_pipeline(self.format);
        let hud_ready = Instant::now();
        let vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained HUD vertices"),
            size: hud::GPU_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut state = self
            .hud
            .take()
            .map(|h| h.state)
            .unwrap_or_else(hud::State::new);
        state.invalidate();
        self.hud = Some(Hud {
            fonts: hud::typeface::upload(&self.device, &self.queue),
            pipeline,
            vertices,
            count: 0,
            state,
        });
        if let Some(error) = scope.pop().await {
            anyhow::bail!("foreground pipeline validation: {error}");
        }
        self.preparation_ms.extend([
            (
                "actor_pipeline_cpu",
                (pipeline_ready - started).as_secs_f64() * 1000.,
            ),
            (
                "actors_upload_and_hud_pipeline_cpu",
                (hud_ready - pipeline_ready).as_secs_f64() * 1000.,
            ),
        ]);
        Ok(())
    }
    fn create_hud_pipeline(&self, format:wgpu::TextureFormat)->wgpu::RenderPipeline {
        let shader = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("HUD"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/hud.wgsl").into()),
            },self.shadow_quality());
        self.device.build_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("HUD"),layout:Some(&self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HUD atlas layout"),
            bind_group_layouts: &[Some(&hud::typeface::layout(&self.device))],
            immediate_size: 0,
        })),vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs_main"),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:std::mem::size_of::<Vertex>() as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3]})]},fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs_main"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format,blend:Some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None})
    }
    pub fn pose(&mut self, index: usize, pose: &Pose) {
        if let Some(actor) = self.actors.get(index) {
            let bytes = pose.upload_bytes();
            self.queue.write_buffer(&actor.pose, 0, bytes);
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += bytes.len() as u64;
                u.1 += 1;
            }
        }
    }
    pub fn original_hatch_visible(&mut self, visible: bool) {
        self.original_hatch_visible=visible;
    }
    pub fn avatar_visible(&mut self, visible: bool) {
        self.avatar_visible = visible;
    }
    pub fn hud(&mut self, lines: &[String], width: u32, height: u32) {
        let _ = self.update_hud(lines,width,height);
    }
    /// Menus come in from the left. Off for a device that asks for less motion.
    pub fn slide_menus(&mut self, on: bool) {
        if let Some(hud) = &mut self.hud { hud.state.slide_menus(on); }
    }
    /// The open menu is still on its way in and needs another frame.
    pub fn menu_sliding(&self) -> bool {
        self.hud.as_ref().is_some_and(|hud| hud.state.sliding())
    }
    /// Same prepaid HUD geometry; explicit dialog placement has no legacy row hit map.
    pub fn hud_at(&mut self,lines:&[String],width:u32,height:u32,placement:HudPlacement)->bool{
        let Some(hud)=&mut self.hud else{return false;};
        hud.state.edges([None;2]);
        let Ok(changed)=hud.state.update_at(lines,width,height,Some(placement)) else{return false;};
        if changed{let vertices=hud.state.vertices();self.queue.write_buffer(&hud.vertices,0,bytemuck::cast_slice(vertices));hud.count=vertices.len() as u32;if self.profiling{let mut u=self.uploads.lock().unwrap();u.0+=std::mem::size_of_val(vertices) as u64;u.1+=1;}}
        true
    }
    pub fn hud_with_layout(&mut self, lines: &[String], width:u32,height:u32)->Option<HudLayout> {
        self.update_hud(lines,width,height)?;
        self.hud.as_ref()?.state.layout()
    }
    pub fn line9_hud(&mut self,lines:&[String],width:u32,height:u32,sheet:Line9Sheet)->Option<HudLayout>{
        let hud=self.hud.as_mut()?;
        if hud.state.update_line9(lines,width,height,sheet).ok()? {
            let vertices=hud.state.vertices();
            self.queue.write_buffer(&hud.vertices,0,bytemuck::cast_slice(vertices));
            hud.count=vertices.len() as u32;
            if self.profiling {
                let mut u=self.uploads.lock().unwrap();
                u.0+=std::mem::size_of_val(vertices) as u64;
                u.1+=1;
            }
        }
        hud.state.layout()
    }
    pub fn start_hud(&mut self,lines:&[String],width:u32,height:u32,cs:bool)->Option<HudLayout>{
        self.start_hud_with_duty(lines,width,height,cs,None)
    }
    pub fn start_hud_with_duty(&mut self,lines:&[String],width:u32,height:u32,cs:bool,departure:Option<sop_core::trams::line9::Departure>)->Option<HudLayout>{
        if self.start_poster_status().is_none_or(|s|s.quads==0){
            return self.hud_with_layout(lines,width,height);
        }
        let hud=self.hud.as_mut()?;
        hud.state.start_duty(departure);
        if hud.state.update_start(lines,width,height,cs,self.start_poster.as_ref()?.entrance()).ok()? {
            let vertices=hud.state.vertices();
            self.queue.write_buffer(&hud.vertices,0,bytemuck::cast_slice(vertices));
            hud.count=vertices.len() as u32;
            if self.profiling {
                let mut u=self.uploads.lock().unwrap();
                u.0+=std::mem::size_of_val(vertices) as u64;
                u.1+=1;
            }
        }
        hud.state.layout()
    }
    pub fn destination_edges(&mut self,goals:[Option<navigation_indicators::Destination>;2],camera:Camera,extent:[u32;2]){
        if let Some(hud)=&mut self.hud {
            hud.state.edges(goals.map(|g|g.and_then(|d|d.edge(camera,extent))));
        }
    }
    pub fn gameplay_feedback(&mut self,value:HudFeedback){
        if let Some(hud)=&mut self.hud{hud.state.feedback(value);}
    }
    pub fn district_title(&mut self,title:Option<car_environment::frame::titles::Title>){
        if let Some(hud)=&mut self.hud{hud.state.title(title);}
    }
    pub fn cinema_bars(&mut self,fraction:f32){
        if let Some(hud)=&mut self.hud{hud.state.cinema(fraction);}
    }
    /// Colour the next published gameplay card only. Names, route numbers
    /// and adjacent street controls never participate in label matching.
    pub fn stage_job_tone(&mut self, tone: JobTone, rows: &[String], compact: bool, trailing: usize) {
        if let Some(hud) = &mut self.hud {
            hud.state.stage_job(tone, rows, compact, trailing);
        }
    }
    pub fn stage_machine_fares(&mut self,rows:Option<&[String;2]>) {
        if let Some(hud)=&mut self.hud {
            for (i,line) in hud.state.fare.iter_mut().enumerate() {
                line.clear();
                if let Some(rows)=rows {line.push_str(&rows[i]);}
            }
        }
    }
    pub fn stage_departures(&mut self, badges: DepartureBadges, rows:usize) {
        if let Some(hud) = &mut self.hud { hud.state.stage_departures(badges.for_rows(rows)); }
    }
    /// Move only the authored interaction prefix of the next street panel.
    pub fn stage_foot_action(&mut self, street_rows: usize, cells: Option<usize>) {
        if let Some(hud) = &mut self.hud {
            hud.state.stage_action(street_rows, cells);
        }
    }
    /// A boarding or parcel prompt occupies a whole row. Other rows stay in place.
    pub fn stage_row_action(&mut self, below: usize, line: &str) {
        if let Some(hud) = &mut self.hud {
            hud.state.stage_row_action(below, line);
        }
    }
    /// Append the Source countdown to the published offer footer. Only the
    /// small moving suffix needs a write between whole-second text changes.
    pub fn job_offer_meter(&mut self, value: Option<(usize, f64)>) {
        let Some(hud) = &mut self.hud else { return };
        let start = hud.state.offer(value);
        let vertices = hud.state.vertices();
        hud.count = vertices.len() as u32;
        if let Some(first) = start {
            let data = bytemuck::cast_slice(&vertices[first..]);
            self.queue.write_buffer(&hud.vertices, (first * std::mem::size_of::<Vertex>()) as u64, data);
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += data.len() as u64;
                u.1 += 1;
            }
        }
    }
    /// One occupied ride picture. Compact actions remain authoritative.
    pub fn stage_ride_guide(&mut self, mode: RideGuide, cs: bool, look: bool) {
        if let Some(hud) = &mut self.hud {
            hud.state.stage_ride_guide(mode, cs, look);
        }
    }

    /// Valid for the next street picture only. Camera and weapon changes
    /// also refresh the guide when the ordinary text rows are unchanged.
    pub fn stage_pad_guide(&mut self, driving:bool, look:bool, armed:bool, cs:bool) {
        if let Some(hud) = &mut self.hud {
            hud.state.stage_pad_guide(driving,look,armed,cs);
        }
    }
    /// Street status is always the first row of the native street suffix.
    /// A timetable, menu or standalone job has no such suffix.
    pub fn stage_street_status(&mut self, rows: usize, desktop_offer_rows: usize) {
        if let Some(hud) = &mut self.hud {
            hud.state.stage_street(rows,desktop_offer_rows);
        }
    }
    pub fn gameplay_hud(&mut self, heading: &str, lines: &[String], width: u32, height: u32) {
        let _ = self.update_labelled_hud(heading, lines, width, height, false);
    }
    pub fn transit_hud(&mut self, heading: &str, lines: &[String], width: u32, height: u32) {
        let _ = self.update_labelled_hud(heading, lines, width, height, true);
    }
    fn update_hud(&mut self,lines:&[String],width:u32,height:u32)->Option<()> {
        self.hud.as_mut()?.state.edges([None;2]);
        self.update_labelled_hud("", lines, width, height, false)
    }
    /// Compose two live panels without another text bank or GPU upload.
    pub fn gameplay_cards(&mut self, heading: &str, card: &[String], street: &[String], width: u32, height: u32) -> Option<usize> {
        let mut rows = [""; hud::MAX_ROWS];
        let n = hud::compact_cards(&mut rows, card, street)?;
        self.update_labelled_hud(heading, &rows[..n], width, height, true)?;
        Some(n - street.len())
    }
    fn update_labelled_hud(&mut self, heading: &str, lines: &[impl AsRef<str>], width: u32, height: u32, transit: bool) -> Option<()> {
        let hud = self.hud.as_mut()?;
        if !hud.state.update_gameplay(heading,lines,width,height,transit).ok()? {return Some(());}
        let vertices = hud.state.vertices();
        self.queue
            .write_buffer(&hud.vertices, 0, bytemuck::cast_slice(vertices));
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += std::mem::size_of_val(vertices) as u64;
            u.1 += 1;
        }
        hud.count = vertices.len() as u32;
        Some(())
    }
    /// Logical retained CPU staging/cache/handle bytes, not allocator or driver RSS.
    pub fn retained_hud_cpu_bytes(&self) -> usize {
        self.hud.as_ref().map_or(0, |h| {
            std::mem::size_of::<Hud>() - std::mem::size_of::<hud::State>()
                + h.state.retained_bytes()
        })
    }
    pub fn hud_lines(&self)->Option<&[String]>{self.hud.as_ref().and_then(|h|h.state.lines())}
    pub fn hud_layout(&self)->Option<HudLayout>{self.hud.as_ref().and_then(|h|h.state.layout())}
    pub fn hud_status(&self) -> Option<HudStatus> {
        self.hud.as_ref().map(|h| HudStatus { vertices: h.count as usize, ..h.state.status() })
    }
    /// Source picker portraits (portraits.rs): created once for a start
    /// screen, released with it. Exact invoice: portraits::GPU_BYTES. One bank
    /// with a pipeline for this renderer's format and each Source UNORM output,
    /// drawn by whichever pass presents the frame (HUD or Source display).
    pub fn prepare_portraits(&mut self) -> Result<()> {
        if self.portraits.is_none() {
            self.portraits = Some(portraits_gpu::Gpu::new(&self.device, self.format)?);
        }
        Ok(())
    }
    pub fn release_portraits(&mut self) {
        self.portraits = None;
    }
    pub fn upload_portrait_head(&mut self, n: u8, head: &portraits::Rgba) -> Result<()> {
        let gpu = self.portraits.as_mut().context("portraits are not prepared")?;
        let bytes = gpu.upload_head(&self.queue, n, head)?;
        let mut u = self.uploads.lock().unwrap();
        u.0 += bytes;
        u.1 += 1;
        Ok(())
    }
    pub fn upload_portrait_large(&mut self, n: u8, large: &portraits::Rgba) -> Result<()> {
        let gpu = self.portraits.as_mut().context("portraits are not prepared")?;
        let bytes = gpu.upload_large(&self.queue, n, large)?;
        let mut u = self.uploads.lock().unwrap();
        u.0 += bytes;
        u.1 += 1;
        Ok(())
    }
    /// The host's quads for this frame (empty hides them); unchanged quads
    /// upload nothing.
    pub fn portrait_quads(&mut self, quads: &[portraits::Quad], width: u32, height: u32) -> Result<()> {
        let Some(gpu) = self.portraits.as_mut() else {
            anyhow::ensure!(quads.is_empty(), "portraits are not prepared");
            return Ok(());
        };
        let bytes = gpu.update(&self.queue, quads, width, height)?;
        if bytes > 0 {
            let mut u = self.uploads.lock().unwrap();
            u.0 += bytes;
            u.1 += 1;
        }
        Ok(())
    }
    pub fn portraits_status(&self) -> Option<portraits::Status> {
        self.portraits.as_ref().map(portraits_gpu::Gpu::status)
    }
    /// Application-owned CPU picture survives scene/device transitions. Missing
    /// map capability is reported to the host, never converted into empty roads.
    pub fn update_minimap(
        &mut self,
        layer: Option<minimap::Layer<'_>>,
        frame: Option<minimap::Frame>,
    ) -> Result<()> {
        self.update_minimap_navigation(layer,frame,None,true)
    }
    pub fn update_minimap_navigation(&mut self,layer:Option<minimap::Layer<'_>>,frame:Option<minimap::Frame>,route:Option<minimap::Route<'_>>,job:bool)->Result<()>{
        self.update_minimap_marks(layer,frame,route,job,&[])
    }
    pub fn update_minimap_marks(&mut self,layer:Option<minimap::Layer<'_>>,frame:Option<minimap::Frame>,route:Option<minimap::Route<'_>>,job:bool,dots:&[minimap::Dot])->Result<()>{
        let map = self
            .minimap
            .as_mut()
            .context("minimap R8 union capability unavailable")?;
        let (bytes, calls) = map.update_navigation(&self.device, &self.queue, layer, frame,route,job,dots)?;
        let mut uploads = self.uploads.lock().unwrap();
        uploads.0 += bytes;
        uploads.1 += calls;
        Ok(())
    }
    pub fn minimap_hit(&self, extent:[u32;2], x:f64,y:f64)->bool {
        self.minimap.as_ref().is_some_and(|map|map.hit(extent,x,y))
    }
    pub fn minimap_status(&self) -> Option<minimap::GpuStatus> {
        self.minimap.as_ref().map(minimap::Gpu::status)
    }
    pub fn prepare_navigation_map(&mut self)->Result<()> {
        anyhow::ensure!(self.source_scene().is_some(),"map requires installed source scene");
        if self.navigation_map.is_none(){self.navigation_map=Some(navigation_map::Gpu::new(&self.device,self.format));}Ok(())
    }
    pub fn update_navigation_map(&mut self,picture:Option<navigation_map::Picture<'_>>,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<()> {
        if self.navigation_map.is_none()&&picture.is_none(){return Ok(());}
        let map=self.navigation_map.as_mut().context("map render resources unavailable")?;
        let(bytes,calls)=map.update(&self.device,&self.queue,picture,cache)?;let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;Ok(())
    }
    pub fn navigation_map_status(&self)->Option<navigation_map::Status>{self.navigation_map.as_ref().map(navigation_map::Gpu::status)}
    pub fn texture(&self, width: u32, height: u32, depth: bool) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(if depth { "depth" } else { "capture" }),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if depth {
                wgpu::TextureFormat::Depth32Float
            } else {
                self.format
            },
            usage: if depth {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
            },
            view_formats: &[],
        })
    }
    pub fn draw(
        &self,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        camera: Camera,
        width: u32,
        height: u32,
    ) {
        let _ = self.draw_frame(view, depth, camera, width, height, None);
    }
    pub fn set_profiling(&mut self, enabled: bool, repeat: u32) {
        self.profiling = enabled;
        self.diagnostic_repeat = repeat.clamp(1, 16);
        *self.timer.lock().unwrap() = if enabled {
            GpuTimer::new(&self.device, &self.queue)
        } else {
            None
        };
    }
    pub fn gpu_samples(&self) -> Vec<GpuSample> {
        let _ = self.device.poll(wgpu::PollType::Poll);
        self.timer
            .lock()
            .unwrap()
            .as_mut()
            .map(|t| t.collect())
            .unwrap_or_default()
    }
    pub fn gpu_status(&self) -> (bool, u64, u64, u64) {
        self.timer
            .lock()
            .unwrap()
            .as_ref()
            .map(|t| (true, t.sampled, t.skipped, t.errors))
            .unwrap_or((false, 0, 0, 0))
    }
    /// Poll without waiting. Legacy and source collectors never consume each
    /// other's tagged slots; callers using both must drain both bounded streams.
    pub fn source_gpu_samples(&self) -> Vec<SourceGpuSample> {
        let _ = self.device.poll(wgpu::PollType::Poll);
        self.timer
            .lock()
            .unwrap()
            .as_mut()
            .map(|t| t.collect_source())
            .unwrap_or_default()
    }
    pub fn source_gpu_status(&self) -> SourceGpuTimingStatus {
        self.timer
            .lock()
            .unwrap()
            .as_ref()
            .map(|t| t.source_status())
            .unwrap_or_default()
    }
    pub fn retained_buffer_bytes(&self) -> u64 {
        let indicators = self.navigation_indicators_status();
        self.camera.size()
            + self.minimap_status().map_or(0, |m| m.buffer_bytes)
            + self.navigation_map_status().map_or(0,|m|m.buffer_bytes)
            + self.navigation_route_status().map_or(0,|m|m.buffer_bytes)
            + indicators.buffer_bytes + indicators.taxi_buffer_bytes + indicators.guide_buffer_bytes
            + self.retained_canopy_buffer_bytes()
            + self.retained_hatch_buffer_bytes()
            + self.retained_detailed_avatar_buffer_bytes()
            + self.retained_city_avatar_buffer_bytes()
            + self.retained_police_person_buffer_bytes()
            + self.retained_lighting_buffer_bytes()
            + self.retained_atmosphere_buffer_bytes()+self.street_lamp_gpu_bytes()
            + self.retained_native_asphalt_uniform_bytes()
            + self.retained_standing_tree_buffer_bytes()
            + self.retained_source_scene_buffer_bytes()
            + self.retained_source_post_buffer_bytes()
            + self.retained_source_mirror_buffer_bytes()
            + self.retained_source_river_buffer_bytes()
            + self.retained_source_streak_buffer_bytes()
            + self.retained_light_fx_buffer_bytes()
            + self.retained_car_environment_buffer_bytes()
            + self.retained_car_shade_buffer_bytes()+self.retained_ironwork_buffer_bytes()+self.retained_castle_buffer_bytes()
            + self.retained_native_stone_buffer_bytes()
            + self.retained_native_display_buffer_bytes()
            + self.retained_native_window_buffer_bytes()
            + self.land_use_bytes()+ self.static_tram_buffer_bytes()+self.mapped_water_buffer_bytes()
            + self.mapped_fence_uniform_bytes()
            + self.precipitation.as_ref().map_or(0, |_|precipitation::GPU_BUFFER_BYTES)
            + if self.chimney_smoke.is_some(){224}else{0}
            + self.spray_status().map_or(0,|s|s.gpu_retained + s.skid_gpu_bytes)
            + self.umbrella_status().map_or(0,|s|s.gpu_retained)
            + if self.local_mist_ready(){(sop_world::local_mist::VERTICES*52*2+sop_world::local_mist::INDICES*2+128)as u64}else{0}
            + self.retained_city_car_buffer_bytes()
            + self.retained_near_city_car_buffer_bytes()
            + self.retained_police_car_buffer_bytes()
            + self.retained_formed_sedan_buffer_bytes()
            + self.retained_formed_coupe_buffer_bytes()
            + self.retained_near_city_driver_buffer_bytes()
            + self.retained_city_cycle_buffer_bytes()
            + self.retained_simple_people_buffer_bytes()
            + self.retained_ground_bag_buffer_bytes()
            + self.retained_stop_sign_buffer_bytes()
            + self.retained_metro_marker_buffer_bytes()
            + self.retained_tram_buffer_bytes()+self.retained_bus_buffer_bytes()+self.retained_heavy_road_buffer_bytes()+self.retained_refuse_bin_buffer_bytes()
            + self.funicular_status().map_or(0,|f|f.bytes)+self.retained_ferry_buffer_bytes()+self.retained_boat_buffer_bytes()
            + self.retained_native_wire_buffer_bytes()
            + self.retained_furniture_bin_buffer_bytes()
            + self.retained_furniture_bench_buffer_bytes()
            + self.frontage_board_buffer_bytes()as u64
            + self.retained_signal_head_buffer_bytes()
            + self.pages.values().map(|p| p.buffer_bytes()).sum::<u64>()
            + {#[cfg(not(target_arch="wasm32"))]{self.shared_landmark_bytes().0}#[cfg(target_arch="wasm32")]{0}}
            + self.vertices.iter().map(|(b, _)| b.size()).sum::<u64>()
            + self
                .actors
                .iter()
                .map(|a| a.vertices.size() + a.indices.size() + a.pose.size())
                .sum::<u64>()
            + self.hud.as_ref().map(|h| h.vertices.size()).unwrap_or(0)
            + self.portraits.as_ref().map_or(0, |_| portraits::INSTANCE_BYTES)
            + self.mission_portraits.as_ref().map_or(0, |_| portraits::INSTANCE_BYTES)
    }
    /// Resident actor atlas and detailed avatar textures, separate from buffers.
    pub fn retained_actor_texture_bytes(&self) -> u64 {
        self.actors.iter().map(Actor::texture_bytes).sum::<u64>()
            + self.retained_detailed_avatar_texture_bytes()
            + self.retained_city_avatar_texture_bytes()
            + self.retained_police_person_texture_bytes()
            + self.retained_simple_people_texture_bytes()
    }
    /// All retained scene textures; named family line items are included here.
    pub fn retained_texture_bytes(&self) -> u64 {
        self.retained_city_car_texture_bytes()+self.retained_castle_texture_bytes()+self.retained_ironwork_texture_bytes()+self.retained_actor_texture_bytes()
            + self.minimap_status().map_or(0, |m| m.texture_bytes)
            + self.navigation_map_status().map_or(0,|m|m.texture_bytes)
            + self.portraits.as_ref().map_or(0, portraits_gpu::Gpu::texture_bytes)
            + self.mission_portraits.as_ref().map_or(0, |_| mission_portraits::TEXTURE_BYTES)
            + self.retained_hatch_texture_bytes()
            + self.retained_tunnel_texture_bytes()
            + self.retained_lighting_texture_bytes()
            + self.retained_atmosphere_texture_bytes()
            + self.retained_native_asphalt_texture_bytes()
            + self.retained_source_post_texture_bytes()
            + self.retained_source_mirror_texture_bytes()
            + self.retained_source_river_texture_bytes()
            + self.retained_car_environment_texture_bytes()
            + self.precipitation.as_ref().map_or(0, |_|precipitation::GPU_TEXTURE_BYTES)
            + if self.local_mist_ready(){sop_world::local_mist::NOISE_BYTES as u64}else{0}
            + self.retained_native_pavement_gpu_bytes()
            + self.retained_native_passage_gpu_bytes()
            + self.retained_native_setts_gpu_bytes()
            + self.retained_standing_tree_texture_bytes()
            + self.mapped_fence_texture_bytes()+self.mapped_water_texture_bytes()
            + self.retained_native_stone_texture_bytes()
            + self.retained_native_masonry_texture_bytes()
            + self.retained_native_shop_signs_texture_bytes()
            + self.retained_native_display_texture_bytes()
            + self.retained_native_window_texture_bytes()
            + self.landmark_texture_bytes()
            + self.retained_near_city_car_texture_bytes()
            + self.retained_police_car_texture_bytes()
            + self.retained_formed_sedan_texture_bytes()
            + self.retained_formed_coupe_texture_bytes()
            + self.retained_stop_sign_texture_bytes()
            + self.retained_metro_marker_texture_bytes()
            + self.retained_tram_texture_bytes()+self.retained_bus_texture_bytes()
            + self.retained_furniture_bin_texture_bytes()
            + self.retained_signal_head_texture_bytes()
    }
    pub fn draw_frame(
        &self,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        camera: Camera,
        width: u32,
        height: u32,
        frame: Option<u64>,
    ) -> DrawStats {
        self.draw_projected_frame(view,depth,CameraUniform::new(camera,width as f32/height as f32),width,height,frame)
    }
    /// Host-provided eye projection for XR. The same retained scene, pipelines
    /// and80-byte camera record serve ordinary and headset views.
    pub fn draw_projected_frame(
        &self,
        view:&wgpu::TextureView,
        depth:&wgpu::TextureView,
        camera_uniform:CameraUniform,
        width:u32,
        height:u32,
        frame:Option<u64>,
    )->DrawStats{
        let profile = self.profiling && frame.is_some();
        self.check_native_wires_source()
            .expect("native wire bank must belong to this renderer and scene");
        self.flush_native_wire_poles().expect("current Source post draw upload");
        {let(bytes,calls)=self.flush_standing_trees().expect("current standing tree draw upload");let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}
        self.check_cockpit_visibility(false)
            .expect("cockpit visibility must match actual renderer path");
        let draw_start = profile.then(Instant::now);
        let mut stats = DrawStats::default();
        let mut timer = self.timer.lock().unwrap();
        let slot = if profile {
            timer.as_mut().and_then(|t| t.acquire())
        } else {
            None
        };
        let camera_matrix = camera_uniform.view_projection;
        self.queue
            .write_buffer(&self.camera, 0, bytemuck::bytes_of(&camera_uniform));
        let encode_start = profile.then(Instant::now);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Prague tile"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.38,
                            g: 0.55,
                            b: 0.72,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: timer
                    .as_ref()
                    .and_then(|t| slot.map(|i| t.writes(i, false))),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0.,0.,width as f32,height as f32,0.,1.);
            pass.set_scissor_rect(0,0,width,height);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            let world_start = profile.then(Instant::now);
            for _ in 0..self.diagnostic_repeat {
                pass.set_pipeline(&self.pipeline);
                for (vertices, count) in &self.vertices {
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.draw(0..*count, 0..1);
                    stats.world_draws += 1;
                    stats.world_chunks += 1;
                    stats.triangles += *count as u64 / 3;
                }
                let mut material_state = (sop_world::MaterialFamily::FlatLit, false);
                #[cfg(not(target_arch="wasm32"))]
                let mut batch = crate::pages::PrimaryBatch::default();
                for page in self.pages.values().filter(|p|p.renderable()) {
                    for chunk in &page.chunks {
                        stats.world_chunks += 1;
                        if !chunk
                            .visibility
                            .visible(self.world_view.0, self.world_view.1)
                        {
                            stats.world_hidden += 1;
                            continue;
                        }
                        if !chunk.visible(camera_matrix) {
                            stats.world_culled += 1;
                            continue;
                        }
                        let state = (chunk.material, chunk.double_sided);
                        if state != material_state {
                            #[cfg(not(target_arch="wasm32"))]
                            batch.flush(&mut pass);
                            if matches!(chunk.material,sop_world::MaterialFamily::KerbStone|sop_world::MaterialFamily::GraniteTread|sop_world::MaterialFamily::CharlesStone|sop_world::MaterialFamily::FlatLit|sop_world::MaterialFamily::Asphalt|sop_world::MaterialFamily::Pavement|sop_world::MaterialFamily::Setts|sop_world::MaterialFamily::AreaAsphalt|sop_world::MaterialFamily::AreaSetts|sop_world::MaterialFamily::ShelteredAsphalt|sop_world::MaterialFamily::CourtPaint|sop_world::MaterialFamily::ZebraPaint|sop_world::MaterialFamily::TactileStuds|sop_world::MaterialFamily::TactileRibs|sop_world::MaterialFamily::LanePaint|sop_world::MaterialFamily::ParkingPaint|sop_world::MaterialFamily::HatchPaint|sop_world::MaterialFamily::TaperPaint|sop_world::MaterialFamily::CyclePaint|sop_world::MaterialFamily::ArrowPaint|sop_world::MaterialFamily::Dirt|sop_world::MaterialFamily::PathMosaic|sop_world::MaterialFamily::BedLawn|sop_world::MaterialFamily::TramBallast|sop_world::MaterialFamily::LegacyBridge|sop_world::MaterialFamily::AreaFlatLit) {
                                let pipeline = if chunk.double_sided {
                                    self.double_sided_pipeline
                                        .as_ref()
                                        .expect("streamed pipelines prepared before readiness")
                                } else {
                                    &self.pipeline
                                };
                                pass.set_pipeline(pipeline);
                            } else {
                                let materials = self
                                    .tunnel_materials
                                    .as_ref()
                                    .expect("tunnel finishes prepared before readiness");
                                pass.set_pipeline(
                                    &materials.pipelines[usize::from(chunk.double_sided)],
                                );
                                pass.set_bind_group(1, materials.bind(chunk.material), &[]);
                            }
                            material_state = state;
                        }
                        #[cfg(not(target_arch="wasm32"))]
                        {
                            batch.draw(&mut pass, chunk, 0, &mut stats);
                        }
                        #[cfg(target_arch="wasm32")]
                        {
                            pass.set_vertex_buffer(0, chunk.vertices());
                            pass.set_index_buffer(chunk.indices(), wgpu::IndexFormat::Uint32);
                            pass.draw_indexed(0..chunk.count, 0, 0..1);
                        }
                        #[cfg(target_arch="wasm32")]
                        { stats.world_draws += 1; }
                        if chunk.role==sop_world::render_roles::Role::GroundUtility{stats.utility_draws+=1;stats.utility_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::GroundCourtPaint{stats.court_paint_draws+=1;stats.court_paint_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::GroundRoadPaint{stats.zebra_draws+=1;stats.zebra_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::GroundTactile{stats.tactile_draws+=1;stats.tactile_triangles+=u64::from(chunk.count)/3;}
                        stats.triangles += chunk.count as u64 / 3;
                    }
                }
                #[cfg(not(target_arch="wasm32"))]
                batch.flush(&mut pass);
                pass.set_pipeline(&self.pipeline);
                for (chunk,is_board) in self.pages.values().filter(|p|p.renderable()).flat_map(|p|p.stone.iter().chain(p.close.iter().flat_map(|c|&c.parts))).map(|c|(c,false)).chain(self.frontage_boards.iter().flat_map(|b|b.parts.iter().map(|p|(&p.chunk,true)))) {
                        stats.world_chunks += 1;
                        if !chunk
                            .visibility
                            .visible(self.world_view.0, self.world_view.1)
                        {
                            stats.world_hidden += 1;
                            continue;
                        }
                        if !chunk.visible(camera_matrix) {
                            stats.world_culled += 1;
                            continue;
                        }
                        if matches!(chunk.family, sop_world::facade_route::FacadeFamily::RoofFitting(_)) {
                            continue;
                        }
                        chunk.draw(&mut pass, false);
                        stats.world_draws += 1;
                        if is_board {stats.frontage_board_draws+=1;}
                        if chunk.family == sop_world::facade_route::FacadeFamily::Stone {
                            stats.world_stone_draws += 1;
                            stats.world_stone_fallback_draws += 1;
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Display {
                            stats.world_display_draws += 1;
                            stats.world_display_fallback_draws += 1;
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Masonry {
                            stats.world_masonry_draws += 1;
                            stats.world_masonry_fallback_draws += 1;
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Metal {
                            stats.world_metal_draws += 1;
                            stats.world_metal_fallback_draws += 1;
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Finish {
                            stats.world_finish_draws += 1;
                            stats.world_finish_fallback_draws += 1;
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::ShopSign {
                            stats.world_shop_sign_draws += 1;
                            stats.world_shop_sign_fallback_draws += 1;
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Paint {
                            stats.world_paint_draws += 1;
                            stats.world_paint_fallback_draws += 1;
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::FlatEquipment {
                            stats.flat_equipment_draws += 1;
                            stats.flat_equipment_triangles += u64::from(chunk.count) / 3;
                            stats.flat_equipment_fallback_draws += 1;
                        } else if matches!(chunk.family,sop_world::facade_route::FacadeFamily::Shell|sop_world::facade_route::FacadeFamily::OsmBuilding|sop_world::facade_route::FacadeFamily::RoofSurface) {
                            stats.world_shell_draws+=1;stats.world_shell_fallback_draws+=1;
                        } else {
                            stats.world_atlas_draws += 1;
                            stats.world_atlas_fallback_draws += 1;
                        }
                        stats.triangles += u64::from(chunk.count) / 3;
                }
            }
            if let Some(wires) = &self.native_wires {
                wires.draw(&mut pass, false, camera_matrix, &mut stats);
            }
            stats.world_encode_ms = world_start
                .map(|t| t.elapsed().as_secs_f64() * 1000.)
                .unwrap_or(0.);
            let actors_start = profile.then(Instant::now);
            if let Some(markers) = &self.metro_markers {
                markers.draw(&mut pass,&mut stats,false,false);
            }
            if let Some(signs) = &self.stop_signs {
                signs.draw(&mut pass, &mut stats, false, false);
            }
            if let Some(cars) = &self.city_cars {
                cars.draw(&mut pass, &cars.legacy, &mut stats);
            }
            if let Some(cars) = &self.near_city_cars {
                cars.draw(&mut pass, &mut stats, false, false);
            }
            if let Some(cars) = &self.police_cars {
                cars.draw(&mut pass, &mut stats, false, false);
            }
            if let Some(drivers) = &self.near_city_drivers {
                drivers.draw(&mut pass, &mut stats, false);
            }
            if let Some(cycles) = &self.city_cycles {
                cycles.draw(&mut pass, &mut stats, false,None);
            }
            if let Some(people) = &self.simple_people {
                people.draw(&mut pass, &mut stats, false);
            }
            if let Some(bags) = &self.ground_bags {
                bags.draw(&mut pass, &mut stats, false);
            }
            if let Some(people) = &self.city_avatars {
                people.draw(&mut pass, &mut stats, false);
            }
            for people in self.police_people.iter().flatten() {
                people.draw(&mut pass, &mut stats, false);
            }
            if let Some(canopy) = self.canopy.as_ref().filter(|c| c.visible) {
                pass.set_bind_group(1, &canopy.bind, &[]);
                for (i, vertices) in [&canopy.wing, &canopy.cords].into_iter().enumerate() {
                    pass.set_pipeline(&canopy.pipelines[i]);
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.draw(0..if i == 0 { 84 } else { 8 }, 0..1);
                    stats.actor_draws += 1;
                }
                stats.triangles += 28;
            }
            if let Some(pipeline) = &self.actor_pipeline {
                pass.set_pipeline(pipeline);
                for (index, actor) in self.actors.iter().enumerate() {
                    if (index == 0 && (!self.avatar_visible || self.detailed_avatar_visible || self.first_person_avatar)) || (index == 1 && !self.original_hatch_visible) {
                        continue;
                    }
                    pass.set_bind_group(1, &actor.bind, &[]);
                    pass.set_vertex_buffer(0, actor.vertices.slice(..));
                    pass.set_index_buffer(actor.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..actor.count, 0, 0..1);
                    stats.actor_draws += 1;
                    stats.triangles += actor.count as u64 / 3;
                }
            }
            if let Some(avatar) = self
                .detailed_avatar
                .as_ref()
                .filter(|_| self.detailed_avatar_visible && !self.cockpit_self_hidden())
            {
                avatar.draw(&mut pass, &mut stats,self.first_person_avatar);
            }
            if let Some(hatch)=&self.hatch{hatch.draw_secondary(&mut pass,false,&mut stats);}
            if let Some(hatch) = &self.hatch && self.original_hatch_visible {
                // Glazing follows every opaque actor. One double-sided pass,
                // source depth testing retained, no transparent depth writes.
                hatch.draw(&mut pass, false, &mut stats);
            }
            if let Some(cars) = &self.near_city_cars {
                cars.draw(&mut pass, &mut stats, false, true);
            }
            if let Some(cars) = &self.police_cars {
                cars.draw(&mut pass, &mut stats, false, true);
            }
            if let Some(hatch)=&self.hatch{hatch.draw_secondary(&mut pass,true,&mut stats);}
            if let Some(hatch) = &self.hatch
                && self.original_hatch_visible
                && !self.original_hatch_cockpit
            {
                hatch.draw(&mut pass, true, &mut stats);
            }
            if let Some(markers) = &self.metro_markers {
                markers.draw(&mut pass,&mut stats,false,true);
            }
            if let Some(signs) = &self.stop_signs {
                signs.draw(&mut pass, &mut stats, false, true);
            }
            stats.actors_encode_ms = actors_start
                .map(|t| t.elapsed().as_secs_f64() * 1000.)
                .unwrap_or(0.);
        }
        let hud_start = profile.then(Instant::now);
        let mut portraits_drawn = None;
        let mut mission_portraits_drawn = None;
        let mut poster_drawn = None;
        if self.hud.is_some()
            || self.minimap_status().is_some_and(|m| m.visible)
            || self.portraits.as_ref().is_some_and(portraits_gpu::Gpu::visible)
            || self.mission_portraits.as_deref().is_some_and(mission_portraits_gpu::Gpu::visible)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("HUD"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: timer.as_ref().and_then(|t| slot.map(|i| t.writes(i, true))),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(map) = &self.minimap {
                stats.minimap_draws += map.draw(&mut pass, self.format);
            }
            if let Some(hud) = &self.hud {
                stats.hud_draws += hud.draw_controls_behind_dialogue(&mut pass,&hud.pipeline);
            }
            // Picker poster under the text panel, which stays on top.
            if let Some(bank) = &self.start_poster {
                poster_drawn = bank.draw(&mut pass,self.format,portraits::Output::Hud);
                stats.hud_draws += u64::from(poster_drawn.is_some());
            }
            if let Some(pictures)=&self.mission_portraits{
                mission_portraits_drawn=pictures.draw(&mut pass,self.format,portraits::Output::Hud);
                stats.hud_draws+=u64::from(mission_portraits_drawn.is_some());
            }
            if let Some(portraits) = &self.portraits {
                portraits_drawn =
                    portraits.draw(&mut pass, self.format, portraits::Output::Hud);
                stats.hud_draws += u64::from(portraits_drawn.is_some());
            }
            if let Some(hud) = &self.hud {
                pass.set_pipeline(&hud.pipeline);
                pass.set_bind_group(0,&hud.fonts,&[]);
                pass.set_vertex_buffer(0, hud.vertices.slice(..));
                pass.draw(0..hud.state.foreground_end(hud.count), 0..1);
                stats.hud_draws += 1;
            }
        }
        stats.hud_encode_ms = hud_start
            .map(|t| t.elapsed().as_secs_f64() * 1000.)
            .unwrap_or(0.);
        if let Some(i) = slot {
            timer
                .as_ref()
                .unwrap()
                .resolve(i, &mut encoder, self.hud.is_some());
        }
        let commands = encoder.finish();
        stats.encode_ms = encode_start
            .map(|t| t.elapsed().as_secs_f64() * 1000.)
            .unwrap_or(0.);
        let submit_start = profile.then(Instant::now);
        self.queue.submit([commands]);
        if let (Some(pictures),Some(drawn))=(&self.mission_portraits,mission_portraits_drawn){pictures.submitted(drawn);}
        if let (Some(bank),Some(drawn))=(&self.start_poster,poster_drawn){bank.submitted(drawn);}
        if let (Some(portraits), Some(drawn)) = (&self.portraits, portraits_drawn) {
            portraits.submitted(drawn);
        }
        stats.submit_ms = submit_start
            .map(|t| t.elapsed().as_secs_f64() * 1000.)
            .unwrap_or(0.);
        if let Some(i) = slot {
            timer
                .as_mut()
                .unwrap()
                .map(i, frame.unwrap(), self.hud.is_some());
        }
        if profile {
            let mut u = self.uploads.lock().unwrap();
            stats.upload_bytes = u.0 + std::mem::size_of_val(&camera_uniform) as u64;
            stats.upload_calls = u.1 + 1;
            *u = (0, 0);
        }
        stats.total_cpu_ms = draw_start
            .map(|t| t.elapsed().as_secs_f64() * 1000.)
            .unwrap_or(0.);
        stats
    }
}

impl Renderer {
    /// Acknowledges all writes from the complete portable Source kit, including
    /// the final tunnel/canopy resources. Keep cold credit alive through this.
    pub async fn wait_source_preparation(&self) -> Result<()> {
        gpu_ready::wait(
            &self.device, &self.queue, self.queue.submit([]), &self.device_loss,
            &self.lighting_owner, std::time::Duration::from_secs(30),
            "Source material kit preparation",
        ).await
    }
}

/// Five-column lettering shared with in-world station signs.
pub fn sign_glyph(c: char) -> [u8; 9] { hud::sign_glyph(c) }
