//! Source High directional sun/moon map. The current atmosphere owns the
//! resources, including a cleared disabled map for coherent fallback bindings.
use crate::pipeline_builds::PipelineBuild as _;
use anyhow::{Result, ensure};
use glam::{DMat4, DVec3};
use wgpu::util::DeviceExt;
pub const SIZE:u32=2048;
pub const TEXTURE_BYTES:u64=SIZE as u64*SIZE as u64*4;
pub const GPU_BYTES:u64=TEXTURE_BYTES+4+80+80+80;
// Staged receiver and separate caster camera each have one bounded Queue write.
pub const GPU_ALLOWANCE_BYTES:u64=GPU_BYTES+80+80;
pub const CPU_BYTES:usize=std::mem::size_of::<Maps>()+1024*std::mem::size_of::<wgpu::RenderPipeline>()+crate::city_cars::SHADOW_CPU_BYTES+64*1024;
pub const WGSL:&str=include_str!("sun_shadows/receiver.wgsl");
#[repr(C)]
#[derive(Clone,Copy,Debug,bytemuck::Pod,bytemuck::Zeroable)]
pub struct Uniform {pub matrix:[[f32;4];4],pub control:[f32;4]}
const _:()=assert!(std::mem::size_of::<Uniform>()==80);
#[derive(Clone,Copy,Debug)]
pub struct Input {
    pub(crate) people_simple:bool,
    pub(crate) camera:crate::CameraUniform,
    pub(crate) milliseconds:f64,
    pub coverage_ready:bool,
    pub owner_epoch:u64,
    pub(crate) uniform:Uniform,
    pub interest:Interest,
    pub(crate) caster:crate::CameraUniform,
}
/// The light camera's depth range, metres.
const RANGE:f32=1399.5;
impl Uniform {
    /// Where a surface asks the sun map, with the map's own texel for a measure. A filter
    /// of `blur` texels compares texels up to 1+blur away, and lifting a plane's lookup by
    /// that much clears the plane at every angle to the sun. Half a texel nearer the sun
    /// is for rounding and for shading normals that lean from their triangle. On level
    /// ground both hide whatever casts from lower down: 0.15 m walking at Ultra, 0.21 m at
    /// High. main.ts used 0.4 m and 0.56 m at every size, and shadows began 0.9 m away.
    pub(crate) fn set_filter(&mut self,blur:f32,size:u32){
        let m=&self.matrix;
        let row=|r:usize|(m[0][r]*m[0][r]+m[1][r]*m[1][r]+m[2][r]*m[2][r]).sqrt();
        let texel=2./(row(0).min(row(1))*size as f32);
        self.control[0]=-(texel*0.5).clamp(0.01,0.2)/RANGE;
        self.control[1]=(texel*(1.+blur)).clamp(0.05,0.4);
        self.control[2]=blur/size as f32;
    }
}
#[cfg(not(target_arch="wasm32"))]
pub(crate) fn filter_mode(soft: bool, street: bool) -> f32 {
    if !soft {
        return 2.;
    }
    // Existing Ultra on overhead and mobile. The desktop trial uses the same
    // texture, sampler and uniforms, including in secondary views.
    static PLANE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if street && cfg!(any(windows, target_os = "linux"))
        && *PLANE.get_or_init(|| std::env::var("SOP_SHADOW_PLANE").as_deref() == Ok("1"))
    {
        return 4.;
    }
    3.
}

// main.ts fits the camera every frame but refreshes the map on a wall
// clock or after moving over five metres. Keep the accepted receiver
// matrix paired with its depth texture even when the sun moves meanwhile.
pub(crate) fn retain_map(previous: &Input, next: &Input, every_frame: bool) -> bool {
    !every_frame
        && previous.owner_epoch == next.owner_epoch
        // Bias and lift belong to the matrix: the kept map keeps its own.
        && previous.uniform.control[2..] == next.uniform.control[2..]
        && previous.people_simple == next.people_simple
        && previous.coverage_ready == next.coverage_ready
        && (0. ..24.).contains(&(next.milliseconds - previous.milliseconds))
        && (0..3).map(|i| (f64::from(next.camera.eye[i]) - f64::from(previous.camera.eye[i])).powi(2)).sum::<f64>() <= 25.
}

