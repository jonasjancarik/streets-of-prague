//! Representative live native stone2–4. Other facade kinds remain actual
//! complete FlatLit geometry. This consumes the existing coherent HDR/atmosphere
//! profile; it does not choose a backend or admit whole building/postFX parity.
crate::antialiasing::visit::fields!(ReadyNativeStone; pipeline; owner,samples=>{owner.samples=samples;});
mod filtering;
use super::{CameraUniform, shared_lighting::LightingUniform};
use super::{
    building_plaster_mips::ReadyPlaster, building_stone_frame::StoneTransforms,
    building_stone_material::StoneFrame, device_loss::DeviceLossState,
};
use anyhow::{Result, ensure};
use std::{sync::Arc, time::Duration};
use wgpu::util::DeviceExt;
pub(crate) mod tags;
pub const TAG_BYTES:u64=tags::BYTES+tags::RELIEF_BYTES;
pub const WGSL: &str = include_str!("../../../shaders/building_stone_gpu.wgsl");
pub fn sun_shader()->String{
    let (a,b)=WGSL.split_once("// NATIVE_STREET_TAGS").expect("stone finish seam");
    let paint="let tx=dpdxCoarse(f.xy);let ty=-dpdyCoarse(f.xy);
        if frame.parameters.y>.5 && (kind==3. || kind==4.) {
            wall=wall_tags(wall,f,input.world,tx,ty,0.);
        }
        if(kind==3.&&input.detail.x>=999.5&&frame.parameters.y>.5){wall=mix(wall,wall*vec3(.50,.46,.40),ledge_dirt(input,f,width));}
        if(blocks_near>0.){
            // The scan stands in for the drawn fleck and sand of the shared shader.
            if(kind==4.){wall=stone_warm*(.90+.20*vnoise(f.xy*1.9));}
            wall=wall*mix(1.,stone_scan.tone,select(1.,.62,kind==4.&&stone_warm.x<.36)*blocks_near);
        }";
    // Blocks of the authored fronts shade each other finer than the sun map.
    let relief="var relief=vec2(1.);if(input.detail.x>=999.5){let code=relief_code(input.detail.x-1000.);let cell=relief_cell(f);
        relief=relief_light(u32(code.x+.5),vec3(cell.xy,input.detail.w),cell.z,sun_way(),code.y,width);}
        var shine=vec3(1.);if(blocks_near>0.){shine=shine+dull_shine(nw,input.world,stone_scan.last,diffuse.rgb)*blocks_near;}
        var fill=indirect;if(input.detail.x>=999.5){
            fill=indirect*shade_grain(nw,normalize(input.geometry_normal))+street_bounce(nw,-input.view_position.z)*(diffuse.rgb*(.3183098861837907*(input.sky*.7+.3)));}
        let rgba=max(vec4(direct*shine*relief.x+fill*relief.y+";
    let b=b.replacen("let rgba=max(vec4(direct+indirect+",relief,1);
    let (b,rest)=b.split_once("let diffuse=color_at(input,f,width);let nv=relief_view(input,f);").expect("stone surface seam");
    let b=format!("{b}read_stone(input,f,width);let diffuse=color_at(input,f,width);let nv=block_view(input,f);{rest}");
    crate::sun_shadows::material_shader(&format!("{a}{paint}{b}\n{}\n{}",tags::SHADER,include_str!("../../../shaders/native_stone.wgsl")))
}
pub const UNIFORM_BYTES: u64 = 352;
pub const FRAME_UPLOAD_BYTES: u64 = 192;
/// One actual native camera/light snapshot, not captured TS solar anchors.
#[derive(Clone, Copy, Debug)]
pub struct NativeStoneFrame {
    camera: CameraUniform,
    lighting: LightingUniform,
    transforms: StoneTransforms,
    material: StoneFrame,
}
impl NativeStoneFrame {
    pub fn new(
        camera: sop_core::Camera,
        aspect: f32,
        lighting: &LightingUniform,
        wet: f32,
        dirt: bool,
    ) -> Result<Self> {
        ensure!(aspect.is_finite() && aspect > 0., "native stone aspect");
        let (p, v) = camera.matrices(aspect);
        let p = p.as_mat4().to_cols_array_2d();
        let v = v.as_mat4().to_cols_array_2d();
        let sun: &[f32] = bytemuck::cast_slice(&lighting.bytes()[..12]);
        let sun = [sun[0], sun[1], sun[2]];
        let target = [0f32; 3];
        let identity = glam::Mat4::IDENTITY.to_cols_array_2d();
        let normal = [[1f32, 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
        let transforms = StoneTransforms::captured(
            bytemuck::bytes_of(&p),
            bytemuck::bytes_of(&v),
            bytemuck::bytes_of(&sun),
            bytemuck::bytes_of(&target),
            bytemuck::bytes_of(&identity),
            bytemuck::bytes_of(&normal),
            bytemuck::bytes_of(&normal),
        )?;
        Ok(Self {
            camera: CameraUniform::new(camera, aspect),
            lighting: *lighting,
            transforms,
            material: StoneFrame::new([0.; 4], wet, dirt)?,
        })
    }
    pub(crate) fn with_look(mut self,look:bool)->Self{
        self.lighting=self.lighting.with_look(look);
        self.material.set_look(look);self
    }
    pub(crate) fn with_cut(mut self,cut:[f32;4])->Self{self.material=self.material.with_cut(cut);self}
    /// Must run before any writes/query acquisition in the source frame path.
    pub fn check(&self, camera: &CameraUniform, lighting: &LightingUniform) -> Result<()> {
        ensure!(
            bytemuck::bytes_of(&self.camera) == bytemuck::bytes_of(camera)
                && self.lighting.bytes() == lighting.bytes(),
            "native stone camera/lighting snapshot mismatch"
        );
        self.transforms.validate()
    }
    pub fn camera(&self) -> &CameraUniform {
        &self.camera
    }
    pub fn transforms(&self) -> &StoneTransforms {
        &self.transforms
    }
    pub fn material(&self) -> &StoneFrame {
        &self.material
    }
}
pub(crate) fn uniform(binding: u32, size: u64, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(size),
        },
        count: None,
    }
}
pub fn material_layout_entries() -> [wgpu::BindGroupLayoutEntry; 4] {
    [
        uniform(0, 32, wgpu::ShaderStages::FRAGMENT),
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
    ]
}
pub fn noise_sampler() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source facade NOISE repeat linear nearest LOD32"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        lod_max_clamp: 32.,
        ..Default::default()
    }
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    super::shared_atmosphere::validate_limits(l)?;
    ensure!(
        l.max_uniform_buffer_binding_size >= 320
            && l.max_bindings_per_bind_group >= 16 && l.max_texture_dimension_2d >= 2048
            && l.max_vertex_buffers >= 2
            && l.max_vertex_attributes >= 6
            && l.max_vertex_buffer_array_stride >= 44
            && l.max_bind_groups_plus_vertex_buffers >= 6
            && l.max_samplers_per_shader_stage >= 5
            && l.max_sampled_textures_per_shader_stage >= 6,
        "native source stone aggregate limits"
    );
    Ok(())
}
pub struct ReadyNativeStone {
    pub(crate) token: Arc<()>,
    pub(crate) transform_layout: wgpu::BindGroupLayout,
    samples: u32,
    shadow_quality:crate::shadow_quality::Quality,
    owner: Arc<()>,
    shared: Arc<()>,
    loss: DeviceLossState,
    transforms: crate::frame_uniform::FrameUniform<160>,
    frame: crate::frame_uniform::FrameUniform<32>,
    material: wgpu::BindGroup,
    transform: wgpu::BindGroup,
    pipeline: crate::antialiasing::Pipeline,
    pub(crate) tags: tags::Tags,
    _plaster: ReadyPlaster,
    _samplers: [wgpu::Sampler; 2],
}
impl ReadyNativeStone {
    pub(crate) fn shadow_quality(&self)->crate::shadow_quality::Quality{self.shadow_quality}
    /// Called cold before activation; group3 is the exact installed atmosphere
    /// layout/token. Shared textures are referenced, never copied or counted twice.
    #[allow(clippy::too_many_arguments)]
    pub async fn prepare(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &DeviceLossState,
        camera_layout: &wgpu::BindGroupLayout,
        shared_layout: &wgpu::BindGroupLayout,
        shared_token: &Arc<()>,
        plaster: ReadyPlaster,
        initial: &NativeStoneFrame,
    ) -> Result<Self> {
        Self::prepare_with_samples(
            adapter,
            device,
            queue,
            owner,
            loss,
            camera_layout,
            shared_layout,
            shared_token,
            plaster,
            initial,
            1,
        )
        .await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn prepare_with_samples(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &DeviceLossState,
        camera_layout: &wgpu::BindGroupLayout,
        shared_layout: &wgpu::BindGroupLayout,
        shared_token: &Arc<()>,
        plaster: ReadyPlaster,
        initial: &NativeStoneFrame,
        samples: u32,
    ) -> Result<Self> {
        Self::prepare_with_samples_and_quality(adapter,device,queue,owner,loss,camera_layout,shared_layout,shared_token,plaster,initial,samples,Default::default()).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn prepare_with_samples_and_quality(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &DeviceLossState,
        camera_layout: &wgpu::BindGroupLayout,
        shared_layout: &wgpu::BindGroupLayout,
        shared_token: &Arc<()>,
        plaster: ReadyPlaster,
        initial: &NativeStoneFrame,
        samples: u32,
        shadow_quality:crate::shadow_quality::Quality,
    ) -> Result<Self> {
        Self::prepare_with_samples_shadow_and_filtering(adapter,device,queue,owner,loss,camera_layout,shared_layout,shared_token,plaster,initial,samples,shadow_quality,Default::default()).await
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn prepare_with_samples_shadow_and_filtering(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        loss: &DeviceLossState,
        camera_layout: &wgpu::BindGroupLayout,
        shared_layout: &wgpu::BindGroupLayout,
        shared_token: &Arc<()>,
        plaster: ReadyPlaster,
        initial: &NativeStoneFrame,
        samples: u32,
        shadow_quality:crate::shadow_quality::Quality,
        filtering:crate::texture_filtering::Filtering,
    ) -> Result<Self> {
        super::source_scene::validate_multisample_formats(
            adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float),
            adapter.get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            samples,
        )?;
        validate_limits(&device.limits())?;
        loss.poll_and_check(device, owner)?;
        plaster.check_owner(owner)?;
        for format in [
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureFormat::Depth32Float,
        ] {
            ensure!(
                adapter
                    .get_texture_format_features(format)
                    .allowed_usages
                    .contains(wgpu::TextureUsages::RENDER_ATTACHMENT),
                "native stone HDR/depth support"
            );
        }
        initial.check(initial.camera(), &initial.lighting)?;
        let pixels=tags::Tags::decode(device.features())?;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let tags=tags::Tags::upload(device,queue,pixels);
        let buffer = |label, contents| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        };
        let transforms = buffer("native stone transforms320", initial.transforms.bytes());
        let frame = buffer(
            "native stone frame32",
            bytemuck::bytes_of(&initial.material),
        );
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native stone material"),
            entries: &tags::layout(material_layout_entries().to_vec()),
        });
        let transform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native stone transform"),
            entries: &[uniform(0, 320, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let samplers = [
            device.create_sampler(&filtering.sampler(super::building_plaster_mips::material_sampler())),
            device.create_sampler(&filtering.sampler(noise_sampler())),
        ];
        let view = plaster.texture().create_view(&Default::default());
        let material = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained native stone material"),
            layout: &material_layout,
            entries: &[
                tags.image(), tags.relief(), tags::binding(&tags::sampler(device,filtering)),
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
                    resource: wgpu::BindingResource::Sampler(&samplers[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&samplers[1]),
                },
            ],
        });
        let transform = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained native stone camera+sun"),
            layout: &transform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: transforms.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native stone unchanged camera/atmosphere groups"),
            bind_group_layouts: &[
                Some(camera_layout),
                Some(&material_layout),
                Some(&transform_layout),
                Some(shared_layout),
            ],
            immediate_size: 0,
        });
        let shader = crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor {
            label: Some("native source stone Lambert"),
            source: wgpu::ShaderSource::Wgsl(sun_shader().into()),
        },shadow_quality);
        let a0 = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 24,
                shader_location: 3,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 12,
                shader_location: 4,
            },
        ];
        let a1 = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 0,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 16,
                shader_location: 2,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32,
                offset: 32,
                shader_location: 5,
            },
        ];
        let pipeline = crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
            label: Some("native representative source stone HDR/depth32"),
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
                entry_point: Some("fs_hdr"),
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
                count: samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let submission = queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(device, queue, submission, loss, owner,
            Duration::from_secs(30), "bounded native stone preparation").await?;
        let validation = validation.await;
        let oom = oom.await;
        loss.poll_and_check(device, owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "native stone prepare failed: {validation:?} {oom:?}"
        );
        Ok(Self {
            token: Arc::new(()),
            transform_layout,
            samples,shadow_quality,
            owner: owner.clone(),
            shared: shared_token.clone(),
            loss: loss.clone(),
            transforms: transforms.into(),
            frame: frame.into(),
            material,
            transform,
            pipeline,
            tags,
            _plaster: plaster,
            _samplers: samplers,
        })
    }
    pub(crate) fn texture_bytes(&self)->u64{crate::texture_resolution::rgba_texture_bytes(self._plaster.texture()) + self.tags.bytes()}
    pub fn retained_bytes(&self) -> u64 {
        crate::texture_resolution::rgba_texture_bytes(self._plaster.texture()) + self.tags.bytes() + UNIFORM_BYTES
    }
    pub const fn sample_count(&self) -> u32 {
        self.samples
    }
    pub fn check(&self, owner: &Arc<()>, shared: &Arc<()>) -> Result<()> {
        ensure!(
            Arc::ptr_eq(owner, &self.owner) && Arc::ptr_eq(shared, &self.shared),
            "native stone renderer/atmosphere owner mismatch"
        );
        self.loss.check_owner(owner)
    }
    /// Exactly two retained-buffer writes,192B. No frame heap/resources/bindings.
    pub fn upload(
        &self,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        shared: &Arc<()>,
        frame: &NativeStoneFrame,
    ) -> Result<()> {
        self.upload_tracked(queue, owner, shared, frame, &mut Default::default())
    }
    pub(crate) fn upload_tracked(
        &self,
        queue: &wgpu::Queue,
        owner: &Arc<()>,
        shared: &Arc<()>,
        frame: &NativeStoneFrame,
        stats: &mut crate::diagnostics::DrawStats,
    ) -> Result<()> {
        self.check(owner, shared)?;
        self.transforms.upload(queue, frame.transforms.hot_bytes(), stats);
        self.frame.upload(queue, bytemuck::bytes_of(&frame.material), stats);
        Ok(())
    }
    /// Camera0 and installed atmosphere3 remain bound by the enclosing HDR pass.
    pub fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.bind_for_pass(pass,None);
    }
    /// Select the pass-compatible pipeline before issuing any bind command.
    pub(crate) fn bind_for_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline:Option<&'a wgpu::RenderPipeline>) {
        pass.set_pipeline(pipeline.unwrap_or(&self.pipeline));
        pass.set_bind_group(1, &self.material, &[]);
        pass.set_bind_group(2, &self.transform, &[]);
    }
    pub(crate) fn filtering_noise(&self)->&wgpu::Sampler{&self._samplers[1]}
    pub(crate) fn plaster_view(&self) -> wgpu::TextureView {
        self._plaster.texture().create_view(&Default::default())
    }
    pub(crate) fn bind_transform<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_bind_group(2, &self.transform, &[]);
    }
}
/// Ready geometry belongs to the same tile ticket as its ordinary chunks.
/// Host chooses upload ordering and makes the whole page visible atomically.
#[derive(Clone)]
pub struct GpuStoneChunk {
    pub family: sop_world::facade_route::FacadeFamily,
    pub vertices: wgpu::Buffer,
    pub attributes: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    pub bounds: [[f32; 3]; 2],
    pub visibility: sop_world::Visibility,
    pub(crate) written:usize,
}
impl GpuStoneChunk {
    pub(crate) fn upload_prefix_empty(device:&wgpu::Device,vertices:&[sop_world::Vertex],attributes:&[sop_world::building_stone::FacadeVertex],indices:&[u32],bounds:[[f32;3];2],visibility:sop_world::Visibility)->Result<Self>{Self::upload_inner(device,vertices,attributes,indices,bounds,visibility,false,true)}
    pub(crate) fn upload_complete(&self)->bool{crate::pages::prefix::complete(&[self.vertices.size() as usize,self.attributes.size() as usize,self.indices.size() as usize],self.written)}
    pub fn upload(device:&wgpu::Device,vertices:&[sop_world::Vertex],attributes:&[sop_world::building_stone::FacadeVertex],indices:&[u32],bounds:[[f32;3];2],visibility:sop_world::Visibility)->Result<Self>{Self::upload_inner(device,vertices,attributes,indices,bounds,visibility,false,false)}
    pub(crate) fn upload_mutable(device:&wgpu::Device,vertices:&[sop_world::Vertex],attributes:&[sop_world::building_stone::FacadeVertex],indices:&[u32],bounds:[[f32;3];2],visibility:sop_world::Visibility)->Result<Self>{Self::upload_inner(device,vertices,attributes,indices,bounds,visibility,true,false)}
    #[allow(clippy::too_many_arguments,reason="Explicit retained Source stream layout and mutable vertex-buffer usage")]
    fn upload_inner(device:&wgpu::Device,vertices:&[sop_world::Vertex],attributes:&[sop_world::building_stone::FacadeVertex],indices:&[u32],bounds:[[f32;3];2],visibility:sop_world::Visibility,mutable:bool,prefix:bool)->Result<Self>{
        ensure!(
            !indices.is_empty()
                && indices.len().is_multiple_of(3)
                && indices.len() <= 8192 * 3
                && vertices.len() == attributes.len()
                && indices.iter().all(|i| (*i as usize) < vertices.len()),
            "native stone chunk streams/count"
        );
        ensure!(
            bounds.iter().flatten().all(|x| x.is_finite())
                && (0..3).all(|a| bounds[0][a] <= bounds[1][a]),
            "native stone chunk bounds"
        );
        let vertex = bytemuck::cast_slice(vertices);
        let attribute = bytemuck::cast_slice(attributes);
        let index = bytemuck::cast_slice(indices);
        ensure!(
            [vertex.len(), attribute.len(), index.len()]
                .into_iter()
                .all(|n| n as u64 <= device.limits().max_buffer_size),
            "native stone chunk buffer limit"
        );
        let buffer = |label, contents:&[u8], usage| {
            if prefix{crate::buffer_upload::empty(device,label,contents.len(),usage)}else{crate::buffer_upload::create(device,label,contents,usage)}
        };
        Ok(Self {
            family: sop_world::facade_route::FacadeFamily::Stone,
            vertices: buffer("route stone44", vertex, wgpu::BufferUsages::VERTEX | if mutable {wgpu::BufferUsages::COPY_DST}else{wgpu::BufferUsages::empty()})?,
            attributes: buffer("route facade36", attribute, wgpu::BufferUsages::VERTEX)?,
            indices: buffer("route stone index", index, wgpu::BufferUsages::INDEX)?,
            count: indices.len() as u32,
            written:if prefix{0}else{vertex.len()+attribute.len()+index.len()},
            bounds,
            visibility,
        })
    }
    pub fn bytes(&self) -> u64 {
        self.vertices.size() + self.attributes.size() + self.indices.size()
    }
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, detailed: bool) {
        self.draw_for_view(pass, detailed, true);
    }
    pub(crate) fn draw_for_view<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, detailed: bool, models: bool) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        if detailed {
            pass.set_vertex_buffer(1, self.attributes.slice(..));
        }
        // A close page may still mask its street parents after the camera
        // switches. Shell vertices are the complete, ordered triangle list.
        if !models && self.family == sop_world::facade_route::FacadeFamily::Shell {
            pass.draw(0..self.count, 0..1);
        } else {
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, 0..1);
        }
    }
    pub fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        sop_world::chunks::Chunk {
            vertices: Vec::new(),
            indices: Vec::new(),
            bounds: self.bounds,
            double_sided: false,
            visibility: self.visibility,
            material: sop_world::MaterialFamily::FlatLit,
            role: Default::default(),
        }
        .visible(matrix)
    }
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyNativeStone{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;1]{[&self.pipeline]}}
