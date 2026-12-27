//! Source atlas glass1 and joinery5, within the explicit Native atmosphere profile.
//! Opaque Lambert + emissive interiors/reflection. No scene/local-lamp claim.
crate::antialiasing::visit::fields!(ReadyNativeWindow; pipeline, shell_pipeline, roof_pipeline, fitting_pipeline; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::{
    CameraUniform,
    facade_atlas::CanonicalFacadeAtlas,
    native_display::{NativeDisplayFrame, ReadyNativeDisplay},
    native_stone::{NativeStoneFrame, ReadyNativeStone},
    shared_lighting::LightingUniform,
};
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
use wgpu::util::DeviceExt;
// native_windows.wgsl stays first: its opening directive and the lamp block that
// material_shader swaps must lead. Other wall materials cut the source at fs_windows.
pub const WGSL: &str = concat!(
    include_str!("../../../shaders/native_windows.wgsl"),
    "\n",
    include_str!("../../../shaders/native_skyline.wgsl"),
    "\n",
    include_str!("../../../shaders/street_mirror.wgsl"),
    "\n",
    include_str!("../../../shaders/pane_mirror.wgsl"),
    "\n",
    include_str!("../../../shaders/household.wgsl"),
    "\n",
    include_str!("../../../shaders/native_windows_fragment.wgsl"),
);
pub fn sun_shader()->String{
    // Bit 1 disables look. Bit 2 selects the overhead atlas. Bit 3 keeps
    // contrast in the skyline above the street haze.
    // Room detail stays bit0, paint's actual bare season stays parameters.w.
    crate::sun_shadows::material_shader(WGSL)
}
/// Other wall materials share the atlas and lighting functions, but have
/// their own fragment entries. Omit fs_windows before assembling them.
pub(crate) fn material_prefix() -> String {
    let (prefix, _) = WGSL.split_once("@fragment fn fs_windows")
        .expect("source window fragment seam");
    crate::sun_shadows::material_shader(prefix)
}
pub(crate) fn shell_shader() -> String {
    let mut code = material_prefix();
    code.push_str(include_str!("../../../shaders/native_shell.wgsl"));
    code
}
pub const FRAME_UPLOAD_BYTES: u64 = 48;
pub const ROOF_GPU_ALLOWANCE_BYTES:u64=32+crate::roof_fittings::BYTES;
// Includes the shared sun and local lamp code in all three assembly copies.
const ROOF_ASSEMBLY_BYTES: usize = 304 * 1024 + 3 * crate::street_lamps::WGSL.len();
pub const ROOF_CPU_ALLOWANCE_BYTES:usize=ROOF_ASSEMBLY_BYTES+std::mem::size_of::<crate::roof_fittings::Shapes>()+2*std::mem::size_of::<crate::antialiasing::Pipeline>()+std::mem::size_of::<wgpu::BindGroup>()+std::mem::size_of::<wgpu::Buffer>()+16;
pub(crate) const ROOF_TILES: &str = include_str!("../../../shaders/roof_tiles.wgsl");
/// What roof coverings are made of: the façades' scanned materials, and how zinc, copper,
/// slate and clay use them.
const ROOF_SKIN: &str = concat!(
    "@group(1) @binding(14) var wall_scans:texture_2d_array<f32>;\n",
    "@group(1) @binding(15) var wall_scan_sampler:sampler;\n",
    include_str!("../../../shaders/wall_materials.wgsl"),
    "\n",
    include_str!("../../../shaders/roof_skin.wgsl"),
);
pub fn roof_shader() -> Result<String> {
    let source = material_prefix();
    let tail = include_str!("../../../shaders/native_roof_clutter.wgsl");
    let fittings = include_str!("../../../shaders/native_roof_fittings.wgsl");
    ensure!(3 * (source.len() + ROOF_TILES.len() + ROOF_SKIN.len() + tail.len() + fittings.len() + 4) <= ROOF_ASSEMBLY_BYTES,
        "roof clutter material assembly allowance");
    Ok(format!("{source}\n{ROOF_TILES}\n{ROOF_SKIN}\n{tail}\n{fittings}"))
}
#[derive(Clone, Copy, Debug)]
pub struct NativeWindowFrame {
    roof_weather:[f32;4],
    stone: NativeStoneFrame,
    uniform: WindowUniform,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WindowUniform {
    cut: [f32; 4],
    parameters: [f32; 4],
}
impl WindowUniform{
    fn set_flag(&mut self, bit:u8, on:bool) {
        self.parameters[2]=f32::from((self.parameters[2] as u8 & !bit) | if on {bit} else {0});
    }
    fn set_view(&mut self, models: bool, skyline: bool) {
        self.set_flag(4, !models);
        self.set_flag(8, models && skyline);
    }
    fn with_ground_controls(mut self,c:sop_world::ground_quality::Controls)->Self{
        self.parameters[1]=f32::from(c.close_relief);
        self.set_flag(2,!c.look);self
    }
}
impl NativeWindowFrame {
    pub(crate) fn with_cut(mut self,cut:[f32;4])->Self{self.stone=self.stone.with_cut(cut);self.uniform.cut=cut;self}
    pub fn new(display: NativeDisplayFrame, room_detail: bool) -> Self {
        let stone = display.stone();
        let p: &[f32] = bytemuck::cast_slice(display.uniform_bytes());
        Self {
            roof_weather:[0.;4],
            uniform: WindowUniform {
                cut: stone.material().cut(),
                parameters: [p[4], p[5], f32::from(room_detail), 0.],
            },
            stone,
        }
    }
    pub(crate) fn with_ground_controls(mut self,c:sop_world::ground_quality::Controls)->Self{
        self.stone=self.stone.with_look(c.look);self.uniform=self.uniform.with_ground_controls(c);self
    }
    pub(crate) fn set_roof_quality(&mut self,detail:bool,clutter:bool){self.uniform.set_flag(1,detail);self.roof_weather[1]=f32::from(!detail);self.roof_weather[2]=f32::from(!clutter);}
    pub(crate) fn set_street_facades(&mut self, models: bool) {
        self.uniform.set_view(models, crate::atmosphere::skyline::enabled());
    }
    pub(crate) fn set_roof_snow(&mut self,snow:f64)->Result<()>{ensure!((0. ..=1.).contains(&snow),"actual Source roof snow");self.roof_weather[0]=snow as f32;Ok(())}
    pub(crate) fn with_bare(mut self, input: crate::native_paint::NativePaintInput) -> Self {
        self.uniform.parameters[3] = input.bare();
        self
    }
    pub(crate) fn source_cut(&self)->[f32;4]{self.uniform.cut}
    pub fn check(&self, camera: &CameraUniform, lighting: &LightingUniform) -> Result<()> {
        self.stone.check(camera, lighting)
    }
    pub fn uniform_bytes(&self) -> &[u8] {
        bytemuck::bytes_of(&self.uniform)
    }
    pub(crate) fn check_display(&self, display: &NativeDisplayFrame) -> Result<()> {
        let stone = display.stone();
        let p: &[f32] = bytemuck::cast_slice(display.uniform_bytes());
        ensure!(
            self.stone.transforms().bytes() == stone.transforms().bytes()
                && bytemuck::bytes_of(self.stone.material())
                    == bytemuck::bytes_of(stone.material())
                && self.uniform.parameters[1] == p[5],
            "windows/display material snapshot mismatch"
        );
        Ok(())
    }
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    crate::native_display::validate_limits(l)?;
    ensure!(
        l.max_texture_array_layers >= 144
            && l.max_bindings_per_bind_group >= 16
            &&l.max_uniform_buffers_per_shader_stage>=9
            && l.max_samplers_per_shader_stage >= 9
            && l.max_sampled_textures_per_shader_stage >= 11
            && l.max_non_sampler_bindings >= 19
            && l.max_buffer_size >= crate::facade_atlas::BASE_BYTES as u64
            && l.max_uniform_buffer_binding_size >= crate::facade_tables::TABLE_BYTES,
        "source windows aggregate limits"
    );
    ensure!(
        crate::facade_atlas::GPU_BYTES
            + crate::facade_atlas::BASE_BYTES as u64
            + crate::facade_tables::TABLE_BYTES
            + 36
            <= 256 * 1024 * 1024,
        "native atlas GPU preparation envelope"
    );
    Ok(())
}
pub fn sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source window sRGB trilinear"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    }
}
pub(crate) fn entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut e = crate::native_display::entries();
    let mut texture = e[1];
    texture.binding = 8;
    texture.ty = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    e.push(texture);
    let mut sampler = e[2];
    sampler.binding = 9;
    e.push(sampler);
    let mut table = e[0];
    table.binding = 10;
    table.ty = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: wgpu::BufferSize::new(crate::facade_tables::TABLE_BYTES),
    };
    e.push(table);
    e
}
pub(crate) struct ReadyNativeWindow {
    pub(crate) token: Arc<()>,
    owner: Arc<()>,
    shared: Arc<()>,
    stone: Arc<()>,
    display: Arc<()>,
    samples: u32,
    frame: crate::frame_uniform::FrameUniform<32>,
    material: wgpu::BindGroup,
    material_layout: wgpu::BindGroupLayout,
    pipeline: crate::antialiasing::Pipeline,
    shell_pipeline:crate::antialiasing::Pipeline,
    roof_pipeline:crate::antialiasing::Pipeline,
    fitting_pipeline:crate::antialiasing::Pipeline,
    shapes:crate::roof_fittings::Shapes,
    roof_material:wgpu::BindGroup,
    pub(crate) roof_weather:crate::frame_uniform::FrameUniform<16>,
    _texture: wgpu::Texture,
    _tables: wgpu::Buffer,
}
impl ReadyNativeWindow {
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
        assets: &CanonicalFacadeAtlas,
        initial: &NativeWindowFrame,
        filtering:crate::texture_filtering::Filtering,
    ) -> Result<Self> {
        validate_limits(&device.limits())?;
        stone.check(owner, shared)?;
        display.check(owner, shared, stone)?;
        loss.poll_and_check(device, owner)?;
        let features = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb);
        crate::building_plaster_mips::validate_format(
            features,
            adapter.get_downlevel_capabilities().flags,
        )?;
        let roof_source=roof_shader()?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let atlas = prepare_image(device, queue, assets.rgba_layers(), 256, 512);
        let frame = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("display frame32"),
            contents: initial.uniform_bytes(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("retained source window material"),
            entries: &crate::native_stone::tags::layout(entries()),
        });
        let plaster = stone.plaster_view();
        let [shop_view, strip_view] = display.views();
        let atlas_view = atlas.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let atlas_sampler = device.create_sampler(&filtering.sampler(sampler()));
        let tables = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("source facade layer tables2176"),
            contents: bytemuck::cast_slice(&crate::facade_tables::TABLES),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let samplers = [
            device.create_sampler(&filtering.sampler(crate::building_plaster_mips::material_sampler())),
            device.create_sampler(&filtering.sampler(crate::native_stone::noise_sampler())),
            device.create_sampler(&filtering.sampler(crate::native_display::sampler(false))),
            device.create_sampler(&filtering.sampler(crate::native_display::sampler(true))),
        ];
        let material = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source window prepared textures"),
            layout: &material_layout,
            entries: &[
                stone.tags.image(), stone.tags.relief(),crate::native_stone::tags::binding(&crate::native_stone::tags::sampler(device,filtering)),
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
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
                    resource: wgpu::BindingResource::TextureView(&shop_view),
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
                    resource: tables.as_entire_binding(),
                },
            ],
        });
        let roof_weather=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Source roof snow16"),contents:bytemuck::cast_slice(&initial.roof_weather),usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST});
        let mut roof_entries=entries();roof_entries.push(wgpu::BindGroupLayoutEntry{binding:11,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new(16)},count:None});
        // The scans, without the façade blocks' relief table at 16.
        let mut roof_entries=crate::native_stone::tags::layout(roof_entries);roof_entries.retain(|e|e.binding<16);
        let roof_scan_sampler=crate::native_stone::tags::sampler(device,filtering);
        let roof_material_layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Source roof existing materials plus snow"),entries:&roof_entries});
        let roof_material = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source window prepared textures"),
            layout: &roof_material_layout,
            entries: &[
                stone.tags.image(),crate::native_stone::tags::binding(&roof_scan_sampler),
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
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
                    resource: wgpu::BindingResource::TextureView(&shop_view),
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
                    resource: tables.as_entire_binding(),
                },
                wgpu::BindGroupEntry{binding:11,resource:roof_weather.as_entire_binding()},
            ],
        });
        let roof_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Source roof owner layout"),bind_group_layouts:&[Some(camera),Some(&roof_material_layout),Some(&stone.transform_layout),Some(shared_layout)],immediate_size:0});
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("display unchanged camera/stone/atmosphere groups"),
            bind_group_layouts: &[
                Some(camera),
                Some(&material_layout),
                Some(&stone.transform_layout),
                Some(shared_layout),
            ],
            immediate_size: 0,
        });
        let shader = crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor {
            label: Some("source opaque display Lambert emissive"),
            source: wgpu::ShaderSource::Wgsl(sun_shader().into()),
        },stone.shadow_quality());
        let roof_shader=crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor{label:Some("Source roof clutter coverings"),source:wgpu::ShaderSource::Wgsl(roof_source.into())},stone.shadow_quality());
        let shell_source = shell_shader();
        let shell_shader=crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor{label:Some("Source shell using Window owner"),source:wgpu::ShaderSource::Wgsl(shell_source.into())},stone.shadow_quality());
        let a0 = wgpu::vertex_attr_array![0=>Float32x3,4=>Float32x3,3=>Float32x3];
        let a1 = wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,5=>Float32];
        use crate::antialiasing::street_variants;
        let ([pipeline,shell_pipeline,roof_pipeline,fitting_pipeline],workers)=street_variants::prepare_on(adapter,device,|slot|match slot{
            0=>crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("native source window HDR/depth32"),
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
                entry_point: Some("fs_windows"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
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
        }),
            1=>crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("native source shell HDR/depth32"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shell_shader,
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
                module: &shell_shader,
                entry_point: Some("fs_shell"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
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
        }),
            2=>crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("native source shell HDR/depth32"),
            layout: Some(&roof_layout),
            vertex: wgpu::VertexState {
                module: &roof_shader,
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
                module: &roof_shader,
                entry_point: Some("fs_roof_clutter"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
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
        }),
            // Chimneys, roof windows and the rest: one shape, an instance for each place.
            3=>crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("roof fittings HDR/depth32"),
            layout: Some(&roof_layout),
            vertex: wgpu::VertexState {
                module: &roof_shader,
                entry_point: Some("vs_fitting"),
                compilation_options: Default::default(),
                buffers: &crate::roof_fittings::layouts(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &roof_shader,
                entry_point: Some("fs_roof_fitting"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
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
        }),
            _=>unreachable!(),
        },street_variants::pop);
        let shapes=crate::roof_fittings::Shapes::new(device);
        let submission = queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(device, queue, submission, loss, owner, Duration::from_secs(30), "bounded native_windows resource preparation").await?;
        let validation = validation.await;
        let oom = oom.await;
        for worker in workers{worker.await?;}
        loss.poll_and_check(device, owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "source window preparation {validation:?} {oom:?}"
        );
        Ok(Self {
            token: Arc::new(()),
            owner: owner.clone(),
            shared: shared.clone(),
            stone: stone.token.clone(),
            display: display.token.clone(),
            samples: stone.sample_count(),
            frame: frame.into(),
            material,
            material_layout,
            pipeline,shell_pipeline,roof_pipeline,fitting_pipeline,shapes,roof_material,roof_weather: roof_weather.into(),
            _texture: atlas,
            _tables: tables,
        })
    }
    pub(crate) fn check(
        &self,
        owner: &Arc<()>,
        shared: &Arc<()>,
        stone: &ReadyNativeStone,
        display: &ReadyNativeDisplay,
    ) -> Result<()> {
        ensure!(
            Arc::ptr_eq(owner, &self.owner)
                && Arc::ptr_eq(shared, &self.shared)
                && Arc::ptr_eq(&stone.token, &self.stone)
                && Arc::ptr_eq(&display.token, &self.display)
                && self.samples == stone.sample_count(),
            "display renderer/atmosphere/stone owner mismatch"
        );
        display.check(owner, shared, stone)
    }
    pub(crate) fn upload(&self, queue: &wgpu::Queue, frame: &NativeWindowFrame, stats: &mut crate::diagnostics::DrawStats) {
        self.frame.upload(queue, frame.uniform_bytes(), stats);
        self.roof_weather.upload(queue, bytemuck::cast_slice(&frame.roof_weather), stats);
    }
    pub(crate) fn masonry_atlas(&self) -> wgpu::TextureView {
        self._texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }
    pub(crate) fn masonry_tables(&self) -> wgpu::BindingResource<'_> {
        self._tables.as_entire_binding()
    }
    pub(crate) fn material_frame_binding(&self) -> wgpu::BindingResource<'_> {
        self.frame.as_entire_binding()
    }
    pub(crate) fn material_layout(&self) -> &wgpu::BindGroupLayout {
        &self.material_layout
    }
    pub(crate) fn bind_material<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stone: &'a ReadyNativeStone,
    ) {
        pass.set_bind_group(1, &self.material, &[]);
        stone.bind_transform(pass);
    }
    pub(crate) fn bind_roof<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,stone:&'a ReadyNativeStone){
        self.bind_roof_for_pass(pass,stone,None);
    }
    /// Select the pass-compatible pipeline before issuing any bind command.
    pub(crate) fn bind_roof_for_pass<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,stone:&'a ReadyNativeStone, pipeline:Option<&'a wgpu::RenderPipeline>){pass.set_pipeline(pipeline.unwrap_or(&self.roof_pipeline));pass.set_bind_group(1,&self.roof_material,&[]);stone.bind_transform(pass);}
    /// The shared roof shapes, with the roof's own materials and scans.
    pub(crate) fn bind_fittings<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,stone:&'a ReadyNativeStone){
        pass.set_pipeline(&self.fitting_pipeline);pass.set_bind_group(1,&self.roof_material,&[]);stone.bind_transform(pass);self.shapes.bind(pass);
    }
    pub(crate) fn bind_shell<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,stone:&'a ReadyNativeStone){
        self.bind_shell_for_pass(pass,stone,None);
    }
    /// Select the pass-compatible pipeline before issuing any bind command.
    pub(crate) fn bind_shell_for_pass<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,stone:&'a ReadyNativeStone, pipeline:Option<&'a wgpu::RenderPipeline>){pass.set_pipeline(pipeline.unwrap_or(&self.shell_pipeline));self.bind_material(pass,stone);}
    pub(crate) fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stone: &'a ReadyNativeStone) {
        self.bind_for_pass(pass,stone,None);
    }
    /// Select the pass-compatible pipeline before issuing any bind command.
    pub(crate) fn bind_for_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stone: &'a ReadyNativeStone, pipeline:Option<&'a wgpu::RenderPipeline>) {
        pass.set_pipeline(pipeline.unwrap_or(&self.pipeline));
        self.bind_material(pass, stone);
    }
}