#[test]
fn source_shadow_refresh_keeps_the_accepted_matrix_until_due() {
    let camera = crate::CameraUniform { eye: [0., 0., 0., 1.], view_projection: glam::Mat4::IDENTITY.to_cols_array_2d() };
    let old = Input::from_source(camera, [0.;3], 40., 55., 1.5, [0., -1.], [80., 500., 200.], [0.;9], 100., 1).unwrap();
    let mut next = old;
    next.uniform.matrix[0][0] += 0.00001;
    next.camera.eye[0] = 5.;
    next.milliseconds = 123.999;
    assert!(retain_map(&old, &next, false));
    let mut changed = next;
    changed.uniform.control[3] = 3.;
    assert!(!retain_map(&old, &changed, false));
    assert!(!retain_map(&old, &next, true));
    for milliseconds in [99., 124., 185.] {
        assert!(!retain_map(&old, &Input { milliseconds, ..next }, false));
    }
    assert!(!retain_map(&old, &Input { owner_epoch: 2, ..next }, false));
    assert!(!retain_map(&old, &Input { coverage_ready: true, ..next }, false));
    assert!(!retain_map(&old, &Input { people_simple: true, ..next }, false));
    next.camera.eye[1] = 0.1;
    assert!(!retain_map(&old, &next, false));
}
#[test]
fn the_lookup_clears_its_own_filter_and_no_more() {
    let camera = crate::CameraUniform { eye: [0., 0., 0., 1.], view_projection: glam::Mat4::IDENTITY.to_cols_array_2d() };
    // Walking (camera height 90 m) and far overhead, sun at 15, 30 and 63 degrees.
    for (height, most) in [(90., 0.24), (400., 0.6)] {
        for sun in [15_f64, 30., 63.].map(f64::to_radians) {
            let mut input = Input::from_source(camera, [0.;3], height, 55., 1.6, [0., -1.], [120. * sun.cos(), 300. * sun.sin(), 275. * sun.cos()], [0.;9], 0., 1).unwrap();
            for (blur, size) in [(2., 4096), (1., 2048)] {
                input.uniform.set_filter(blur, size);
                let [bias, lift, radius, _] = input.uniform.control;
                let hidden = f64::from(lift) + f64::from(-bias * RANGE) * sun.sin();
                assert!(hidden < most, "{hidden} m hidden from {height} m at {size}");
                // The widest texel is the one that has to be cleared.
                let m = input.uniform.matrix;
                let texel = (0..2).map(|r| 2. / (glam::Vec3::new(m[0][r], m[1][r], m[2][r]).length() * size as f32)).fold(0., f32::max);
                assert!(lift >= texel * (1. + blur) * 0.999 || lift == 0.4);
                assert_eq!(radius, blur / size as f32);
            }
        }
    }
}
impl Input {
    /// Actual Source fitShadow rectangle. Ground and its nine terrain samples
    /// are authenticated host inputs; no missing terrain becomes a made-up zero.
    #[allow(clippy::too_many_arguments,reason="Actual Source fitShadow inputs")]
    pub fn from_source(camera:crate::CameraUniform,centre:[f64;3],height:f64,fov:f64,aspect:f64,screen_up:[f64;2],offset:[f64;3],terrain:[f64;9],milliseconds:f64,owner_epoch:u64)->Result<Self>{
        ensure!(centre.into_iter().chain(offset).chain(terrain).chain(screen_up).chain([height,fov,aspect,milliseconds]).all(f64::is_finite)&&height>0.&&height<=5000.&&(1. ..179.).contains(&fov)&&aspect>0.,"sun shadow actual Source fitting inputs");
        let sz=DVec3::from_array(offset).normalize();
        let sx=(DVec3::X-sz*sz.x).normalize();
        let sy=sz.cross(sx);
        let length=screen_up[0].hypot(screen_up[1]);
        ensure!(length>0.&&sz.is_finite()&&sx.is_finite(),"sun shadow actual directional basis");
        let [ux,uz]=screen_up.map(|n|n/length);
        let tan=(fov.to_radians()*0.5).tan();
        let low=terrain.into_iter().fold(0.,f64::min)-5.;
        let high=terrain.into_iter().fold(0.,f64::max)+40.;
        let mut bounds=[f64::INFINITY,f64::NEG_INFINITY,f64::INFINITY,f64::NEG_INFINITY];
        for dy in [low,high] {let d=(height-dy).max(0.);for x in [-1.,1.] {for z in [-1.,1.] {let cw=x*d*tan*aspect;let ch=z*d*tan;let p=DVec3::new(cw*-uz+ch*ux,dy,cw*ux+ch*uz);let a=p.dot(sx);let b=p.dot(sy);bounds[0]=bounds[0].min(a);bounds[1]=bounds[1].max(a);bounds[2]=bounds[2].min(b);bounds[3]=bounds[3].max(b);}}}
        let [l,r,b,t]=bounds.map(|n|n/4.);
        let [l,r,b,t]=[(l.floor()-1.)*4.,(r.ceil()+1.)*4.,(b.floor()-1.)*4.,(t.ceil()+1.)*4.];
        let target=DVec3::from_array(centre);let eye=target+DVec3::from_array(offset);
        // Three directional shadow camera: near 0.5, far1400. WGPU uses [0,1].
        let matrix=(DMat4::orthographic_rh(l,r,b,t,0.5,1400.)*DMat4::look_at_rh(eye,target,sy)).as_mat4().to_cols_array_2d();
        ensure!(matrix.into_iter().flatten().all(f32::is_finite),"sun shadow finite f32 matrix");
        let mut interest=Interest::receiver([centre[0],-centre[2]],height,fov,aspect,screen_up);
        let span=(high-low).max(0.);let reach=if sz.y>0.000001{span/sz.y}else{1e9};let shift=[sz.x*reach,-sz.z*reach];for a in 0..2{interest.bounds[0][a]=(interest.bounds[0][a]+shift[a].min(0.)).max(interest.centre[a]-400.);interest.bounds[1][a]=(interest.bounds[1][a]+shift[a].max(0.)).min(interest.centre[a]+400.);}
        let mut uniform=Uniform{matrix,control:[0.,0.,0.,1.]};uniform.set_filter(1.,SIZE);
        Ok(Self{people_simple:false,camera,milliseconds,owner_epoch,coverage_ready:false,interest,uniform,caster:crate::CameraUniform{view_projection:matrix,eye:[eye.x as f32,eye.y as f32,eye.z as f32,1.]}})
    }
    pub(crate) fn check(&self,camera:&crate::CameraUniform)->Result<()> {ensure!(bytemuck::bytes_of(&self.camera)==bytemuck::bytes_of(camera),"sun shadow final camera/source frame mismatch");Ok(())}
}
pub(crate) struct Maps {
    pub size:u32,
    pub blur:f32,
    pub every_frame:bool,
    pub uniform:wgpu::Buffer,
    pub next_uniform:wgpu::Buffer,
    pub camera:wgpu::Buffer,
    pub camera_bind:wgpu::BindGroup,
    pub texture:wgpu::Texture,
    pub fallback:wgpu::Texture,
    pub sampler:wgpu::Sampler,
    pub static_kit:Static,
    pub last:std::sync::Mutex<Option<Input>>,
    pub coverage:std::sync::atomic::AtomicBool,
    pub counts:std::sync::Mutex<[u64;5]>,
}
impl Maps {
    pub fn new(r:&crate::Renderer)->Result<Self>{
        let quality=r.shadow_quality();quality.validate()?;
        let size=r.shadow_resources().sun_size();
        let f=r.adapter.get_texture_format_features(wgpu::TextureFormat::Depth32Float);
        ensure!(r.device.limits().max_texture_dimension_2d>=size&&f.allowed_usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING),"Source directional sampled depth unavailable");
        let uniform=r.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Source sun/moon matrix and disabled fallback80"),contents:bytemuck::bytes_of(&Uniform::zeroed()),usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST});
        // Queue writes precede all commands in the submission. Publish the
        // new matrix with an ordered copy only after the reflection passes
        // have sampled last frame's map and its matching transform.
        let next_uniform=r.device.create_buffer(&wgpu::BufferDescriptor{
            label:Some("Source sun receiver for next depth map"),size:80,
            usage:wgpu::BufferUsages::COPY_SRC|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false,
        });
        let camera=r.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Source separate light camera80"),size:80,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let camera_bind=r.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source caster camera separate from player80"),layout:&r.camera_layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:camera.as_entire_binding()}]});
        let texture=r.device.create_texture(&wgpu::TextureDescriptor{label:Some("Source High2048 directional sun/moon depth"),size:wgpu::Extent3d{width:size,height:size,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Depth32Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let fallback=r.device.create_texture(&wgpu::TextureDescriptor{label:Some("Source caster non-feedback depth fallback"),size:wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Depth32Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let sampler=r.device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Source High PCF depth comparison"),compare:Some(wgpu::CompareFunction::LessEqual),mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,..Default::default()});
        let mut encoder=r.device.create_command_encoder(&Default::default());for view in [&texture,&fallback].map(|t|t.create_view(&Default::default())){let _pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Source disabled shadow map clear"),depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:&view,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.),store:wgpu::StoreOp::Store}),stencil_ops:None}),..Default::default()});}r.queue.submit([encoder.finish()]);
        Ok(Self{size,blur:quality.sun_blur,every_frame:quality.sun_every_frame,uniform,next_uniform,camera,camera_bind,texture,fallback,sampler,static_kit:Static::new(r),last:std::sync::Mutex::new(None),coverage:std::sync::atomic::AtomicBool::new(false),counts:std::sync::Mutex::new([0;5])})
    }
}
impl crate::Renderer {
    /// The city's picture of the sun's shadows with the matrix that belongs to it and its
    /// filter's reach, for what is drawn over the finished city.
    pub fn sun_map(&self)->Option<(wgpu::TextureView,[[f32;4];4],f32)>{
        let maps=&self.shared_atmosphere.as_ref()?.sun_shadows;
        let last=(*maps.last.lock().unwrap())?;
        (last.coverage_ready&&last.uniform.control[3]>0.5).then(||(maps.texture.create_view(&Default::default()),last.uniform.matrix,last.uniform.control[2]))
    }
}
impl Uniform {fn zeroed()->Self{Self{matrix:[[0.;4];4],control:[0.;4]}}}

/// Same actual vertex transform/layout, single sampled-depth attachment. No
/// geometry copy, simulation state, asynchronous scope or pipeline registry.
pub(crate) fn pipeline(device:&wgpu::Device,source:&wgpu::RenderPipelineDescriptor<'_>,fragment:Option<&str>)->wgpu::RenderPipeline {
    let mut descriptor=source.clone();
    descriptor.label=Some("Source directional shadow current vertex transform");
    descriptor.fragment=fragment.map(|entry|wgpu::FragmentState{module:source.vertex.module,entry_point:Some(entry),compilation_options:Default::default(),targets:&[]});
    descriptor.depth_stencil=Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:Some(true),depth_compare:Some(wgpu::CompareFunction::LessEqual),stencil:Default::default(),bias:Default::default()});
    descriptor.multisample=Default::default();
    // Three's default shadowSide reverses a one-sided surface; DoubleSide stays.
    descriptor.primitive.cull_mode=source.primitive.cull_mode.map(|s|match s{wgpu::Face::Front=>wgpu::Face::Back,wgpu::Face::Back=>wgpu::Face::Front});
    device.build_pipeline(&descriptor)
}

#[allow(clippy::too_many_arguments,reason="Cold exact Source vertex shader contract")]
pub(crate) fn vertex_pipeline(device:&wgpu::Device,module:&wgpu::ShaderModule,layouts:&[Option<&wgpu::BindGroupLayout>],entry:&str,buffers:&[Option<wgpu::VertexBufferLayout<'_>>],cull:Option<wgpu::Face>,alpha:Option<&str>)->wgpu::RenderPipeline{
 let layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Source exact caster vertex bindings"),bind_group_layouts:layouts,immediate_size:0});
 pipeline(device,&wgpu::RenderPipelineDescriptor{label:None,layout:Some(&layout),vertex:wgpu::VertexState{module,entry_point:Some(entry),compilation_options:Default::default(),buffers},fragment:None,primitive:wgpu::PrimitiveState{cull_mode:cull,..Default::default()},depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None},alpha)
}
#[derive(Clone)]
pub(crate) struct Static {
 #[cfg(not(target_arch="wasm32"))]
 pub reuse_world_streams:bool,
 world:[wgpu::RenderPipeline;2],stone:[wgpu::RenderPipeline;2],landmark:[wgpu::RenderPipeline;2]}
impl Static{
 pub fn new(r:&crate::Renderer)->Self{
 let module=crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor{label:Some("Source static world-position shadow caster"),source:wgpu::ShaderSource::Wgsl("struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};@group(0) @binding(0) var<uniform> camera:Camera;@vertex fn vs_main(@location(0)position:vec3<f32>)->@builtin(position) vec4<f32>{return camera.view_projection*vec4(position,1.);}".into())},r.shadow_quality());
 const ATTR:[wgpu::VertexAttribute;1]=wgpu::vertex_attr_array![0=>Float32x3];
 let make=|stride|[false,true].map(|double|vertex_pipeline(&r.device,&module,&[Some(&r.camera_layout)],"vs_main",&[Some(wgpu::VertexBufferLayout{array_stride:stride,step_mode:wgpu::VertexStepMode::Vertex,attributes:&ATTR})],if double{None}else{Some(wgpu::Face::Back)},None));
 Self{
    #[cfg(not(target_arch="wasm32"))]
    reuse_world_streams:std::env::var_os("SOP_DIRECT_SUN_STREAMS").is_none(),
    world:make(44),stone:make(44),landmark:make(40)
 }
 }
 pub fn world(&self,double:bool)->&wgpu::RenderPipeline{&self.world[usize::from(double)]}
 pub fn stone(&self,double:bool)->&wgpu::RenderPipeline{&self.stone[usize::from(double)]}
 pub fn landmark(&self,double:bool)->&wgpu::RenderPipeline{&self.landmark[usize::from(double)]}
}

/// A cold, fixed current-transform colour/depth pair; no runtime registry.
#[derive(Clone)]
#[doc(hidden)]
pub struct Pipeline{colour:crate::antialiasing::Pipeline,depth:wgpu::RenderPipeline}
impl std::ops::Deref for Pipeline{type Target=wgpu::RenderPipeline;fn deref(&self)->&Self::Target{&self.colour}}
/// Source car.ts puts body pages on LAMP_CAST_LAYER. The local depth
/// renderer in webgpu/lampShadows.ts excludes transparent draws.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum VehicleShadow { Sun, Lamp }
impl VehicleShadow {
    pub(crate) fn materials(self) -> std::ops::Range<usize> {
        0..if self == Self::Lamp { 1 } else { 2 }
    }
}

/// beacons.ts adds LED and halo meshes outside both caster sets.
pub(crate) enum ResponderPass {
    Body(Pipeline),
    Light(crate::antialiasing::Pipeline),
}
impl ResponderPass {
    pub(crate) fn prepare(
        device: &wgpu::Device,
        descriptor: &wgpu::RenderPipelineDescriptor<'_>,
        body: Option<&std::sync::OnceLock<wgpu::RenderPipeline>>,
    ) -> Self {
        match body {
            Some(depth) => Self::Body(Pipeline::vehicle(device, descriptor, Some(depth))),
            None => Self::Light(crate::antialiasing::create(device, descriptor)),
        }
    }
}

impl Pipeline{
    /// One slot per identical shadow descriptor within a single device
    /// preparation. Colour pipelines remain independent (including MSAA
    /// rebuilds). Only blend, colour fragment and depth state may differ:
    /// pipeline() replaces all three for this vertex-only shadow pass.
    pub(crate) fn vehicle(
        device: &wgpu::Device,
        descriptor: &wgpu::RenderPipelineDescriptor<'_>,
        shared: Option<&std::sync::OnceLock<wgpu::RenderPipeline>>,
    ) -> Self {
        let Some(slot) = shared else { return Self::new(device, descriptor) };
        debug_assert_ne!(descriptor.vertex.entry_point, Some("vs_body"));
        let colour = crate::antialiasing::create_with_alpha(
            device, descriptor, descriptor.multisample.alpha_to_coverage_enabled,
        );
        let depth = slot.get_or_init(|| pipeline(device, descriptor, None)).clone();
        Self { colour, depth }
    }
 pub fn new(device:&wgpu::Device,descriptor:&wgpu::RenderPipelineDescriptor<'_>)->Self{Self::with_alpha(device,descriptor,if descriptor.vertex.entry_point==Some("vs_body"){Some("fs_shadow")}else{None})}
 pub fn with_alpha(device:&wgpu::Device,descriptor:&wgpu::RenderPipelineDescriptor<'_>,alpha:Option<&str>)->Self{Self::with_alpha_policy(device,descriptor,alpha,descriptor.multisample.alpha_to_coverage_enabled)}
 pub fn with_alpha_policy(device:&wgpu::Device,descriptor:&wgpu::RenderPipelineDescriptor<'_>,alpha:Option<&str>,coverage:bool)->Self{Self{colour:crate::antialiasing::create_with_alpha(device,descriptor,coverage),depth:pipeline(device,descriptor,alpha)}}
 pub fn depth_ref(&self)->&wgpu::RenderPipeline{&self.depth}
    /// One scene descriptor and its always single-sampled reflection. The
    /// shadow descriptor already resets multisampling. Keep separate owners
    /// for AA changes even when both colour slots initially use one handle.
    pub(crate) fn with_reflection(
        device: &wgpu::Device,
        descriptor: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> [Self; 2] {
        let scene = Self::new(device, descriptor);
        let colour = if descriptor.multisample.count == 1 {
            crate::antialiasing::fixed(scene.colour.clone())
        } else {
            let mut single = descriptor.clone();
            single.multisample.count = 1;
            crate::antialiasing::create_fixed(device, &single)
        };
        let depth = scene.depth.clone();
        [scene, Self { colour, depth }]
    }
 pub(crate) fn aa(&self)->&crate::antialiasing::Pipeline{&self.colour}
 pub(crate) fn aa_mut(&mut self)->&mut crate::antialiasing::Pipeline{&mut self.colour}
}

#[cfg(all(test, target_os = "windows"))]
#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_reflection_keeps_one_sample_and_the_same_caster_after_aa_changes() {
    use crate::test_device::{dx12, ready};
    let r = dx12();
    let d = &r.device;
    let check = d.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(r#"
            @vertex fn vs_main() -> @builtin(position) vec4<f32> { return vec4(0.,0.,0.,1.); }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4(1.); }
        "#.into()),
    });
    let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None, bind_group_layouts: &[], immediate_size: 0,
    });
    for count in [1,4] {
        let [mut scene, fixed] = Pipeline::with_reflection(d, &wgpu::RenderPipelineDescriptor {
            label: None, layout: Some(&layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"),
                compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(crate::source_scene::SCENE_FORMAT.into())] }),
            primitive: Default::default(), depth_stencil: None,
            multisample: wgpu::MultisampleState { count, ..Default::default() },
            multiview_mask: None, cache: None,
        });
        assert_eq!(scene.depth_ref(),fixed.depth_ref());
        assert_eq!(scene.aa().same_raw(fixed.aa()),count==1);
        assert!(fixed.aa().prepare_samples(d,4).unwrap().is_none());
        let next = 5-count;
        let new = scene.aa().prepare_samples(d,next).unwrap().unwrap();
        scene.aa_mut().publish_samples(new,next);
        assert_eq!(scene.aa().samples(),next);
        assert_eq!(fixed.aa().samples(),1);
        assert_eq!(scene.depth_ref(),fixed.depth_ref());
    }
    assert!(ready(check.pop()).is_none());
}

