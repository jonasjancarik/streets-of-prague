//! Actual four Source police body pages. No ordinary-class model substitution.
crate::antialiasing::visit::fields!(ReadyPoliceCars; legacy, source, legacy_beacons, source_beacons; owner,samples=>{if let Some(value)=&mut owner.scene{value.samples=samples;}});
mod filtering;
use super::*;
use sop_core::police::BodyKey;
use sop_world::models::police::PreparedPolice;
/// SAME bounded City-car union, independent of global pedestrian namespace.
pub const MAX_INSTANCES: usize = 1024;
/// Same Source Police cabin/SELF fit used by both hosts, including the actual
/// bounded dent displacement. No actor, model or pose history is constructed.
pub fn player_seat(body:&sop_world::models::near_traffic::Body,seats:&sop_world::models::avatar::AvatarDriverSeats,matrix:glam::DMat4,dents:dents::Dents)->Result<sop_world::models::avatar::AvatarSeat>{
    ensure!(body.class==sop_core::vehicle::FourWheelClass::Police,"actual Police cabin body");
    dents.validate()?;
    let l=&body.cabin_layout;
    ensure!(l.len()>10,"actual Police cabin layout");
    let (x,y,z,top)=(l[9]-0.14,l[3]+0.205,-l[10],l[5]);
    let seat=seats.put_at([x,y,z,top],0,false,matrix,Some(dents.seat(x,y,z,top)?))?;
    Ok(sop_world::models::avatar::AvatarSeat{seat,door:[0.;2],elapsed:0.,duration:0.62})
}
#[path="police_beacons.rs"]
mod beacons;
pub const MAX_GPU_BYTES: u64 = 16 * 1024 * 1024;
const EXTERNAL_WHEEL_BYTES: usize = MAX_INSTANCES * size_of::<crate::hatch::ExternalWheels>();
#[derive(Clone, Copy)]
pub struct Instance {
    pub id: CityActorId,
    pub key: BodyKey,
    pub pose: HatchPose,
    pub occupied: bool,
    pub distant: bool,
    pub external:Option<crate::hatch::ExternalWheels>,
    pub dents:dents::Dents,
    pub self_owned:bool,
    pub cockpit:bool,
    pub flash:[f32;2],
}
#[derive(Clone,Copy,Debug,serde::Serialize)]
pub struct Plate {pub id:CityActorId,pub registration:u32,pub external:bool}
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Status {
    pub visible: usize,
    pub bodies: [usize; 4],
    pub plates:Vec<Plate>,
    pub beacon_lamps:usize,
}
struct PoliceFrame {
    packed: Vec<HatchPose>,
    external:Vec<crate::hatch::ExternalWheels>,
    dents:Vec<dents::Dents>,
    cockpit:Option<u32>,
    beacons:Vec<beacons::Beacon>,
    ranges: [Range<u32>; 8],
    status: Status,
    camera: Option<CameraUniform>,
    sequence: u64,
    inputs: Vec<Instance>,
    identities:Vec<CityActorId>,
    pose_indices:Vec<u32>,
}
impl PoliceFrame {
    fn new() -> Self {
        Self {
            packed: Vec::with_capacity(MAX_INSTANCES),
            external:Vec::with_capacity(MAX_INSTANCES),
            dents:Vec::with_capacity(MAX_INSTANCES),
            cockpit:None,
            beacons:Vec::with_capacity(beacons::LAMPS),
            ranges: std::array::from_fn(|_| 0..0),
            status: Status{plates:Vec::with_capacity(MAX_INSTANCES),..Default::default()},
            camera: None,
            sequence: 0,
            inputs: Vec::with_capacity(MAX_INSTANCES),
            identities:Vec::with_capacity(MAX_INSTANCES),
            pose_indices:Vec::with_capacity(MAX_INSTANCES),
        }
    }
    fn prepare(&mut self, camera: Camera, aspect: f32, input: &[Instance]) -> Result<()> {
        ensure!(
            self.sequence < u64::MAX,
            "police picture sequence exhausted"
        );
        ensure!(input.len() <= MAX_INSTANCES, "police picture capacity");
        ensure!(aspect.is_finite() && aspect > 0., "police camera aspect");
        let camera = CameraUniform::new(camera, aspect);
        ensure!(
            camera
                .view_projection
                .iter()
                .flatten()
                .chain(&camera.eye)
                .all(|n| n.is_finite()),
            "police camera"
        );
        self.identities.clear();self.identities.extend(input.iter().map(|i|i.id));
        self.identities.sort_unstable_by_key(|id|id.slot());
        ensure!(self.identities.windows(2).all(|p|p[0].slot()!=p[1].slot()),"duplicate Police body slot/full generation");
        for i in input {
            i.external.unwrap_or_default().validate()?;
            i.dents.validate()?;
            ensure!(i.flash.into_iter().all(|v|v==0.||v==1.),"actual Police Source strobe");
            ensure!(i.flash[0]+i.flash[1]<=1.,"Police Source half-cycle cannot light both sides");
            ensure!(!i.cockpit||i.self_owned,"Police own-glass mask requires actual player");
            let p = i.pose;
            let mut validated = p;
            validated.roll[3] = -p.roll[3].abs();
            validated.validate()?;
            crate::hatch::HatchPose::new(
                p.model,
                crate::hatch::HatchAppearance {
                    linear: [p.paint[0], p.paint[1], p.paint[2]],
                    lamps: p.paint[3] as u32,
                },
                p.doors,
                crate::hatch::HatchWheels {
                    roll: p.roll,
                    level: p.level,
                    shift: p.shift,
                },
            )?;
            ensure!(
                p.paint[3].is_finite()
                    && p.paint[3].fract() == 0.
                    && (0. ..crate::car_environment::frame::PACKED_LIMIT as f32).contains(&p.paint[3]),
                "police lamp flags"
            );
            ensure!(
                (100000. ..=999999.).contains(&p.roll[3].abs()) && p.roll[3].fract() == 0.,
                "police registration"
            );
            let colour = crate::hatch::HatchAppearance::from_hex(i.key.livery.paint(), 0)?.linear;
            ensure!(p.paint[..3] == colour, "police body livery ownership");
        }
        self.packed.clear();
        self.external.clear();
        self.dents.clear();
        self.cockpit=None;
        self.inputs.clear();
        self.inputs.extend_from_slice(input);
        self.status.plates.clear();
        self.status.plates.extend(input.iter().map(|i|Plate{id:i.id,registration:i.pose.roll[3].abs()as u32,external:i.external.is_some()}));
        self.status.visible=input.len();self.status.bodies=[0;4];
        self.pose_indices.clear();self.pose_indices.resize(input.len(),0);
        for distant in [false,true] {
        for key in BodyKey::ALL {
            let start = self.packed.len() as u32;
            for (n,i) in input.iter().enumerate().filter(|(_,i)| i.key == key && i.distant==distant) {
                self.pose_indices[n]=self.packed.len()as u32;
                if i.cockpit{ensure!(self.cockpit.is_none(),"only one actual Police cockpit");self.cockpit=Some(self.packed.len()as u32);}
                self.packed.push(i.pose);
                self.dents.push(i.dents);
                self.external.push(i.external.unwrap_or_default());
            }
            let slot=key.slot()+usize::from(distant)*4;
            self.ranges[slot] = start..self.packed.len() as u32;
            self.status.bodies[key.slot()] += self.ranges[slot].len();
        }
        }
        self.beacons.clear();
        'lamps:for (n,i) in input.iter().enumerate(){for bar in 0..4{let side=usize::from(bar<2);if i.flash[side]>0.{if self.beacons.len()==beacons::LAMPS{break 'lamps;}self.beacons.push(beacons::Beacon{pose:self.pose_indices[n],bar,pad:[0;2]});}}}
        self.status.beacon_lamps=self.beacons.len();
        self.camera = Some(camera);
        self.sequence += 1;
        Ok(())
    }
}
pub struct ReadyPoliceCars {
    token: Arc<()>,
    owner: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Option<Scene>,
    bodies: Vec<Body>,
    instances: crate::road_pose::Bank,
    external_wheels: crate::road_pose::Bank,
    dents: crate::road_pose::Bank,
    beacons: crate::road_pose::Bank,
    legacy_beacons:[crate::antialiasing::Pipeline;2],
    source_beacons:Option<[crate::antialiasing::Pipeline;2]>,
    bind: wgpu::BindGroup,
    beacon_bind:Option<wgpu::BindGroup>,
    material: wgpu::BindGroup,
    registration: wgpu::Texture,
    registration_bytes: u64,
    legacy: [crate::sun_shadows::Pipeline; 2],
    source: Option<[crate::sun_shadows::Pipeline; 2]>,
    frame: PoliceFrame,
    cabins: [Vec<f64>; 4],
    /// The car environment whose views the material group embeds.
    environment: Arc<()>,
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) probe_sampling:Option<Arc<crate::car_probe::Sampling>>,
}
impl ReadyPoliceCars {
    pub(super) fn driver_inputs(&self) -> impl Iterator<Item = (CityActorId, HatchPose, &[f64])> {
        self.frame
            .inputs
            .iter()
            .filter(|i| !i.distant&&i.occupied&&!i.self_owned)
            .map(|i| (i.id, i.pose, self.cabins[i.key.slot()].as_slice()))
    }
    pub(super) fn driver_proof(&self) -> (Arc<()>, u64) {
        (self.token.clone(), self.frame.sequence)
    }
    pub(super) fn owns_driver_proof(&self, token: &Arc<()>, sequence: u64) -> bool {
        Arc::ptr_eq(&self.token, token) && self.frame.sequence == sequence
    }
    pub fn owns(&self, s: &PreparedPolice) -> bool {
        s.owns(&self.owner)
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.instances.buffer_bytes()
            + self.external_wheels.buffer_bytes()+self.dents.buffer_bytes()+self.beacons.buffer_bytes()
            + self
                .bodies
                .iter()
                .map(|b| b.vertices.size() + b.indices.size())
                .sum::<u64>()
    }
    pub(crate) fn queue_bytes(&self) -> u64 {
        [&self.instances,&self.external_wheels,&self.dents,&self.beacons].into_iter()
            .map(|b|b.buffer_bytes()+b.texture_bytes()).sum()
    }
    pub fn pose_texture_bytes(&self) -> u64 {
        [&self.instances,&self.external_wheels,&self.dents,&self.beacons].into_iter().map(|b|b.texture_bytes()).sum()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.bodies.capacity() * size_of::<Body>()
            + self.frame.packed.capacity() * size_of::<HatchPose>()
            + self.frame.external.capacity()*size_of::<crate::hatch::ExternalWheels>()
            + self.frame.inputs.capacity() * size_of::<Instance>()
            + self.frame.identities.capacity()*size_of::<CityActorId>()
            + self.frame.pose_indices.capacity()*size_of::<u32>()
            + self.frame.dents.capacity()*size_of::<dents::Dents>()
            + self.frame.status.plates.capacity()*size_of::<Plate>()
            + self.frame.beacons.capacity()*size_of::<beacons::Beacon>()
            + self.cabins.iter().map(|c| c.capacity() * 8).sum::<usize>()
    }
    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner) && self.generation == r.source_generation,
            "police car renderer/generation mismatch"
        );
        match (&self.scene, &r.source_scene) {
            (Some(ours), Some(scene)) => {
                r.check_source_owner(scene)?;
                ensure!(
                    Arc::ptr_eq(&ours.token, scene.city_token())
                        && ours.profile == scene.profile()
                        && ours.samples == scene.sample_count(),
                    "police car source profile/scene mismatch"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("police car profile changed; prepare bank again"),
        }
        let hatch = r
            .hatch
            .as_ref()
            .context("police car registration atlas owner removed")?;
        ensure!(
            hatch.registration_resources().0 == &self.registration,
            "police car registration atlas replaced"
        );
        ensure!(
            Arc::ptr_eq(&r.car_environment()?.token, &self.environment),
            "police car environment replaced"
        );
        Ok(())
    }

    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
        glass: bool,
    ) {
        if self.frame.status.visible == 0 {
            return;
        }
        let pipelines = if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        };
        pass.set_pipeline(&pipelines[usize::from(glass)]);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.material, &[]);
        for (body, instances) in self.bodies.iter().zip(&self.frame.ranges) {
            if instances.is_empty() || glass && body.glazing.is_empty() {
                continue;
            }
            let range = if glass {
                body.glazing.clone()
            } else {
                body.opaque.clone()
            };
            pass.set_vertex_buffer(0, body.vertices.slice(..));
            pass.set_index_buffer(body.indices.slice(..), wgpu::IndexFormat::Uint32);
            let spans=if glass{glazing_spans(instances.clone(),self.frame.cockpit)}else{[instances.clone(),0..0]};
            for span in spans{if !span.is_empty(){
                pass.draw_indexed(range.clone(),0,span.clone());stats.actor_draws+=1;stats.near_city_car_draws+=1;
                stats.triangles+=u64::from(range.end-range.start)*u64::from(span.end-span.start)/3;
            }}

        }
        if !self.frame.beacons.is_empty(){
            let effects=if source{self.source_beacons.as_ref().unwrap()}else{&self.legacy_beacons};
            if let Some(bind)=&self.beacon_bind{pass.set_bind_group(1,bind,&[]);pass.set_bind_group(2,None::<&wgpu::BindGroup>,&[]);}
            pass.set_pipeline(&effects[usize::from(glass)]);
            let vertices=if glass{6}else{36};let count=self.frame.beacons.len()as u32;
            pass.draw(0..vertices,0..count);stats.actor_draws+=1;stats.triangles+=u64::from(vertices*count/3);
        }
        if !glass {
            stats.near_city_car_instances += self.frame.status.visible as u64;
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
        glass: bool,
    ) {
        if self.frame.status.visible == 0 {
            return;
        }
        let pipelines = if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        };
        pass.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&pipelines[usize::from(glass)]));
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.material, &[]);
        for (body, instances) in self.bodies.iter().zip(&self.frame.ranges) {
            if instances.is_empty() || glass && body.glazing.is_empty() {
                continue;
            }
            let range = if glass {
                body.glazing.clone()
            } else {
                body.opaque.clone()
            };
            pass.set_vertex_buffer(0, body.vertices.slice(..));
            pass.set_index_buffer(body.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(range.clone(), 0, instances.clone());
            stats.actor_draws += 1;
            stats.near_city_car_draws += 1;
            stats.triangles +=
                u64::from(range.end - range.start) * u64::from(instances.end - instances.start) / 3;
        }
        if !glass {
            stats.near_city_car_instances += self.frame.status.visible as u64;
        }
    }
}
pub(crate) fn registration_layout_entries()->[wgpu::BindGroupLayoutEntry;2]{
    [
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ]
}
pub(crate) fn pose_layout_entries(mode:crate::road_pose::Mode)->[wgpu::BindGroupLayoutEntry;4]{
    [mode.entry(0,(MAX_INSTANCES*INSTANCE_BYTES)as u64),mode.entry(1,EXTERNAL_WHEEL_BYTES as u64),mode.entry(2,(MAX_INSTANCES*size_of::<dents::Dents>())as u64),mode.entry(3,beacon_bytes(mode))]
}
impl Renderer {
    /// Immutable model plus exact mutable banks; the registration atlas remains
    /// owned and charged once by Hatch. Caller pays actual candidate/Queue loans.
    pub fn police_cars_gpu_bytes(&self,s:&PreparedPolice)->Result<u64>{gpu_bytes(s,crate::road_pose::Mode::for_renderer(self))}
    /// Maximum existing four packet writes; immutable model storage is excluded.
    pub fn police_cars_queue_bytes(&self)->u64{(MAX_INSTANCES*(INSTANCE_BYTES+size_of::<dents::Dents>())+EXTERNAL_WHEEL_BYTES)as u64+beacon_bytes(crate::road_pose::Mode::for_renderer(self))}
    pub fn police_beacon_faces(&self)->usize{self.police_cars.as_ref().map_or(0,|p|p.frame.beacons.len())}
    pub async fn prepare_police_cars(&self, s: &PreparedPolice) -> Result<ReadyPoliceCars> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let mode=crate::road_pose::Mode::for_renderer(self);
        validate_limits_mode(&self.device.limits(),mode)?;
        ensure!(mode==crate::road_pose::Mode::UintTexture||self.device.limits().max_storage_buffers_per_shader_stage>=4,"Police four actual pose banks");
        let limits=self.device.limits();
        for bytes in [(MAX_INSTANCES*INSTANCE_BYTES)as u64,EXTERNAL_WHEEL_BYTES as u64,(MAX_INSTANCES*size_of::<dents::Dents>())as u64,beacon_bytes(mode)]{
            ensure!(if mode==crate::road_pose::Mode::Storage{bytes<=limits.max_buffer_size&&bytes<=limits.max_storage_buffer_binding_size}else{limits.max_sampled_textures_per_shader_stage>=16&&bytes/4096<=u64::from(limits.max_texture_dimension_2d)&&limits.max_texture_dimension_2d>=crate::road_pose::WIDTH},"Police actual pose transport limits");
        }
        ensure!(
            self.hatch.is_some() && s.bodies().len() == 4,
            "police car original far bank/all classes required"
        );
        ensure!(
            gpu_bytes(s,mode)? <= MAX_GPU_BYTES,
            "police car GPU byte budget"
        );
        for b in s.bodies().iter().chain(s.distant()) {
            ensure!(
                b.vertices.len() * size_of::<NearTrafficVertex>()
                    <= self.device.limits().max_buffer_size as usize
                    && b.indices.len() * 4 <= self.device.limits().max_buffer_size as usize,
                "police car individual GPU buffer limit"
            );
        }
        let scene = self.source_scene.as_ref().map(|s| Scene {
            token: s.city_token().clone(),
            profile: s.profile(),
            samples: s.sample_count(),
        });
        if let Some(s) = &self.source_scene {
            self.check_source_owner(s)?;
        }
        let shared = if let Some(s) = &scene {
            let light = self
                .shared_lighting
                .as_ref()
                .context("police car shared light missing")?;
            Some(
                if s.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("police car atmosphere missing")?
                        .layout
                } else {
                    light.layout()
                },
            )
        } else {
            None
        };
        let hatch = self
            .hatch
            .as_ref()
            .context("police car actual registration atlas not prepared")?;
        let (texture, sampler, registration_bytes) = hatch.registration_resources();
        let legacy_code = crate::road_pose::police(shader(None)?,mode,false)?;
        let source_code = scene
            .as_ref()
            .map(|s| crate::road_pose::police(shader(Some(s.profile))?,mode,false))
            .transpose()?;
        let legacy_beacon_code=crate::road_pose::police(beacons::code(None)?,mode,true)?;
        let source_beacon_code=scene.as_ref().map(|s|crate::road_pose::police(beacons::code(Some(s.profile))?,mode,true)).transpose()?;
        let material_entries=self.car_environment()?.material_layout_entries(&registration_layout_entries());
        let pose_entries=pose_layout_entries(mode);
        let body_entries=&pose_entries[..if mode==crate::road_pose::Mode::UintTexture{3}else{4}];
        if mode==crate::road_pose::Mode::UintTexture{
            let g3=crate::shared_atmosphere::layout_entries_portable();
            let g3=&g3[..scene.as_ref().map_or(0,|s|if s.profile==SourceProfile::BaseLightingAtmosphereNoPost{20}else{5})];
            crate::shadow_quality::portable::layout_limits(&self.device.limits(),&[&crate::camera_layout_entries(),body_entries,&material_entries,g3])?;
            crate::shadow_quality::portable::layout_limits(&self.device.limits(),&[&crate::camera_layout_entries(),&pose_entries,&[],g3])?;
        }
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pose_layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Police body pose/wheels/dents"),entries:body_entries});
        let beacon_layout=(mode==crate::road_pose::Mode::UintTexture).then(||self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Police beacon same pose + lamp rows"),entries:&pose_entries}));
        let material_layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("police shared existing registration atlas"),entries:&material_entries});
        let environment = self.car_environment()?;
        let instances=crate::road_pose::Bank::new(&self.device,"Police actual poses",(MAX_INSTANCES*INSTANCE_BYTES)as u64,mode)?;
        let external_wheels=crate::road_pose::Bank::new(&self.device,"Police actual wheel readback",EXTERNAL_WHEEL_BYTES as u64,mode)?;
        let dents=crate::road_pose::Bank::new(&self.device,"Police actual Source blow rows",(MAX_INSTANCES*size_of::<dents::Dents>())as u64,mode)?;
        let beacons=if mode==crate::road_pose::Mode::Storage{
            crate::road_pose::Bank::from_storage(self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Source Police64 lamp rows"),size:beacon_bytes(mode),usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}))
        }else{crate::road_pose::Bank::new(&self.device,"Source Police64 lamp rows",beacon_bytes(mode),mode)?};
        let pose_bind_entries=[wgpu::BindGroupEntry {
                binding: 0,
                resource: instances.binding(),
            },wgpu::BindGroupEntry {
                binding:1,
                resource:external_wheels.binding(),
            },wgpu::BindGroupEntry{binding:2,resource:dents.binding()},wgpu::BindGroupEntry{binding:3,resource:beacons.binding()}];
        let bind=self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Police body accepted pose binding"),layout:&pose_layout,entries:&pose_bind_entries[..body_entries.len()]});
        let beacon_bind=beacon_layout.as_ref().map(|layout|self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Police beacon accepted same pose binding"),layout,entries:&pose_bind_entries}));
        let view = texture.create_view(&Default::default());

        let material = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("one police plate + car environment binding"),
            layout: &material_layout,
            entries: &environment.binding_entries(&[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ]),
        });
        let bodies = s
            .bodies()
            .iter()
            .chain(s.distant())
            .enumerate()
            .map(|(slot,b)| Body {
                fitted:if slot<4{s.fitted(slot)}else{None},
                vertices: self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("actual source police body vertices"),
                        contents: bytemuck::cast_slice(&b.vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                indices: self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("actual source police body indices"),
                        contents: bytemuck::cast_slice(&b.indices),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                opaque: b
                    .draws
                    .iter()
                    .find(|d| d.surface == Surface::Opaque)
                    .unwrap()
                    .indices
                    .clone(),
                glazing: b
                    .draws
                    .iter()
                    .find(|d| d.surface == Surface::Glazing)
                    .map_or(0..0,|d|d.indices.clone()),
                kit: 0..0,
                old: None,
            })
            .collect();
        let lamps = beacon_layout.as_ref().unwrap_or(&pose_layout);
        let (legacy_beacons, source_beacons, beacon_workers) = fleet(
            self,
            beacons::pipelines(self, legacy_beacon_code, lamps, &material_layout, None, 1),
            source_beacon_code.map(|code| beacons::pipelines(
                self, code, lamps, &material_layout, shared, scene.as_ref().unwrap().samples,
            )),
        );
        let (legacy, source, body_workers) = fleet(
            self,
            pipelines(self, legacy_code, &pose_layout, &material_layout, None, 1),
            source_code.map(|code| pipelines(
                self, code, &pose_layout, &material_layout, shared, scene.as_ref().unwrap().samples,
            )),
        );
        let validation = validation.pop();
        let oom = oom.pop();
        self.wait_source_preparation().await?;
        let validation = validation.await;
        let oom = oom.await;
        for checked in beacon_workers {
            checked.await?;
        }
        for checked in body_workers {
            checked.await?;
        }
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("police complete GPU preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;

        let ready = ReadyPoliceCars {
            token: Arc::new(()),
            owner: s.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene,
            bodies,
            instances,
            external_wheels,
            dents,
            beacons,legacy_beacons,source_beacons,
            bind,beacon_bind,
            material,
            registration: texture.clone(),
            registration_bytes,
            legacy,
            source,
            frame: PoliceFrame::new(),
            cabins: std::array::from_fn(|i| s.get(BodyKey::ALL[i]).cabin_layout.clone()),
            environment: environment.token.clone(),
            #[cfg(not(target_arch="wasm32"))]
            probe_sampling:environment.probe_sampling(),
        };
        ready.check(self)?;
        Ok(ready)
    }
    pub fn install_police_cars(
        &mut self,
        ready: ReadyPoliceCars,
        s: &PreparedPolice,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(ready.owns(s), "police model owner mismatch");
        self.police_cars = Some(ready);
        Ok(())
    }
    pub fn police_cars_ready(&self, s: &PreparedPolice) -> bool {
        self.police_cars
            .as_ref()
            .is_some_and(|r| r.check(self).is_ok() && r.owns(s))
    }
    pub fn update_police_cars(
        &mut self,
        s: &PreparedPolice,
        camera: Camera,
        aspect: f32,
        input: &[Instance],
    ) -> Result<()> {
        let ready = self
            .police_cars
            .as_ref()
            .context("police cars not prepared")?;
        ready.check(self)?;
        ensure!(ready.owns(s), "police picture asset mismatch");
        let ready = self.police_cars.as_mut().unwrap();
        ensure!(ready.bodies.len()==8 || !input.iter().any(|i|i.distant),"missing distant Police geometry");
        ready.frame.prepare(camera, aspect, input)?;
        if !self.stage_service_poses() {
            self.flush_source_police_bodies();
        }
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Police, input.iter().map(|i| {
            crate::dlss_nr::Actor::car(i.id.encoded(), i.pose.model)
        }));
        Ok(())
    }
    pub(crate) fn flush_source_police_bodies(&self) -> bool {
        let Some(ready) = &self.police_cars else { return false };
        if !ready.frame.packed.is_empty() {
            let bytes = bytemuck::cast_slice(&ready.frame.packed);
            let mut calls=ready.instances.write(&self.queue,bytes);
            let external=bytemuck::cast_slice(&ready.frame.external);
            calls+=ready.external_wheels.write(&self.queue,external);
            let dents=bytemuck::cast_slice(&ready.frame.dents);calls+=ready.dents.write(&self.queue,dents);
            calls+=ready.beacons.write(&self.queue,bytemuck::cast_slice(&ready.frame.beacons));
            if self.profiling {
                let mut uploads = self.uploads.lock().unwrap();
                uploads.0 += (bytes.len()+external.len()+dents.len()+ready.frame.beacons.len()*size_of::<beacons::Beacon>()) as u64;
                uploads.1 += calls;
            }
            return true;
        }
        false
    }
    pub fn clear_police_cars(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Police, []);
        // Clear coupled donors too: a cleared/replaced body cannot retain a driver.
        if let Some(d) = &mut self.near_city_drivers {
            d.clear_draws();
        }
        if let Some(r) = &mut self.police_cars {
            r.frame.packed.clear();
            r.frame.external.clear();
            r.frame.dents.clear();
            r.frame.status.visible=0;r.frame.status.bodies=[0;4];r.frame.status.plates.clear();r.frame.status.beacon_lamps=0;r.frame.beacons.clear();
            for range in &mut r.frame.ranges {
                *range = 0..0;
            }
            r.frame.inputs.clear();
        }
    }
    /// Readonly: this exact City ID is published in the current Police body
    /// frame at exactly `model` (Source CarPool.matrixOf). No gameplay state.
    pub fn police_body_drawn(&self, id: CityActorId, model: [[f32; 4]; 4]) -> Result<bool> {
        let Some(p) = &self.police_cars else {
            return Ok(false);
        };
        p.check(self)?;
        Ok(p.frame.inputs.iter().any(|i| i.id == id && i.pose.model == model))
    }
    pub fn police_light_picture(&self, id: CityActorId) -> Result<bool> {
        Ok(self.police_optics(id)?.is_some())
    }
    pub fn police_optics(&self,id:CityActorId)->Result<Option<(bool,Option<sop_world::models::headlights::Mount>)>> {
        let Some(p) = &self.police_cars else {
            return Ok(None);
        };
        p.check(self)?;
        Ok(p.frame.inputs.iter().find(|i|i.id==id).map(|i|{
            let mount=p.bodies[i.key.slot()+usize::from(i.distant)*4].fitted;
            (mount.is_some(),mount)
        }))
    }
    pub fn police_car_status(&self) -> Option<&Status> {
        self.police_cars.as_ref().map(|r| &r.frame.status)
    }
    pub fn retained_police_car_buffer_bytes(&self) -> u64 {
        self.police_cars
            .as_ref()
            .map_or(0, ReadyPoliceCars::buffer_bytes)
    }
    pub fn retained_police_car_texture_bytes(&self) -> u64 {
        self.police_cars.as_ref().map_or(0, |r| {
            r.pose_texture_bytes()+if self
                .hatch
                .as_ref()
                .is_some_and(|h| h.registration_resources().0 == &r.registration)
            {
                0
            } else {
                r.registration_bytes
            }
        })
    }
    pub fn retained_police_car_cpu_bytes(&self) -> usize {
        self.police_cars
            .as_ref()
            .map_or(0, ReadyPoliceCars::retained_cpu_bytes)
    }
    pub(crate) fn check_police_cars_source(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(r) = &self.police_cars {
            r.check(self)?;
            ensure!(
                r.source.is_some(),
                "police cars require current Source profile"
            );
            if r.frame.status.visible > 0 {
                ensure!(
                    r.frame.camera.is_some_and(
                        |c| c.view_projection == camera.view_projection && c.eye == camera.eye
                    ),
                    "police picture camera changed"
                );
            }
        }
        Ok(())
    }
}

