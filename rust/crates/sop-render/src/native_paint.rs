//! Source shopPaint11/canvas12 with actual seasonal BARE, no new resource owner.
#[cfg(not(target_arch = "wasm32"))]
crate::antialiasing::visit::fields!(ReadyNativePaint; pipeline);
use crate::{
    native_display::ReadyNativeDisplay, native_stone::ReadyNativeStone,
    native_windows::ReadyNativeWindow,
};
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
/// Actual Source weather.share values, sampled by the host from one Progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativePaintInput {
    leaf: f64,
    cover: f64,
    bare: f32,
}
impl NativePaintInput {
    pub fn from_source(leaf: f64, cover: f64) -> Result<Self> {
        ensure!(
            leaf.is_finite()
                && cover.is_finite()
                && (0. ..=1.).contains(&leaf)
                && (0. ..=1.).contains(&cover),
            "paint leaf/snow cover unavailable or invalid"
        );
        Ok(Self {
            leaf,
            cover,
            bare: (1. - leaf).max(cover) as f32,
        })
    }
    pub fn leaf(self) -> f64 {
        self.leaf
    }
    pub fn cover(self) -> f64 {
        self.cover
    }
    pub fn bare(self) -> f32 {
        self.bare
    }
}
pub fn shader() -> String {
    let s = crate::native_windows::sun_shader();
    let at = s
        .find("@fragment fn fs_windows")
        .expect("source window fragment seam");
    format!(
        "{}\n{}",
        &s[..at],
        include_str!("../../../shaders/native_paint.wgsl")
    )
}
pub(crate) struct ReadyNativePaint {
    owner: Arc<()>,
    shared: Arc<()>,
    stone: Arc<()>,
    windows: Arc<()>,
    pipeline: crate::antialiasing::Pipeline,
}
impl ReadyNativePaint {
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn prepare(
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
    ) -> Result<Self> {
        crate::native_windows::validate_limits(&device.limits())?;
        windows.check(owner, shared, stone, display)?;
        loss.poll_and_check(device, owner)?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("paint unchanged camera/stone/atmosphere groups"),
            bind_group_layouts: &[
                Some(camera),
                Some(windows.material_layout()),
                Some(&stone.transform_layout),
                Some(shared_layout),
            ],
            immediate_size: 0,
        });
        let shader = crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor {
            label: Some("source paint Lambert relief"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        },stone.shadow_quality());
        let a0 = wgpu::vertex_attr_array![0=>Float32x3,4=>Float32x3,3=>Float32x3];
        let a1 = wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,5=>Float32];
        let pipeline = crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("native source paint HDR/depth32"),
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
                entry_point: Some("fs_paint"),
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
            .context("bounded paint preparation")?;
        let validation = validation.await;
        let oom = oom.await;
        loss.poll_and_check(device, owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "paint preparation {validation:?} {oom:?}"
        );
        Ok(Self {
            owner: owner.clone(),
            shared: shared.clone(),
            stone: stone.token.clone(),
            windows: windows.token.clone(),
            pipeline,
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
            "paint resource owner mismatch"
        );
        windows.check(owner, shared, stone, display)
    }
    pub(crate) fn bind<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stone: &'a ReadyNativeStone,
        windows: &'a ReadyNativeWindow,
    ) {
        self.bind_for_pass(pass,stone,windows,None);
    }
    /// Select the pass-compatible pipeline before issuing any bind command.
    pub(crate) fn bind_for_pass<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stone: &'a ReadyNativeStone,
        windows: &'a ReadyNativeWindow, pipeline:Option<&'a wgpu::RenderPipeline>) {
        pass.set_pipeline(pipeline.unwrap_or(&self.pipeline));
        windows.bind_material(pass, stone);
    }
}
impl crate::Renderer {
    pub async fn prepare_native_paint(&mut self) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.source_scene.is_none() && self.native_paint.is_none(),
            "paint prepare requires cold SourceScene"
        );
        let stone = self.native_stone.as_ref().context("paint require stone")?;
        let display = self
            .native_display
            .as_ref()
            .context("paint require display")?;
        let windows = self
            .native_windows
            .as_ref()
            .context("paint require windows")?;
        let a = self
            .shared_atmosphere
            .as_ref()
            .context("paint require atmosphere")?;
        let ready = ReadyNativePaint::prepare(
            &self.device,
            &self.queue,
            &self.lighting_owner,
            &self.device_loss,
            &self.camera_layout,
            &a.layout,
            &a.token,
            stone,
            display,
            windows,
        )
        .await?;
        self.native_paint = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_paint_ready(&self) -> bool {
        self.native_paint.is_some()
    }
    /// Pipeline/driver overhead is not a buffer/texture payload; shared owners counted once.
    pub fn retained_native_paint_cpu_bytes(&self) -> usize {
        self.native_paint
            .as_ref()
            .map_or(0, |_| std::mem::size_of::<ReadyNativePaint>())
    }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyNativePaint{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;1]{[&self.pipeline]}}
