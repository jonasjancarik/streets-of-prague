//! Source kind13 printed Czech shop signs on original retained facade streams.
crate::antialiasing::visit::fields!(ReadyNativeShopSigns; pipeline);
mod filtering;
use crate::{
    native_display::ReadyNativeDisplay,
    native_stone::ReadyNativeStone,
    native_windows::ReadyNativeWindow,
    shop_signs::{self, PreparedShopSigns},
};
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
/// One format for raw-mask capability, allocation and every mip destination.
pub const MASK_FORMAT: wgpu::TextureFormat = crate::native_masonry::MASK_FORMAT;
/// Logical GPU/upload overlap; driver/compiler allocations are device-owned.
pub const PREPARATION_BYTES: u64 = 12 * 1024 * 1024;
pub const PREPARATION_PAYLOAD_BYTES: u64 =
    shop_signs::GPU_BYTES + shop_signs::BASE_BYTES as u64 + 4;
pub fn shader() -> String {
    let source = crate::native_windows::sun_shader();
    let source = crate::native_display::layers::arrayed(&source);
    let at = source
        .find("@fragment fn fs_windows")
        .expect("source native windows fragment seam");
    format!(
        "{}\n{}",
        &source[..at],
        concat!(include_str!("../../../shaders/facade_gloss.wgsl"),include_str!("../../../shaders/shop_light.wgsl"),include_str!("../../../shaders/shop_goods.wgsl"),include_str!("../../../shaders/shop_kit.wgsl"),include_str!("../../../shaders/native_shop_signs.wgsl"),include_str!("../../../shaders/shop_prints.wgsl"))
    )
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    crate::native_windows::validate_limits(l)?;
    ensure!(
        l.max_texture_dimension_2d >= 2432
            && l.max_bindings_per_bind_group >= 14
            && l.max_sampled_textures_per_shader_stage >= 10
            && l.max_samplers_per_shader_stage >= 8
            && l.max_non_sampler_bindings >= 16,
        "shop_signs aggregate resource caps"
    );
    Ok(())
}
pub fn mask_sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("Source facade masks clamp linear mip aniso4"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    }
}
fn entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut e = crate::native_windows::entries();
    crate::native_display::layers::entry(&mut e);
    let mut t = e[1];
    t.binding = 11;
    e.push(t);
    let mut s = e[2];
    s.binding = 12;
    e.push(s);t.binding=13;e.push(t);
    e
}
pub(crate) struct ReadyNativeShopSigns {
    owner: Arc<()>,
    shared: Arc<()>,
    stone: Arc<()>,
    windows: Arc<()>,
    material: wgpu::BindGroup,
    pipeline: crate::antialiasing::Pipeline,
    _texture: wgpu::Texture,
}
impl ReadyNativeShopSigns {
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn prepare(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &crate::device_loss::DeviceLossState,
        camera: &wgpu::BindGroupLayout,
        shared_layout: &wgpu::BindGroupLayout,
        shared: &Arc<()>,
        stone: &ReadyNativeStone,
        display: &ReadyNativeDisplay,
        windows: &ReadyNativeWindow,
        assets: &PreparedShopSigns,
        filtering:crate::texture_filtering::Filtering,
    ) -> Result<Self> {
        validate_limits(&device.limits())?;
        ensure!(
            PREPARATION_PAYLOAD_BYTES <= PREPARATION_BYTES,
            "shop_signs preparation payload budget"
        );
        windows.check(owner, shared, stone, display)?;
        loss.poll_and_check(device, owner)?;
        crate::building_plaster_mips::validate_format(
            adapter.get_texture_format_features(MASK_FORMAT),
            adapter.get_downlevel_capabilities().flags,
        )?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        ensure!(assets.rgba().len()==shop_signs::BASE_BYTES,"canonical vinyl mask");
        let mask=display.vinyl.clone();
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("retained source shop_signs material"),
            entries: &entries(),
        });
        let plaster = stone.plaster_view();
        let [_, strip_view] = display.views();
        let atlas_view = windows.masonry_atlas();
        let atlas_sampler = device.create_sampler(&filtering.sampler(crate::native_windows::sampler()));
        let mask_sampler = device.create_sampler(&filtering.sampler(mask_sampler()));
        let mask_view = mask.create_view(&Default::default());
        let samplers = [
            device.create_sampler(&filtering.sampler(crate::building_plaster_mips::material_sampler())),
            device.create_sampler(&filtering.sampler(crate::native_stone::noise_sampler())),
            device.create_sampler(&filtering.sampler(crate::native_display::sampler(false))),
            device.create_sampler(&filtering.sampler(crate::native_display::sampler(true))),
        ];
        let material = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source shop_signs shared textures and raw mask"),
            layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: windows.material_frame_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&plaster),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&samplers[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&samplers[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&display.layer_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&samplers[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&strip_view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&samplers[3]),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: windows.masonry_tables(),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding:13,resource:wgpu::BindingResource::TextureView(&display.front_view)},
                wgpu::BindGroupEntry{binding: 12,
                    resource: wgpu::BindingResource::Sampler(&mask_sampler),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shop_signs unchanged camera/stone/atmosphere groups"),
            bind_group_layouts: &[
                Some(camera),
                Some(&material_layout),
                Some(&stone.transform_layout),
                Some(shared_layout),
            ],
            immediate_size: 0,
        });
        let shader = crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor {
            label: Some("source shop_signs Lambert grain relief"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        },stone.shadow_quality());
        let a0 = wgpu::vertex_attr_array![0=>Float32x3,4=>Float32x3,3=>Float32x3];
        let a1 = wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,5=>Float32];
        let pipeline = crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("native source shop_signs HDR/depth32"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 44,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &a0,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 36,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &a1,
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_shop_signs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: crate::source_scene::SCENE_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                front_face: wgpu::FrontFace::Ccw,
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
            .context("bounded shop_signs preparation")?;
        let validation = validation.await;
        let oom = oom.await;
        loss.poll_and_check(device, owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "shop_signs preparation {validation:?} {oom:?}"
        );
        Ok(Self {
            owner: owner.clone(),
            shared: shared.clone(),
            stone: stone.token.clone(),
            windows: windows.token.clone(),
            material,
            pipeline,
            _texture: mask,
        })
    }
    pub(crate) fn check(
        &self,
        owner: &Arc<()>,
        shared: &Arc<()>,
        stone: &ReadyNativeStone,
        display: &ReadyNativeDisplay,
        windows: &ReadyNativeWindow,
    ) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, owner)
                && Arc::ptr_eq(&self.shared, shared)
                && Arc::ptr_eq(&self.stone, &stone.token)
                && Arc::ptr_eq(&self.windows, &windows.token),
            "shop_signs resource owner mismatch"
        );
        windows.check(owner, shared, stone, display)
    }
    pub(crate) fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stone: &'a ReadyNativeStone) {
        self.bind_for_pass(pass,stone,None);
    }
    /// Select the pass-compatible pipeline before issuing any bind command.
    pub(crate) fn bind_for_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stone: &'a ReadyNativeStone, pipeline:Option<&'a wgpu::RenderPipeline>) {
        pass.set_pipeline(pipeline.unwrap_or(&self.pipeline));
        pass.set_bind_group(1, &self.material, &[]);
        stone.bind_transform(pass);
    }
}
impl crate::Renderer {
    pub async fn prepare_native_shop_signs(&mut self, mask: &PreparedShopSigns) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.source_scene.is_none(),
            "shop_signs must prepare before SourceScene"
        );
        ensure!(
            self.native_shop_signs.is_none(),
            "shop_signs already prepared"
        );
        let stone = self
            .native_stone
            .as_ref()
            .context("shop_signs requires stone")?;
        let display = self
            .native_display
            .as_ref()
            .context("shop_signs requires display")?;
        let windows = self
            .native_windows
            .as_ref()
            .context("shop_signs requires window atlas")?;
        let atmosphere = self
            .shared_atmosphere
            .as_ref()
            .context("shop_signs requires atmosphere")?;
        let ready = ReadyNativeShopSigns::prepare(
            &self.adapter,
            &self.device,
            &self.queue,
            &self.lighting_owner,
            &self.device_loss,
            &self.camera_layout,
            &atmosphere.layout,
            &atmosphere.token,
            stone,
            display,
            windows,
            mask,
            self.texture_filtering,
        )
        .await?;
        self.native_shop_signs = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_shop_signs_ready(&self) -> bool {
        self.native_shop_signs.is_some()
    }
    pub fn retained_native_shop_signs_texture_bytes(&self) -> u64 {
        if self.native_display.is_some() {
            shop_signs::GPU_BYTES
        } else {
            0
        }
    }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyNativeShopSigns{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;1]{[&self.pipeline]}}
