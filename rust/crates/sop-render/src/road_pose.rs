//! Lossless transport for the existing immutable road pose ABIs. This changes
//! only GPU backing on storage-less portable devices, never model or motion.
use crate::{Renderer, capabilities::Profile};
use anyhow::{Context, Result, ensure};
pub(crate) mod avatar;
pub(crate) const WIDTH: u32 = 256;
const ROW_BYTES: usize = WIDTH as usize * 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Storage,
    UintTexture,
}
impl Mode {
    pub fn storage_available(l: &wgpu::Limits) -> bool {
        l.max_storage_buffers_per_shader_stage >= 3
            && l.max_storage_buffer_binding_size
                >= (crate::bus_service::MAX_INSTANCES * crate::bus_service::POSE_BYTES) as u64
    }
    pub fn for_renderer(r: &Renderer) -> Self {
        if r.capabilities.profile == Profile::PortableSourceRoad
            && !Self::storage_available(&r.device.limits())
        {
            Self::UintTexture
        } else {
            Self::Storage
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Storage => "storage",
            Self::UintTexture => "rgba32uint",
        }
    }
    pub fn entry(self, binding: u32, bytes: u64) -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: match self {
                Self::Storage => wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(bytes),
                },
                Self::UintTexture => wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            },
            count: None,
        }
    }
}
pub(crate) fn validate_adapter(adapter: &wgpu::Adapter) -> Result<()> {
    let l = adapter.limits();
    let f = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba32Uint);
    ensure!(
        l.max_texture_dimension_2d >= 644
            && l.max_sampled_textures_per_shader_stage >= 16
            && f.allowed_usages
                .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST),
        "Source road Uint vertex-texture transport unavailable: dimension={} sampled={} usages={:?}",l.max_texture_dimension_2d,l.max_sampled_textures_per_shader_stage,f.allowed_usages
    );
    Ok(())
}
enum Resource {
    Storage(wgpu::Buffer),
    Texture {
        texture: wgpu::Texture,
        view: wgpu::TextureView,
    },
}
pub(crate) struct Bank {
    resource: Resource,
    bytes: u64,
}
const _: () = assert!(std::mem::size_of::<Bank>() <= 1024);
impl Bank {
    /// Original compact rows on storage devices; whole lossless texture rows
    /// on portable devices. The actual padded resident is quoted before alloc.
    pub fn padded_bytes(bytes:u64,mode:Mode)->Result<u64>{
        ensure!(bytes>0&&bytes.is_multiple_of(16),"actual road packet vec4 rows");
        if mode==Mode::Storage{Ok(bytes)}else{
            bytes.checked_add(ROW_BYTES as u64-1).map(|n|n/ROW_BYTES as u64*ROW_BYTES as u64).ok_or_else(||anyhow::anyhow!("road packet row padding overflow"))
        }
    }
    pub fn new_padded(device:&wgpu::Device,label:&str,bytes:u64,mode:Mode)->Result<Self>{
        let resident=Self::padded_bytes(bytes,mode)?;
        if mode==Mode::UintTexture{return Self::new(device,label,resident,mode);}
        ensure!(resident<=device.limits().max_buffer_size&&resident<=device.limits().max_storage_buffer_binding_size,"actual packet storage limits");
        Ok(Self::from_storage(device.create_buffer(&wgpu::BufferDescriptor{label:Some(label),size:resident,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false})))
    }
    pub fn from_storage(buffer:wgpu::Buffer)->Self{Self{bytes:buffer.size(),resource:Resource::Storage(buffer)}}
    pub fn new(device: &wgpu::Device, label: &str, bytes: u64, mode: Mode) -> Result<Self> {
        ensure!(
            bytes > 0 && bytes.is_multiple_of(ROW_BYTES as u64),
            "road pose whole fixed-capacity rows"
        );
        let resource = match mode {
            Mode::Storage => Resource::Storage(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })),
            Mode::UintTexture => {
                let height = u32::try_from(bytes / ROW_BYTES as u64)?;
                ensure!(
                    height <= device.limits().max_texture_dimension_2d,
                    "road pose texture dimensions"
                );
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: WIDTH,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba32Uint,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = texture.create_view(&Default::default());
                Resource::Texture { texture, view }
            }
        };
        Ok(Self { resource, bytes })
    }
    pub fn binding(&self) -> wgpu::BindingResource<'_> {
        match &self.resource {
            Resource::Storage(b) => b.as_entire_binding(),
            Resource::Texture { view, .. } => wgpu::BindingResource::TextureView(view),
        }
    }
    pub fn buffer_bytes(&self) -> u64 {
        if matches!(self.resource, Resource::Storage(_)) {
            self.bytes
        } else {
            0
        }
    }
    pub fn texture_bytes(&self) -> u64 {
        self.bytes - self.buffer_bytes()
    }
    /// Existing typed staging is already bounded/validated before publication.
    /// At most a full-row prefix and one partial row; no image repack/copy Vec.
    pub fn write(&self, queue: &wgpu::Queue, data: &[u8]) -> u64 {
        assert!(data.len() as u64 <= self.bytes && data.len().is_multiple_of(16));
        if data.is_empty() {
            return 0;
        }
        match &self.resource {
            Resource::Storage(b) => {
                queue.write_buffer(b, 0, data);
                1
            }
            Resource::Texture { texture, .. } => {
                let full = data.len() / ROW_BYTES;
                let tail = data.len() % ROW_BYTES;
                let mut calls = 0;
                if full > 0 {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &data[..full * ROW_BYTES],
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(ROW_BYTES as u32),
                            rows_per_image: None,
                        },
                        wgpu::Extent3d {
                            width: WIDTH,
                            height: full as u32,
                            depth_or_array_layers: 1,
                        },
                    );
                    calls += 1;
                }
                if tail > 0 {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: 0,
                                y: full as u32,
                                z: 0,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        &data[full * ROW_BYTES..],
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: None,
                            rows_per_image: None,
                        },
                        wgpu::Extent3d {
                            width: (tail / 16) as u32,
                            height: 1,
                            depth_or_array_layers: 1,
                        },
                    );
                    calls += 1;
                }
                calls
            }
        }
    }
}
pub(crate) fn replace_one(s: &mut String, old: &str, new: &str) -> Result<()> {
    ensure!(
        s.matches(old).count() == 1,
        "road pose shader declaration moved: {old}"
    );
    *s = s.replacen(old, new, 1);
    Ok(())
}
fn vec_load(name: &str) -> String {
    format!(
        "fn {name}_word(at:u32)->vec4<f32>{{return bitcast<vec4<f32>>(textureLoad({name}_texture,vec2<i32>(i32(at%256u),i32(at/256u)),0));}}\n"
    )
}
fn load(name: &str, offset: usize) -> String {
    format!("{name}_word(base+{offset}u)")
}
fn matrix(name: &str) -> String {
    format!(
        "mat4x4<f32>({})",
        (0..4).map(|i| load(name, i)).collect::<Vec<_>>().join(",")
    )
}
fn dent_rows(name: &str, start: usize) -> String {
    format!(
        "DentRows(array<vec4<f32>,16>({}))",
        (start..start + 16)
            .map(|i| load(name, i))
            .collect::<Vec<_>>()
            .join(",")
    )
}
fn typed_loader(name: &str, kind: &str, stride: usize, fields: Vec<String>) -> String {
    format!(
        "{}fn {name}(index:u32)->{kind}{{let base=index*{stride}u;return {kind}({});}}\n",
        vec_load(name),
        fields.join(",")
    )
}
pub(crate) fn tram(mut s:String,mode:Mode)->Result<String>{
    if mode==Mode::Storage{return Ok(s);}
    replace_one(&mut s,"@group(1) @binding(0) var<storage,read> tram_poses:array<TramPose>;","@group(1) @binding(0) var road_tram_texture:texture_2d<u32>;")?;
    replace_one(&mut s,"tram_poses[i]","road_tram(i)")?;
    // Word 4 is mixed. Preserve the integer caption directly, even for
    // values such as 0xff800000 which would not survive float math.
    s.push_str(&vec_load("road_tram"));
    s.push_str(&format!(
        "fn road_tram(index:u32)->TramPose{{let base=index*6u;let k=base+4u;
        let c=textureLoad(road_tram_texture,vec2i(i32(k%256u),i32(k/256u)),0);
        return TramPose({},bitcast<f32>(c.x),c.y,c.z,bitcast<f32>(c.w),{});}}\n",
        matrix("road_tram"), load("road_tram",5)
    ));
    Ok(s)
}
pub(crate) fn dent_reads(s: &mut String, prefix: &str, name: &str) -> Result<()> {
    for (row, expected) in [("1", 2), ("i*2u", 1), ("i*2u+1u", 1), ("2u*j", 1), ("2u*j+1u", 1)] {
        let old = format!("{prefix}.rows[{row}]");
        ensure!(
            s.matches(&old).count() == expected,
            "Source dent row reads moved: {old}"
        );
        *s = s.replace(
            &old,
            &format!("{name}(instance,{})", if row == "1" { "1u" } else { row }),
        );
    }
    ensure!(!s.contains(prefix), "unhandled actual Source dent row read");
    Ok(())
}
pub(crate) fn near(mut s: String, mode: Mode) -> Result<String> {
    if mode == Mode::Storage {
        return Ok(s);
    }
    for (old, new) in [
        (
            "@group(1) @binding(0) var<storage,read> cars:array<Hatch>;",
            "@group(1) @binding(0) var road_car_texture:texture_2d<u32>;",
        ),
        (
            "@group(1) @binding(1) var<storage,read> actual_wheels_bank:array<ExternalWheels>;",
            "@group(1) @binding(1) var road_wheels_texture:texture_2d<u32>;",
        ),
        (
            "@group(1) @binding(2) var<storage,read> dents_bank:array<DentRows>;",
            "@group(1) @binding(2) var road_dents_texture:texture_2d<u32>;",
        ),
    ] {
        replace_one(&mut s, old, new)?;
    }
    ensure!(
        s.contains("cars[instance]")
            && s.contains("actual_wheels_bank[instance]")
            && s.contains("dents_bank[instance]"),
        "road near shader reads moved"
    );
    dent_reads(&mut s, "dents_bank[instance]", "road_dent")?;
    s = s
        .replace("cars[instance]", "road_car(instance)")
        .replace("actual_wheels_bank[instance]", "road_wheels(instance)");
    let mut fields = vec![matrix("road_car")];
    fields.extend((4..9).map(|i| load("road_car", i)));
    s.push_str(&typed_loader("road_car", "Hatch", 9, fields));
    s.push_str(&typed_loader(
        "road_wheels",
        "ExternalWheels",
        4,
        vec![format!(
            "array<vec4<f32>,4>({})",
            (0..4)
                .map(|i| load("road_wheels", i))
                .collect::<Vec<_>>()
                .join(",")
        )],
    ));
    s.push_str(&format!(
        "{}fn road_dent(index:u32,row:u32)->vec4<f32>{{return road_dents_word(index*16u+row);}}\n",
        vec_load("road_dents")
    ));
    Ok(s)
}
/// The real Police appendix shares the ordinary Hatch/wheel/dent ABI. Only
/// its four original integer beacon words need an additional lossless reader.
pub(crate) fn police(s: String, mode: Mode, beacons: bool) -> Result<String> {
    // The beacon entries use only the SAME accepted model matrix and lamp row.
    // Do not inherit body paint/environment/wheel/dent shader declarations on
    // GLES: their actual material layout would exceed the combined image limit.
    let mut s = if mode == Mode::UintTexture && beacons {
        let authored = include_str!("../../../shaders/hatch.wgsl");
        let start = authored.find("struct Camera").context("Police actual Camera ABI")?;
        let end = authored.find("@group(1)").context("Police actual Hatch ABI")?;
        let appendix = s.find("struct PoliceBeacon").context("Police actual beacon appendix")?;
        ensure!(s.matches("struct PoliceBeacon").count() == 1, "Police beacon appendix identity");
        let fog = if s.contains("var<uniform> source_atmosphere:") {
            crate::source_shaders::fog_bindings()
        } else { String::new() };
        let mut out = format!("{}\n{fog}\n@group(1) @binding(0) var road_car_texture:texture_2d<u32>;\n{}", &authored[start..end], &s[appendix..]);
        let mut fields = vec![matrix("road_car")];
        fields.extend((4..9).map(|i| load("road_car", i)));
        out.push_str(&typed_loader("road_car", "Hatch", 9, fields));
        out
    } else { near(s, mode)? };
    if mode == Mode::Storage || !beacons {
        return Ok(s);
    }
    replace_one(
        &mut s,
        "@group(1) @binding(3) var<storage,read> police_beacons:array<PoliceBeacon>;",
        "@group(1) @binding(3) var road_police_beacon_texture:texture_2d<u32>;",
    )?;
    ensure!(s.matches("cars[police_beacons[i].pose]").count() == 3
        && s.matches("police_beacons[i]").count() == 7,
        "actual Police beacon pose/bar reads moved");
    s = s.replace("cars[police_beacons[i].pose]", "road_car(road_police_beacon(i).pose)")
        .replace("police_beacons[i]", "road_police_beacon(i)");
    s.push_str("\nfn road_police_beacon(index:u32)->PoliceBeacon{let word=textureLoad(road_police_beacon_texture,vec2<i32>(i32(index%256u),i32(index/256u)),0);return PoliceBeacon(word.x,word.y,word.zw);}\n");
    Ok(s)
}
pub(crate) fn air(mut s:String,mode:Mode,effects:bool)->Result<String>{
    if mode==Mode::Storage{return Ok(s);}
    let (name,kind,stride,fields,reads)=if effects{
        ("road_air_fx","PoliceFx",11,{
            let mut fields=vec![matrix("road_air_fx"),format!("mat4x4<f32>({})",(4..8).map(|i|load("road_air_fx",i)).collect::<Vec<_>>().join(","))];
            fields.extend((8..11).map(|i|load("road_air_fx",i)));fields
        },["fx[i]","fx[i.row]"])
    }else{
        ("road_air","AirPose",12,{
            let mut fields=vec![matrix("road_air"),format!("mat4x4<f32>({})",(4..8).map(|i|load("road_air",i)).collect::<Vec<_>>().join(","))];
            fields.extend((8..12).map(|i|load("road_air",i)));fields
        },["air[i]","air[i.row]"])
    };
    let bank=if effects{"fx"}else{"air"};
    // The authored Air declaration separates the variable token; FX does not.
    let separator=if effects{""}else{" "};
    replace_one(&mut s,&format!("@group(1)@binding(0)var<storage,read>{separator}{bank}:array<{kind}>;"),&format!("@group(1)@binding(0)var {name}_texture:texture_2d<u32>;"))?;
    for (old,index) in reads.into_iter().zip(["i","i.row"]){
        ensure!(s.matches(old).count()==1,"actual Source aircraft row read moved: {old}");
        s=s.replacen(old,&format!("{name}({index})"),1);
    }
    s.push_str(&typed_loader(name,kind,stride,fields));Ok(s)
}
pub(crate) fn sedan(mut s: String, mode: Mode) -> Result<String> {
    if mode == Mode::Storage {
        return Ok(s);
    }
    replace_one(
        &mut s,
        "@group(1) @binding(0) var<storage,read> cars:array<Pose>;",
        "@group(1) @binding(0) var road_sedan_texture:texture_2d<u32>;",
    )?;
    ensure!(
        s.contains("cars[index]") && s.contains("cars[instance]"),
        "road Sedan shader reads moved"
    );
    dent_reads(&mut s, "cars[instance].blows", "road_sedan_dent")?;
    s = s.replace("cars[index]", "road_sedan(index)");
    let mut fields = vec![matrix("road_sedan")];
    fields.extend((4..10).map(|i| load("road_sedan", i)));
    fields.push(dent_rows("road_sedan", 10));
    s.push_str(&typed_loader("road_sedan", "Pose", 26, fields));
    s.push_str("fn road_sedan_dent(index:u32,row:u32)->vec4<f32>{return road_sedan_word(index*26u+10u+row);}\n");
    Ok(s)
}
pub(crate) fn bus(mut s: String, mode: Mode) -> Result<String> {
    if mode == Mode::Storage {
        return Ok(s);
    }
    replace_one(
        &mut s,
        "@group(1) @binding(0) var<storage,read> bus_poses:array<BusPose>;",
        "@group(1) @binding(0) var road_bus_texture:texture_2d<u32>;",
    )?;
    ensure!(
        s.contains("bus_poses[i]") && s.contains("bus_poses[instance]"),
        "road bus shader reads moved"
    );
    dent_reads(&mut s, "bus_poses[instance].blows", "road_bus_dent")?;
    s = s.replace("bus_poses[i]", "road_bus(i)");
    let mut fields = vec![matrix("road_bus")];
    fields.extend((4..7).map(|i| load("road_bus", i)));
    fields.push(dent_rows("road_bus", 7));
    s.push_str(&typed_loader("road_bus", "BusPose", 23, fields));
    s.push_str(
        "fn road_bus_dent(index:u32,row:u32)->vec4<f32>{return road_bus_word(index*23u+7u+row);}\n",
    );
    Ok(s)
}
impl Renderer {
    pub fn road_pose_transport(&self) -> &'static str {
        Mode::for_renderer(self).name()
    }
    pub fn retained_road_pose_texture_bytes(&self) -> u64 {
        self.retained_near_city_car_pose_texture_bytes()
            + self.retained_formed_sedan_pose_texture_bytes()
            + self.retained_bus_pose_texture_bytes()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_road_pose_fallback_shaders_validate_and_emit_webgl300() {
        use wgpu::naga::{self, back::glsl};
        let profile = crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost;
        let sources = [
            near(
                crate::near_city_cars::shader(None).unwrap(),
                Mode::UintTexture,
            )
            .unwrap(),
            near(
                crate::near_city_cars::shader(Some(profile)).unwrap(),
                Mode::UintTexture,
            )
            .unwrap(),
            near(
                crate::formed_coupe::shader(profile).unwrap(),
                Mode::UintTexture,
            )
            .unwrap(),
            sedan(crate::formed_sedan::shader(profile), Mode::UintTexture).unwrap(),
            bus(crate::bus_service::shader().unwrap(), Mode::UintTexture).unwrap(),
            tram(crate::tram_service::shader().unwrap(),Mode::UintTexture).unwrap(),
            crate::mist_sheets::WGSL.to_owned(),
            crate::precipitation::seed_shader(true).unwrap(),
            avatar::shader(crate::city_avatars::shader(Some(profile)).unwrap(),Mode::UintTexture).unwrap(),
        ];
        for (family, source) in ["near legacy", "near atmosphere", "formed Coupe", "formed Sedan", "Bus", "Tram", "mist sheets", "rain snow", "M013"].into_iter().zip(sources).chain([
            #[cfg(not(target_arch="wasm32"))]
            ("uniform figures",crate::simple_people::role::shader_for(Some(profile),Mode::UintTexture).unwrap()),
            ("Police aircraft",air(crate::police_air::shader().unwrap(),Mode::UintTexture,false).unwrap()),
            ("Police aircraft effects",air(crate::police_air::effect_shader().unwrap(),Mode::UintTexture,true).unwrap()),
            ("Police legacy",crate::police_cars::portable_shader(None,false).unwrap()),
            ("Police atmosphere",crate::police_cars::portable_shader(Some(profile),false).unwrap()),
            ("Police beacon legacy",crate::police_cars::portable_shader(None,true).unwrap()),
            ("Police beacon atmosphere",crate::police_cars::portable_shader(Some(profile),true).unwrap()),
            ("umbrellas vertex",crate::umbrellas::shader(true).unwrap()),
            ("spray vertex",crate::spray::vertex_shader().unwrap()),
            ("local mist volume",crate::local_mist::shader(1).unwrap()),
            ("post glow high",crate::source_post::module_source(crate::source_post::Module::HighGlow,1,crate::grade::WGSL).unwrap()),
            ("post glow output",crate::source_post::module_source(crate::source_post::Module::OutputGlow,1,crate::grade::WGSL).unwrap()),
            ("post motion high",crate::source_post::module_source(crate::source_post::Module::High,1,crate::grade::WGSL).unwrap()),
            ("post motion output",crate::source_post::module_source(crate::source_post::Module::Output,1,crate::grade::WGSL).unwrap()),
            ("post ambient high",crate::source_post::module_source(crate::source_post::Module::HighAmbient,1,crate::grade::WGSL).unwrap()),
            ("post ambient output",crate::source_post::module_source(crate::source_post::Module::OutputAmbient,1,crate::grade::WGSL).unwrap()),
            ("post GTAO",crate::source_post::module_source(crate::source_post::Module::Gtao,1,crate::grade::WGSL).unwrap()),
            ("post blur",crate::source_post::module_source(crate::source_post::Module::Blur,1,crate::grade::WGSL).unwrap()),
            ("post composite",crate::source_post::module_source(crate::source_post::Module::Composite,1,crate::grade::WGSL).unwrap()),
        ]) {
            for soft in [false,true]{
            let adapted=crate::shadow_quality::adapt(source.clone().into(),soft).unwrap_or_else(|e|panic!("{family} soft={soft} adaptation: {e:#}"));
            let source=crate::shadow_quality::portable::adapt_source(crate::portable_depth::posed(adapted),&wgpu::Limits::downlevel_webgl2_defaults()).unwrap_or_else(|e|panic!("{family} soft={soft} resource census: {e:#}")).into_owned();
            if family.starts_with("Police beacon "){
                assert!(!source.contains("@group(2)"));
                assert!(!source.contains("source_car_environment"));
                assert!(!source.contains("road_wheels_texture"));assert!(!source.contains("road_dents_texture"));
                assert!(source.contains("fn road_car(index:u32)->Hatch"));
                assert!(source.contains("fn road_police_beacon(index:u32)->PoliceBeacon"));
                let pose=crate::police_cars::pose_layout_entries(Mode::UintTexture);
                let atmosphere=crate::shared_atmosphere::layout_entries_portable();
                let groups:&[wgpu::BindGroupLayoutEntry]=if family.ends_with("atmosphere"){&atmosphere}else{&[]};
                crate::shadow_quality::portable::layout_limits(&wgpu::Limits::downlevel_webgl2_defaults(),&[&crate::camera_layout_entries(),&pose,&[],groups]).unwrap();
                assert_eq!(pose.len(),4);assert_eq!(pose[3].binding,3);
            }
            if family=="Police atmosphere"{
                let pose=crate::police_cars::pose_layout_entries(Mode::UintTexture);
                let material=crate::car_environment::CarEnvironment::owner_layout_entries(&crate::police_cars::registration_layout_entries(),#[cfg(not(target_arch="wasm32"))]false);
                let camera=crate::camera_layout_entries();let atmosphere=crate::shared_atmosphere::layout_entries_portable();
                let limits=wgpu::Limits::downlevel_webgl2_defaults();
                crate::shadow_quality::portable::layout_limits(&limits,&[&camera,&pose[..3],&material,&atmosphere]).unwrap();
                assert!(crate::shadow_quality::portable::layout_limits(&limits,&[&camera,&pose,&material,&atmosphere]).is_err(),"unused beacon image in body layout must still refuse17");
            }
            if family=="M013"{
                assert!(source.contains("city_top.w+city_bottom.w"),"Source dye-presence guard must read both original words");
                assert!(source.contains("dyed(diffuse.rgb,in.uv,city_top,city_bottom)"),"Source dye calculation must receive those same words");
            }
            assert!(!source.contains("var<storage"));
            let pose = !matches!(family,"mist sheets"|"rain snow"|"umbrellas vertex"|"spray vertex"|"local mist volume")&&!family.starts_with("post ");
            if pose { assert!(source.contains("bitcast<vec4<f32>>(textureLoad(")); }
            if family.starts_with("post ")&&!family.starts_with("post motion ")&&!family.starts_with("post ambient ")&&family!="post GTAO"{assert!(!source.contains("texture_depth"),"{family}: no unrequested motion/AO dependency");}
            assert!(!source.contains("textureLoad(lamp_close"),"{family}: posed depth load must lower");
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{family}: {}", e.emit_to_string(&source)));
            let info = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{family} WGSL validation: {e:?}"));
            let options = glsl::Options {
                version: glsl::Version::Embedded {
                    version: 300,
                    is_webgl: true,
                },
                ..Default::default()
            };
            let mut mappings = std::collections::BTreeSet::new();
            for entry in &module.entry_points {
                let mut output = String::new();
                let pipeline = glsl::PipelineOptions {
                    shader_stage: entry.stage,
                    entry_point: entry.name.clone(),
                    multiview: None,
                };
                // Match the pinned wgpu GLES backend: select/compact the actual
                // entry before reflecting the combined image/sampler union.
                let mut constants=naga::back::PipelineConstants::default();
                if module.overrides.iter().any(|(_,v)|v.name.as_deref()==Some(crate::shadow_quality::FILTER_OVERRIDE)){constants.insert(crate::shadow_quality::FILTER_OVERRIDE.into(),if soft{1.}else{0.});}
                let (active, active_info) = naga::back::pipeline_constants::process_overrides(
                    &module, &info, Some((entry.stage, &entry.name)), &constants,
                ).unwrap_or_else(|e| panic!("{family} {:?}/{} overrides: {e:?}", entry.stage, entry.name));
                let unchecked = naga::proc::BoundsCheckPolicy::Unchecked;
                let reflection = glsl::Writer::new(
                    &mut output, &active, &active_info, &options, &pipeline,
                    naga::proc::BoundsCheckPolicies {index:unchecked,buffer:unchecked,image_load:unchecked,binding_array:unchecked},
                )
                .unwrap_or_else(|e| panic!("{family} {:?}/{} GLES setup: {e:?}", entry.stage, entry.name))
                .write()
                .unwrap_or_else(|e| panic!("{family} {:?}/{} GLES write: {e:?}", entry.stage, entry.name));
                assert!(output.starts_with("#version 300 es"));
                assert!(reflection.texture_mapping.len() <= 16);
                for (name,mapping) in &reflection.texture_mapping {
                    let binding = |handle: naga::Handle<naga::GlobalVariable>| {
                        let b = active.global_variables[handle].binding.as_ref().expect("bound shader image/sampler");
                        (b.group,b.binding)
                    };
                    let resource=&active.global_variables[mapping.texture];
                    if matches!(active.types[resource.ty].inner,naga::TypeInner::Image{class:naga::ImageClass::Depth{..},..}){
                        if family.starts_with("post motion ")||family.starts_with("post ambient ")||family=="post GTAO"{
                            assert_eq!(binding(mapping.texture),if family=="post GTAO"{(0,0)}else{(0,1)},"{family}: actual Source depth binding");
                            assert!(mapping.sampler.is_none(),"{family}: texelFetch must not acquire a filtering/comparison sampler");
                            assert!(output.contains(&format!("sampler2D {name};")),"{family}: real depth, ordinary GLSL fetch interface");
                            assert!(output.contains(&format!("texelFetch({name},"))&&output.contains(").x"),"{family}: exact integer fetch/scalar component");
                        }else if family=="local mist volume"&&binding(mapping.texture)==(2,0){
                            assert!(mapping.sampler.is_none(),"volume depth must use exact raw texelFetch");
                            assert!(output.contains(&format!("sampler2D {name};"))&&output.contains(&format!("texelFetch({name},")),"volume actual stored depth interface");
                        }else if binding(mapping.texture)==(3,19){
                            assert!(mapping.sampler.is_none(),"{family}: Source blocker search must retain raw depth fetch");
                            assert!(output.contains(&format!("sampler2D {name};"))&&output.contains(&format!("texelFetch({name},")),"{family}: actual Source raw-depth alias");
                        }else if mapping.sampler.is_some(){
                            assert!(output.contains(&format!("sampler2DShadow {name};")),"{family}: unchanged Source comparison interface");
                        }
                    }
                    mappings.insert((binding(mapping.texture), mapping.sampler.map(binding)));
                }
                if entry.stage == naga::ShaderStage::Vertex && pose {
                    assert!(output.contains("texelFetch"));
                    assert!(output.contains("uintBitsToFloat"));
                }
            }
            eprintln!("{family} soft={soft}: actual GLES combined image/sampler bindings {}",mappings.len());
            assert!(
                mappings.len() <= 16,
                "{family} combined GLES image/sampler slot envelope: {}",
                mappings.len()
            );
            }
        }
    }
    #[test]
    fn fixed_whole_banks_keep_exact_bytes_and_row_crossings() {
        for (stride, count, height) in [
            (144, 1024, 36),
            (64, 1024, 16),
            (256, 1024, 64),
            (416, 1024, 104),
            (368, 7168, 644),
        ] {
            let bytes = stride * count;
            assert_eq!(bytes, ROW_BYTES * height);
            // Actual first/last record and words straddling a256-texel row.
            for row in [0, count / 2, count - 1] {
                for word in 0..stride / 4 {
                    let absolute = row * stride / 4 + word;
                    let texel = absolute / 4;
                    let lane = absolute % 4;
                    let fetched =
                        ((texel / WIDTH as usize) * WIDTH as usize + texel % WIDTH as usize) * 4
                            + lane;
                    assert_eq!(fetched, absolute);
                    assert!(fetched * 4 < bytes);
                }
            }
        }
        use crate::hatch::HatchPose;
        assert_eq!(std::mem::size_of::<HatchPose>(), 144);
        assert_eq!(std::mem::offset_of!(HatchPose, paint), 64);
        assert_eq!(std::mem::offset_of!(HatchPose, doors), 80);
        assert_eq!(std::mem::offset_of!(HatchPose, roll), 96);
        assert_eq!(std::mem::offset_of!(HatchPose, level), 112);
        assert_eq!(std::mem::offset_of!(HatchPose, shift), 128);
    }
}
