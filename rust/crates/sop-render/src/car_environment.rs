//! Source car environment atlas (reflections.ts strips sampled by the car
//! paint and glass, webgpu/vehicles.ts `carStreet`/`carCoat`).
//!
//! One renderer-owned environment serves every car family at group 2,
//! bindings 8 (16 B uniform), 9 (the strips) and 10 (the strips sampler):
//! - Original Hatch and city cycles: group 2 was empty; they bind this
//!   owner's own bind group.
//! - Near bank, police bank, formed Coupe and formed Sedan: the three
//!   entries are appended to their existing group-2 material layouts.
//!
//! The strips texture is `public/reflections.webp` (the canonical decode in
//! `display_textures`). This owner prepares it once, before any car family,
//! and the facade display owner adopts the same texture rather than making
//! a second copy. Until then, and if the strips never come, the stand-in
//! 1x1 texel is bound and STRIPS_ON is 0: the cars keep the made-up street,
//! as in Source.
pub mod frame;
mod shader;
pub use shader::{AREA_LOCATION, hatch_family};
pub(crate) use shader::output_field;
use crate::display_textures::CanonicalDisplayTextures;
use anyhow::{Context, Result, ensure};
pub use frame::{EnvironmentFrame, EnvironmentUniform};
use std::{sync::Arc, time::Duration};
use wgpu::util::DeviceExt;

/// Group 2 bindings of every car family.
pub const BINDINGS: [u32; 3] = [8, 9, 10];
/// Exact strips mip chain (1024x896 sRGB, 11 levels): 4,893,340 B.
pub const STRIP_TEXTURE_BYTES: u64 = strip_chain_bytes();
pub const STAND_IN_TEXTURE_BYTES: u64 = 4;
const fn strip_chain_bytes() -> u64 {
    let (mut w, mut h, mut sum) = (1024u64, 896u64, 0u64);
    loop {
        sum += w * h * 4;
        if w == 1 && h == 1 {
            return sum;
        }
        w = if w > 1 { w / 2 } else { 1 };
        h = if h > 1 { h / 2 } else { 1 };
    }
}
const _: () = assert!(STRIP_TEXTURE_BYTES == 4_893_340);
// The display owner's charge is exactly the shop chain (1024x1024, 11
// levels: 5,592,404 B) plus this one, so its share stays exact when adopted.
const _: () = assert!(
    crate::display_textures::GPU_TEXTURE_BYTES - STRIP_TEXTURE_BYTES == 27_962_032
);

pub fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 3] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: BINDINGS[0],
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(frame::UNIFORM_BYTES),
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: BINDINGS[1],
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: BINDINGS[2],
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}
/// `layout_entries` appended to a family's own group-2 entries.
pub fn with_entries(own:&[wgpu::BindGroupLayoutEntry])->Vec<wgpu::BindGroupLayoutEntry>{let mut all=Vec::with_capacity(own.len()+3);all.extend_from_slice(own);all.extend(layout_entries());all}

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    /// Actual installed atmosphere-profile detailed-car consumers, not a
    /// claim that a particular pixel or frame displayed their reflection.
    pub sedan_sky_reflection:bool,
    pub coupe_sky_reflection:bool,
    /// The strips texture is in (the canonical `reflections.webp`).
    pub strips_loaded: bool,
    pub bus_consumer:bool,
    pub heavy_consumer:bool,
    pub medical_consumer:bool,
    pub fire_consumer:bool,
    /// The facade display owner adopted this texture (no second copy).
    pub shared_with_displays: bool,
    /// The last staged frame: strips on, street view, wet, snow.
    pub control: [f32; 4],
    pub staged: bool,
    pub uploads: u64,
    pub texture_bytes: u64,
    pub buffer_bytes: u64,
}