/// Complete old/new coordinator plus maximum one-write upload overlap. Shared
/// immutable models/registration/atmosphere remain charged by their real owners.
pub fn cpu_preparation_bytes(source:&PreparedPolice)->usize{
 let frame=size_of::<ReadyPoliceCars>()+(source.bodies().len()+source.distant().len())*size_of::<Body>()+MAX_INSTANCES*(size_of::<HatchPose>()+size_of::<crate::hatch::ExternalWheels>()+size_of::<dents::Dents>()+size_of::<Instance>()+size_of::<Plate>()+size_of::<CityActorId>()+size_of::<u32>())+4*18*8+beacons::LAMPS*size_of::<beacons::Beacon>();
 source.bytes()+2*frame+MAX_INSTANCES*(size_of::<HatchPose>()+size_of::<crate::hatch::ExternalWheels>()+size_of::<dents::Dents>())+beacons::LAMPS*size_of::<beacons::Beacon>()
}

fn beacon_bytes(mode:crate::road_pose::Mode)->u64{
    if mode==crate::road_pose::Mode::Storage{(beacons::LAMPS*size_of::<beacons::Beacon>())as u64}else{4096}
}
#[cfg(test)]
pub(crate) fn portable_shader(profile:Option<SourceProfile>,lamps:bool)->Result<String>{
    crate::road_pose::police(if lamps{beacons::code(profile)?}else{shader(profile)?},crate::road_pose::Mode::UintTexture,lamps)
}
fn gpu_bytes(s:&PreparedPolice,mode:crate::road_pose::Mode)->Result<u64>{
    let rows=(MAX_INSTANCES*(INSTANCE_BYTES+size_of::<dents::Dents>())+EXTERNAL_WHEEL_BYTES)as u64;
    let bytes=(s.bytes()as u64).checked_add(rows).and_then(|b|b.checked_add(beacon_bytes(mode))).context("Police GPU invoice overflow")?;
    ensure!(bytes<=MAX_GPU_BYTES,"Police actual family GPU guard");Ok(bytes)
}