pub(crate) const FENCE_SHADOW:&str="@fragment fn fs_fence_shadow(i:Out){let k=material.kind.x;if(k==4u&&textureSample(picture,picture_sampler,i.uv).a<.5){discard;}}";

/// Keep diagnostic/private qualification shader bytes immutable; the installed
/// Native material adds only the actual shared directional visibility term.
#[doc(hidden)]
pub fn material_shader(source:&str)->String{
 let normal=source.replace("\r\n","\n");let source=if let (Some(a),Some(b))=(normal.find("struct LampFrame"),normal.find("\n\n")){if b>a{format!("{}{}{}",&normal[..a],crate::street_lamps::WGSL,&normal[b..])}else{normal}}else{normal};let source=source.as_str();
 let at=source.find('\n').unwrap_or(0);
 format!("{}\n{}\n{}",&source[..at],WGSL,&source[at..]).replace("light.radiance.rgb*vec3(1.-light.cloud.z","light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z")
}

/// Exact Source-loaded footprint; separate from player-frustum draw visibility.
#[derive(Clone,Copy,Debug,PartialEq,serde::Serialize)]
pub struct Interest{pub centre:[f64;2],pub bounds:[[f64;2];2]}
impl Interest{
 pub fn receiver(centre:[f64;2],height:f64,fov:f64,aspect:f64,up:[f64;2])->Self{let h=height*(fov.to_radians()*0.5).tan();let len=up[0].hypot(up[1]);let [ux,uz]=up.map(|n|n/len);let hx=(uz.abs()*h*aspect+ux.abs()*h+8.).min(400.);let hz=(ux.abs()*h*aspect+uz.abs()*h+8.).min(400.);Self{centre,bounds:[[centre[0]-hx,centre[1]-hz],[centre[0]+hx,centre[1]+hz]]}}
 pub fn intersects(&self,bounds:[[f64;2];2])->bool{(0..2).all(|a|bounds[1][a]>=self.bounds[0][a]&&bounds[0][a]<=self.bounds[1][a])&&(0..2).map(|a|(self.centre[a]-self.centre[a].clamp(bounds[0][a],bounds[1][a])).powi(2)).sum::<f64>()<=400.*400.}
}

