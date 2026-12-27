//! Retained Source WeatherFx rain/snow and default mist sheets. Cosmetic seeds never touch gameplay RNG.
crate::antialiasing::visit::fields!(Ready; pipelines, mist, volume; owner,samples=>{owner.samples=samples;});
use anyhow::{Context, Result, ensure};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
pub const RAIN: u32 = 13000;
pub const SNOW: u32 = 10000;
pub const COVER_BYTES: usize = 36 * 36 * 4;
pub const FRAME_UPLOAD_BYTES: u64 = 192 + crate::mist_sheets::UNIFORM_BYTES;
pub const GPU_BUFFER_BYTES: u64 = (RAIN + SNOW) as u64 * 16 + FRAME_UPLOAD_BYTES;
pub const MIST_WGSL: &str = crate::mist_sheets::WGSL;
pub const GPU_TEXTURE_BYTES: u64 = COVER_BYTES as u64;
pub const WGSL: &str = include_str!("../../../shaders/precipitation.wgsl");
/// Additional retained layout handle + one bounded actual shader-source assembly.
pub const LAMP_CPU_BYTES:usize=std::mem::size_of::<wgpu::BindGroupLayout>()+4*(WGSL.len()+crate::street_lamps::WGSL.len()+1)+2048;
/// Actual seed initialization bytes, current renderer metadata and both cover images.
pub const PREPARATION_CPU_BYTES:usize=(RAIN+SNOW)as usize*16+LAMP_CPU_BYTES+16*1024;
pub fn shader()->Result<String>{let bytes=WGSL.len()+crate::street_lamps::WGSL.len()+1;let mut out=String::new();out.try_reserve_exact(bytes)?;ensure!(out.capacity()<=2*bytes,"weather lamp shader finite assembly");out.push_str(crate::street_lamps::WGSL);out.push('\n');out.push_str(WGSL);Ok(out)}
/// Native/WebGPU storage and GLES attributes use the same immutable records.
pub(crate) fn seed_shader(vertex:bool)->Result<String>{
    let source=shader()?;
    if !vertex{return Ok(source);}
    let source=source.replace("@group(1) @binding(1) var<storage,read> seeds:array<vec4<f32>>;","")
        .replace("@builtin(instance_index) i:u32","@location(0) seed:vec4<f32>")
        .replace("let seed=seeds[i];","").replace("let seed=seeds[13000u+i];","");
    ensure!(!source.contains("seeds[")&&!source.contains("var<storage"),"rain/snow portable seed transport");Ok(source)
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub(crate) values: [[f32; 4]; 12],
    view_projection: [[f32; 4]; 4],
    eye: [f32; 4],
    extent: [u32; 2],
    rain: u32,
    snow: u32,
    mist: crate::mist_sheets::Input,
    pub(crate) volume:Option<crate::local_mist::Input>,
}
#[test]
fn photo_zoom_controls_fog_and_precipitation_without_moving_the_lens() -> Result<()> {
    use sop_core::{season::Season, weather::{Kind, Weather}};
    let weather = Weather::new(Some(Kind::Storm), 43200., Season::at(110.).unwrap(), 11)?.conditions();
    let source = crate::source_host::Input {
        clock:43200., season:110., phase:0., weather, street:false, show_sky:true,
    };
    let sky = source.sky_at_height(100., true, 400.)?;
    assert_eq!(sky.atmosphere.fog.near, 50.);
    for altitude in [5., 35., 200.] {
        let camera = sop_core::Camera {
            eye:[0.,altitude,30.], target:[0.,0.,0.], up:[0.,1.,0.], fov:38., near:1.,
        };
        let view = View {camera, extent:[960,640], aspect:1.5, street:false, ground:0.,
            radius:82., time:0., cover:[0.;4]};
        let wide = Input::at_height(view, weather, &sky, 100.)?;
        assert_eq!(wide.eye, crate::CameraUniform::new(camera, 1.5).eye);
        assert_eq!(wide.values[4], [0.,-2.,0.,184.]);
        assert_eq!(wide.values[5][0], 45.);
        assert_eq!(wide.counts(), [RAIN,0]);
        let offset = Input::at_centre(view, weather, &sky, 100., [7.,13.])?;
        assert_eq!(offset.values[4], [7.,-2.,-13.,184.]);
        assert_eq!(offset.view_projection, wide.view_projection);
        assert!(Input::at_centre(view, weather, &sky, 100., [f64::NAN,0.]).is_err());
        let street = Input::at_centre(View {street:true,cover:[0.,0.,0.,1.],..view}, weather, &sky, 100., [7.,13.])?;
        assert_eq!(street.values[4], [0.,(altitude-4.) as f32,30.,42.]);
        assert_eq!(street.values[5][0], 18.);
        assert_eq!(street.counts(), [3500,0]);
        assert_eq!(wide.values[11], [0.; 4]);
        let lens = rain_lens(&view, 0., true);
        assert_eq!(lens, [0.; 4]);
        let foot = View {street: true, ..view};
        assert_eq!(rain_lens(&foot, 1., false), [0.; 4]);
        let regular = rain_lens(&foot, 0., true);
        let storm = rain_lens(&foot, 1., true);
        assert!(regular[0] > 0. && regular[0] < storm[0] && storm[0] < 1.);
        assert!(regular[1] > 0. && regular[1] < storm[1] && storm[1] < 1.);
        assert!(regular[2] > 0. && regular[2] < 0.1);
        assert!(Input::at_height(view, weather, &sky, f64::NAN).is_err());
    }
    Ok(())
}