pub struct CarEnvironment {
    /// Changes whenever this owner is replaced (strips in); families that
    /// embedded the previous views check it.
    pub(crate) token: Arc<()>,
    owner: Arc<()>,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    strips: bool,
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) bind: wgpu::BindGroup,
    last: Option<EnvironmentUniform>,
    uploads: u64,
    shared_with_displays: bool,
    #[cfg(not(target_arch="wasm32"))]
    probe:Option<Arc<crate::car_probe::Sampling>>,
}
impl CarEnvironment {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn with_probe_sampling(&self,device:&wgpu::Device,probe:Arc<crate::car_probe::Sampling>)->Self{
        let mut next=Self{token:Arc::clone(&self.token),owner:Arc::clone(&self.owner),uniform:self.uniform.clone(),sampler:self.sampler.clone(),texture:self.texture.clone(),view:self.view.clone(),strips:self.strips,layout:self.layout.clone(),bind:self.bind.clone(),last:self.last,uploads:self.uploads,shared_with_displays:self.shared_with_displays,probe:Some(probe)};
        next.bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source probe staged shared car environment"),layout:&next.layout,entries:&next.binding_entries(&[])});next
    }
    fn new(
        device: &wgpu::Device,
        owner: &Arc<()>,
        texture: wgpu::Texture,
        strips: bool,
        #[cfg(not(target_arch="wasm32"))] probe:Option<Arc<crate::car_probe::Sampling>>,
    ) -> Self {
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Source car environment16"),
            contents: bytemuck::bytes_of(&EnvironmentUniform::default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        // reflections.ts: wrapS Repeat, wrapT ClampToEdge, LinearMipmapLinear.
        // The stand-in is LinearFilter; it has one level, so the same sampler
        // reads it identically.
        let sampler = device.create_sampler(&crate::native_display::sampler(true));
        let view = texture.create_view(&Default::default());
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Source car environment group 2"),
            entries: &Self::owner_layout_entries(&[],#[cfg(not(target_arch="wasm32"))]probe.is_some()),
        });
        #[cfg(not(target_arch="wasm32"))]
        let entries={let mut entries=Self::entries_of(&uniform,&view,&sampler).to_vec();if let Some(probe)=&probe{entries.extend(probe.entries());}entries};
        #[cfg(target_arch="wasm32")]
        let entries=Self::entries_of(&uniform,&view,&sampler);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source car environment"),
            layout: &layout,
            entries: &entries,
        });
        Self {
            token: Arc::new(()),
            owner: owner.clone(),
            uniform,
            sampler,
            texture,
            view,
            strips,
            layout,
            bind,
            last: None,
            uploads: 0,
            shared_with_displays: false,
            #[cfg(not(target_arch="wasm32"))]
            probe,
        }
    }
    fn entries_of<'a>(
        uniform: &'a wgpu::Buffer,
        view: &'a wgpu::TextureView,
        sampler: &'a wgpu::Sampler,
    ) -> [wgpu::BindGroupEntry<'a>; 3] {
        [
            wgpu::BindGroupEntry {
                binding: BINDINGS[0],
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: BINDINGS[1],
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: BINDINGS[2],
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ]
    }
    /// The three entries for a family's own group-2 bind group.
    pub(crate) fn entries(&self) -> [wgpu::BindGroupEntry<'_>; 3] {
        Self::entries_of(&self.uniform, &self.view, &self.sampler)
    }
    pub(crate) fn owner_layout_entries(own:&[wgpu::BindGroupLayoutEntry],#[cfg(not(target_arch="wasm32"))]probe:bool)->Vec<wgpu::BindGroupLayoutEntry>{
        #[cfg(not(target_arch="wasm32"))]let extra=usize::from(probe)*3;
        #[cfg(target_arch="wasm32")]let extra=0;
        let mut all=Vec::with_capacity(own.len()+3+extra);all.extend_from_slice(own);all.extend(layout_entries());
        #[cfg(not(target_arch="wasm32"))]
        if probe{all.extend(crate::car_probe::Sampling::layouts());}all
    }
    pub(crate) fn material_layout_entries(&self,own:&[wgpu::BindGroupLayoutEntry])->Vec<wgpu::BindGroupLayoutEntry>{Self::owner_layout_entries(own,#[cfg(not(target_arch="wasm32"))]self.probe.is_some())}
    pub(crate) fn binding_entries<'a>(&'a self,own:&[wgpu::BindGroupEntry<'a>])->Vec<wgpu::BindGroupEntry<'a>>{
        #[cfg(not(target_arch="wasm32"))]let extra=usize::from(self.probe.is_some())*3;
        #[cfg(target_arch="wasm32")]let extra=0;
        let mut all=Vec::with_capacity(own.len()+3+extra);all.extend_from_slice(own);all.extend(self.entries());
        #[cfg(not(target_arch="wasm32"))]if let Some(probe)=&self.probe{all.extend(probe.entries());}all
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn probe_sampling(&self)->Option<Arc<crate::car_probe::Sampling>>{self.probe.clone()}
    /// Source's stand-in: one transparent sRGB texel (STRIPS_ON stays 0).
    pub(crate) fn stand_in(device: &wgpu::Device, queue: &wgpu::Queue, owner: &Arc<()>,#[cfg(not(target_arch="wasm32"))]probe:bool) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Source car strips stand-in"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0; 4],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        Self::new(device, owner, texture, false,
            #[cfg(not(target_arch="wasm32"))]
            probe.then(||crate::car_probe::Sampling::off(device,queue)),
        )
    }
    pub(crate) fn check(&self, owner: &Arc<()>) -> Result<()> {
        ensure!(
            Arc::ptr_eq(owner, &self.owner),
            "car environment renderer owner mismatch"
        );
        Ok(())
    }
    pub fn strips_loaded(&self) -> bool {
        self.strips
    }
    /// The prepared strips texture, for the display owner to adopt.
    pub(crate) fn strips_texture(&self) -> Option<&wgpu::Texture> {
        self.strips.then_some(&self.texture)
    }
    pub fn texture_bytes(&self) -> u64 {
        crate::texture_resolution::rgba_texture_bytes(&self.texture)
    }
    pub fn buffer_bytes(&self) -> u64 {
        frame::UNIFORM_BYTES
    }
}

impl crate::Renderer {
    #[cfg(not(target_arch="wasm32"))]
    pub fn car_probe_supported(&self)->bool{self.car_environment.as_ref().is_some_and(|e|e.probe.is_some())}
    pub(crate) fn create_car_shader(&self,desc:wgpu::ShaderModuleDescriptor<'_>)->wgpu::ShaderModule{
        #[cfg(not(target_arch="wasm32"))]
        if self.car_environment.as_ref().is_some_and(|e|e.probe.is_some()){
            let mut desc=desc;
            desc.source=match desc.source{wgpu::ShaderSource::Wgsl(source)=>wgpu::ShaderSource::Wgsl(match crate::shadow_quality::adapt_for_device(source,self.shadow_quality().soft,&self.device).and_then(crate::car_probe::installed_shader){Ok(s)=>s,Err(error)=>std::borrow::Cow::Owned(format!("// Source probe refused: {error:#}\n@fragment fn source_probe_refused()->@location(0) vec4<f32>{{return SOURCE_PROBE_PREPARATION_REFUSED;}}"))}),other=>other};
            return crate::portable_depth::create(&self.device,desc);
        }
        crate::portable_depth::create_with_quality(&self.device,desc,self.shadow_quality())
    }

    /// Cold, at startup and after GPU recovery, BEFORE any car family and the
    /// facade displays: prepares the canonical strips (with their mips) once.
    /// `None` keeps the stand-in (Source "no strips: the made-up street
    /// stays"). Refused once a family has embedded the stand-in.
    pub async fn prepare_car_environment(
        &mut self,
        displays: Option<&CanonicalDisplayTextures>,
    ) -> Result<()> {
        let Some(displays) = displays else {
            return Ok(());
        };
        ensure!(
            self.tram_service.is_none()
                && self.funicular.is_none()
                && self.ambulance_service.is_none()
                && self.fire_service.is_none()
                && self.heavy_road.is_none()
                && self.bus_service.is_none()
                && self.city_cycles.is_none()
                && self.near_city_cars.is_none()
                && self.police_cars.is_none()
                && self.formed_sedan.is_none()
                && self.formed_coupe.is_none()
                && self.native_display.is_none(),
            "prepare the car environment before the car families and displays"
        );
        ensure!(
            self.car_environment.as_ref().is_some_and(|e| !e.strips),
            "car environment strips already prepared"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        ensure!(
            self.device.limits().max_texture_dimension_2d >= 1024,
            "car strips texture dimension"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let strips_picture=self.picture(displays.strips(),[1024,896],true)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let texture = strips_picture.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb);
        let ready = CarEnvironment::new(&self.device, &self.lighting_owner, texture, true,
            #[cfg(not(target_arch="wasm32"))]
            self.car_environment.as_ref().unwrap().probe_sampling(),
        );
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &self.lighting_owner,
            Duration::from_secs(30),
            "Source car strips preparation",
        )
        .await?;
        let validation = validation.await;
        let oom = oom.await;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "car strips preparation {validation:?} {oom:?}"
        );
        // Old (stand-in) and new are both alive only for this swap: 4 B + 16 B.
        self.car_environment = Some(ready);
        Ok(())
    }
    pub(crate) fn car_environment(&self) -> Result<&CarEnvironment> {
        let e = self
            .car_environment
            .as_ref()
            .context("car environment absent")?;
        e.check(&self.lighting_owner)?;
        Ok(e)
    }
    /// Once per picture (live and photo), before drawing: 16 B, written only
    /// when it changes.
    pub fn stage_car_environment(&mut self, frame: EnvironmentFrame) -> Result<()> {
        self.device_loss.check_owner(&self.lighting_owner)?;
        let e = self
            .car_environment
            .as_mut()
            .context("car environment absent")?;
        let uniform = frame.uniform(e.strips)?;
        if e.last != Some(uniform) {
            self.queue
                .write_buffer(&e.uniform, 0, bytemuck::bytes_of(&uniform));
            e.last = Some(uniform);
            e.uploads += 1;
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += frame::UNIFORM_BYTES;
                u.1 += 1;
            }
        }
        Ok(())
    }
    pub fn car_environment_status(&self) -> Option<Status> {
        self.car_environment.as_ref().map(|e| Status {
            sedan_sky_reflection:self.formed_sedan.as_ref().is_some_and(|s|s.ready.sky_reflection()),
            coupe_sky_reflection:self.formed_coupe.as_ref().is_some_and(|s|s.ready.source_profile()==crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost),
            strips_loaded: e.strips,
            shared_with_displays: e.shared_with_displays,
            bus_consumer:self.bus_service.as_ref().is_some_and(|b|b.check(self).is_ok()),
            heavy_consumer:self.heavy_road.as_ref().is_some_and(|b|b.check(self).is_ok()),
            medical_consumer:self.ambulance_service.as_ref().is_some_and(|b|b.check(self).is_ok()),
            fire_consumer:self.fire_service.as_ref().is_some_and(|b|b.check(self).is_ok()),
            control: e.last.map_or([0.; 4], |u| u.control),
            staged: e.last.is_some(),
            uploads: e.uploads,
            texture_bytes: e.texture_bytes(),
            buffer_bytes: e.buffer_bytes(),
        })
    }
    pub(crate) fn mark_car_strips_shared(&mut self) {
        if let Some(e) = &mut self.car_environment {
            e.shared_with_displays = e.strips;
        }
    }
    pub fn retained_car_environment_buffer_bytes(&self) -> u64 {
        self.car_environment
            .as_ref()
            .map_or(0, CarEnvironment::buffer_bytes)
    }
    pub fn retained_car_environment_texture_bytes(&self) -> u64 {
        self.car_environment
            .as_ref()
            .map_or(0, CarEnvironment::texture_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::frame::*;
    use crate::source_scene::SourceProfile;
    fn validate(name: &str, source: &str) -> wgpu::naga::Module {
        let module=validate_variant(name,source);
        #[cfg(not(target_arch="wasm32"))]
        validate_variant(name,&crate::car_probe::installed_shader(source.into()).unwrap());
        module
    }
    fn validate_variant(name:&str,source:&str)->wgpu::naga::Module {
        use wgpu::naga::{self,back::glsl};
        let module = wgpu::naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        let info=wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            if source.contains("BEGIN_NATIVE_CAR_PROBE"){wgpu::naga::valid::Capabilities::CUBE_ARRAY_TEXTURES}else{wgpu::naga::valid::Capabilities::empty()},
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        for entry in &module.entry_points {
            let (active,info)=naga::back::pipeline_constants::process_overrides(&module,&info,Some((entry.stage,&entry.name)),&Default::default()).unwrap();
            let options=glsl::Options{version:if source.contains("texture_cube_array"){glsl::Version::Desktop(430)}else{glsl::Version::Embedded{version:310,is_webgl:false}},..Default::default()};
            let pipeline=glsl::PipelineOptions{shader_stage:entry.stage,entry_point:entry.name.clone(),multiview:None};
            glsl::Writer::new(&mut String::new(),&active,&info,&options,&pipeline,Default::default()).unwrap_or_else(|e|panic!("{name}/{} GLSL setup: {e:?}",entry.name)).write().unwrap_or_else(|e|panic!("{name}/{} GLSL: {e:?}",entry.name));
        }
        module
    }
    /// Group 2 bindings 8, 9, 10 exist and the fragment stage reads them.
    fn reads_environment(name: &str, source: &str) {
        let module = validate(name, source);
        for b in super::BINDINGS {
            assert!(
                module.global_variables.iter().any(|(_, g)| g
                    .binding
                    .as_ref()
                    .is_some_and(|r| r.group == 2 && r.binding == b)),
                "{name}: group 2 binding {b}"
            );
        }
        assert!(source.contains("car_coat("), "{name}: carCoat");
        #[cfg(not(target_arch="wasm32"))]
        {
            let active = crate::car_probe::installed_shader(source.into()).unwrap();
            assert_eq!(
                active.contains(include_str!("car_probe/lamps.wgsl")),
                module.global_variables.iter().any(|(_, g)| g.name.as_deref() == Some("lamp_close")),
                "{name}: reflect close lamps only where the depth atlas is bound"
            );
            for (at, _) in active.match_indices("car_coat(").filter(|(at, _)| !active[..*at].ends_with("fn ")) {
                let call = active[at..].split(';').next().unwrap();
                assert!(call.contains(",in.world)") || call.contains(",i.world)"), "{name}: probe skipped {call}");
            }
        }
        if matches!(name,"near"|"coupe"|"original hatch") {
            assert!(source.contains("@invariant @builtin(position) clip:"),"{name}: preserve composed door depth on GPU");
            assert!(source.contains("out.clip=(camera.view_projection*car.model)*vec4(p,1.);"),"{name}: stable authored projection");
            assert!(source.contains("out.wear_local=position;out.wear_original=color;"),"{name}: unmodified Source wear attributes");
            assert!(source.contains("p+=dent_move(p,"),"{name}: actual dents still precede local projection");
        }
        let glow = match name {
            "near" | "original hatch" => Some("input.color*max(input.lit,0.)*1.6"),
            "coupe" => Some("i.color*max(i.lit,0.)*1.6"),
            "Bike/Moto" => Some("in.color*max(in.lit,0.)*1.6"),
            _ => None,
        };
        if let Some(term) = glow {
            assert_eq!(source.matches(term).count(), 1, "{name}: emit tinted lamps once before wear");
        }
        if source.contains("fn source_lamp_light(") {
            let (raw, diffuse, coat) = match name {
                "coupe" => ("lamps=source_lamp_base(i.world,n,true,false)", "c*source_lamp_diffuse(lamps,n)", "car_coat(c,n,v,lamps,"),
                "sedan" => ("lamp=source_lamp_base(i.world,n,true,false)", "c*source_lamp_diffuse(lamp,n)", "car_coat(c,n,v,lamp,"),
                "far" => ("lamps=source_lamp_base(in.world,n,true,false)", "c*source_lamp_diffuse(lamps,n)", "car_coat(c,n,v,lamps,"),
                "near" | "Bike/Moto" | "original hatch" => ("lamps=source_lamp_base(in.world,n,true,false)", "color*source_lamp_diffuse(lamps,n)", "car_coat(color,n,v,lamps,"),
                _ => ("lamps=source_lamp_base(w,n,true,false)", "c*source_lamp_diffuse(lamps,n)", "car_coat(colour,n,v,illumination.lamps,"),
            };
            for term in [raw, diffuse, coat] {
                assert!(source.contains(term), "{name}: missing vehicle lamp term {term}");
            }
        }
        if name=="coupe"{assert_eq!(source.matches("out.finish=round(fract(painted)*16.);").count(),1,"actual Coupe finish varying");}
    }
    #[test]
    fn marine_hulls_light_navigation_lenses_from_the_unworn_colour() {
        use sop_world::models::ferry_service::{Glass, Material, Wear};
        let material = Material {
            glass: Glass { colour_linear:[0.1;3], opacity:0.3, specular_linear:[0.4;3],
                shininess:75., depth_write:false, double_side:true },
            wear: Wear { foot:0.9, grime:0.75, streaks:0.35, dust:0.45, mottle:0.08, glass:true },
        };
        for (name, body) in [("ferry", include_str!("ferry_service.wgsl")),
                             ("boat", include_str!("river_boats.wgsl"))] {
            let code = crate::ferry_service::shader_material(&material,body).unwrap();
            assert!(code.contains("let face=transport_face(i.world,n)"));
            assert!(code.contains("i.c*1.6,i.glow>1.5)*lamp_frame.control.y"));
            validate(name, &code);
        }
    }
    #[test]
    fn rail_glazing_samples_source_area_one_and_native_probe() {
        for (name, source) in [("tram", crate::tram_service::shader().unwrap()),
                               ("funicular", crate::funicular::shader().unwrap())] {
            assert!(source.contains("car_street_soft(reflect(-v,n),1.,0.)"));
            assert!(source.contains("frame_normal=transport_face(i.world,n)"));
            assert!(source.contains("!transport_glass(i.c)"));
            assert!(source.contains("lit+=i.c*(i.glow*lamp_frame.control.y"));
            assert!(source.contains("dot(i.c,vec3(.3,.59,.11))<.03"));
            validate(name, &source);
            #[cfg(not(target_arch="wasm32"))]
            {
                let active = crate::car_probe::installed_shader(source.into()).unwrap();
                assert!(active.contains("car_street_soft(reflect(-v,n),1.,0.,i.world)"));
                assert!(active.contains("source_car_probe(c0,r,world)"));
            }
        }
    }

    #[test]
    fn every_production_car_family_reads_the_environment_and_validates() {
        for profile in [
            SourceProfile::BaseLightingNoPost,
            SourceProfile::BaseLightingAtmosphereNoPost,
        ] {
            // Near and police banks (one shader), formed Coupe, formed Sedan.
            let far = if profile == SourceProfile::BaseLightingAtmosphereNoPost {
                crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)
            } else {
                crate::source_shaders::shader(crate::source_shaders::Family::World)
            };
            reads_environment("far", &crate::city_cars::impacts::shader(far.unwrap()).unwrap());
            reads_environment("near", &crate::city_cars::near::shader(Some(profile)).unwrap());
            reads_environment("coupe", &crate::formed_coupe::shader(profile).unwrap());
            reads_environment("sedan", &crate::formed_sedan::shader(profile));
            reads_environment("Bike/Moto", &crate::city_cycles::shader(Some(profile)).unwrap());
            for(name,source)in[("Bus/Minibus",crate::bus_service::shader().unwrap()),("Truck/Artic/Garbage",crate::heavy_road::shader().unwrap()),("Medical",crate::ambulance_service::shader().unwrap()),("Fire",crate::fire_service::shader().unwrap())]{reads_environment(name,&source);}
            // The Original Hatch, exactly as SourceScene assembles it.
            let family = if profile == SourceProfile::BaseLightingAtmosphereNoPost {
                crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::Hatch)
            } else {
                crate::source_shaders::shader(crate::source_shaders::Family::Hatch)
            }
            .unwrap();
            let original = crate::hatch::original_body_shader(&family, true).unwrap();
            reads_environment("original hatch", &original);
            // Lamp light enters the coat only where the profile has it.
            assert_eq!(
                original.contains("car_coat(color,n,v,lamps,"),
                profile == SourceProfile::BaseLightingAtmosphereNoPost
            );
        }
        // The native (non-Source) profile is untouched.
        assert!(!crate::city_cars::near::shader(None).unwrap().contains("car_environment"));
    }
    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn source_probe_keeps_cadence_roles_warmup_and_namespace_ownership(){
      crate::car_probe::assert_source_rules();
      let base=super::CarEnvironment::owner_layout_entries(&[],false);assert_eq!(base.len(),3);assert!(base.iter().all(|e|super::BINDINGS.contains(&e.binding)));
      let capable=super::CarEnvironment::owner_layout_entries(&[],true);assert_eq!(capable.len(),6);assert!(capable.iter().any(|e|matches!(e.ty,wgpu::BindingType::Texture{view_dimension:wgpu::TextureViewDimension::CubeArray,..})));
    }
    #[test]
    fn kinds_of_area_follow_reflections_ts() {
        let c = [100., -50.];
        assert_eq!(kind_at(0., 0., Some("Malá Strana"), true, c), RIVER);
        assert_eq!(kind_at(0., 0., Some("Malá Strana"), false, c), OLDTOWN);
        assert_eq!(kind_at(0., 0., Some("Smíchov"), false, c), TENEMENTS);
        assert_eq!(kind_at(0., 0., Some("Černý Most"), false, c), 2);
        assert_eq!(kind_at(0., 0., Some("Troja"), false, c), VILLAS);
        // Another district within 8 km of the centre: villas; further: country.
        assert_eq!(kind_at(7000., -50., Some("Unlisted"), false, c), VILLAS);
        assert_eq!(kind_at(9000., -50., Some("Unlisted"), false, c), COUNTRY);
        // No district (or Source's falsy empty name): country, however near.
        assert_eq!(kind_at(100., -50., None, false, c), COUNTRY);
        assert_eq!(kind_at(100., -50., Some(""), false, c), COUNTRY);
        assert_eq!(KINDS[RIVER as usize], "river");
        assert_eq!(KINDS[COUNTRY as usize], "country");
    }
    #[test]
    fn area_packing_and_the_25_m_reuse_follow_car_ts() {
        let mut deferred=AreaCache::deferred();
        assert_eq!(deferred.retained_bytes(),size_of::<AreaCache>());
        assert!(deferred.area(7,0.,0.,|_,_|COUNTRY).is_err(),"unfunded cache cannot allocate on lookup");
        assert_eq!(pack_area(16 + 32 + 3, 4).unwrap(), 51 + 4 * 256);
        assert_eq!(unpack_area(51 + 4 * 256), (51, 4));
        assert!(pack_area(256, 0).is_err() && pack_area(0, 7).is_err());
        assert_eq!(PACKED_LIMIT, 1792);
        let mut cache = AreaCache::new().unwrap();
        cache.begin();
        let mut looks = 0;
        let mut at = |cache: &mut AreaCache, x: f64, y: f64, k: u8| {
            cache
                .area(7, x, y, |_, _| {
                    looks += 1;
                    k
                })
                .unwrap()
        };
        assert_eq!(at(&mut cache, 0., 0., 1), 1);
        // Within 25 m (Manhattan) the kept kind stands, whatever is there now.
        assert_eq!(at(&mut cache, 12., 12.9, 4), 1);
        // From 25 m it is looked up again, where the body is now.
        assert_eq!(at(&mut cache, 12., 13., 4), 4);
        assert_eq!(at(&mut cache, 20., 13., 6), 4);
        drop(at);
        assert_eq!(looks, 2);
        assert_eq!(cache.stats().bodies, 1);
    }
    #[test]
    fn area_cursor_preserves_reordered_slots_recycling_and_eviction() {
        let mut c = AreaCache::deferred();
        c.reserve_capacity(4).unwrap();
        let recycled = 2 + (1_u64 << 32);
        c.begin();
        for n in 1..=4 {
            c.area(n, 0., 0., |_, _| n as u8).unwrap();
        }
        c.begin();
        assert_eq!(c.area(1, 0., 0., |_, _| panic!()).unwrap(), 1);
        assert_eq!(c.area(recycled, 0., 0., |_, _| 5).unwrap(), 5);
        assert_eq!(c.kind_of(2), None);
        for n in [4, 3, 4, recycled] {
            assert_eq!(c.area(n, 0., 0., |_, _| panic!()).unwrap(), if n == recycled { 5 } else { n as u8 });
        }
        assert_eq!((c.stats().looked_up, c.stats().reused), (1, 5));
        assert!(c.area(6, 0., 0., |_, _| 1).is_err());
    }
    #[test]
    fn district_lookup_is_districts_ts_even_odd() {
        let square = District {
            name: "Josefov".into(),
            bounds: [0., 0., 10., 10.],
            rings: vec![vec![0., 0., 10., 0., 10., 10., 0., 10.], vec![4., 4., 6., 4., 6., 6., 4., 6.]],
        };
        let d = Districts::new(vec![square]).unwrap();
        assert_eq!(d.at(1., 1.), Some("Josefov"));
        assert_eq!(d.at(5., 5.), None, "a hole is outside");
        assert_eq!(d.at(11., 5.), None);
        assert!(Districts::new(vec![District { name: "x".into(), bounds: [0.; 4], rings: vec![vec![0., 0.]] }]).is_err());
    }
    #[test]
    fn environment_uniform_is_strips_on_street_wet_snow() {
        let f = EnvironmentFrame { strips_wanted: true, street_view: true, wet: 0.5, snow: 0.25 };
        assert_eq!(f.uniform(true).unwrap().control, [1., 1., 0.5, 0.25]);
        assert_eq!(f.uniform(false).unwrap().control[0], 0., "not loaded: the made-up street");
        assert!(EnvironmentFrame { wet: f32::NAN, ..f }.uniform(true).is_err());
        assert_eq!(UNIFORM_BYTES, 16);
    }
    #[test]
    fn native_service_materials_keep_the_existing_resource_union_and_pose_abis() {
        use wgpu::naga;
        for(name,source,pose,bytes)in[
            ("Bus/Minibus",crate::bus_service::shader().unwrap(),"BusPose",crate::bus_service::POSE_BYTES),
            ("Truck/Artic/Garbage",crate::heavy_road::shader().unwrap(),"HeavyPose",crate::heavy_road::POSE_BYTES),
            ("Medical",crate::ambulance_service::shader().unwrap(),"MedicalPose",crate::ambulance_service::POSE_BYTES),
            ("Fire",crate::fire_service::shader().unwrap(),"FirePose",crate::fire_service::POSE_BYTES),
        ]{
            let module=validate(name,&source);
            let info=naga::valid::Validator::new(naga::valid::ValidationFlags::all(),naga::valid::Capabilities::empty()).validate(&module).unwrap();
            let (_,ty)=module.types.iter().find(|(_,t)|t.name.as_deref()==Some(pose)).unwrap();
            let naga::TypeInner::Struct{span,..}=ty.inner else{panic!("service pose ABI");};
            assert_eq!(span,bytes as u32);
            // Native Vulkan/Metal/DX12 support the original depth textureLoad.
            // Reflect their actual active WGSL resources, not an unused Desktop
            // GLSL export. The real browser GL2 transport has its own gate.
            let mut images=std::collections::BTreeSet::new();
            let mut samplers=std::collections::BTreeSet::new();
            for (index,entry) in module.entry_points.iter().enumerate(){
                let active=info.get_entry_point(index);
                let (mut image_count,mut sampler_count)=(0,0);
                for (handle,global) in module.global_variables.iter(){
                    if active[handle].is_empty(){continue;}
                    let binding=global.binding.as_ref().map(|b|(b.group,b.binding));
                    match module.types[global.ty].inner {
                        naga::TypeInner::Image{class:naga::ImageClass::Storage{..},..}=>{},
                        naga::TypeInner::Image{..}=>{image_count+=1;images.insert(binding.unwrap());},
                        naga::TypeInner::Sampler{..}=>{sampler_count+=1;samplers.insert(binding.unwrap());},
                        _=>{},
                    }
                }
                assert!(image_count<=16&&sampler_count<=16,"{name} {:?}/{} active resources",entry.stage,entry.name);
            }
            eprintln!("{name}: Native active images={} samplers={}",images.len(),samplers.len());
            assert!(images.len()<=16&&samplers.len()<=16,"{name}: existing Native resource union");
        }
        assert_eq!(crate::bus_service::ENVIRONMENT_CPU_BYTES+crate::heavy_road::ENVIRONMENT_CPU_BYTES+crate::ambulance_service::ENVIRONMENT_CPU_BYTES+crate::fire_service::ENVIRONMENT_CPU_BYTES,64);
    }
}
