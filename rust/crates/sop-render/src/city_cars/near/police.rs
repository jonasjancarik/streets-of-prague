//! Actual four Source police body pages. No ordinary-class model substitution.
use super::*;
use sop_core::police::BodyKey;
use sop_world::models::police::PreparedPolice;
pub const MAX_INSTANCES: usize = 16;
pub const MAX_GPU_BYTES: u64 = 16 * 1024 * 1024;
const EXTERNAL_WHEEL_BYTES: usize = MAX_INSTANCES * size_of::<crate::hatch::ExternalWheels>();
#[derive(Clone, Copy)]
pub struct Instance {
    pub id: CityActorId,
    pub key: BodyKey,
    pub pose: HatchPose,
    pub occupied: bool,
    pub external:Option<crate::hatch::ExternalWheels>,
}
#[derive(Clone,Copy,Debug,serde::Serialize)]
pub struct Plate {pub id:CityActorId,pub registration:u32,pub external:bool}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub visible: usize,
    pub bodies: [usize; 4],
    pub plates:[Option<Plate>;MAX_INSTANCES],
}
struct PoliceFrame {
    packed: Vec<HatchPose>,
    external:Vec<crate::hatch::ExternalWheels>,
    ranges: [Range<u32>; 4],
    status: Status,
    camera: Option<CameraUniform>,
    sequence: u64,
    inputs: Vec<Instance>,
}
impl PoliceFrame {
    fn new() -> Self {
        Self {
            packed: Vec::with_capacity(MAX_INSTANCES),
            external:Vec::with_capacity(MAX_INSTANCES),
            ranges: std::array::from_fn(|_| 0..0),
            status: Status::default(),
            camera: None,
            sequence: 0,
            inputs: Vec::with_capacity(MAX_INSTANCES),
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
        for (n, i) in input.iter().enumerate() {
            ensure!(
                !input[..n].iter().any(|j| j.id == i.id),
                "duplicate police body identity"
            );
            i.external.unwrap_or_default().validate()?;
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
                    && (0. ..128.).contains(&p.paint[3]),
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
        self.inputs.clear();
        self.inputs.extend_from_slice(input);
        let mut status = Status {
            visible: input.len(),
            plates:std::array::from_fn(|n|input.get(n).map(|i|Plate{id:i.id,registration:i.pose.roll[3].abs()as u32,external:i.external.is_some()})),
            ..Default::default()
        };
        for key in BodyKey::ALL {
            let start = self.packed.len() as u32;
            for i in input.iter().filter(|i| i.key == key) {
                self.packed.push(i.pose);
                self.external.push(i.external.unwrap_or_default());
            }
            self.ranges[key.slot()] = start..self.packed.len() as u32;
            status.bodies[key.slot()] = self.ranges[key.slot()].len();
        }
        self.status = status;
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
    instances: wgpu::Buffer,
    external_wheels: wgpu::Buffer,
    bind: wgpu::BindGroup,
    material: wgpu::BindGroup,
    registration: wgpu::Texture,
    registration_bytes: u64,
    legacy: [crate::sun_shadows::Pipeline; 2],
    source: Option<[crate::sun_shadows::Pipeline; 2]>,
    frame: PoliceFrame,
    cabins: [Vec<f64>; 4],
}
impl ReadyPoliceCars {
    pub(super) fn driver_inputs(&self) -> impl Iterator<Item = (CityActorId, HatchPose, &[f64])> {
        self.frame
            .inputs
            .iter()
            .filter(|i| i.occupied)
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
        self.instances.size()
            + self.external_wheels.size()
            + self
                .bodies
                .iter()
                .map(|b| b.vertices.size() + b.indices.size())
                .sum::<u64>()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.bodies.capacity() * size_of::<Body>()
            + self.frame.packed.capacity() * size_of::<HatchPose>()
            + self.frame.external.capacity()*size_of::<crate::hatch::ExternalWheels>()
            + self.frame.inputs.capacity() * size_of::<Instance>()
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
            if instances.is_empty() {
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
            if instances.is_empty() {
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
impl Renderer {
    pub async fn prepare_police_cars(&self, s: &PreparedPolice) -> Result<ReadyPoliceCars> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        validate_limits(&self.device.limits())?;
        ensure!(
            self.hatch.is_some() && s.bodies().len() == 4,
            "police car original far bank/all classes required"
        );
        ensure!(
            (s.bytes() + MAX_INSTANCES * INSTANCE_BYTES + EXTERNAL_WHEEL_BYTES) as u64 <= MAX_GPU_BYTES,
            "police car GPU byte budget"
        );
        for b in s.bodies() {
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
        let legacy_code = shader_without_dents(None)?;
        let source_code = scene
            .as_ref()
            .map(|s| shader_without_dents(Some(s.profile)))
            .transpose()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pose_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("police shared source pose storage"),
                entries: &pose_layout_entries(MAX_INSTANCES),
            });
        let material_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("police shared existing registration atlas"),
                    entries: &[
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
                    ],
                });
        let instances = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("police retained actual poses"),
            size: (MAX_INSTANCES * INSTANCE_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Ordinary Source poses keep zero flags; actual finite R2 poses upload
        // their already allocated per-wheel readback into this same bank.
        let external_wheels=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("police retained actual wheel readback"),
            contents: &[0u8;EXTERNAL_WHEEL_BYTES],
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("one police pose binding"),
            layout: &pose_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: instances.as_entire_binding(),
            },wgpu::BindGroupEntry {
                binding:1,
                resource:external_wheels.as_entire_binding(),
            }],
        });
        let view = texture.create_view(&Default::default());
        let material = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("one police plate binding"),
            layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        let bodies = s
            .bodies()
            .iter()
            .map(|b| Body {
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
                    .unwrap()
                    .indices
                    .clone(),
            })
            .collect();
        let legacy = pipelines(self, legacy_code, &pose_layout, &material_layout, None, 1);
        let source = source_code.map(|code| {
            pipelines(
                self,
                code,
                &pose_layout,
                &material_layout,
                shared,
                scene.as_ref().unwrap().samples,
            )
        });
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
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
            bind,
            material,
            registration: texture.clone(),
            registration_bytes,
            legacy,
            source,
            frame: PoliceFrame::new(),
            cabins: std::array::from_fn(|i| s.get(BodyKey::ALL[i]).cabin_layout.clone()),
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
        ready.frame.prepare(camera, aspect, input)?;
        if !ready.frame.packed.is_empty() {
            let bytes = bytemuck::cast_slice(&ready.frame.packed);
            self.queue.write_buffer(&ready.instances, 0, bytes);
            let external=bytemuck::cast_slice(&ready.frame.external);
            self.queue.write_buffer(&ready.external_wheels,0,external);
            if self.profiling {
                let mut uploads = self.uploads.lock().unwrap();
                uploads.0 += (bytes.len()+external.len()) as u64;
                uploads.1 += 2;
            }
        }
        Ok(())
    }
    pub fn clear_police_cars(&mut self) {
        // Clear coupled donors too: a cleared/replaced body cannot retain a driver.
        if let Some(d) = &mut self.near_city_drivers {
            d.clear_draws();
        }
        if let Some(r) = &mut self.police_cars {
            r.frame.status = Status::default();
            for range in &mut r.frame.ranges {
                *range = 0..0;
            }
            r.frame.inputs.clear();
        }
    }
    pub fn police_light_picture(&self, id: CityActorId) -> Result<bool> {
        let Some(p) = &self.police_cars else {
            return Ok(false);
        };
        p.check(self)?;
        Ok(p.frame.inputs.iter().any(|i| i.id == id))
    }
    pub fn police_car_status(&self) -> Option<Status> {
        self.police_cars.as_ref().map(|r| r.frame.status)
    }
    pub fn retained_police_car_buffer_bytes(&self) -> u64 {
        self.police_cars
            .as_ref()
            .map_or(0, ReadyPoliceCars::buffer_bytes)
    }
    pub fn retained_police_car_texture_bytes(&self) -> u64 {
        self.police_cars.as_ref().map_or(0, |r| {
            if self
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
