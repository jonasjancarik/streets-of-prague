//! Retained optional Source contact shade on actual final visible ground.
//! No texture, clock, ground/support change or implicit renderer readiness.
crate::antialiasing::visit::fields!(Ready; pipeline);
use crate::{native_stone::ReadyNativeStone, native_windows::ReadyNativeWindow};
use anyhow::{Context, Result, ensure};
use sop_world::{facade_shade::Prepared, streaming::Ticket};
use std::{
    sync::{Arc, Weak},
    time::Duration,
};
pub const MAX_TILES: usize = 49;
pub const STRIDE: u64 = 16;
pub fn shader() -> String {
    let source = crate::native_windows::WGSL;
    let end = source
        .find("struct Output")
        .expect("shared source resource declarations");
    crate::sun_shadows::material_shader(&format!(
        "{}\nconst window_falloff = {};\n{}",
        &source[..end],
        crate::graphics_mode::feature("SOP_EMISSIVE_VOXELS"),
        include_str!("../../../shaders/native_foot_shade.wgsl")
    ))
}
/// A linear exact charge receipt. Only its actual current renderer owner can
/// authorize release; a tile ticket by itself survives device reset.
pub struct Upload {
    owner: Weak<()>,
    ticket: Ticket,
    bytes: usize,
    geometry: Weak<Prepared>,
}
impl Upload {
    fn current_owner(&self, owner: &Arc<()>) -> bool {
        self.owner.ptr_eq(&Arc::downgrade(owner))
    }
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}
struct Tile {
    ticket: Ticket,
    geometry: Weak<Prepared>,
    vertices: Option<wgpu::Buffer>,
    indices: Vec<IndexPage>,
    bounds: Option<[[f32; 3]; 2]>,
    bytes: usize,
}
struct IndexPage {
    buffer: wgpu::Buffer,
    count: u32,
}
pub(crate) struct Ready {
    token: Arc<()>,
    owner: Arc<()>,
    shared: Arc<()>,
    stone: Arc<()>,
    windows: Arc<()>,
    pipeline: crate::antialiasing::Pipeline,
    tiles: Vec<Tile>,
}
impl Ready {
    #[allow(clippy::too_many_arguments)]
    async fn prepare(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &crate::device_loss::DeviceLossState,
        camera: &wgpu::BindGroupLayout,
        shared_layout: &wgpu::BindGroupLayout,
        shared: &Arc<()>,
        stone: &ReadyNativeStone,
        windows: &ReadyNativeWindow,
    ) -> Result<Self> {
        let mut tiles = Vec::new();
        tiles.try_reserve_exact(MAX_TILES)?;
        loss.poll_and_check(device, owner)?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("contact shade existing camera/windows/transforms/atmosphere"),
            bind_group_layouts: &[
                Some(camera),
                Some(windows.material_layout()),
                Some(&stone.transform_layout),
                Some(shared_layout),
            ],
            immediate_size: 0,
        });
        let module = crate::portable_depth::create(device,wgpu::ShaderModuleDescriptor {
            label: Some("Source black alpha contact shade"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        });
        let attributes = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32];
        let pipeline = crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("contact shade HDR depth32 -2/-2 no depth write"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_foot_shade"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_foot_shade"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: crate::source_scene::SCENE_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: -2,
                    slope_scale: -2.,
                    clamp: 0.,
                },
            }),
            multisample: wgpu::MultisampleState {
                count: stone.sample_count(),
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let submission = queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            })
            .context("bounded contact shade preparation")?;
        let validation = validation.await;
        let oom = oom.await;
        loss.poll_and_check(device, owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "contact shade preparation {validation:?} {oom:?}"
        );
        Ok(Self {
            token: Arc::new(()),
            owner: owner.clone(),
            shared: shared.clone(),
            stone: stone.token.clone(),
            windows: windows.token.clone(),
            pipeline,
            tiles,
        })
    }
    pub(crate) fn check(
        &self,
        owner: &Arc<()>,
        shared: &Arc<()>,
        stone: &ReadyNativeStone,
        windows: &ReadyNativeWindow,
    ) -> Result<()> {
        ensure!(
            Arc::ptr_eq(owner, &self.owner)
                && Arc::ptr_eq(shared, &self.shared)
                && Arc::ptr_eq(&stone.token, &self.stone)
                && Arc::ptr_eq(&windows.token, &self.windows),
            "contact shade resource owner mismatch"
        );
        stone.check(owner, shared)
    }
    fn preflight(&self, ticket: Ticket, geometry: &Arc<Prepared>) -> Result<usize> {
        ensure!(
            self.tiles.len() < MAX_TILES && !self.tiles.iter().any(|t| t.ticket == ticket),
            "contact shade bank full or repeat ticket"
        );
        let plan = crate::projection_pages::Plan::new(geometry.vertices().len(), geometry.indices())
            .map_err(anyhow::Error::msg)?;
        ensure!(
            geometry
                .vertices()
                .iter()
                .all(|v| v.position.iter().all(|v| v.is_finite()) && (0. ..=1.).contains(&v.alpha)),
            "contact shade invalid vertices/indices"
        );
        ensure!(
            geometry.bounds().is_some() == !geometry.indices().is_empty(),
            "contact shade bounds/empty mismatch"
        );
        Ok(plan.bytes)
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stone: &'a ReadyNativeStone,
        windows: &'a ReadyNativeWindow,
        main:crate::source_scene::MainView<'_>,
        pages: &std::collections::BTreeMap<Ticket, crate::pages::Page>,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        pass.set_pipeline(&self.pipeline);
        windows.bind_material(pass, stone);
        for tile in &self.tiles {
            if tile.geometry.strong_count() == 0
                || !pages.get(&tile.ticket).is_some_and(|p| p.renderable())
            {
                continue;
            }
            let Some(bounds) = tile.bounds else { continue };
            let visible = sop_world::chunks::Chunk {
                vertices: Vec::new(),
                indices: Vec::new(),
                bounds,
                double_sided: true,
                visibility: Default::default(),
                material: Default::default(),
                role: Default::default(),
            }
            .visible(*main.matrix);
            if !visible {
                stats.foot_shade_culled += 1;
                continue;
            }
            if main.hidden(bounds) {
                stats.foot_shade_culled+=1;
                stats.omitted_street_part(tile.indices.iter().map(|p|u64::from(p.count)/3).sum());
                continue;
            }
            pass.set_vertex_buffer(0, tile.vertices.as_ref().unwrap().slice(..));
            for page in &tile.indices {
                pass.set_index_buffer(page.buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..page.count, 0, 0..1);
                stats.foot_shade_draws += 1;
                stats.foot_shade_triangles += u64::from(page.count) / 3;
                stats.triangles += u64::from(page.count) / 3;
            }
        }
    }
}
impl crate::Renderer {
    pub async fn prepare_foot_shade(&mut self) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.source_scene.is_none() && self.foot_shade.is_none(),
            "contact shade requires cold SourceScene"
        );
        let stone = self
            .native_stone
            .as_ref()
            .context("contact shade requires actual stone frame")?;
        let windows = self
            .native_windows
            .as_ref()
            .context("contact shade requires actual window/cut frame")?;
        let atmosphere = self
            .shared_atmosphere
            .as_ref()
            .context("contact shade requires actual atmosphere")?;
        stone.check(&self.lighting_owner, &atmosphere.token)?;
        let ready = Ready::prepare(
            &self.device,
            &self.queue,
            &self.lighting_owner,
            &self.device_loss,
            &self.camera_layout,
            &atmosphere.layout,
            &atmosphere.token,
            stone,
            windows,
        )
        .await?;
        self.foot_shade = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn foot_shade_ready(&self) -> bool {
        self.foot_shade.is_some()
    }
    pub fn can_install_foot_shade(
        &self,
        ticket: Ticket,
        geometry: &Arc<Prepared>,
    ) -> Result<usize> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.foot_shade
            .as_ref()
            .context("contact shade kit unavailable")?
            .preflight(ticket, geometry)
    }
    /// Host must reserve the exact returned preflight bytes under Cache BEFORE
    /// calling. Failure releases that same charge only under this GPU owner.
    pub fn install_foot_shade(
        &mut self,
        ticket: Ticket,
        geometry: &Arc<Prepared>,
    ) -> Result<Upload> {
        let bytes = self.can_install_foot_shade(ticket, geometry)?;
        let plan = crate::projection_pages::Plan::new(geometry.vertices().len(), geometry.indices())
            .map_err(anyhow::Error::msg)?;
        let vertices = if bytes == 0 {
            None
        } else {
            Some(crate::buffer_upload::create(
                &self.device,
                "contact shade16",
                bytemuck::cast_slice(geometry.vertices()),
                wgpu::BufferUsages::VERTEX,
            )?)
        };
        let mut indices = Vec::new();
        indices.try_reserve_exact(plan.len())?;
        for range in plan.ranges() {
            indices.push(IndexPage {
                buffer: crate::buffer_upload::create(
                    &self.device,
                    "contact shade index page",
                    bytemuck::cast_slice(&geometry.indices()[range.clone()]),
                    wgpu::BufferUsages::INDEX,
                )?,
                count: u32::try_from(range.len())?,
            });
        }
        self.poll_device_loss()?;
        let kit = self.foot_shade.as_mut().unwrap();
        let weak = Arc::downgrade(geometry);
        let at = kit
            .tiles
            .binary_search_by_key(&ticket, |t| t.ticket)
            .unwrap_err();
        kit.tiles.insert(
            at,
            Tile {
                ticket,
                geometry: weak.clone(),
                vertices,
                indices,
                bounds: geometry.bounds(),
                bytes,
            },
        );
        Ok(Upload {
            owner: Arc::downgrade(&kit.token),
            ticket,
            bytes,
            geometry: weak,
        })
    }
    pub fn owns_foot_shade_upload(&self, upload: &Upload) -> bool {
        self.foot_shade
            .as_ref()
            .is_some_and(|k| upload.current_owner(&k.token))
    }
    pub fn forget_foot_shade(&mut self, upload: &Upload) -> bool {
        let Some(k) = self
            .foot_shade
            .as_mut()
            .filter(|k| upload.owner.ptr_eq(&Arc::downgrade(&k.token)))
        else {
            return false;
        };
        let Some(i) = k
            .tiles
            .iter()
            .position(|t| t.ticket == upload.ticket && t.geometry.ptr_eq(&upload.geometry))
        else {
            return false;
        };
        k.tiles.remove(i);
        true
    }
    pub fn retained_foot_shade_gpu_bytes(&self) -> usize {
        self.foot_shade
            .as_ref()
            .map_or(0, |k| k.tiles.iter().map(|t| t.bytes).sum())
    }
    pub fn retained_foot_shade_cpu_bytes(&self) -> usize {
        self.foot_shade.as_ref().map_or(0, |k| {
            std::mem::size_of::<Ready>()
                + k.tiles.capacity() * std::mem::size_of::<Tile>()
                + k.tiles.iter().map(|t| t.indices.capacity() * std::mem::size_of::<IndexPage>()).sum::<usize>()
                + k.tiles.len()
                    * (std::mem::size_of::<Prepared>() + 2 * std::mem::size_of::<usize>())
        })
    }
    pub fn foot_shade_tiles(&self) -> usize {
        self.foot_shade.as_ref().map_or(0, |k| k.tiles.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_gpu_receipt_does_not_authorize_new_owner_same_ticket_charge() {
        use sop_world::streaming::{Budget, Cache, Demand, TileId};
        let mut cache = Cache::new(Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes: 100,
            gpu_bytes: 100,
        })
        .unwrap();
        cache
            .reconcile([Demand { cpu_required: false, gpu_requested: true,
                tile: TileId(0, 0),
                priority: 0,
                required: true,
            }])
            .unwrap();
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(((), 1))));
        assert!(cache.coarse_ready(ticket, 50));
        let old_owner = Arc::new(());
        let old = Upload {
            owner: Arc::downgrade(&old_owner),
            ticket,
            bytes: 20,
            geometry: Weak::new(),
        };
        assert!(cache.add_fine_gpu_bytes(ticket, 20));
        cache.reset_render();
        let new_owner = Arc::new(());
        assert!(cache.coarse_ready(ticket, 60));
        if old.current_owner(&new_owner) {
            cache.release_fine_gpu_bytes(old.ticket(), old.bytes());
        }
        assert_eq!(cache.counts().gpu_bytes, 60);
        assert!(old.current_owner(&old_owner));
        assert!(!old.current_owner(&new_owner));
    }
}
