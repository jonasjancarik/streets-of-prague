//! Real baked occupied-car donors; no walking-avatar or wardrobe substitution.
crate::antialiasing::visit::fields!(ReadyNearCityDrivers; legacy, source);
use super::*;
use sop_world::models::{
    avatar::AvatarDriverSeats,
    traffic_drivers::{DriverVertex, PreparedTrafficDrivers},
};
pub const MAX_INSTANCES: usize = super::MAX_INSTANCES;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverRole {
    Civilian,
    /// Controlled car, player still outside, original occupant at the wheel.
    Entering,
    Officer,
}
#[derive(Clone, Copy)]
pub struct DriverInstance {
    pub id: CityActorId,
    pub role: DriverRole,
}
/// Civilian cabin occupancy belongs to the exact ordinary-body input just
/// published by the caller. Service-family bodies have their own donors and
/// never enter this input. The renderer still validates every full ID against
/// the same accepted near-car frame; this iterator grants no readiness.
pub fn civilian_roles(input:&[super::Instance])->impl Iterator<Item=DriverInstance>+'_ {
    input.iter().filter(|p|p.occupied).map(|p|DriverInstance{id:p.id,role:DriverRole::Civilian})
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct DriverStatus {
    pub candidates: usize,
    pub visible: usize,
    pub donor_counts: [usize; 3],
}
#[derive(Clone, Copy)]
struct Role {
    id: u64,
    role: DriverRole,
}
#[derive(Clone, Copy)]
struct TaggedDriver {
    donor: usize,
    model: [[f32; 4]; 4],
}
#[derive(Clone, Copy, Debug)]
pub struct EntrySeat {
    pub id: CityActorId,
    pub donor: usize,
    pub seat: glam::DMat4,
}
struct DriverFrame {
    entry: Option<EntrySeat>,
    roles: Vec<Role>,
    tagged: Vec<TaggedDriver>,
    packed: Vec<[[f32; 4]; 4]>,
    ranges: [Range<u32>; 3],
    status: DriverStatus,
    sequence: u64,
    pending: bool,
    police:Option<(Arc<()>,u64)>,
}
impl DriverFrame {
    fn new() -> Self {
        Self {
            entry: None,
            roles: Vec::with_capacity(MAX_INSTANCES),
            tagged: Vec::with_capacity(MAX_INSTANCES),
            packed: Vec::with_capacity(MAX_INSTANCES),
            ranges: std::array::from_fn(|_| 0..0),
            status: DriverStatus::default(),
            sequence: 0,
            pending: false,
            police:None,
        }
    }
    fn clear(&mut self) {
        self.entry=None;
        self.pending=false;
        self.police=None;
        self.status = DriverStatus::default();
        self.ranges = std::array::from_fn(|_| 0..0);
    }
    #[cfg(test)]
    fn prepare(
        &mut self,
        frame: &super::Frame,
        cabins: &[Vec<f64>; super::CLASSES.len()],
        seats: &AvatarDriverSeats,
        roles: &[DriverInstance],
    ) -> Result<(DriverStatus, [Range<u32>; 3])> {
        self.prepare_with_police(frame,cabins,seats,roles,None)
    }
    fn prepare_with_police(&mut self,frame:&super::Frame,cabins:&[Vec<f64>; super::CLASSES.len()],seats:&AvatarDriverSeats,roles:&[DriverInstance],police:Option<&super::police::ReadyPoliceCars>)->Result<(DriverStatus,[Range<u32>;3])>{
        self.pending=true;
        self.police=None;
        ensure!(
            !frame.pending,
            "drivers require a successfully published near-car frame"
        );
        ensure!(roles.len() <= MAX_INSTANCES, "traffic driver role capacity");
        self.entry = None;
        self.roles.clear();
        for role in roles {
            ensure!(
                (Some(role.id) == frame.player) == (role.role == DriverRole::Entering),
                "traffic driver role does not match controlled vehicle"
            );
            ensure!(
                frame.ids.binary_search(&role.id.encoded()).is_ok(),
                "driver role outside current near traffic ID cohort"
            );
            self.roles.push(Role {
                id: role.id.encoded(),
                role: role.role,
            });
        }
        self.roles.sort_unstable_by_key(|r| r.id);
        ensure!(
            self.roles.windows(2).all(|r| r[0].id != r[1].id),
            "duplicate traffic driver role"
        );
        self.tagged.clear();
        let mut status = DriverStatus {
            candidates: roles.len(),
            ..Default::default()
        };
        for body in &frame.tagged {
            let Ok(at) = self
                .roles
                .binary_search_by_key(&body.id.encoded(), |r| r.id)
            else {
                continue;
            };
            let officer = self.roles[at].role == DriverRole::Officer;
            let registration = body.pose.roll[3].abs() as u32;
            let donor = if officer {
                2
            } else {
                (registration % 2) as usize
            };
            let l = &cabins[body.class];
            let model = glam::DMat4::from_cols_array_2d(
                &body.pose.model.map(|column| column.map(f64::from)),
            );
            let seat = seats.put_at(
                [l[9] - 0.14, l[3] + 0.205, -l[10], l[5]],
                registration,
                officer,
                model,
                Some(body.dents.seat(l[9]-0.14,l[3]+0.205,-l[10],l[5])?),
            )?;
            if self.roles[at].role == DriverRole::Entering {
                ensure!(!body.occupied, "controlled SELF cannot use a traffic driver donor");
                self.entry = Some(EntrySeat { id: body.id, donor, seat });
            }
            self.tagged.push(TaggedDriver {
                donor,
                model: seat.as_mat4().to_cols_array_2d(),
            });
            status.donor_counts[donor] += 1;
            status.visible += 1;
        }
        if let Some(police)=police {
            for (id,pose,l) in police.driver_inputs(){
                ensure!(self.tagged.len()<MAX_INSTANCES && frame.ids.binary_search(&id.encoded()).is_err(),"police/ordinary driver ownership or aggregate capacity");
                let model=glam::DMat4::from_cols_array_2d(&pose.model.map(|c|c.map(f64::from)));
                let seat=seats.put_at([l[9]-0.14,l[3]+0.205,-l[10],l[5]],pose.roll[3].abs() as u32,true,model,None)?;
                self.tagged.push(TaggedDriver{donor:2,model:seat.as_mat4().to_cols_array_2d()});status.visible+=1;status.candidates+=1;status.donor_counts[2]+=1;
            }
            self.police=Some(police.driver_proof());
        }
        self.tagged.sort_unstable_by_key(|r| r.donor);
        self.packed.clear();
        let ranges = std::array::from_fn(|donor| {
            let start = self.packed.len() as u32;
            for d in &self.tagged {
                if d.donor == donor {
                    self.packed.push(d.model);
                }
            }
            start..self.packed.len() as u32
        });
        Ok((status, ranges))
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.roles.capacity() * size_of::<Role>()
            + self.tagged.capacity() * size_of::<TaggedDriver>()
            + self.packed.capacity() * 64
    }
}
pub fn vertex_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const V: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Unorm16x4];
    const I: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4];
    [
        wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &V,
        },
        wgpu::VertexBufferLayout {
            array_stride: 64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &I,
        },
    ]
}
pub fn shader(profile: Option<SourceProfile>) -> Result<String> {
    let mut code = match profile {
        None => super::super::legacy_shader(),
        Some(SourceProfile::BaseLightingNoPost) => source_shaders::shader(Family::World)?,
        Some(SourceProfile::BaseLightingAtmosphereNoPost) => {
            source_shaders::atmosphere_shader(Family::World)?
        }
    };
    let depth = if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
        "driver_out.view_depth=driver_out.clip.w;"
    } else {
        ""
    };
    let vertex = format!(
        "\n@vertex fn vs_driver(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec4<f32>,@location(3) m0:vec4<f32>,@location(4) m1:vec4<f32>,@location(5) m2:vec4<f32>,@location(6) m3:vec4<f32>)->Output{{let model=mat4x4<f32>(m0,m1,m2,m3);let world=model*vec4(position,1.);var driver_out:Output;driver_out.clip=camera.view_projection*world;driver_out.normal=traffic_transform_normal(model,normal);driver_out.color=color.rgb*0.78;driver_out.world=world.xyz;{depth}return driver_out;}}\n"
    );
    let at = code
        .find("@fragment")
        .context("traffic driver fragment contract moved")?;
    code.insert_str(at, &vertex);
    Ok(code)
}
struct Donor {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}
pub struct ReadyNearCityDrivers {
    owner: ModelIdentity,
    renderer: Arc<()>,
    near: Arc<()>,
    seats: AvatarDriverSeats,
    donors: Vec<Donor>,
    instances: wgpu::Buffer,
    legacy: crate::sun_shadows::Pipeline,
    source: Option<crate::sun_shadows::Pipeline>,
    empty: wgpu::BindGroup,
    _empty_layout: wgpu::BindGroupLayout,
    frame: DriverFrame,
}
/// Logical handle/vector ownership, before allocation (backend RSS is separate).
pub const CPU_CAPACITY_BYTES:usize=size_of::<ReadyNearCityDrivers>()+MAX_INSTANCES*(size_of::<Role>()+size_of::<TaggedDriver>()+64)+3*size_of::<Donor>();
pub fn source_gpu_bytes(source:&PreparedTrafficDrivers)->usize{source.bytes()+MAX_INSTANCES*64}
impl ReadyNearCityDrivers {
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.instances.size()}
    pub fn owns(&self, s: &PreparedTrafficDrivers) -> bool {
        s.owns(&self.owner)
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.instances.size()
            + self
                .donors
                .iter()
                .map(|d| d.vertices.size() + d.indices.size())
                .sum::<u64>()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<DriverFrame>()
            + self.frame.cpu_bytes()
            + self.donors.capacity() * size_of::<Donor>()
    }
    pub(crate) fn clear_draws(&mut self) {
        self.frame.clear();
    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner),
            "driver renderer owner mismatch"
        );
        let near = r
            .near_city_cars
            .as_ref()
            .context("driver near car bank removed")?;
        near.check(r)?;
        ensure!(
            Arc::ptr_eq(&self.near, &near.token),
            "driver near car bank replaced"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        s: &mut DrawStats,
        source: bool,
    ) {
        if self.frame.status.visible == 0 {
            return;
        }
        p.set_pipeline(if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        });
        if source {
            p.set_bind_group(1, &self.empty, &[]);
            p.set_bind_group(2, &self.empty, &[]);
        }
        p.set_vertex_buffer(1, self.instances.slice(..));
        for (d, range) in self.donors.iter().zip(&self.frame.ranges) {
            if range.is_empty() {
                continue;
            }
            p.set_vertex_buffer(0, d.vertices.slice(..));
            p.set_index_buffer(d.indices.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..d.count, 0, range.clone());
            s.actor_draws += 1;
            s.near_city_driver_draws += 1;
            s.triangles += u64::from(d.count) * u64::from(range.end - range.start) / 3;
        }
        s.near_city_driver_instances += self.frame.status.visible as u64;
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        s: &mut DrawStats,
        source: bool,
    ) {
        if self.frame.status.visible == 0 {
            return;
        }
        p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        }));
        if source {
            p.set_bind_group(1, &self.empty, &[]);
            p.set_bind_group(2, &self.empty, &[]);
        }
        p.set_vertex_buffer(1, self.instances.slice(..));
        for (d, range) in self.donors.iter().zip(&self.frame.ranges) {
            if range.is_empty() {
                continue;
            }
            p.set_vertex_buffer(0, d.vertices.slice(..));
            p.set_index_buffer(d.indices.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..d.count, 0, range.clone());
            s.actor_draws += 1;
            s.near_city_driver_draws += 1;
            s.triangles += u64::from(d.count) * u64::from(range.end - range.start) / 3;
        }
        s.near_city_driver_instances += self.frame.status.visible as u64;
    }
}
fn pipeline(
    r: &Renderer,
    code: &str,
    empty: &wgpu::BindGroupLayout,
    shared: Option<&wgpu::BindGroupLayout>,
    samples: u32,
) -> crate::sun_shadows::Pipeline {
    let mut groups = vec![Some(&r.camera_layout)];
    if let Some(shared) = shared {
        groups.extend([Some(empty), Some(empty), Some(shared)]);
    }
    let layout = r
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shared source driver layouts"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
    let module = crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor {
        label: Some("source SeatedDrivers Lambert0.78"),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    },r.shadow_quality());
    crate::sun_shadows::Pipeline::new(&r.device,&wgpu::RenderPipelineDescriptor {
            label: Some("retained actual car driver donors"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_driver"),
                compilation_options: Default::default(),
                buffers: &vertex_layouts().map(Some),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(if shared.is_some() {
                    "fs_main"
                } else {
                    "fs_traffic"
                }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: if shared.is_some() {
                        SCENE_FORMAT
                    } else {
                        r.format
                    },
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
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        })
}
impl Renderer {
    pub async fn prepare_near_city_drivers(
        &self,
        s: &PreparedTrafficDrivers,
    ) -> Result<ReadyNearCityDrivers> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let near = self
            .near_city_cars
            .as_ref()
            .context("prepare actual near cars before drivers")?;
        near.check(self)?;
        let limits = self.device.limits();
        ensure!(
            limits.max_vertex_buffers >= 2
                && limits.max_vertex_attributes >= 7
                && limits.max_vertex_buffer_array_stride >= 64
                && limits.max_buffer_size >= (MAX_INSTANCES * 64) as u64
                && s.donors().len() == 3
                && s.bytes() + MAX_INSTANCES * 64 <= 2 * 1024 * 1024,
            "driver vertex/buffer budget"
        );
        for d in s.donors() {
            ensure!(
                d.vertices.len() * size_of::<DriverVertex>() <= limits.max_buffer_size as usize
                    && d.indices.len() * 4 <= limits.max_buffer_size as usize,
                "driver static stream limit"
            );
        }
        let shared = if let Some(scene) = &near.scene {
            let light = self
                .shared_lighting
                .as_ref()
                .context("driver shared light missing")?;
            Some(
                if scene.profile == SourceProfile::BaseLightingAtmosphereNoPost {
                    &self
                        .shared_atmosphere
                        .as_ref()
                        .context("driver atmosphere missing")?
                        .layout
                } else {
                    light.layout()
                },
            )
        } else {
            None
        };
        let legacy_code = shader(None)?;
        let source_code = near
            .scene
            .as_ref()
            .map(|s| shader(Some(s.profile)))
            .transpose()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("driver explicit unused slots"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("driver explicit unused slots"),
            layout: &empty_layout,
            entries: &[],
        });
        let donors = s
            .donors()
            .iter()
            .map(|d| Donor {
                vertices: self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("source baked seated driver position/normal/RGBA16"),
                        contents: bytemuck::cast_slice(&d.vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                indices: self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("source baked seated driver triangles"),
                        contents: bytemuck::cast_slice(&d.indices),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                count: d.indices.len() as u32,
            })
            .collect();
        let instances = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained occupied traffic seat poses"),
            size: (MAX_INSTANCES * 64) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        use crate::antialiasing::street_variants;
        let (legacy, source, workers) = if let Some(code) = source_code {
            let samples = near.scene.as_ref().unwrap().samples;
            let ([legacy, source], workers) = street_variants::prepare(self, |slot| {
                if slot == 0 {
                    pipeline(self, &legacy_code, &empty_layout, None, 1)
                } else {
                    pipeline(self, &code, &empty_layout, shared, samples)
                }
            }, street_variants::pop);
            (legacy, Some(source), workers)
        } else {
            (pipeline(self, &legacy_code, &empty_layout, None, 1), None, Vec::new())
        };
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        for checked in workers {
            checked.await?;
        }
        if let Some(e) = validation.or(oom) {
            anyhow::bail!("complete traffic driver preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let ready = ReadyNearCityDrivers {
            owner: s.identity(),
            renderer: self.hatch_owner.clone(),
            near: near.token.clone(),
            seats: *s.seats(),
            donors,
            instances,
            legacy,
            source,
            empty,
            _empty_layout: empty_layout,
            frame: DriverFrame::new(),
        };
        ready.check(self)?;
        Ok(ready)
    }
    pub fn install_near_city_drivers(
        &mut self,
        ready: ReadyNearCityDrivers,
        s: &PreparedTrafficDrivers,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(ready.owns(s), "traffic driver model owner mismatch");
        self.near_city_drivers = Some(ready);
        Ok(())
    }
    pub fn update_near_city_drivers(&mut self, roles: &[DriverInstance]) -> Result<()> {
        self.near_city_drivers
            .as_ref()
            .context("traffic drivers not prepared")?
            .check(self)?;
        let near = self.near_city_cars.as_ref().unwrap();
        let drivers = self.near_city_drivers.as_mut().unwrap();
        if near.frame.status.near == 0 && self.police_cars.as_ref().is_none_or(|p|p.driver_inputs().next().is_none()) {
            drivers.clear_draws();
            return Ok(());
        }
        let (status, ranges) =
            drivers
                .frame
                .prepare_with_police(&near.frame, &near.cabins, &drivers.seats, roles,self.police_cars.as_ref())?;
        if !drivers.frame.packed.is_empty() {
            self.queue.write_buffer(
                &drivers.instances,
                0,
                bytemuck::cast_slice(&drivers.frame.packed),
            );
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += (drivers.frame.packed.len() * 64) as u64;
                u.1 += 1;
            }
        }
        drivers.frame.status = status;
        drivers.frame.ranges = ranges;
        drivers.frame.sequence = near.frame.sequence;
        drivers.frame.pending = false;
        Ok(())
    }
    pub fn near_city_drivers_ready(&self) -> bool {
        self.near_city_drivers
            .as_ref()
            .is_some_and(|d| d.check(self).is_ok())
    }
    pub fn near_city_entry_seat(&self) -> Option<EntrySeat> {
        let drivers = &self.near_city_drivers.as_ref()?.frame;
        let cars = &self.near_city_cars.as_ref()?.frame;
        drivers.entry.filter(|e| !drivers.pending && !cars.pending
            && drivers.sequence == cars.sequence && Some(e.id) == cars.player)
    }
    pub fn near_city_driver_status(&self) -> Option<DriverStatus> {
        self.near_city_drivers.as_ref().map(|d| d.frame.status)
    }
    pub fn retained_near_city_driver_buffer_bytes(&self) -> u64 {
        self.near_city_drivers
            .as_ref()
            .map_or(0, ReadyNearCityDrivers::buffer_bytes)
    }
    pub fn retained_near_city_driver_cpu_bytes(&self) -> usize {
        self.near_city_drivers
            .as_ref()
            .map_or(0, ReadyNearCityDrivers::retained_cpu_bytes)
    }
    pub(crate) fn check_near_city_drivers_source(&self) -> Result<()> {
        if let Some(d) = &self.near_city_drivers {
            ensure!(!d.frame.pending, "driver preparation not published");
            if d.frame.status.visible == 0 {
                return Ok(());
            }
            d.check(self)?;
            let near = self.near_city_cars.as_ref().unwrap();
            if let Some((token,sequence))=&d.frame.police{let p=self.police_cars.as_ref().context("police driver body removed")?;p.check(self)?;ensure!(p.owns_driver_proof(token,*sequence),"police driver/body frame mismatch");}
            ensure!(
                !near.frame.pending
                    && d.frame.sequence == near.frame.sequence
                    && d.source.is_some(),
                "driver/body frame mismatch"
            );
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
    };
    fn public()->std::path::PathBuf{
        std::env::var_os("SOP_NATIVE_PUBLIC").map(Into::into).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public"))
    }
    fn prepared() -> PreparedTrafficDrivers {
        PreparedTrafficDrivers::decode(
            &std::fs::read(public().join("car-drivers.glb"))
            .unwrap(),
        )
        .unwrap()
    }
    fn cabins() -> [Vec<f64>; CLASSES.len()] {
        let b = std::fs::read(public().join("e0af0444/cars.glb"))
        .unwrap();
        let glb = gltf_json(&b);
        std::array::from_fn(|i| {
            glb["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["name"] == CLASSES[i].body_key())
                .unwrap()["extras"]["cabinLayout"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect()
        })
    }
    fn gltf_json(b: &[u8]) -> serde_json::Value {
        let len = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&b[20..20 + len]).unwrap()
    }
    fn body(frame: &mut super::super::Frame, id: CityActorId, class: usize, plate: u32) {
        frame.ids.push(id.encoded());
        frame.ids.sort_unstable();
        let root = glam::Mat4::from_rotation_y(0.71)
            * glam::Mat4::from_translation(glam::vec3(12., 4., -9.));
        frame.tagged.push(super::super::Tagged {
            dents:Default::default(),
            id,
            class,
            external:Default::default(),
            occupied: true,
            forward_speed: 0.,
            pose: HatchPose {
                model: root.to_cols_array_2d(),
                paint: [0.; 4],
                doors: [0.; 4],
                roll: [1., 0., 0., plate as f32],
                level: [0., 0., 0., 1.],
                shift: [0.; 4],
            },
        });
        frame.status.near += 1;
        frame.sequence = 12;
    }
    #[test]
    fn actual_bus_lease_keeps_its_own_driver_and_exact_ordinary_roles_stay_complete(){
        let p=prepared();let c=cabins();
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),46).unwrap();
        let leases:Vec<_>=(0..46).map(|_|ids.allocate().unwrap()).collect();
        let bus=leases[45].id();assert_eq!(bus.slot(),45);
        let mut near=super::super::Frame::new();
        for(i,l)in leases[..9].iter().enumerate(){body(&mut near,l.id(),i%8,123456+i as u32);}
        near.tagged[8].occupied=false;
        let input:Vec<_>=near.tagged.iter().map(|b|super::super::Instance{
            id:b.id,class:CLASSES[b.class],model:b.pose.model,paint:b.pose.paint,lamps:0,
            position:[12.,9.],heading:0.,forward_speed:0.,angular_velocity:0.,occupied:b.occupied,wheel_picture:None,
        }).collect();
        let mut roles:Vec<_>=civilian_roles(&input).collect();
        assert_eq!(roles.iter().map(|r|r.id).collect::<Vec<_>>(),leases[..8].iter().map(|l|l.id()).collect::<Vec<_>>());
        let mut frame=DriverFrame::new();
        assert_eq!(frame.prepare(&near,&c,p.seats(),&roles).unwrap().0.visible,8);
        // Reproduces R184's invalid wider Traffic list: the authentic Bus lease
        // is live in the SAME issuer, but its body/donor belongs to bus_service.
        assert!(ids.is_live(bus)&&ids.owns(&leases[45]));
        roles.push(DriverInstance{id:bus,role:DriverRole::Civilian});
        assert!(frame.prepare(&near,&c,p.seats(),&roles).unwrap_err().to_string().contains("driver role outside current near traffic ID cohort"));
        roles.pop();assert_eq!(frame.prepare(&near,&c,p.seats(),&roles).unwrap().0.visible,8);
        assert!(ids.is_live(bus)&&ids.owns(&leases[45]),"service driver selection cannot retire the actual Bus lease");
    }
    #[test]
    fn entry_keeps_the_same_donor_until_eviction_but_never_overlaps_self() {
        let p = prepared();
        let c = cabins();
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 8).unwrap();
        let lease = ids.allocate().unwrap();
        let id = lease.id();
        let mut near = super::super::Frame::new();
        body(&mut near, id, 1, 123457);
        let mut f = DriverFrame::new();
        let entry = [DriverInstance { id, role: DriverRole::Entering }];
        let traffic = [DriverInstance { id, role: DriverRole::Civilian }];
        assert!(f.prepare(&near, &c, p.seats(), &entry).is_err());
        f.prepare(&near, &c, p.seats(), &traffic).unwrap();
        let original = f.packed[0];
        near.player = Some(id);
        assert!(f.prepare(&near, &c, p.seats(), &entry).is_err());
        near.tagged[0].occupied = false;
        assert!(f.prepare(&near, &c, p.seats(), &traffic).is_err());
        assert_eq!(f.prepare(&near, &c, p.seats(), &entry).unwrap().0.visible, 1);
        let held = f.entry.unwrap();
        assert_eq!((held.id, held.donor), (id, 1));
        assert_eq!(held.seat.as_mat4().to_cols_array_2d(), original);
        assert_eq!(f.prepare(&near, &c, p.seats(), &[]).unwrap().0.visible, 0);
        assert!(f.entry.is_none());
    }
    #[test]
    fn actual_donor_fits_use_every_real_cabin_and_explicit_roles_only() {
        let p = prepared();
        let c = cabins();
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 8).unwrap();
        let leases: Vec<_> = (0..8).map(|_| ids.allocate().unwrap()).collect();
        let mut near = super::super::Frame::new();
        for (i, l) in leases.iter().enumerate() {
            body(&mut near, l.id(), i, 123456 + i as u32);
        }
        let roles: Vec<_> = leases
            .iter()
            .enumerate()
            .map(|(i, l)| DriverInstance {
                id: l.id(),
                role: if i == 7 {
                    DriverRole::Officer
                } else {
                    DriverRole::Civilian
                },
            })
            .collect();
        let mut f = DriverFrame::new();
        let (s, _) = f.prepare(&near, &c, p.seats(), &roles).unwrap();
        assert_eq!(s.visible, 8);
        assert_eq!(s.donor_counts, [4, 3, 1]);
        for original in &near.tagged {
            let i = original.class;
            let officer = i == 7;
            let plate = original.pose.roll[3] as u32;
            let l = &c[i];
            let expected = p
                .seats()
                .put_at(
                    [l[9] - 0.14, l[3] + 0.205, -l[10], l[5]],
                    plate,
                    officer,
                    glam::DMat4::from_cols_array_2d(&original.pose.model.map(|c| c.map(f64::from))),
                    None,
                )
                .unwrap()
                .as_mat4()
                .to_cols_array_2d();
            assert!(f.packed.contains(&expected));
        }
        let (s, _) = f.prepare(&near, &c, p.seats(), &[]).unwrap();
        assert_eq!(s.visible, 0, "no invented driver for Loose/unoccupied");
    }
    #[test]
    fn identity_errors_pending_body_and_repeated_full_bank_updates_are_bounded() {
        let p = prepared();
        let c = cabins();
        let ids =
            CityIds::new(&GraphBudget::new(GraphLimits::default()), MAX_INSTANCES + 1).unwrap();
        let leases: Vec<_> = (0..=MAX_INSTANCES)
            .map(|_| ids.allocate().unwrap())
            .collect();
        let mut near = super::super::Frame::new();
        for (i, l) in leases[..MAX_INSTANCES].iter().enumerate() {
            body(&mut near, l.id(), i % 8, 123456 + i as u32);
        }
        let mut roles: Vec<_> = leases[..MAX_INSTANCES]
            .iter()
            .map(|l| DriverInstance {
                id: l.id(),
                role: DriverRole::Civilian,
            })
            .collect();
        let mut f = DriverFrame::new();
        let bytes = f.cpu_bytes();
        crate::city_cars::tests::ALLOCS.set(Some(0));
        for _ in 0..32 {
            roles.rotate_left(1);
            let (s, r) = f.prepare(&near, &c, p.seats(), &roles).unwrap();
            f.status = s;
            f.ranges = r;
            f.sequence = near.sequence;
        }
        let n = crate::city_cars::tests::ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(f.status.visible, MAX_INSTANCES);
        assert_eq!(f.cpu_bytes(), bytes);
        let old = f.ranges.clone();
        let duplicate = [roles[0], roles[0]];
        assert!(f.prepare(&near, &c, p.seats(), &duplicate).is_err());
        let unknown = [DriverInstance {
            id: leases[MAX_INSTANCES].id(),
            role: DriverRole::Civilian,
        }];
        assert!(f.prepare(&near, &c, p.seats(), &unknown).is_err());
        near.pending = true;
        assert!(f.prepare(&near, &c, p.seats(), &roles).is_err());
        assert_eq!(f.ranges, old);
        f.clear();
        assert_eq!(f.status.visible, 0);
        assert!(f.ranges.iter().all(Range::is_empty));
        println!(
            "driver CPUstaging={} GPUstatic={} GPUposes={} GPUtotal={}",
            bytes,
            p.bytes(),
            MAX_INSTANCES * 64,
            p.bytes() + MAX_INSTANCES * 64
        );
    }
    #[test]
    fn shader_layout_source_tint_and_send_future_match_actual_pipeline_contract() {
        for profile in [
            None,
            Some(SourceProfile::BaseLightingNoPost),
            Some(SourceProfile::BaseLightingAtmosphereNoPost),
        ] {
            let code = shader(profile).unwrap();
            let m = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&m)
            .unwrap();
            assert!(code.contains("driver_out.color=color.rgb*0.78"));
        }
        let layouts = vertex_layouts();
        assert_eq!(layouts[0].array_stride, 32);
        assert_eq!(
            layouts[0].attributes[2].format,
            wgpu::VertexFormat::Unorm16x4
        );
        assert_eq!(layouts[1].array_stride, 64);
        fn compile_send(r: &Renderer, p: &PreparedTrafficDrivers) {
            fn send(_: impl Send) {}
            send(r.prepare_near_city_drivers(p));
        }
        let _ = compile_send;
    }
}