#[derive(serde::Serialize)]
pub struct Status{pub people_simple:Option<bool>,pub map_passes:u64,pub world_draws:u64,pub actor_draws:u64,pub vegetation_draws:u64,pub umbrella_instances:u64,pub active:bool,pub coverage_ready:bool,pub size:u32,pub gpu_bytes:u64,pub gpu_allowance_bytes:u64,pub cpu_allowance_bytes:usize,pub owner_epoch:Option<u64>,pub interest:Option<Interest>,pub refresh_ms:u32,pub lamplight_shadows:bool,pub ultra_filter:bool}
impl crate::Renderer{
 pub fn sun_shadow_status(&self,epoch:u64)->Option<Status>{let maps=&self.shared_atmosphere.as_ref()?.sun_shadows;let last=maps.last.lock().unwrap();let [map_passes,world_draws,actor_draws,vegetation_draws,umbrella_instances]=*maps.counts.lock().unwrap();Some(Status{people_simple:last.map(|i|i.people_simple),map_passes,world_draws,actor_draws,vegetation_draws,umbrella_instances,active:last.is_some(),coverage_ready:last.is_some_and(|i|i.owner_epoch==epoch)&&maps.coverage.load(std::sync::atomic::Ordering::Relaxed),size:maps.size,gpu_bytes:u64::from(maps.size).pow(2)*4+(GPU_BYTES-TEXTURE_BYTES),gpu_allowance_bytes:u64::from(maps.size).pow(2)*4+(GPU_ALLOWANCE_BYTES-TEXTURE_BYTES),cpu_allowance_bytes:CPU_BYTES,owner_epoch:last.map(|i|i.owner_epoch),interest:last.map(|i|i.interest),refresh_ms:if maps.every_frame{0}else{24},lamplight_shadows:false,ultra_filter:self.shadow_quality().soft})}
}
