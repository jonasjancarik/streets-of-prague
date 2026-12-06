//! A bounded recipe attached to its existing colour pipeline. Handles refer to
//! the SAME modules/layouts; no shader source, image, geometry or registry copy.
//! Fullscreen output, HUD, shadow and post pipelines keep their own contracts.
#[cfg(not(target_arch = "wasm32"))]
use anyhow::{Context, Result, ensure};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
const BUFFERS: usize = 8;
#[cfg(not(target_arch = "wasm32"))]
const ATTRIBUTES: usize = 32;
#[cfg(not(target_arch = "wasm32"))]
const TARGETS: usize = 8;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SCRATCH_BYTES: usize =
    std::mem::size_of::<(Recipe, [Option<wgpu::VertexBufferLayout<'static>>; BUFFERS])>();
// Arc's two reference counters precede this naturally pointer-aligned payload.
// Include both counters in the same prepaid cold/candidate CPU envelope.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const RECIPE_ALLOCATION_BYTES: usize =
    std::mem::size_of::<Recipe>() + 2 * std::mem::size_of::<usize>();
#[cfg(not(target_arch = "wasm32"))]
const _: () = assert!(std::mem::align_of::<Recipe>() <= std::mem::align_of::<usize>());

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
struct Name {
    bytes: [u8; 64],
    len: Option<u8>,
}
#[cfg(not(target_arch = "wasm32"))]
impl Name {
    fn new(name: Option<&str>) -> Option<Self> {
        let mut bytes = [0; 64];
        let len = match name {
            None => None,
            Some(name) => {
                if name.len() > bytes.len() || !name.is_ascii() {
                    return None;
                }
                bytes[..name.len()].copy_from_slice(name.as_bytes());
                Some(name.len() as u8)
            }
        };
        Some(Self { bytes, len })
    }
    fn get(&self) -> Option<&str> {
        self.len.map(|len| {
            std::str::from_utf8(&self.bytes[..usize::from(len)])
                .expect("captured Source ASCII entry")
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
struct Buffer {
    stride: u64,
    step: wgpu::VertexStepMode,
    first: u8,
    count: u8,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
struct Recipe {
    layout: wgpu::PipelineLayout,
    vertex: wgpu::ShaderModule,
    fragment: Option<wgpu::ShaderModule>,
    vertex_entry: Name,
    fragment_entry: Name,
    vertex_zero: bool,
    fragment_zero: bool,
    buffers: [Option<Buffer>; BUFFERS],
    buffer_count: u8,
    attributes: [wgpu::VertexAttribute; ATTRIBUTES],
    targets: [Option<wgpu::ColorTargetState>; TARGETS],
    target_count: u8,
    primitive: wgpu::PrimitiveState,
    depth: Option<wgpu::DepthStencilState>,
    multisample: wgpu::MultisampleState,
    alpha_to_coverage: bool,
    multiview: Option<std::num::NonZeroU32>,
    cache: Option<wgpu::PipelineCache>,
}
#[cfg(not(target_arch = "wasm32"))]
impl Recipe {
    fn capture(d: &wgpu::RenderPipelineDescriptor<'_>, alpha: bool) -> Option<Self> {
        let fragment = d.fragment.as_ref();
        // All actual Source colour entries have explicit compatible layouts
        // and no pipeline overrides. An unrecordable future kit refuses the
        // live edit; its current genuine pipeline remains usable.
        if d.vertex.buffers.len() > BUFFERS
            || fragment.is_some_and(|f| f.targets.len() > TARGETS)
            || !d.vertex.compilation_options.constants.is_empty()
            || fragment.is_some_and(|f| !f.compilation_options.constants.is_empty())
        {
            return None;
        }
        let mut attributes = [wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32,
            offset: 0,
            shader_location: 0,
        }; ATTRIBUTES];
        let mut buffers = [None; BUFFERS];
        let mut at = 0;
        for (i, source) in d.vertex.buffers.iter().enumerate() {
            if let Some(source) = source {
                let end = at + source.attributes.len();
                if end > ATTRIBUTES {
                    return None;
                }
                attributes[at..end].copy_from_slice(source.attributes);
                buffers[i] = Some(Buffer {
                    stride: source.array_stride,
                    step: source.step_mode,
                    first: at as u8,
                    count: source.attributes.len() as u8,
                });
                at = end;
            }
        }
        let mut targets = std::array::from_fn(|_| None);
        if let Some(fragment) = fragment {
            targets[..fragment.targets.len()].clone_from_slice(fragment.targets);
        }
        Some(Self {
            layout: d.layout?.clone(),
            vertex: d.vertex.module.clone(),
            fragment: fragment.map(|f| f.module.clone()),
            vertex_entry: Name::new(d.vertex.entry_point)?,
            fragment_entry: Name::new(fragment.and_then(|f| f.entry_point))?,
            vertex_zero: d
                .vertex
                .compilation_options
                .zero_initialize_workgroup_memory,
            fragment_zero: fragment
                .is_none_or(|f| f.compilation_options.zero_initialize_workgroup_memory),
            buffers,
            buffer_count: d.vertex.buffers.len() as u8,
            attributes,
            targets,
            target_count: fragment.map_or(0, |f| f.targets.len()) as u8,
            primitive: d.primitive,
            depth: d.depth_stencil.clone(),
            multisample: d.multisample,
            alpha_to_coverage: alpha,
            multiview: d.multiview_mask,
            cache: d.cache.cloned(),
        })
    }
    fn prepare(&self, device: &wgpu::Device, samples: u32, soft:Option<bool>) -> wgpu::RenderPipeline {
        let values=soft.map(|on|[(crate::shadow_quality::FILTER_OVERRIDE,if on{1.}else{0.})]);
        let constants=values.as_ref().map_or(&[][..],|v|&v[..]);
        let buffers: [_; BUFFERS] = std::array::from_fn(|i| {
            self.buffers[i].map(|b| {
                let first = usize::from(b.first);
                wgpu::VertexBufferLayout {
                    array_stride: b.stride,
                    step_mode: b.step,
                    attributes: &self.attributes[first..first + usize::from(b.count)],
                }
            })
        });
        let mut multisample = self.multisample;
        multisample.count = samples;
        multisample.alpha_to_coverage_enabled = self.alpha_to_coverage && samples > 1;
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Source compatible AA colour candidate"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.vertex,
                entry_point: self.vertex_entry.get(),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants,
                    zero_initialize_workgroup_memory: self.vertex_zero,
                },
                buffers: &buffers[..usize::from(self.buffer_count)],
            },
            fragment: self.fragment.as_ref().map(|module| wgpu::FragmentState {
                module,
                entry_point: self.fragment_entry.get(),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants,
                    zero_initialize_workgroup_memory: self.fragment_zero,
                },
                targets: &self.targets[..usize::from(self.target_count)],
            }),
            primitive: self.primitive,
            depth_stencil: self.depth.clone(),
            multisample,
            multiview_mask: self.multiview,
            cache: self.cache.as_ref(),
        })
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) type Pipeline = wgpu::RenderPipeline;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub(crate) struct Pipeline {
    raw: wgpu::RenderPipeline,
    world: bool,
    depth_reader: bool,
    samples: u32,
    soft: Option<bool>,
    #[cfg(not(target_arch = "wasm32"))]
    // Keep Renderer and every async kit return small. Cloned installed handles
    // share one immutable descriptor owner instead of copying its fixed arrays.
    recipe: Option<Arc<Recipe>>,
}
#[cfg(not(target_arch = "wasm32"))]
const _: () = assert!(std::mem::size_of::<Pipeline>() <= 4 * std::mem::size_of::<usize>());
#[cfg(not(target_arch = "wasm32"))]
impl std::ops::Deref for Pipeline {
    type Target = wgpu::RenderPipeline;
    fn deref(&self) -> &Self::Target {
        &self.raw
    }
}
pub(crate) fn create(device: &wgpu::Device, d: &wgpu::RenderPipelineDescriptor<'_>) -> Pipeline {
    create_with_alpha(device, d, d.multisample.alpha_to_coverage_enabled)
}
pub(crate) fn create_with_alpha(
    device: &wgpu::Device,
    d: &wgpu::RenderPipelineDescriptor<'_>,
    alpha: bool,
) -> Pipeline {
    create_kind(device, d, alpha, None)
}
/// A genuine auxiliary attachment, independent of the Source scene's samples.
/// RGBA16F alone cannot distinguish a lamp map from a primary colour pass.
pub(crate) fn create_fixed(device:&wgpu::Device,d:&wgpu::RenderPipelineDescriptor<'_>)->Pipeline{
    create_kind(device,d,d.multisample.alpha_to_coverage_enabled,Some(false))
}
#[cfg(not(target_arch="wasm32"))]
fn world_targets(targets:Option<&[Option<wgpu::ColorTargetState>]>,world_override:Option<bool>)->bool{
    world_override.unwrap_or_else(||targets.is_some_and(|targets|targets.iter().flatten().any(|t|t.format==crate::source_scene::SCENE_FORMAT)))
}
#[cfg(not(target_arch="wasm32"))]
fn samples_compatible(world:bool,actual:u32,expected:u32)->bool{!world||actual==expected}
pub(crate) fn create_world(
    device: &wgpu::Device,
    d: &wgpu::RenderPipelineDescriptor<'_>,
) -> Pipeline {
    create_kind(
        device,
        d,
        d.multisample.alpha_to_coverage_enabled,
        Some(true),
    )
}
fn create_kind(
    device: &wgpu::Device,
    d: &wgpu::RenderPipelineDescriptor<'_>,
    alpha: bool,
    world_override: Option<bool>,
) -> Pipeline {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (alpha, world_override);
        device.create_render_pipeline(d)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let world=world_targets(d.fragment.as_ref().map(|f|f.targets),world_override);
        Pipeline {
            raw: device.create_render_pipeline(d),
            world,
            depth_reader: false,
            samples: d.multisample.count,
            soft: None,
            #[cfg(not(target_arch = "wasm32"))]
            recipe: if world {
                Recipe::capture(d, alpha).map(Arc::new)
            } else {
                None
            },
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Pipeline {
    pub(crate) fn compatible_samples(&self,expected:u32)->bool{samples_compatible(self.world,self.samples,expected)}
    pub(crate) fn samples(&self) -> u32 {
        self.samples
    }
    pub(crate) fn is_depth_reader(&self) -> bool {
        self.depth_reader
    }
    pub(crate) fn same_raw(&self, other: &wgpu::RenderPipeline) -> bool {
        self.raw == *other
    }
    pub(crate) fn raw_clone(&self) -> wgpu::RenderPipeline {
        self.raw.clone()
    }
    pub(crate) fn is_world(&self) -> bool {
        self.world
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn prepare_samples(
        &self,
        device: &wgpu::Device,
        samples: u32,
    ) -> Result<Option<wgpu::RenderPipeline>> {
        ensure!(matches!(samples, 1 | 4), "actual Source AA sample contract");
        if !self.world {
            return Ok(None);
        }
        Ok(Some(
            self.recipe
                .as_ref()
                .context("installed Source colour pipeline has no compatible AA recipe")?
                .prepare(device, samples,self.soft),
        ))
    }
    pub(crate) fn prepare_filter(&self,device:&wgpu::Device,samples:u32,soft:bool)->Result<wgpu::RenderPipeline>{
        ensure!(self.world&&matches!(samples,1|4),"actual Source filter colour/sample role");
        Ok(self.recipe.as_ref().context("installed Source colour pipeline has no filter recipe")?.prepare(device,samples,Some(soft)))
    }
    pub(crate) fn filter_recorded(&self)->bool{!self.world||self.recipe.is_some()}
    pub(crate) fn publish_filter(&mut self,candidate:wgpu::RenderPipeline,soft:bool){self.raw=candidate;self.soft=Some(soft);}
    pub(crate) fn prepare_depth_variant(
        &self,
        device: &wgpu::Device,
        samples: u32,
        layout: wgpu::PipelineLayout,
        module: wgpu::ShaderModule,
    ) -> Result<Self> {
        ensure!(
            self.world && self.depth_reader,
            "actual Source depth-reader candidate"
        );
        ensure!(
            matches!(samples, 1 | 4),
            "actual Source depth-reader sample count"
        );
        let mut recipe = self
            .recipe
            .as_deref()
            .context("current Source depth-reader recipe unavailable")?
            .clone();
        recipe.layout = layout;
        recipe.vertex = module.clone();
        recipe.fragment = Some(module);
        let raw = recipe.prepare(device, samples,self.soft);
        Ok(Self {
            raw,
            world: true,
            depth_reader: true,
            samples,
            soft:self.soft,
            // This independently specialized descriptor is paid in AA_CPU_BYTES
            // before preparation; the installed recipe remains immutable/alive.
            recipe: Some(Arc::new(recipe)),
        })
    }
    pub(crate) fn publish_samples(&mut self, candidate: wgpu::RenderPipeline, samples: u32) {
        self.raw = candidate;
        self.samples = samples;
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn raw(pipeline: Pipeline) -> wgpu::RenderPipeline {
    pipeline.raw
}
#[cfg(target_arch = "wasm32")]
pub(crate) fn raw(pipeline: Pipeline) -> wgpu::RenderPipeline {
    pipeline
}

pub(crate) fn create_depth_reader(
    device: &wgpu::Device,
    d: &wgpu::RenderPipelineDescriptor<'_>,
) -> Pipeline {
    #[allow(unused_mut)]
    let mut pipeline = create_world(device, d);
    #[cfg(not(target_arch = "wasm32"))]
    {
        pipeline.depth_reader = true;
    }
    pipeline
}
pub(crate) fn fixed(pipeline: Pipeline) -> Pipeline {
    #[cfg(target_arch = "wasm32")]
    {
        pipeline
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut pipeline = pipeline;
        pipeline.world = false;
        pipeline.depth_reader = false;
        pipeline.recipe = None;
        pipeline
    }
}

#[cfg(all(test,not(target_arch="wasm32")))]
mod sample_role_tests{
    use super::*;
    #[test]
    fn rgba16_lamp_map_is_fixed_while_real_world_samples_remain_strict(){
        let pool_targets=[Some(wgpu::ColorTargetState{format:wgpu::TextureFormat::Rgba16Float,blend:Some(wgpu::BlendState{color:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::One,dst_factor:wgpu::BlendFactor::One,operation:wgpu::BlendOperation::Add},alpha:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::One,dst_factor:wgpu::BlendFactor::One,operation:wgpu::BlendOperation::Add}}),write_mask:wgpu::ColorWrites::ALL})];
        // Exact auxiliary-map target format/blending previously inferred world.
        assert!(world_targets(Some(&pool_targets),None));
        assert!(!world_targets(Some(&pool_targets),Some(false)));
        assert!(world_targets(None,Some(true)),"explicit depth/colour world passes retain their role");
        for source in [0,4]{
            let physical=crate::antialiasing::Choice::from_source(source).unwrap().physical_samples();
            assert!(samples_compatible(false,1,physical),"the map is always genuinely one-sampled");
            assert!(samples_compatible(true,physical,physical));
        }
        assert!(!samples_compatible(true,1,4),"do not waive an installed primary family mismatch");
        assert!(!samples_compatible(true,4,1));
    }
}