// Same source TexturePassUtils array-layer shader, now rendered to sRGB as
// source getFormat(RGBAFormat,UnsignedByteType,SRGBColorSpace) specifies.
fn prepare_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> wgpu::Texture {
    let levels = 32 - width.max(height).leading_zeros();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("source window canonical sRGB mip chain"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 144,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: crate::building_plaster_mips::USAGES,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 144,
        },
    );
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("source sRGB mip preparation"),
        entries: &crate::building_plaster_mips::layout_entries(),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("window source mip pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let shader = device.create_shader_module( wgpu::ShaderModuleDescriptor {
        label: Some("literal Three187 mip shader"),
        source: wgpu::ShaderSource::Wgsl(crate::building_plaster_mips::WGSL.into()),
    });
    let pipeline = crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
        label: Some("window source linear-filter sRGB mip output"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("mainVS"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("main_2d_array"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let sampler = device.create_sampler(&crate::building_plaster_mips::mip_sampler());
    let no_flip = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("source zero noFlip16"),
        size: crate::building_plaster_mips::NO_FLIP_BYTES,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("source ordered sRGB mip passes"),
    });
    for level in 1..levels {
        let source = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            base_mip_level: level - 1,
            mip_level_count: Some(1),
            array_layer_count: Some(144),
            ..Default::default()
        });
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source previous sRGB mip"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&source),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: no_flip.as_entire_binding(),
                },
            ],
        });
        for layer in 0..144 {
            let destination = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("source sRGB mip"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &destination,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &binding, &[]);
            pass.draw(0..3, layer..layer + 1);
        }
    }
    queue.submit([encoder.finish()]);
    texture
}
impl crate::Renderer {
    /// Cold only, AFTER Stone/Atmosphere and BEFORE preparing SourceScene.
    /// Retained geometry continues using FlatLit if this optional kit is absent.
    pub async fn prepare_native_windows(
        &mut self,
        assets: &CanonicalFacadeAtlas,
        initial: &NativeWindowFrame,
    ) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.native_windows.is_none(),
            "native windows already prepared"
        );
        let stone = self
            .native_stone
            .as_ref()
            .context("display requires installed stone resources")?;
        let display = self
            .native_display
            .as_ref()
            .context("windows require installed display resources")?;
        let atmosphere = self
            .shared_atmosphere
            .as_ref()
            .context("display requires installed atmosphere")?;
        if let Some(scene) = self.source_scene.as_ref() {
            ensure!(
                scene.sample_count() == stone.sample_count(),
                "display/source sample mismatch"
            );
        }
        let ready = ReadyNativeWindow::prepare(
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
            assets,
            initial,
            self.texture_filtering,
        )
        .await?;
        self.native_windows = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_windows_ready(&self) -> bool {
        self.native_windows.is_some()
    }
    pub fn retained_native_window_buffer_bytes(&self) -> u64 {
        if self.native_windows.is_some() {
            48 + crate::facade_tables::TABLE_BYTES + crate::roof_fittings::BYTES
        } else {
            0
        }
    }
    pub fn retained_native_window_texture_bytes(&self) -> u64 {
        if self.native_windows.is_some() {
            crate::facade_atlas::GPU_BYTES
        } else {
            0
        }
    }
    pub fn retained_native_window_bytes(&self) -> u64 {
        self.retained_native_window_buffer_bytes() + self.retained_native_window_texture_bytes()
    }
}

