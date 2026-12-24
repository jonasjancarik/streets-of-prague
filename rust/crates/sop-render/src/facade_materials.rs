//! Three opaque facade materials use the same window input, layout and
//! vertex shader. Keep the fragment entry and retained recipe distinct.
use crate::{
    native_display::ReadyNativeDisplay, native_stone::ReadyNativeStone,
    native_windows::ReadyNativeWindow,
};
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};

use crate::antialiasing::{Pipeline, street_variants};
pub(crate) const METALS: usize = 0;
pub(crate) const FINISH: usize = 1;
pub(crate) const PAINT: usize = 2;
const ENTRIES: [&str; 3] = ["fs_metals", "fs_finish", "fs_paint"];
const LABELS: [&str; 3] = [
    "native source metals HDR/depth32",
    "native source finish HDR/depth32",
    "native source paint HDR/depth32",
];
const ALL: [usize; 3] = [METALS, FINISH, PAINT];

pub(crate) fn shader(slots: &[usize]) -> String {
    let mut code = crate::native_windows::sun_shader();
    let at = code
        .find("@fragment fn fs_windows")
        .expect("source window fragment seam");
    code.truncate(at);
    code.push_str(crate::native_stone::tags::SHADER);
    for slot in slots {
        code.push('\n');
        match *slot {
            METALS => code.push_str(include_str!("../../../shaders/native_metals.wgsl")),
            FINISH => code.push_str(
                include_str!("../../../shaders/native_finish.wgsl"),
            ),
            PAINT => {
                code.push_str(include_str!("../../../shaders/native_enamel.wgsl"));
                code.push('\n');
                code.push_str(include_str!("../../../shaders/native_paint.wgsl"));
            }
            _ => unreachable!(),
        }
    }
    code
}

crate::antialiasing::visit::fields!(Ready<METALS>; pipeline);
crate::antialiasing::visit::fields!(Ready<FINISH>; pipeline);
crate::antialiasing::visit::fields!(Ready<PAINT>; pipeline);
pub(crate) struct Ready<const SLOT: usize> {
    owner: Arc<()>,
    shared: Arc<()>,
    stone: Arc<()>,
    windows: Arc<()>,
    pipeline: crate::antialiasing::Pipeline,
}
impl<const SLOT: usize> Ready<SLOT> {
    pub(crate) fn new(r: &crate::Renderer, pipeline: Pipeline) -> Result<Self> {
        Ok(Self {
            owner: r.lighting_owner.clone(),
            shared: r
                .shared_atmosphere
                .as_ref()
                .context("missing atmosphere")?
                .token
                .clone(),
            stone: r
                .native_stone
                .as_ref()
                .context("missing stone")?
                .token
                .clone(),
            windows: r
                .native_windows
                .as_ref()
                .context("missing windows")?
                .token
                .clone(),
            pipeline,
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn probe_recipes(&self) -> [&Pipeline; 1] {
        [&self.pipeline]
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
            "facade resource owner mismatch"
        );
        windows.check(owner, shared, stone, display)
    }
    pub(crate) fn bind<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stone: &'a ReadyNativeStone,
        windows: &'a ReadyNativeWindow,
    ) {
        self.bind_for_pass(pass, stone, windows, None);
    }
    /// Select the pass-compatible pipeline before issuing any bind command.
    pub(crate) fn bind_for_pass<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stone: &'a ReadyNativeStone,
        windows: &'a ReadyNativeWindow,
        pipeline: Option<&'a wgpu::RenderPipeline>,
    ) {
        pass.set_pipeline(pipeline.unwrap_or(&self.pipeline));
        windows.bind_material(pass, stone);
    }
}

impl crate::Renderer {
    pub(crate) async fn facade_pipelines<const N: usize>(
        &self,
        slots: [usize; N],
    ) -> Result<[Pipeline; N]> {
        let device = &self.device;
        let owner = &self.lighting_owner;
        let stone = self
            .native_stone
            .as_ref()
            .context("facade requires stone")?;
        let display = self
            .native_display
            .as_ref()
            .context("facade requires display")?;
        let windows = self
            .native_windows
            .as_ref()
            .context("facade requires windows")?;
        let atmosphere = self
            .shared_atmosphere
            .as_ref()
            .context("facade requires atmosphere")?;
        crate::native_windows::validate_limits(&device.limits())?;
        windows.check(owner, &atmosphere.token, stone, display)?;
        self.device_loss.poll_and_check(device, owner)?;
        self.compile_facades(
            slots,
            [
                windows.material_layout(),
                &stone.transform_layout,
                &atmosphere.layout,
            ],
            stone.shadow_quality(),
            stone.sample_count(),
        )
        .await
    }

