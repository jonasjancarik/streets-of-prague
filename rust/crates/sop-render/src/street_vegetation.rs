//! Source street grass/litter. Immutable actual CPU recipes are host-owned;
//! candidates stay private until Queue acknowledgement; no shadow casters.
crate::antialiasing::visit::fields!(Ready; pipelines; owner,samples=>{owner.samples=samples;});
mod filtering;
pub mod assets;
use crate::{CameraUniform, Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_world::street_vegetation::{grass, litter};
use std::{sync::Arc, time::Duration};
// Same World GPU envelope: retained kit plus a complete cold/recovery upload.
pub const KIT_GPU_BYTES: usize = 2 * (assets::MIP_BYTES + litter::INDEX_BYTES + 48);
pub const CPU_METADATA_BYTES: usize = 512 * 1024 + (grass::CELLS + 1) * grass::CARDS * size_of::<f32>();
#[derive(Clone, Copy, Debug)]
pub struct Input {
    values: [[f32; 4]; 3],
    pub grass: bool,
    pub photo_focus: Option<[f64; 2]>,
    pub litter: bool,
}
impl Input {
    pub fn from_source(
        day: f64,
        conditions: sop_core::weather::Conditions,
        time: f64,
        grass: bool,
        litter: bool,
    ) -> Result<Self> {
        Self::with_straw(day, conditions, time, grass, litter, 1.)
    }
    pub fn with_straw(
        day: f64,
        conditions: sop_core::weather::Conditions,
        time: f64,
        grass: bool,
        litter: bool,
        straw: f64,
    ) -> Result<Self> {
        let season = sop_core::season::Season::at(day).context("vegetation Source season")?;
        ensure!(time.is_finite() && time >= 0., "vegetation Source time");
        let park = crate::land_use::grass(season, straw)[0];
        let wind = [1.5 + 5. * conditions.storm, 0.6 + 2. * conditions.storm];
        let len = wind[0].hypot(wind[1]);
        let values = [
            park,
            [
                conditions.wet as f32,
                conditions.cover as f32,
                0.,
                season.turn as f32,
            ],
            [
                time as f32,
                (0.3 + 0.7 * conditions.storm) as f32,
                (wind[0] / len) as f32,
                (wind[1] / len) as f32,
            ],
        ];
        ensure!(
            values.iter().flatten().all(|n| n.is_finite())
                && [conditions.wet, conditions.cover, conditions.storm]
                    .into_iter()
                    .all(|x| (0. ..=1.).contains(&x)),
            "vegetation finite actual weather"
        );
        Ok(Self {
            values,
            photo_focus: None,
            grass,
            litter: litter && season.turn > 0.4,
        })
    }
}
pub fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let at = s
        .find("struct Camera")
        .context("vegetation shared light prefix")?;
    Ok(format!(
        "{}\n{}\n{}",
        &s[..at],
        include_str!("street_vegetation.wgsl"),
        include_str!("../../../shaders/lawn_tone.wgsl")
    ))
}
// Main street camera only. Envelope the actual card vertices once during
// upload, including maximum width, snow shrink and both gust harmonics.
struct GrassBounds { lo: glam::Vec3, hi: glam::Vec3 }
impl GrassBounds {
    fn new() -> Self {
        Self { lo: glam::Vec3::splat(f32::INFINITY), hi: glam::Vec3::splat(f32::NEG_INFINITY) }
    }
    fn include(&mut self, v: &grass::Vertex) {
        let c = glam::Vec3::from_array(v.centre);
        // street_vegetation.wgsl vs_grass: gust <= 1 + .4 + .5,
        // strength and wind components <= 1, horizontal widening <= 1.9.
        let bend = (v.uv[1] * v.blade[2]).abs() * 1.05;
        let r = glam::Vec3::from_array(v.corner).abs() * glam::Vec3::new(1.9,1.,1.9)
            + glam::Vec3::new(bend,0.,bend) + glam::Vec3::splat(0.25);
        self.lo = self.lo.min(c-r);
        self.hi = self.hi.max(c+r);
    }
    fn bounds(&self) -> [[f32;3];2] { [self.lo.to_array(), self.hi.to_array()] }
}
struct Part {
    ranks: Vec<f32>,
    grass_bounds: GrassBounds,
    vertices: wgpu::Buffer,
    indices: Option<wgpu::Buffer>,
    count: u32,
}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    frame: wgpu::Buffer,
    bind: wgpu::BindGroup,
    _texture: wgpu::Texture,
    index: wgpu::Buffer,
    pipelines: [crate::antialiasing::Pipeline; 2],
    cells: Vec<(grass::Cell, Part)>,
    litter: Option<Part>,
    litter_visible: bool,
    samples: u32,
}
impl Ready {
    fn check(&self, r: &Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.shared_atmosphere
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&s.token, &self.shared)),
            "vegetation actual renderer/atmosphere owner"
        );
        if let Some(s) = &r.source_scene {
            ensure!(
                self.samples == s.sample_count(),
                "vegetation actual samples"
            );
        }
        r.device_loss.check_owner(&self.owner)
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: CameraUniform,
        input: Input,
        main: crate::source_scene::MainView<'_>,
        stats: &mut DrawStats,
    ) {
        pass.set_bind_group(1, &self.bind, &[]);
        if input.grass {
            pass.set_pipeline(&self.pipelines[0]);
            let focus=input.photo_focus.unwrap_or([f64::from(camera.eye[0]), -f64::from(camera.eye[2])]);
            let matrix = glam::Mat4::from_cols_array_2d(main.matrix);
            for (cell, p) in &self.cells {
                let count=grass::elements(cell.distance(focus),&p.ranks);
                if count==0 {
                    continue;
                }
                let bounds = p.grass_bounds.bounds();
                if !sop_world::chunks::bounds_visible(bounds, matrix) {
                    stats.street_grass_culled += 1;
                    continue;
                }
                if main.hidden(bounds) {
                    stats.street_grass_culled += 1;
                    stats.omitted_street_part(u64::from(count)/3);
                    continue;
                }
                pass.set_vertex_buffer(0, p.vertices.slice(..));
                pass.set_index_buffer(
                    p.indices.as_ref().unwrap().slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(0..count, 0, 0..1);
                stats.street_grass_draws += 1;
                stats.triangles += u64::from(count) / 3;
            }
        }
        if input.litter
            && self.litter_visible
            && let Some(p) = &self.litter
        {
            pass.set_pipeline(&self.pipelines[1]);
            pass.set_vertex_buffer(0, p.vertices.slice(..));
            pass.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..p.count, 0, 0..1);
            stats.street_litter_draws += 1;
            stats.triangles += u64::from(p.count) / 3;
        }
    }
}
#[derive(Clone, Copy)]
enum Geometry<'a> {
    Grass(&'a grass::Prepared),
    Litter(&'a litter::Prepared),
}
impl Renderer {
    pub fn street_vegetation_owner(&self) -> Option<std::sync::Weak<()>> {
        self.street_vegetation
            .as_ref()
            .map(|s| Arc::downgrade(&s.owner))
    }
    pub fn street_vegetation_ready(&self) -> bool {
        self.street_vegetation.is_some()
    }
    pub fn clear_street_vegetation(&mut self) {
        if let Some(s) = &mut self.street_vegetation {
            s.cells.clear();
            s.litter = None;
            s.litter_visible = false;
        }
    }
    pub fn retire_street_grass(&mut self, cell: grass::Cell) {
        if let Some(s) = &mut self.street_vegetation {
            s.cells.retain(|(c, _)| *c != cell);
        }
    }
    pub fn show_street_litter(&mut self) {
        if let Some(s) = &mut self.street_vegetation {
            s.litter_visible = s.litter.is_some();
        }
    }
    pub fn hide_street_litter(&mut self) {
        if let Some(s) = &mut self.street_vegetation {
            s.litter_visible = false;
        }
    }
    pub fn street_vegetation_gpu_bytes(&self) -> u64 {
        self.street_vegetation.as_ref().map_or(0, |s| {
            assets::MIP_BYTES as u64
                + 48
                + s.index.size()
                + s.cells
                    .iter()
                    .map(|(_, p)| {
                        p.vertices.size() + p.indices.as_ref().map_or(0, wgpu::Buffer::size)
                    })
                    .sum::<u64>()
                + s.litter.as_ref().map_or(0, |p| p.vertices.size())
        })
    }
    pub(crate) fn upload_street_vegetation_frame(&self, input: Input) -> Result<()> {
        let s = self
            .street_vegetation
            .as_ref()
            .context("vegetation bank absent")?;
        s.check(self)?;
        self.queue
            .write_buffer(&s.frame, 0, bytemuck::cast_slice(&input.values));
        Ok(())
    }
    pub async fn prepare_street_vegetation(
        &mut self,
        source: &assets::Prepared,
        samples: u32,
    ) -> Result<()> {
        ensure!(
            self.street_vegetation.is_none(),
            "vegetation already prepared"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("vegetation atmosphere")?;
        let light = self.shared_lighting.as_ref().context("vegetation light")?;
        shared.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        let limits = self.device.limits();
        ensure!(
            limits.max_vertex_attributes >= 6
                && limits.max_vertex_buffer_array_stride >= 64
                && limits.max_bind_groups >= 4
                && limits.max_texture_dimension_2d >= 1024,
            "vegetation device limits"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let code = shader()?;
        ensure!(
            code.len() * 3
                + grass::CELLS * std::mem::size_of::<(grass::Cell, Part)>()
                + std::mem::size_of::<Ready>()
                <= CPU_METADATA_BYTES,
            "vegetation shader/handle CPU invoice"
        );
        let indices = litter::indices()?;
        let mut cells = Vec::new();
        cells.try_reserve_exact(grass::CELLS)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source street vegetation material"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(48),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let empty = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("vegetation empty2"),
                entries: &[],
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source vegetation layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(
            &self.device,
            wgpu::ShaderModuleDescriptor {
                label: Some("Source grass/litter"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },
            self.shadow_quality(),
        );
        let frame = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vegetation actual season/weather/sway"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Source photographed lawn"),
            size: wgpu::Extent3d {
                width: 1024,
                height: 512,
                depth_or_array_layers: 1,
            },
            mip_level_count: source.chain.levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, mip) in source.chain.levels.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mip.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(mip.width * 4),
                    rows_per_image: Some(mip.height),
                },
                wgpu::Extent3d {
                    width: mip.width,
                    height: mip.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&Default::default());
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let noise = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vegetation Source texture/frame"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&noise),
                },
            ],
        });
        let (pipelines, workers) = crate::antialiasing::street_variants::prepare(self, |i| {
            let a = if i == 0 {
                wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x3,4=>Float32x2]
                    .to_vec()
            } else {
                wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2,4=>Float32x3,5=>Float32x2].to_vec()
            };
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source receive-only grass/litter"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(if i == 0 { "vs_grass" } else { "vs_litter" }),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: if i == 0 { 52 } else { 64 },
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &a,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(if i == 0 { "fs_grass" } else { "fs_litter" }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: None,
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
        }, crate::antialiasing::street_variants::pop);
        let index = crate::buffer_upload::create(
            &self.device,
            "Source litter immutable fan indices",
            bytemuck::cast_slice(&indices),
            wgpu::BufferUsages::INDEX,
        );
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        let ack = crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &self.lighting_owner,
            Duration::from_secs(30),
            "street vegetation cold upload",
        )
        .await;
        let validation = validation.await;
        let oom = oom.await;
        if let Err(error) = ack {
            self.device.destroy();
            return Err(error);
        }
        for errors in workers { errors.await?; }
        ensure!(
            validation.is_none() && oom.is_none(),
            "vegetation GPU preparation: {validation:?} {oom:?}"
        );
        self.street_vegetation = Some(Ready {
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
            frame,
            bind,
            _texture: texture,
            index: index?,
            pipelines,
            cells,
            litter: None,
            litter_visible: false,
            samples,
        });
        Ok(())
    }
    pub async fn upload_street_grass(&mut self, data: &grass::Prepared) -> Result<()> {
        let s = self.street_vegetation.as_ref().context("grass GPU bank")?;
        s.check(self)?;
        ensure!(
            s.cells.len() < grass::CELLS
                && !s.cells.iter().any(|(c, _)| *c == data.cell)
                && data.cards.len() <= grass::CARDS,
            "grass whole Source bank/cell ownership"
        );
        if data.cards.is_empty() {
            return Ok(());
        }
        let p = self.vegetation_part(Geometry::Grass(data)).await?;
        self.street_vegetation
            .as_mut()
            .unwrap()
            .cells
            .push((data.cell, p));
        Ok(())
    }
    pub async fn upload_street_litter(&mut self, data: &litter::Prepared) -> Result<()> {
        self.street_vegetation
            .as_ref()
            .context("litter GPU bank")?
            .check(self)?;
        ensure!(
            data.leaves() <= litter::LEAVES,
            "litter complete Source leaves"
        );
        if data.records.is_empty() {
            let submission = self.queue.submit([]);
            if let Err(e) = crate::gpu_ready::wait(
                &self.device,
                &self.queue,
                submission,
                &self.device_loss,
                &self.lighting_owner,
                Duration::from_secs(30),
                "empty Source litter replacement",
            )
            .await
            {
                self.device.destroy();
                return Err(e);
            }
            let s = self.street_vegetation.as_mut().unwrap();
            s.litter = None;
            s.litter_visible = false;
            return Ok(());
        }

        let p = self.vegetation_part(Geometry::Litter(data)).await?;
        let s = self.street_vegetation.as_mut().unwrap();
        s.litter = Some(p);
        s.litter_visible = true;
        Ok(())
    }
    async fn vegetation_part(&self, data: Geometry<'_>) -> Result<Part> {
        let mut ranks=Vec::new();
        if let Geometry::Grass(p)=&data {
            ranks.try_reserve_exact(p.cards.len())?;
            ranks.extend(p.cards.iter().map(|card|card.blade[1]));
            ensure!(ranks.capacity()<=grass::CARDS && ranks.is_sorted(),"lawn rank storage and order");
        }
        let (vertex_bytes, index_bytes, count) = match data {
            Geometry::Grass(p) => (p.vertex_bytes(), p.index_bytes(), p.cards.len() * 6),
            Geometry::Litter(p) => (p.vertex_bytes(), 0, p.leaves() * litter::RIM * 3),
        };
        ensure!(
            vertex_bytes > 0
                && vertex_bytes + index_bytes <= 4 * 1024 * 1024
                && vertex_bytes as u64 <= self.device.limits().max_buffer_size,
            "vegetation actual-frame upload bound"
        );
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut grass_bounds = GrassBounds::new();
        let buffers = (|| -> Result<_> {
            let vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source vegetation candidate vertices"),
                size: vertex_bytes as u64,
                usage: wgpu::BufferUsages::VERTEX,
                mapped_at_creation: true,
            });
            {
                let mut mapped = vertices
                    .get_mapped_range_mut(..)
                    .map_err(|e| anyhow::anyhow!("vegetation mapped vertex upload: {e}"))?;
                match data {
                    Geometry::Grass(p) => {
                        for (i, card) in p.cards.iter().enumerate() {
                            let v = card.vertices();
                            for vertex in &v { grass_bounds.include(vertex); }
                            mapped
                                .slice(i * 208..(i + 1) * 208)
                                .copy_from_slice(bytemuck::cast_slice(&v));
                        }
                    }
                    Geometry::Litter(p) => {
                        for (i, leaf) in p.records.iter().enumerate() {
                            let v = leaf.vertices();
                            mapped
                                .slice(i * 1152..(i + 1) * 1152)
                                .copy_from_slice(bytemuck::cast_slice(&v));
                        }
                    }
                }
            }
            vertices.unmap();
            let indices = if let Geometry::Grass(p) = data {
                let index = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Source grass immutable quad indices"),
                    size: index_bytes as u64,
                    usage: wgpu::BufferUsages::INDEX,
                    mapped_at_creation: true,
                });
                {
                    let mut mapped = index
                        .get_mapped_range_mut(..)
                        .map_err(|e| anyhow::anyhow!("grass mapped index upload: {e}"))?;
                    for i in 0..p.cards.len() {
                        let n = (i * 4) as u16;
                        let quad = [n, n + 1, n + 2, n, n + 2, n + 3];
                        mapped
                            .slice(i * 12..(i + 1) * 12)
                            .copy_from_slice(bytemuck::cast_slice(&quad));
                    }
                }
                index.unmap();
                Some(index)
            } else {
                None
            };
            Ok((vertices, indices))
        })();
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        let ack = crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &self.lighting_owner,
            Duration::from_secs(30),
            "vegetation candidate upload",
        )
        .await;
        let validation = validation.await;
        let oom = oom.await;
        if let Err(e) = ack {
            self.device.destroy();
            return Err(e);
        }
        ensure!(
            validation.is_none() && oom.is_none(),
            "vegetation candidate rejected: {validation:?} {oom:?}"
        );
        let (vertices, indices) = buffers?;
        Ok(Part {
            ranks,
            grass_bounds,
            vertices,
            indices,
            count: count as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn swept_grass_bounds_cover_wind_fade_and_paid_cell_headers() {
        use super::*;
        let card = grass::Card {
            centre: [-4062., 23., -1436.],
            corners: [[-0.7,0.,0.4],[0.7,0.,-0.4],[0.8,1.2,-0.5],[-0.8,1.2,0.5]],
            root:0.1, lie:[0.,0.], us:[0.,1.], blade:[0.5,0.2,1.4],
        };
        let mut b = GrassBounds::new();
        for v in card.vertices() { b.include(&v); }
        for v in card.vertices() {
            for gust in [-0.9,1.9] {
                for width in [1.,1.9] {
                    for kept in [0.,1.] {
                        let p = glam::Vec3::from_array(v.centre)
                            + glam::Vec3::from_array(v.corner) * glam::Vec3::new(width,kept,width)
                            + glam::Vec3::new(1.,0.,-1.) * (gust*v.uv[1]*v.blade[2]*0.55);
                        assert!(p.cmpge(b.lo).all() && p.cmple(b.hi).all());
                    }
                }
            }
        }
        assert!(shader().unwrap().len()*3 + grass::CELLS*std::mem::size_of::<(grass::Cell,Part)>()
            + std::mem::size_of::<Ready>() <= CPU_METADATA_BYTES);
    }
    #[test]
    #[ignore = "actual authored Source grass photograph; Root serialized CPU qualification"]
    fn actual_source_grass_photograph_has_complete_authenticated_mips() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/grass-blades.webp");
        let raw = std::fs::read(file).unwrap();
        let prepared = super::assets::Prepared::decode(&raw).unwrap();
        assert!(prepared.retained_bytes() + 128 < super::assets::COLD_CPU_BYTES);
        assert_eq!(prepared.chain.bytes(), super::assets::MIP_BYTES);
    }
    #[test]
    fn authentic_receiver_only_street_family_validates() {
        let s = super::shader().unwrap();
        let module = wgpu::naga::front::wgsl::parse_str(&s).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        assert!(s.contains("source_sun_visibility"));
        assert_eq!(super::KIT_GPU_BYTES, 6326904);
    }
}