#[cfg(all(test, not(target_arch="wasm32")))]
#[path = "native_windows/roof_tests.rs"]
mod roof_tests;

#[cfg(test)]
mod material_control_tests{
    #[test]
    fn actual_window_flags_keep_room_bit_bare_snow_and_layout_independent(){
        use super::*;
        assert_eq!(std::mem::size_of::<WindowUniform>(),32);
        for room in [0.,1.]{for look in [false,true]{for close in [false,true]{
            let before=WindowUniform{cut:[1.,2.,3.,4.],parameters:[0.6,1.,room,0.37]};
            let c=sop_world::ground_quality::Controls{look,close_relief:close,..Default::default()};
            let after=before.with_ground_controls(c);
            assert_eq!(after.cut,before.cut);assert_eq!((after.parameters[0],after.parameters[3]),(0.6,0.37));
            assert_eq!(after.parameters[2] as u32&1,room as u32);
            assert_eq!(after.parameters[2]<1.5,look);assert_eq!(after.parameters[1]>0.5,close);
            if look&&close{assert_eq!(bytemuck::bytes_of(&after),bytemuck::bytes_of(&before));}
            let mut view=after;
            view.set_view(true, true);
            assert_eq!(view.parameters[2], after.parameters[2] + 8.);
            view.set_view(false, true);
            view=view.with_ground_controls(c);
            view.set_flag(1,room>0.);
            assert_eq!(view.parameters[2],after.parameters[2]+4.);
            assert_eq!(view.parameters[2] as u32 & 2 == 0, look);
            view.set_view(true, false);
            assert_eq!(bytemuck::bytes_of(&view),bytemuck::bytes_of(&after));
        }}}
    }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyNativeWindow{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;3]{[&self.pipeline,&self.shell_pipeline,&self.roof_pipeline]}}
