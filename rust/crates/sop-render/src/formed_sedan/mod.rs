//! Uninstalled complete source coachwork/coachglass kit: explicit NativeSunHemi.
//! Source environment/probe/local lights/shadows remain independent gaps.
crate::antialiasing::visit::fields!(ReadyFormedSedan; pipelines; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::{
    CameraUniform, Renderer,
    hatch::HatchPose,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_core::{Camera, city_identity::CityActorId};
use sop_world::models::{ModelIdentity, formed_sedan::PreparedFormedSedan};
use std::{mem::size_of, ops::Range, sync::Arc};
use wgpu::util::DeviceExt;
mod gpu;
pub(crate) use gpu::upload_mips_levels;
pub mod textures;
pub const MAX_INSTANCES: usize = 1024;
pub const POSE_BYTES: usize = 416;
pub const MAX_GEOMETRY_BYTES: usize = 16 * 1024 * 1024;
pub const OWNED_GPU_BYTES: u64 =
    4035332 + (MAX_INSTANCES * POSE_BYTES) as u64 + 16 + textures::GPU_BYTES;
pub const PREPARATION_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Profile {
    NativeSunHemi,
    PortableSunHemi,
}
#[derive(Clone, Copy, Debug)]
pub struct Weather {
    wet: f32,
    snow: f32,
}
impl Weather {
    pub fn new(wet: f32, snow: f32) -> Result<Self> {
        ensure!(
            [wet, snow]
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v)),
            "formed actual weather invalid"
        );
        Ok(Self { wet, snow })
    }
    pub fn wet(self) -> f32 {
        self.wet
    }
    pub fn snow(self) -> f32 {
        self.snow
    }
}
#[derive(Clone, Copy)]
pub struct Frame {
    camera: CameraUniform,
    weather: [f32; 4],
}
impl Frame {
    pub fn new(camera: Camera, aspect: f32, wet: f32, snow: f32) -> Result<Self> {
        ensure!(
            camera
                .eye
                .into_iter()
                .chain(camera.target)
                .chain(camera.up)
                .all(f64::is_finite)
                && camera.fov.is_finite()
                && (0. ..180.).contains(&camera.fov)
                && camera.fov > 0.
                && camera.near.is_finite()
                && (0. ..4000.).contains(&camera.near)
                && camera.near > 0.,
            "formed camera projection invalid"
        );
        let eye = glam::DVec3::from(camera.eye);
        let target = glam::DVec3::from(camera.target);
        let up = glam::DVec3::from(camera.up);
        ensure!(
            (target - eye).length_squared() > 1e-20
                && (target - eye).cross(up).length_squared() > 1e-20,
            "formed camera basis invalid"
        );
        ensure!(
            aspect.is_finite()
                && aspect > 0.
                && [wet, snow]
                    .into_iter()
                    .all(|v| v.is_finite() && (0. ..=1.).contains(&v)),
            "formed camera aspect/weather invalid"
        );
        let camera = CameraUniform::new(camera, aspect);
        ensure!(
            bytemuck::cast_slice::<CameraUniform, f32>(&[camera])
                .iter()
                .all(|v| v.is_finite()),
            "formed camera invalid"
        );
        Ok(Self {
            camera,
            weather: [wet, snow, 0., 0.],
        })
    }
    pub fn camera(&self) -> &CameraUniform {
        &self.camera
    }
}
/// Source pose BEFORE dial-length packing. It carries the producer's actual
/// matrix, paint, doors, steer/travel/quaternion and registration. Never advances
/// motion; occupancy and speed must be supplied from the genuine body role.
#[derive(Clone, Copy)]
pub struct Instance {
    pub dents:crate::city_cars::near::dents::Dents,
    pub id: CityActorId,
    pub pose: HatchPose,
    pub physical: bool,
    pub occupied: bool,
    pub forward_speed: f64,
}
/// Existing source pose144B + controls16B + actual Source blow rows256B.
/// One bounded family buffer preserves its standalone material API.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FormedPose {
    source: HatchPose,
    controls: [f32; 4],
    blows:crate::city_cars::near::dents::Dents,
}
const _:()=assert!(size_of::<FormedPose>()==POSE_BYTES);
const _:()=assert!(std::mem::offset_of!(FormedPose,source)==0&&std::mem::offset_of!(FormedPose,controls)==144&&std::mem::offset_of!(FormedPose,blows)==160);
impl Instance {
    pub fn packed(self) -> Result<FormedPose> {
        self.dents.validate()?;
        ensure!(
            self.forward_speed.is_finite() && self.forward_speed.abs() < 1e7,
            "formed actual speed invalid"
        );
        ensure!(
            self.physical == (self.pose.roll[3] < 0.),
            "formed Physical/source wheel sign mismatch"
        );
        let mut validate = self.pose;
        validate.roll[3] = -validate.roll[3].abs();
        validate.validate()?;
        let dial = if self.occupied {
            2. + (self.forward_speed.abs() * 3.6 / 240.).min(1.)
        } else {
            1.
        };
        Ok(FormedPose {
            source: self.pose,
            blows:self.dents,
            controls: [
                f32::from(self.occupied),
                dial as f32,
                f32::from(self.physical),
                0.,
            ],
        })
    }
}
#[derive(Default)]
struct Staging {
    poses: Vec<FormedPose>,
    ids: Vec<u64>,
    cockpit: Option<CityActorId>,
}
impl Staging {
    fn new() -> Self {
        Self {
            poses: Vec::with_capacity(MAX_INSTANCES),
            ids: Vec::with_capacity(MAX_INSTANCES),
            cockpit: None,
        }
    }
    fn prepare(&mut self, instances: &[Instance]) -> Result<()> {
        self.prepare_cockpit(instances, None)
    }
    fn prepare_cockpit(
        &mut self,
        instances: &[Instance],
        cockpit: Option<CityActorId>,
    ) -> Result<()> {
        ensure!(instances.len() <= MAX_INSTANCES, "formed instance cap");
        self.ids.clear();
        for i in instances {
            let _ = i.packed()?;
            self.ids.push(i.id.encoded());
        }
        self.ids.sort_unstable();
        ensure!(
            self.ids.windows(2).all(|p| p[0] != p[1]),
            "duplicate formed CityID"
        );
        ensure!(
            cockpit.is_none()
                || instances
                    .iter()
                    .any(|i| Some(i.id) == cockpit && i.occupied),
            "cockpit not actual occupied formed cohort member"
        );
        self.poses.clear();
        for i in instances {
            let mut pose = i.packed()?;
            pose.controls[3] = f32::from(cockpit == Some(i.id));
            self.poses.push(pose);
        }
        self.cockpit = cockpit;
        Ok(())
    }
    fn bytes(&self) -> usize {
        self.poses.capacity() * POSE_BYTES + self.ids.capacity() * size_of::<u64>()
    }
}
pub struct ReadyFormedSedan {
    owner: ModelIdentity,
    instrument: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    lighting: Arc<()>,
    profile: SourceProfile,
    preparation:Profile,
    samples: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    poses: crate::road_pose::Bank,
    weather: wgpu::Buffer,
    pose_bind: wgpu::BindGroup,
    material_bind: wgpu::BindGroup,
    pipelines: [crate::sun_shadows::Pipeline; 2],
    _textures: [wgpu::Texture; 2],
    registration: wgpu::Texture,
    shared_registration_bytes: u64,
    opaque: Range<u32>,
    glass: Range<u32>,
    staging: Staging,
    count: u32,
    camera: Option<CameraUniform>,
    cockpit: Option<CityActorId>,
    /// The car environment whose views the material group embeds.
    environment: Arc<()>,
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) probe_sampling:Option<Arc<crate::car_probe::Sampling>>,
}
impl ReadyFormedSedan {
    pub(crate) fn sky_reflection(&self)->bool{self.profile==SourceProfile::BaseLightingAtmosphereNoPost}
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.poses.buffer_bytes()+self.poses.texture_bytes()+self.weather.size()}
    pub fn cockpit_id(&self) -> Option<CityActorId> {
        self.cockpit
    }
    pub fn owns(&self, s: &PreparedFormedSedan) -> bool {
        s.owns(&self.owner) && s.instruments().is_some_and(|p| p.owns(&self.instrument))
    }
    pub fn profile(&self) -> Profile {
        self.preparation
    }
    pub fn sample_count(&self) -> u32 {
        self.samples
    }
    pub fn instance_count(&self) -> u32 {
        self.count
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size() + self.poses.buffer_bytes() + self.weather.size()
    }
    pub fn texture_bytes(&self) -> u64 {
        self._textures.iter().map(crate::texture_resolution::rgba_texture_bytes).sum::<u64>()+self.poses.texture_bytes()
    }
    pub fn pose_texture_bytes(&self)->u64{self.poses.texture_bytes()}
    pub fn retained_gpu_bytes(&self) -> u64 {
        self.buffer_bytes() + self.texture_bytes()
    }
    /// Already charged to the retained Hatch atlas owner, never add twice.
    pub fn shared_registration_bytes(&self) -> u64 {
        self.shared_registration_bytes
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() + self.staging.bytes()
    }
    pub fn check(&self, r: &Renderer, s: &PreparedFormedSedan) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            self.owns(s)
                && Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation,
            "formed model/renderer/generation mismatch"
        );
        let scene = r
            .source_scene
            .as_ref()
            .context("formed source scene removed")?;
        r.check_source_owner(scene)?;
        ensure!(
            Arc::ptr_eq(&self.scene, scene.city_token())
                && scene.profile() == self.profile
                && scene.sample_count() == self.samples,
            "formed scene/profile/samples mismatch"
        );
        let light = r
            .shared_lighting
            .as_ref()
            .context("formed shared light removed")?;
        ensure!(
            Arc::ptr_eq(&self.lighting, light.atmosphere_resources().3),
            "formed light replaced"
        );
        ensure!(
            r.hatch
                .as_ref()
                .context("formed plate owner removed")?
                .registration_resources()
                .0
                == &self.registration,
            "formed registration owner replaced"
        );
        ensure!(
            Arc::ptr_eq(&r.car_environment()?.token, &self.environment),
            "formed car environment replaced"
        );
        Ok(())
    }
    pub fn check_camera(&self, camera: &CameraUniform) -> Result<()> {
        ensure!(
            self.camera
                .as_ref()
                .is_some_and(|c| bytemuck::bytes_of(c) == bytemuck::bytes_of(camera)),
            "formed picture/camera mismatch"
        );
        Ok(())
    }
    /// Bounded existing staging writes after complete immutable preflight, no resources,
    /// bindings, clocks or heap growth. Error keeps published count/camera.
    pub fn update(
        &mut self,
        r: &Renderer,
        source: &PreparedFormedSedan,
        frame: Frame,
        instances: &[Instance],
    ) -> Result<()> {
        self.check(r, source)?;
        self.stage_instances(instances)?;
        r.device_loss.check_owner(&r.lighting_owner)?;
        self.publish(&r.queue, frame);
        Ok(())
    }
    pub(crate) fn stage_instances(&mut self, instances: &[Instance]) -> Result<()> {
        self.staging.prepare(instances)
    }
    pub(crate) fn stage_instances_with_cockpit(
        &mut self,
        instances: &[Instance],
        id: Option<CityActorId>,
    ) -> Result<()> {
        self.staging.prepare_cockpit(instances, id)
    }
    pub(crate) fn publish(&mut self, queue: &wgpu::Queue, frame: Frame)->u64 {
        let calls=self.poses.write(queue,bytemuck::cast_slice(&self.staging.poses));
        queue.write_buffer(&self.weather, 0, bytemuck::cast_slice(&frame.weather));
        self.count = self.staging.poses.len() as u32;
        self.camera = Some(frame.camera);
        self.cockpit = self.staging.cockpit;
        calls+1
    }
    pub(crate) fn clear(&mut self) {
        self.count = 0;
        self.camera = None;
        self.cockpit = None;
        self.staging.cockpit = None;
        self.staging.poses.clear();
        self.staging.ids.clear();
    }
    /// Parent installs/checks coherent group0 camera and group3 lighting/fog.
    /// Call opaque with the scene, glazing in its transparent phase before grade.
    pub(crate) fn draw<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, glass: bool) {
        if self.count == 0 {
            return;
        }
        p.set_pipeline(&self.pipelines[usize::from(glass)]);
        p.set_bind_group(1, &self.pose_bind, &[]);
        p.set_bind_group(2, &self.material_bind, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(
            if glass {
                self.glass.clone()
            } else {
                self.opaque.clone()
            },
            0,
            0..self.count,
        );
    }
    pub(crate) fn draw_sun_shadow<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, glass: bool) {
        if self.count == 0 {
            return;
        }
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&self.pipelines[usize::from(glass)]));
        p.set_bind_group(1, &self.pose_bind, &[]);
        p.set_bind_group(2, &self.material_bind, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(
            if glass {
                self.glass.clone()
            } else {
                self.opaque.clone()
            },
            0,
            0..self.count,
        );
    }
}
pub fn shader(profile: SourceProfile) -> String {
    let atmosphere = if profile == SourceProfile::BaseLightingAtmosphereNoPost {
        include_str!("atmosphere.wgsl")
    } else {
        "fn formed_fog(c:vec4<f32>,depth:f32)->vec4<f32>{return c;}"
    };
    let sun=if profile==SourceProfile::BaseLightingAtmosphereNoPost{crate::sun_shadows::WGSL}else{"fn source_sun_visibility(world:vec3<f32>,normal:vec3<f32>)->f32{return 1.;}"};
    let lamps=if profile==SourceProfile::BaseLightingAtmosphereNoPost{crate::street_lamps::WGSL}else{"fn source_lamp_base(w:vec3<f32>,n:vec3<f32>,has_normal:bool,roofs:bool)->vec3<f32>{return vec3(0.);}\nfn source_lamp_diffuse(c:vec3<f32>,n:vec3<f32>)->vec3<f32>{return c;}"};
    let mut source=format!(
        "{sun}\n{lamps}\n{}\n{}\n{}\n{}\n{atmosphere}\n{}\n{}",
        crate::material_closure::WGSL,
        crate::light_models::WGSL,
        include_str!("formed.wgsl").replace("*cloud_at(world)","*cloud_at(world)*source_sun_visibility(world,n)").replace("cloud_at(i.world)","(cloud_at(i.world)*source_sun_visibility(i.world,n))"),crate::city_cars::near::dents::WGSL.replace("@group(1) @binding(2) var<storage,read> dents_bank:array<DentRows>;", "").replace("dents_bank[instance].rows","cars[instance].blows.rows"),
        crate::car_environment::frame::wgsl(),crate::source_wear::WGSL
    );
    crate::hero_sky::append(&mut source,profile);source
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {validate_limits_mode(l,crate::road_pose::Mode::Storage)}
pub(super) fn validate_limits_mode(l:&wgpu::Limits,mode:crate::road_pose::Mode)->Result<()>{
    ensure!(
        (mode==crate::road_pose::Mode::UintTexture||l.max_storage_buffers_per_shader_stage >= 1
            && l.max_storage_buffer_binding_size >= (MAX_INSTANCES * POSE_BYTES) as u64)
            && l.max_buffer_size >= 5_000_000
            && l.max_vertex_buffer_array_stride >= 52
            && l.max_vertex_buffers >= 1
            && l.max_vertex_attributes >= 7
            && l.max_bind_groups >= 4
            && l.max_bind_groups_plus_vertex_buffers >= 5
            && l.max_bindings_per_bind_group >= 8
            && l.max_sampled_textures_per_shader_stage >= 8
            && l.max_samplers_per_shader_stage >= 6
            && l.max_inter_stage_shader_variables >= 16
            && l.max_uniform_buffers_per_shader_stage >= 3
            && l.max_uniform_buffer_binding_size >= 304
            && l.max_texture_dimension_2d >= 512
            && l.max_texture_array_layers >= 1
            && l.max_inter_stage_shader_variables >= 12,
        "formed storage/geometry/texture/binding limits"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn camera() -> Camera {
        Camera {
            eye: [0., 2., 6.],
            target: [0., 1., 0.],
            up: [0., 1., 0.],
            fov: 55.,
            near: 0.2,
        }
    }
    #[test]
    #[ignore = "requires existing actual source CPU cache; no device"]
    fn actual_complete_source_preflights_geometry_and_requires_both_real_textures() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let cache = std::fs::read(
            std::env::var_os("SOP_FORMED_SEDAN_CACHE")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| root.join(".codex-attachments/cache-e0af0444/formed-sedan-v1.bin")),
        )
        .unwrap();
        let cars = std::fs::read(root.join("public/e0af0444/cars.glb")).unwrap();
        let sedan = std::fs::read(root.join("public/e0af0444/sedan-street.glb")).unwrap();
        let weave = std::fs::read(root.join("public/sedan-upholstery.webp")).unwrap();
        let mut source = PreparedFormedSedan::decode(&cache, &cars, &sedan, Some(&weave)).unwrap();
        gpu::validate_source(&source, &wgpu::Limits::default()).unwrap();
        assert!(textures::decode(&source).is_err());
        source
            .attach_instruments(Arc::new(
                sop_world::models::formed_sedan::textures::InstrumentTexture::from_embedded()
                    .unwrap(),
            ))
            .unwrap();
        let bases = textures::decode(&source).unwrap();
        assert_eq!(bases.instruments.len(), 524288);
        assert_eq!(bases.upholstery.len(), 1048576);
        let mut no_weave = PreparedFormedSedan::decode(&cache, &cars, &sedan, None).unwrap();
        no_weave
            .attach_instruments(source.instruments().unwrap().clone())
            .unwrap();
        assert!(textures::decode(&no_weave).is_err());
    }
    #[test]
    fn both_forward_profiles_are_valid_wgsl_without_a_device() {
        for profile in [
            SourceProfile::BaseLightingNoPost,
            SourceProfile::BaseLightingAtmosphereNoPost,
        ] {
            let code = shader(profile);
            let module = wgpu::naga::front::wgsl::parse_str(&code)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
            let (_, pose) = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("Pose"))
                .unwrap();
            match &pose.inner {
                wgpu::naga::TypeInner::Struct { members, span } => {
                    assert_eq!(*span, POSE_BYTES as u32);
                    assert_eq!(members.last().unwrap().offset, 160);
                }
                _ => panic!("pose ABI"),
            }
            assert!(code.contains("normalize(roll.xy)"));
            assert!(code.contains("hinge.z> -1."));
            assert!(code.contains(".010"));
            assert!(code.contains("round(fract(painted)*16.)"));
            assert!(code.contains("@location(10) @interpolate(flat) glass_hidden:u32"));
            assert!(code.contains("o.glass_hidden=u32(car.controls.w)"));
            assert!(code.contains(
                "let color=shade(i,front,true);if(i.glass_hidden!=0u){discard;}return color;"
            ));
            let (_,output)=module.types.iter().find(|(_,t)|t.name.as_deref()==Some("Out")).unwrap();
            let wgpu::naga::TypeInner::Struct{members,..}=&output.inner else{panic!("formed output ABI");};
            // Actual Vulkan startup rejected 16 user varyings once Position
            // and FrontFacing consumed the portable pipeline budget. Keep all
            // Source wear inputs and pack only the four smooth scalar controls.
            let varyings=members.iter().filter(|m|matches!(m.binding,Some(wgpu::naga::Binding::Location{..}))).count();
            assert!(varyings+2<=wgpu::Limits::default().max_inter_stage_shader_variables as usize,"formed fragment inputs including builtins exceed portable limit");
            let surface=members.iter().find(|m|m.name.as_deref()==Some("surface")).unwrap();
            assert!(matches!(module.types[surface.ty].inner,wgpu::naga::TypeInner::Vector{size:wgpu::naga::VectorSize::Quad,..}));
            for(name,location)in[("coat",12),("car_area",13)]{
                let field=members.iter().find(|m|m.name.as_deref()==Some(name)).unwrap();
                assert!(matches!(field.binding,Some(wgpu::naga::Binding::Location{location:actual,..}) if actual==location));
            }
            assert!(code.contains("o.coat=select(1.,mix(.08,1.,smoothstep(.035,.17,brightness))"));
            assert!(code.contains("finish*source_coach_reflection(car_coat(c,n,v,"));
            assert!(code.contains("glass||code==1.,glass)"));
            crate::hero_sky::assert_source_contract(&code,profile);
            #[cfg(not(target_arch="wasm32"))]
            if profile==SourceProfile::BaseLightingAtmosphereNoPost{
                let probe=crate::car_probe::installed_shader(code.clone().into()).unwrap();
                assert!(probe.contains("fn source_coach_probe_active()->bool{return car_probe.at.w>=.5;}"));
                let m=wgpu::naga::front::wgsl::parse_str(&probe).unwrap();
                wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::all()).validate(&m).unwrap();
            }
        }
        fn send<T: Send>(_: T) {}
        fn future(r: &Renderer, s: &PreparedFormedSedan) {
            send(r.prepare_formed_sedan(s));
        }
        let _ = future;
    }
    #[test]
    fn layouts_caps_weather_and_mip_contracts_are_explicit() {
        crate::hero_sky::assert_portable_layout(&gpu::pose_entries(crate::road_pose::Mode::UintTexture),&gpu::material_entries());
        assert_eq!(size_of::<HatchPose>(), 144);
        assert_eq!(size_of::<FormedPose>(), POSE_BYTES);
        assert_eq!(std::mem::offset_of!(FormedPose, controls), 144);
        assert_eq!(
            size_of::<sop_world::models::near_traffic::NearTrafficVertex>(),
            52
        );
        validate_limits(&wgpu::Limits::default()).unwrap();
        assert!(validate_limits(&wgpu::Limits::downlevel_webgl2_defaults()).is_err());
        assert_eq!(textures::mip_bytes(512, 256), 699052);
        assert_eq!(textures::mip_bytes(512, 512), 1398100);
        assert_eq!(OWNED_GPU_BYTES, 6558484);
        println!(
            "formed readyCPU_fixed={} staging={} ownedGPU={} sharedRegistrationExcluded",
            size_of::<ReadyFormedSedan>(),
            MAX_INSTANCES * (POSE_BYTES + 8),
            OWNED_GPU_BYTES
        );
        assert!(Frame::new(camera(), 1., 0., 0.).is_ok());
        assert!(Frame::new(camera(), 0., 0., 0.).is_err());
        assert!(Frame::new(camera(), 1., f32::NAN, 0.).is_err());
        assert!(Frame::new(camera(), 1., 0., 1.01).is_err());
        let mut bad = camera();
        bad.target = bad.eye;
        assert!(Frame::new(bad, 1., 0., 0.).is_err());
    }
    #[test]
    fn explicit_occupied_speed_does_not_change_source_registration_or_wheel_phase() {
        let budget = sop_core::network::GraphBudget::new(sop_core::network::GraphLimits::default());
        let ids = sop_core::city_identity::CityIds::new(&budget, 1).unwrap();
        let lease = ids.allocate().unwrap();
        let pose = HatchPose {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            paint: [0.2, 0.3, 0.4, 0.],
            doors: [0.1, 0.2, 0.3, 0.4],
            roll: [0.6, 0.8, 0., -123456.],
            level: [0., 0., 0., 1.],
            shift: [0.; 4],
        };
        let mut i = Instance {
            dents:Default::default(),
            id: lease.id(),
            pose,
            physical: true,
            occupied: false,
            forward_speed: 200.,
        };
        let p = i.packed().unwrap();
        assert_eq!(p.source.roll, pose.roll);
        assert_eq!(p.controls[1], 1.);
        i.occupied = true;
        i.forward_speed = 0.;
        let p = i.packed().unwrap();
        assert_eq!(p.source.roll, pose.roll);
        assert_eq!(p.controls[1], 2.);
        i.forward_speed = 240. / 3.6;
        let p = i.packed().unwrap();
        assert_eq!(p.controls[1], 3.);
        assert_eq!(p.source.doors, pose.doors);
        assert_eq!(p.source.level, pose.level);
        i.physical = false;
        assert!(i.packed().is_err());
        i.pose.roll[3] = 123456.;
        assert!(i.packed().is_ok());
        let mut stage = Staging::new();
        stage.prepare(&[i]).unwrap();
        let pointers = (stage.ids.as_ptr(), stage.poses.as_ptr());
        for _ in 0..64 {
            stage.prepare(&[i]).unwrap();
        }
        assert_eq!(pointers, (stage.ids.as_ptr(), stage.poses.as_ptr()));
        assert!(stage.prepare(&[i, i]).is_err());
        i.forward_speed = f64::NAN;
        assert!(stage.prepare(&[i]).is_err());
    }

    #[test]
    fn cockpit_mask_is_only_selected_glass_and_keeps_source_pose_and_capacity() {
        let budget = sop_core::network::GraphBudget::new(sop_core::network::GraphLimits::default());
        let ids = sop_core::city_identity::CityIds::new(&budget, 3).unwrap();
        let a = ids.allocate().unwrap();
        let b = ids.allocate().unwrap();
        let foreign = ids.allocate().unwrap();
        let pose = HatchPose {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            paint: [0.2, 0.3, 0.4, 0.],
            doors: [0.1, 0.2, 0.3, 0.4],
            roll: [0.6, 0.8, 0., -123456.],
            level: [0., 0., 0., 1.],
            shift: [0.; 4],
        };
        let first = Instance {
            dents:Default::default(),
            id: a.id(),
            pose,
            physical: true,
            occupied: true,
            forward_speed: 2.,
        };
        let second = Instance {
            id: b.id(),
            ..first
        };
        let mut stage = Staging::new();
        let capacity = stage.bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for n in 0..64 {
            let input = if n % 2 == 0 {
                [first, second]
            } else {
                [second, first]
            };
            stage.prepare_cockpit(&input, Some(a.id())).unwrap();
            for (p, i) in stage.poses.iter().zip(input) {
                assert_eq!(bytemuck::bytes_of(&p.source), bytemuck::bytes_of(&i.pose));
                assert_eq!(&p.controls[..3], &i.packed().unwrap().controls[..3]);
                assert_eq!(p.controls[3], f32::from(i.id == a.id()));
            }
        }
        assert_eq!(crate::city_cars::tests::ALLOCS.replace(None), Some(0));
        let old = bytemuck::cast_slice::<FormedPose, u8>(&stage.poses).to_vec();
        assert!(
            stage
                .prepare_cockpit(&[first, second], Some(foreign.id()))
                .is_err()
        );
        assert!(
            stage
                .prepare_cockpit(
                    &[
                        Instance {
                            occupied: false,
                            ..first
                        },
                        second
                    ],
                    Some(a.id())
                )
                .is_err()
        );
        assert_eq!(bytemuck::cast_slice::<FormedPose, u8>(&stage.poses), old);
        assert_eq!(stage.cockpit, Some(a.id()));
        stage.prepare(&[first, second]).unwrap();
        assert_eq!(stage.cockpit, None);
        assert!(stage.poses.iter().all(|p| p.controls[3] == 0.));
        assert_eq!(stage.bytes(), capacity);
    }
}
