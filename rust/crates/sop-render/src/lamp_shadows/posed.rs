//! Source LAMP_CAST_LAYER depth only: current posed people and road vehicles.
use crate::lamp_shadows::close::{COUNT, SIZE};
use crate::{
    Renderer, diagnostics::DrawStats, source_scene::SourceFramePacket, street_lamps::Uniform,
};
use anyhow::{Context, Result, ensure};
pub(crate) struct Last {
    epoch: u32,
    rows: [u32; 3],
    ms: f64,
    matrices: [[[f32; 4]; 4]; 3],
}
pub(crate) struct Maps {
    pub texture: wgpu::Texture,
    pub available: bool,
    cameras: [wgpu::Buffer; COUNT],
    binds: [wgpu::BindGroup; COUNT],
    last: std::sync::Mutex<Option<Last>>,
    owner: std::sync::Mutex<Option<(u32, std::sync::Weak<sop_world::MapIndex>)>>,
    pub passes: std::sync::atomic::AtomicU64,
}
impl Maps {
    pub fn active(&self) -> bool {
        self.last
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|l| l.rows.iter().any(|r| *r != u32::MAX))
    }
    pub fn set_owner(&self, epoch: u32, map: &std::sync::Arc<sop_world::MapIndex>) {
        let mut old = self.owner.lock().unwrap();
        let next = std::sync::Arc::downgrade(map);
        if old
            .as_ref()
            .is_none_or(|(e, m)| *e != epoch || !std::sync::Weak::ptr_eq(m, &next))
        {
            *self.last.lock().unwrap() = None;
        }
        *old = Some((epoch, next));
    }
    pub(crate) fn capable(r:&Renderer)->bool{
        let feature=r.adapter.get_texture_format_features(wgpu::TextureFormat::Depth32Float);r.device.limits().max_texture_dimension_2d>=SIZE*COUNT as u32&&feature.allowed_usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING)
    }
    pub(crate) fn prepare_texture(r:&Renderer,full:bool)->Result<wgpu::Texture>{
        Self::prepare_texture_device(&r.device,full,Self::capable(r))
    }
    pub(crate) fn prepare_texture_device(device:&wgpu::Device,full:bool,capable:bool)->Result<wgpu::Texture>{
        ensure!(!full||capable,"Source level3 posed lamp atlas capability unavailable");
        Ok(device.create_texture(&wgpu::TextureDescriptor{label:Some(if full{"Source level3 three-slot posed depth atlas"}else{"Source inactive posed-lamp D2 depth1x1"}),size:crate::lamp_shadows::close::extent(full),mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Depth32Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]}))
    }
    pub(crate) fn allocated(&self)->bool{self.texture.width()==SIZE*COUNT as u32&&self.texture.height()==SIZE}
    pub(crate) fn replace_texture(&mut self,texture:wgpu::Texture)->wgpu::Texture{*self.last.lock().unwrap()=None;self.passes.store(0,std::sync::atomic::Ordering::Relaxed);std::mem::replace(&mut self.texture,texture)}
    pub fn new(r: &Renderer) -> Result<Self> {
        let available=Self::capable(r);
        let texture=Self::prepare_texture(r,r.shadow_resources().close())?;
        // Separate80B buffers obey every backend's uniform offset alignment.
        let cameras = std::array::from_fn(|_| {
            r.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source Ultra separate posed camera80"),
                size: 80,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let binds = std::array::from_fn(|i| {
            r.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source Ultra posed camera"),
                layout: &r.camera_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: cameras[i].as_entire_binding(),
                }],
            })
        });
        let mut encoder = r.device.create_command_encoder(&Default::default());
        let view = texture.create_view(&Default::default());
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Source Ultra cold disabled clear"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
        }
        r.queue.submit([encoder.finish()]);
        Ok(Self {
            texture,
            available,
            cameras,
            binds,
            last: std::sync::Mutex::new(None),
            owner: std::sync::Mutex::new(None),
            passes: std::sync::atomic::AtomicU64::new(0),
        })
    }
}
impl Renderer {
    pub fn street_lamp_close_extent(&self)->Option<[u32;3]>{self.shared_atmosphere.as_ref().map(|s|[s.lamps.close.texture.width(),s.lamps.close.texture.height(),s.lamps.close.texture.depth_or_array_layers()])}
    pub fn street_lamp_close_available(&self) -> bool {
        self.shared_atmosphere
            .as_ref()
            .is_some_and(|s| s.lamps.close.available)
    }
    pub(crate) fn encode_lamp_close(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        packet: &SourceFramePacket,
        u: &mut Uniform,
        stats: &mut DrawStats,
    ) -> Result<()> {
        let Some(shared) = &self.shared_atmosphere else {
            return Ok(());
        };
        let maps = &shared.lamps.close;
        let Some(input) = packet.street_lamps else {
            *maps.last.lock().unwrap() = None;
            return Ok(());
        };
        if !maps.available || !maps.allocated() || u.shadow[0] < 2.5 || u.roi[3] < 0.5 {
            u.roi[3] = 0.;
            *maps.last.lock().unwrap() = None;
            return Ok(());
        }
        ensure!(
            maps.owner
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|(epoch, map)| *epoch == input.close_epoch && map.upgrade().is_some()),
            "Source Ultra current weak map/epoch"
        );
        let mut last = maps.last.lock().unwrap();
        if let Some(old) = last.as_ref().filter(|l| {
            l.epoch == input.close_epoch
                && l.rows == input.close_rows
                && input.close_ms >= l.ms
                && input.close_ms - l.ms < 24.
        }) {
            for (slot, matrix) in u.close.iter_mut().zip(old.matrices) {
                slot.matrix = matrix;
            }
            return Ok(());
        }
        let source = self
            .source_scene
            .as_ref()
            .context("Source Ultra current scene")?;
        for i in 0..COUNT {
            if input.close_rows[i] != u32::MAX {
                let camera = crate::CameraUniform {
                    view_projection: u.close[i].matrix,
                    eye: [
                        u.close[i].head[0],
                        u.close[i].head[1],
                        u.close[i].head[2],
                        1.,
                    ],
                };
                self.queue
                    .write_buffer(&maps.cameras[i], 0, bytemuck::bytes_of(&camera));
                stats.upload_calls += 1;
                stats.upload_bytes += 80;
            }
        }
        let view = maps.texture.create_view(&Default::default());
        let mut d = DrawStats::default();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Source Ultra current posed lamp casters"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            for i in 0..COUNT {
                if input.close_rows[i] == u32::MAX {
                    continue;
                }
                pass.set_viewport(
                    (i as u32 * SIZE) as f32,
                    0.,
                    SIZE as f32,
                    SIZE as f32,
                    0.,
                    1.,
                );
                pass.set_scissor_rect(i as u32 * SIZE, 0, SIZE, SIZE);
                pass.set_bind_group(0, &maps.binds[i], &[]);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
                pass.set_bind_group(3, &shared.shadow_bind, &[]);
                self.draw_lamp_casters(&mut pass, &mut d, u.close[i].matrix)?;
            }
        }
        *last = Some(Last {
            epoch: input.close_epoch,
            rows: input.close_rows,
            ms: input.close_ms,
            matrices: u.close.map(|s| s.matrix),
        });
        maps.passes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }
    pub(super) fn draw_lamp_casters<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, d: &mut DrawStats, matrix: [[f32;4];4])->Result<()> {
        let source = self.source_scene.as_ref().unwrap();
        let shared = self.shared_atmosphere.as_ref().unwrap();
        if let (Some(cars), Some(pipeline)) = (&self.city_cars, &source.shadow_traffic) {
            cars.draw_secondary(pass, pipeline, d, matrix);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let Some(cars) = &self.near_city_cars {
            cars.draw_sun_shadow(pass, d, true, false);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let Some(cars) = &self.police_cars {
            cars.draw_sun_shadow(pass, d, true, false);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let Some(s) = &self.formed_sedan {
            s.ready.draw_sun_shadow(pass, false);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if self.avatar_visible && !self.detailed_avatar_visible {
            let a = &self.actors[0];
            pass.set_pipeline(&source.shadow_actor);
            pass.set_bind_group(1, &a.bind, &[]);
            pass.set_vertex_buffer(0, a.vertices.slice(..));
            pass.set_index_buffer(a.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..a.count, 0, 0..1);
            d.actor_draws += 1;
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if self.detailed_avatar_visible {
            self.detailed_avatar
                .as_ref()
                .unwrap()
                .draw_with(pass,d,source.shadow_avatar.as_ref().context("Source detailed lamp caster pipeline absent")?);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if source.actors==super::SourceActors::NativeDetailed && let Some(h)=&self.hatch {
            h.draw_secondary_with(pass,false,d,source.shadow_hatch.as_ref().context("Source restored Hatch lamp caster pipeline absent")?);
        }
        if self.original_hatch_visible {
            if source.actors==super::SourceActors::PortableCanonical {
                let a=&self.actors[1];pass.set_pipeline(&source.shadow_actor);pass.set_bind_group(1,&a.bind,&[]);pass.set_vertex_buffer(0,a.vertices.slice(..));pass.set_index_buffer(a.indices.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..a.count,0,0..1);d.actor_draws+=1;
            }else{self.hatch.as_ref().context("Source formed lamp caster absent")?.draw_with(pass,false,d,source.shadow_hatch.as_ref().context("Source formed lamp caster pipeline absent")?);}
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let Some(p) = &self.city_avatars {
            p.draw_sun_shadow(pass, d, true, false);
        }
        for p in self
            .police_people
            .iter()
            .chain(&self.fire_people)
            .chain(&self.medical_people)
            .chain(&self.refuse_people)
            .flatten()
        {
            pass.set_bind_group(1, &source.empty, &[]);
            pass.set_bind_group(2, &source.empty, &[]);
            p.draw_sun_shadow(pass, d, true, false);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let Some(p) = &self.fire_gear {
            p.draw_sun_shadow(pass, &shared.shadow_bind, d);
        }
        if let Some(p) = &self.bus_service {
            pass.set_bind_group(1, &source.empty, &[]);
            pass.set_bind_group(2, &source.empty, &[]);
            p.draw_vehicle_shadow(pass, &self.car_environment()?.bind, &shared.shadow_bind, d, crate::sun_shadows::VehicleShadow::Lamp);
        }
        if let Some(p) = &self.heavy_road {
            pass.set_bind_group(1, &source.empty, &[]);
            pass.set_bind_group(2, &source.empty, &[]);
            p.draw_vehicle_shadow(pass, &self.car_environment()?.bind, d, crate::sun_shadows::VehicleShadow::Lamp);
        }
        if let Some(p) = &self.fire_service {
            pass.set_bind_group(1, &source.empty, &[]);
            pass.set_bind_group(2, &source.empty, &[]);
            p.draw_vehicle_shadow(pass, &self.car_environment()?.bind, &shared.shadow_bind, d, crate::sun_shadows::VehicleShadow::Lamp);
        }
        if let Some(p) = &self.ambulance_service {
            pass.set_bind_group(1, &source.empty, &[]);
            pass.set_bind_group(2, &source.empty, &[]);
            p.draw_vehicle_shadow(pass, &self.car_environment()?.bind, &shared.shadow_bind, d, crate::sun_shadows::VehicleShadow::Lamp);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let (Some(p), Some(n)) = (&self.formed_coupe, &self.near_city_cars)
            && n.formed_coupe_active()
        {
            p.ready.draw_sun_shadow(pass, n, false);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let Some(p) = &self.near_city_drivers {
            p.draw_sun_shadow(pass, d, true);
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let Some(p) = &self.city_cycles {
            p.draw_sun_shadow(pass, d, true,Some(&self.car_environment()?.bind));
        }
        pass.set_bind_group(1, &source.empty, &[]);
        pass.set_bind_group(2, &source.empty, &[]);
        if let Some(p) = &self.simple_people {
            p.draw_sun_shadow(pass, d, true, false);
        }
        Ok(())
    }
}