    async fn compile_facades<const N: usize>(
        &self,
        slots: [usize; N],
        groups: [&wgpu::BindGroupLayout; 3],
        quality: crate::shadow_quality::Quality,
        samples: u32,
    ) -> Result<[Pipeline; N]> {
        let device = &self.device;
        let owner = &self.lighting_owner;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("opaque facade camera/stone/atmosphere groups"),
            bind_group_layouts: &[
                Some(&self.camera_layout),
                Some(groups[0]),
                Some(groups[1]),
                Some(groups[2]),
            ],
            immediate_size: 0,
        });
        let shader = crate::portable_depth::create_with_quality(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("source facade Lambert relief"),
                source: wgpu::ShaderSource::Wgsl(shader(&slots).into()),
            },
            quality,
        );
        let (pipelines, workers) = street_variants::prepare(
            self,
            |i| {
                let a0 = wgpu::vertex_attr_array![0=>Float32x3,4=>Float32x3,3=>Float32x3];
                let a1 = wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,5=>Float32];
                crate::antialiasing::create(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some(LABELS[slots[i]]),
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
                            entry_point: Some(ENTRIES[slots[i]]),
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
                            count: samples,
                            ..Default::default()
                        },
                        multiview_mask: None,
                        cache: None,
                    },
                )
            },
            street_variants::pop,
        );
        let submission = self.queue.submit([]);
        let check = street_variants::pop(validation, oom);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            })
            .context("bounded facade material preparation")?;
        check.await?;
        for worker in workers {
            worker.await?;
        }
        self.device_loss.poll_and_check(device, owner)?;
        Ok(pipelines)
    }

    /// The full bank is published only after every pipeline and device check.
    /// Individual preparation remains available for diagnostics and fallback.
    pub async fn prepare_facade_materials(&mut self) -> Result<()> {
        let generation = self
            .next_source_generation()?
            .checked_add(2)
            .context("facade generation exhausted")?;
        ensure!(
            self.native_metals.is_none()
                && self.native_finish.is_none()
                && self.native_paint.is_none(),
            "facade materials require cold slots"
        );
        let [metals, finish, paint] = self.facade_pipelines(ALL).await?;
        let metals = Ready::new(self, metals)?;
        let finish = Ready::new(self, finish)?;
        let paint = Ready::new(self, paint)?;
        self.native_metals = Some(metals);
        self.native_finish = Some(finish);
        self.native_paint = Some(paint);
        self.source_generation = generation;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "requires a Windows DX12 GPU and FXC"]
    fn dx12_facade_bank_against_individual_materials() {
        measure_facades(false);
    }
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "requires a Windows DX12 GPU and FXC, run in a separate process"]
    fn dx12_facade_bank_first() {
        measure_facades(true);
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn measure_facades(first: bool) {
        use crate::test_device::{dx12, ready};
        let r = dx12();
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            r.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: None,
                    entries,
                })
        };
        let windows = layout(&crate::native_stone::tags::layout(crate::native_windows::entries()));
        let transforms = layout(&[crate::native_stone::uniform(
            0,
            320,
            wgpu::ShaderStages::VERTEX_FRAGMENT,
        )]);
        let atmosphere = layout(&crate::shared_atmosphere::layout_entries());
        let groups = [&windows, &transforms, &atmosphere];
        for samples in [1, 4] {
            for combined in [first, !first, !first, first] {
                let start = std::time::Instant::now();
                let assert_valid = |p: Pipeline| {
                    assert_eq!(p.samples(), samples);
                };
                if combined {
                    for p in
                        ready(r.compile_facades(ALL, groups, Default::default(), samples)).unwrap()
                    {
                        assert_valid(p);
                    }
                } else {
                    for i in ALL {
                        let [p] =
                            ready(r.compile_facades([i], groups, Default::default(), samples))
                                .unwrap();
                        assert_valid(p);
                    }
                }
                eprintln!(
                    "facade pipelines {samples}x combined={combined} {:?}",
                    start.elapsed()
                );
            }
        }
    }

    #[test]
    fn opaque_bank_keeps_all_three_original_fragments() {
        let code = shader(&ALL);
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        let base = crate::native_windows::sun_shader();
        let prefix = base.split_once("@fragment fn fs_windows").unwrap().0;
        assert!(code.starts_with(prefix));
        for i in ALL {
            let single = shader(&[i]);
            // The scans and tags come once, before all three fragments.
            let own = single.strip_prefix(prefix).unwrap().strip_prefix(crate::native_stone::tags::SHADER).unwrap();
            assert!(code.contains(own));
            assert_eq!(
                module
                    .entry_points
                    .iter()
                    .filter(|e| e.name == ENTRIES[i])
                    .count(),
                1
            );
        }
        assert_eq!(
            module
                .entry_points
                .iter()
                .filter(|e| e.name == "vs_main")
                .count(),
            1
        );
        assert!(!code.contains("@fragment fn fs_windows"));
        fn send(r: &mut crate::Renderer) {
            fn check(_: impl Send) {}
            check(r.prepare_facade_materials());
        }
        let _ = send;
    }
}