#[derive(Clone,Copy)]
pub struct View {
    pub camera: sop_core::Camera,
    pub extent: [u32; 2],
    /// Camera aspect is the physical viewport, independently of render pixels.
    pub aspect:f32,
    pub street: bool,
    pub ground: f64,
    pub radius: f64,
    pub time: f64,
    pub cover: [f64; 4],
}
impl Input {
    /// This family requests rain/snow only; mist has its own readiness contract.
    pub fn rain_snow_only(mut self)->Result<Self>{self.mist.origin(None)?;self.volume=None;Ok(self)}
    pub fn with_local_mist(self,v:&View,amount:f64,sky:&crate::atmosphere::SourceSkyFrame,epoch:u32,bank:Option<(u64,u32)>)->Result<Self>{
        self.with_volume(v,amount,sky,epoch,bank,crate::local_mist::Volume::SOURCE)
    }
    pub fn with_volume(mut self,v:&View,amount:f64,sky:&crate::atmosphere::SourceSkyFrame,epoch:u32,bank:Option<(u64,u32)>,volume:crate::local_mist::Volume)->Result<Self>{
        let camera=crate::CameraUniform::new(v.camera,v.aspect);
        ensure!(self.view_projection==camera.view_projection&&self.eye==camera.eye&&self.extent==v.extent&&self.values[5][3]==v.time as f32,"local mist same weather camera/extent/time");self.volume=bank.map(|(token,count)|crate::local_mist::Input::new(v,amount,sky,epoch,token,count,volume)).transpose()?;Ok(self)}
    pub fn with_mist_origin(mut self, origin: Option<([f64; 3], f64)>) -> Result<Self> {
        self.mist.origin(origin)?;
        Ok(self)
    }
    pub fn mist_sheets(&self) -> u32 {
        if self.volume.is_some(){0}else{self.mist.sheets}
    }
    pub fn local_mist_banks(&self)->Option<u32>{self.volume.map(|v|v.count)}
    pub fn counts(&self) -> [u32; 2] {
        [self.rain, self.snow]
    }
    pub(crate) fn check(
        &self,
        camera: &crate::CameraUniform,
        extent: crate::source_scene::SourceExtent,
    ) -> Result<()> {
        ensure!(
            self.view_projection == camera.view_projection
                && self.eye == camera.eye
                && self.extent == [extent.width(), extent.height()],
            "precipitation actual camera/extent mismatch"
        );
        Ok(())
    }
    pub fn from_source(
        v: View,
        w: sop_core::weather::Conditions,
        sky: &crate::atmosphere::SourceSkyFrame,
    ) -> Result<Self> {
        Self::at_height(v, w, sky, v.camera.eye[1] - v.ground)
    }
    /// weather.ts uses the actor zoom for the wide particle box. Keep the
    /// actual lens and projection, even for a low or tilted free camera.
    pub fn at_height(
        v: View,
        w: sop_core::weather::Conditions,
        sky: &crate::atmosphere::SourceSkyFrame,
        height: f64,
    ) -> Result<Self> {
        Self::at_centre(v, w, sky, height, [v.camera.target[0], -v.camera.target[2]])
    }
    /// Source weather.ts centres the wide box on camPos, independent of
    /// camera shake. A street eye still owns the narrow exposure box.
    pub fn at_centre(
        v: View,
        w: sop_core::weather::Conditions,
        sky: &crate::atmosphere::SourceSkyFrame,
        height: f64,
        point: [f64; 2],
    ) -> Result<Self> {
        Self::at_centre_with_sheets(v,w,sky,height,point,crate::local_mist::Sheets::SOURCE)
    }
    pub fn at_centre_with_sheets(v:View,w:sop_core::weather::Conditions,sky:&crate::atmosphere::SourceSkyFrame,
        height:f64,point:[f64;2],sheets:crate::local_mist::Sheets)->Result<Self>{
        ensure!(
            point.into_iter().all(|n| (n as f32).is_finite()) &&
            height.is_finite() && v.aspect.is_finite()&&v.aspect>0.&&v.extent.into_iter().all(|n| n > 0)
                && v.ground.is_finite()
                && v.radius.is_finite()
                && v.radius > 0.
                && v.time.is_finite()
                && v.time >= 0.
                && v.cover.into_iter().all(f64::is_finite),
            "precipitation actual view/cover"
        );
        ensure!(
            [w.rain, w.snow, w.storm, w.mist]
                .into_iter()
                .all(|n| n.is_finite() && (0. ..=1.).contains(&n)),
            "precipitation actual conditions"
        );
        let mut values = [[0.; 4]; 12];
        let (_, view) = v.camera.matrices(v.aspect);
        values[..4].copy_from_slice(&view.to_cols_array_2d().map(|r| r.map(|n| n as f32)));
        values[4] = if v.street {
            [
                v.camera.eye[0] as f32,
                (v.camera.eye[1] - 4.) as f32,
                v.camera.eye[2] as f32,
                42.,
            ]
        } else {
            [
                point[0] as f32,
                (v.ground - 2.) as f32,
                -point[1] as f32,
                (2. * v.radius + 20.) as f32,
            ]
        };
        values[5] = [
            if v.street {
                18.
            } else {
                (height - 15.).clamp(10., 45.) as f32
            },
            (1.5 + 5. * w.storm) as f32,
            (0.6 + 2. * w.storm) as f32,
            v.time as f32,
        ];
        let linear = |x: f64| {
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        let rain = crate::atmosphere::before_curve(
            sky.atmosphere.tint.map(|x| linear(x).min(0.7)),
            sky.lighting.exposure,
        );
        let snow = crate::atmosphere::before_curve(
            std::array::from_fn(|i| {
                linear(
                    (sky.atmosphere.tint[i] * 1.3)
                        .max([0.32, 0.34, 0.38][i])
                        .min(1.),
                )
                .min(0.7)
            }),
            sky.lighting.exposure,
        );
        values[6] = [
            rain[0] as f32,
            rain[1] as f32,
            rain[2] as f32,
            w.rain as f32,
        ];
        values[7] = [
            snow[0] as f32,
            snow[1] as f32,
            snow[2] as f32,
            w.snow as f32,
        ];
        values[8] = [
            v.extent[0] as f32,
            v.extent[1] as f32,
            v.extent[1] as f32 * 1.4,
            f32::from(v.street),
        ];
        values[9] = v.cover.map(|n| n as f32);
        // Previously unused frame192 slot10: Source display tint/exposure before
        // the per-drop lamplight is added and the display curve is undone.
        values[10]=[sky.atmosphere.tint[0]as f32,sky.atmosphere.tint[1]as f32,sky.atmosphere.tint[2]as f32,sky.lighting.exposure as f32];
        values[11] = rain_lens(&v, w.storm, crate::source_mirror::wet_gloss());
        ensure!(
            values.iter().flatten().all(|v| v.is_finite()),
            "precipitation representable actual frame"
        );
        let exposed = !v.street || v.cover[3] > 0.;
        let camera = crate::CameraUniform::new(v.camera, v.aspect);
        Ok(Self {
            volume:None,
            view_projection: camera.view_projection,
            eye: camera.eye,
            extent: v.extent,
            mist: crate::mist_sheets::Input::from_source(&v, w.mist, sky, sheets)?,
            values,
            rain: if exposed && w.rain > 0.01 {
                if v.street { 3500 } else { RAIN }
            } else {
                0
            },
            snow: if exposed && w.snow > 0.01 {
                if v.street { 2500 } else { SNOW }
            } else {
                0
            },
        })
    }
}
// Narrow the streaks in a street lens. The last unused frame slot holds
// shutter scale, opacity and a projected limit of 1.7% of the image height
// per drop, independent of resolution. Snow keeps its original exposure.
fn rain_lens(v: &View, storm: f64, enabled: bool) -> [f32; 4] {
    if !enabled || !v.street {
        return [0.; 4];
    }
    let storm = storm.clamp(0., 1.) as f32;
    let span = (v.camera.fov.to_radians() * 0.5).tan() as f32 * 0.034;
    [0.56 + 0.18 * storm, 0.48 + 0.17 * storm, span, 0.]
}

pub(crate) struct Ready {
    owner: Arc<()>,
    samples: u32,
    pipelines: [crate::antialiasing::Pipeline; 2],
    mist: crate::mist_sheets::Ready,
    pub(crate) volume:Option<crate::local_mist::Ready>,
    bind: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    _seeds: wgpu::Buffer,
    seed_vertex: bool,
    cover: wgpu::Texture,
    generation: AtomicU64,
}
impl Ready {
    pub fn check(&self, r: &crate::Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.source_scene
                    .as_ref()
                    .is_none_or(|s| s.sample_count() == self.samples),
            "precipitation actual owner/sample mismatch"
        );
        r.device_loss.check_owner(&self.owner)?;
        Ok(())
    }
    pub fn upload(&self, q: &wgpu::Queue, input: Input) {
        q.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&input.values));
        self.mist.upload(q, input.mist);
    }
    pub fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        input: Input,
        atmosphere: &'a wgpu::BindGroup,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        if input.volume.is_none(){self.mist.draw(p, input.mist, atmosphere, stats);}
        self.mist.bind_shared(p,atmosphere);
        p.set_bind_group(1, &self.bind, &[]);
        if input.rain > 0 {
            p.set_pipeline(&self.pipelines[0]);
            if self.seed_vertex {p.set_vertex_buffer(0,self._seeds.slice(..u64::from(RAIN)*16));}
            p.draw(0..2, 0..input.rain);
            stats.rain_draws += 1;
            stats.rain_instances += u64::from(input.rain);
        }
        if input.snow > 0 {
            p.set_pipeline(&self.pipelines[1]);
            if self.seed_vertex {p.set_vertex_buffer(0,self._seeds.slice(u64::from(RAIN)*16..));}
            p.draw(0..6, 0..input.snow);
            stats.snow_draws += 1;
            stats.snow_instances += u64::from(input.snow);
            stats.triangles += u64::from(input.snow) * 2;
        }
    }
}
/// Native cosmetic distribution only. Source independent uniform seeds/ranges;
/// this deterministic retained bank survives renderer/context recreation.
fn seeds() -> Vec<[f32; 4]> {
    let mut state = 0x94d049bbu32;
    (0..RAIN + SNOW)
        .map(|_| {
            std::array::from_fn(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                ((state >> 8) as f64 / 16777216.) as f32
            })
        })
        .collect()
}
impl crate::Renderer {
    pub fn precipitation_ready(&self) -> bool {
        self.precipitation.is_some()
    }
    pub fn precipitation_cover(&self, pixels: &[u8; COVER_BYTES], generation: u64) -> Result<()> {
        let bank = self
            .precipitation
            .as_ref()
            .context("precipitation GPU bank unavailable")?;
        bank.check(self)?;
        if bank.generation.load(Ordering::Acquire) != generation {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &bank.cover,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(36 * 4),
                    rows_per_image: Some(36),
                },
                wgpu::Extent3d {
                    width: 36,
                    height: 36,
                    depth_or_array_layers: 1,
                },
            );
            bank.generation.store(generation, Ordering::Release);
            let mut uploads = self.uploads.lock().unwrap();
            uploads.0 += COVER_BYTES as u64;
            uploads.1 += 1;
        }
        Ok(())
    }
    pub async fn prepare_precipitation(&mut self,samples:u32)->Result<()>{self.prepare_precipitation_family(samples,true).await}
    /// Portable rain/snow bank: no local volume resource allocation.
    pub async fn prepare_rain_snow(&mut self,samples:u32)->Result<()>{self.prepare_precipitation_family(samples,false).await}
    async fn prepare_precipitation_family(&mut self, samples: u32, full_mist:bool) -> Result<()> {
        ensure!(
            self.precipitation.is_none(),
            "precipitation already prepared"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        // GLES exposes no vertex storage. The records stay identical: a 16B
        // instance attribute supplies the same seed indexed by the Source draw.
        let seed_vertex=self.device.limits().max_storage_buffers_per_shader_stage==0;
        ensure!(!seed_vertex||self.device.limits().max_vertex_attributes>=1,"precipitation seed vertex capability");
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut entries=vec![

                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(192),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
];
        if seed_vertex {entries.retain(|e|e.binding!=1);}
        let layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Source precipitation"),entries:&entries});
        let uniform = crate::buffer_upload::create(
            &self.device,
            "weather actual frame",
            &[0; 192],
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        )?;
        let seeds = crate::buffer_upload::create(
            &self.device,
            "weather retained cosmetic seeds",
            bytemuck::cast_slice(&seeds()),
            if seed_vertex {wgpu::BufferUsages::VERTEX}else{wgpu::BufferUsages::STORAGE},
        )?;
        let cover = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Source complete precipitation cover"),
            size: wgpu::Extent3d {
                width: 36,
                height: 36,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let cover_view = cover.create_view(&Default::default());
        let mut entries=vec![

                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: seeds.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&cover_view),
                },
];
        if seed_vertex {entries.retain(|e|e.binding!=1);}
        let bind=self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source precipitation"),layout:&layout,entries:&entries});
        let shader=seed_shader(seed_vertex)?;let mist=crate::mist_sheets::Ready::new(self,samples)?;let volume=if full_mist{crate::local_mist::Ready::new(self,samples)?}else{None};
        let atmosphere=self.shared_atmosphere.as_ref().context("weather lamp atmosphere absent")?;
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source precipitation"),
                bind_group_layouts: &[Some(&self.camera_layout), Some(&layout),Some(&mist.empty_layout),Some(&atmosphere.layout)],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source rain and snow"),
                source: wgpu::ShaderSource::Wgsl(shader.into()),
            },self.shadow_quality());
        let (pipelines, workers) = crate::antialiasing::street_variants::prepare(self, |i| {
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source rain/snow blend"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(if i == 0 { "rain_vertex" } else { "snow_vertex" }),
                        compilation_options: Default::default(),
                        buffers: if seed_vertex {&[Some(wgpu::VertexBufferLayout{array_stride:16,step_mode:wgpu::VertexStepMode::Instance,attributes:&wgpu::vertex_attr_array![0=>Float32x4]})]}else{&[]},
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(if i == 0 {
                            "rain_fragment"
                        } else {
                            "snow_fragment"
                        }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: if i == 0 {
                            wgpu::PrimitiveTopology::LineList
                        } else {
                            wgpu::PrimitiveTopology::TriangleList
                        },
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(false),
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
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.device_loss,&self.lighting_owner,Duration::from_secs(30),"Source precipitation").await?;
        for errors in workers { errors.await?; }
        let v = validation.await;
        let o = oom.await;
        ensure!(
            v.is_none() && o.is_none(),
            "precipitation GPU preparation: {v:?} {o:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.precipitation = Some(Ready {
            owner: self.lighting_owner.clone(),
            samples,
            pipelines,
            mist,volume,
            bind,
            uniform,
            _seeds: seeds,
            seed_vertex,
            cover,
            generation: AtomicU64::new(u64::MAX),
        });
        Ok(())
    }
}
