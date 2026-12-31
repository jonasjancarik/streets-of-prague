//! Retained static Source tram surface pages; no moving tram or physics owner.
crate::antialiasing::visit::fields!(Ready; pipeline,projection; owner,samples=>{owner.samples=samples;});
use anyhow::{Context, Result, ensure};
use sop_world::{
    static_tram::{Kind, Prepared},
    streaming::Ticket,
};
use std::sync::Arc;
mod overlay;
mod projection;
#[cfg(not(target_arch = "wasm32"))]
mod ground;
pub use overlay::Upload;

// Source tram finishes and certified projection seams emit double-sided
// geometry for every family. Retain the browser's existing variant bank.
#[cfg(not(target_arch="wasm32"))]
const SIDES: [bool; 1] = [false];
#[cfg(target_arch="wasm32")]
const SIDES: [bool; 2] = [false,true];
const FAMILIES: [(Kind, &str); 11] = [
    (Kind::Rail, "fs_tram_rail"),
    (Kind::Trambed, "fs_tram_gravel"),
    (Kind::DeckMosaic, "fs_tram_mosaic"),
    (Kind::DeckAsphalt, "fs_tram_asphalt"),
    (Kind::DeckKerb, "fs_tram_kerb"),
    (Kind::SurveyPavement, "fs_tram_survey_pavement"),
    (Kind::SurveyRoad, "fs_tram_survey_road"),
    (Kind::Paint, "fs_deck_paint"),
    (Kind::EndCurtain,"fs_end_curtain"),
    (Kind::PathBorder,"fs_path_border"),
    // Solid sleepers, fastenings and rails occlude one another. Only
    // the embedded rails and other surface finishes use a decal bias.
    (Kind::Tie, "fs_tram_formed"),
];

pub(crate) const PIPELINE_COUNT: usize = FAMILIES.len() * SIDES.len();
// The projected rail and gravel entries precede the surface families.
// Start the expensive wet mosaic and both gravel shaders together.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const COMPILE_ORDER: [usize; 2 + FAMILIES.len()] = [
    4, 1, 3, 12, 7, 8, 5, 9, 6, 0, 2, 11, 10,
];
// The same gravel receiver can shade both ballast and unpatterned
// railway strips. Pass a draw-constant material id without extra vertices.
fn instance(kind:Kind,level:i32)->u32 {
    match kind {
        Kind::DeckBallast=>2,
        Kind::DeckSteel=>3,
        Kind::StationBed=>4,
        Kind::StationSleeper=>5,
        Kind::StationSteel=>6,
        Kind::SurveyGrass=>7,
        Kind::SurveyBallast=>8,
        Kind::Tie=>9,Kind::RailFoot=>10,Kind::CrossingPanel=>11,Kind::RailHead=>12,
        Kind::SurveyRail=>13,
        Kind::LiftDeck=>14,Kind::LiftBed=>15,Kind::LiftTies=>16,Kind::LiftHead=>17,
        Kind::GroundBed=>18,Kind::GroundTies=>19,Kind::GroundHead=>20,
        Kind::ServiceBed=>21,Kind::FormationBed=>22,Kind::MouthFloor=>23,
        _=>u32::from(level==0),
    }
}
fn slot(kind:Kind,top_only:bool)->usize {
    if kind==Kind::PathBorder{return 9*SIDES.len()+usize::from(top_only)}
    if kind==Kind::EndCurtain{return 8*SIDES.len()+usize::from(top_only)}
    if kind==Kind::SurveyRail{return slot(Kind::Rail,false)}
    if matches!(kind,Kind::Tie|Kind::RailFoot|Kind::CrossingPanel|Kind::RailHead) {
        return 10 * SIDES.len() + usize::from(top_only);
    }
    if instance(kind,0)>=14||matches!(kind,Kind::SurveyGrass|Kind::SurveyBallast){return slot(Kind::Trambed,false)}
    if kind==Kind::SurveyBase{return slot(Kind::SurveyPavement,false)}
    if kind.railway() {
        debug_assert!(top_only);
        return slot(Kind::Trambed,SIDES.len()==2);
    }
    debug_assert!(!top_only || SIDES.len() == 2);
    kind as usize * SIDES.len() + usize::from(top_only)
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    cut: [f32; 4],
    held: [f32; 4],
}
impl Input {
    pub fn from_source(cut: Option<[f32; 4]>) -> Result<Self> {
        ensure!(
            cut.is_none_or(|c| c.iter().all(|v| v.is_finite()) && c[3] > 0.),
            "tram actual Metro cut"
        );
        Ok(Self {
            cut: cut.unwrap_or([0.; 4]),
            held: [0.; 4],
        })
    }
}
impl Input {
    /// Real current perspective and physical drawing-buffer height, including
    /// capture/Photo. No assumed viewport, DPR or invented world zoom.
    pub fn with_source_view(
        mut self,
        camera: sop_core::Camera,
        extent: crate::source_scene::SourceExtent,
    ) -> Result<Self> {
        ensure!(
            camera.fov.is_finite() && (0. ..180.).contains(&camera.fov) && camera.fov > 0.,
            "deck held camera unavailable"
        );
        let factor = 2. * (camera.fov.to_radians() * 0.5).tan() / f64::from(extent.height());
        let factor = factor as f32;
        ensure!(
            factor.is_finite() && factor > 0.,
            "deck held projection unavailable"
        );
        self.held = [factor, 1.6, 0., 0.];
        Ok(self)
    }
    pub fn with_source_street(mut self, street: bool) -> Self {
        self.held[2] = f32::from(street);
        self.held[3] = f32::from(street && crate::source_mirror::wet_gloss());
        self
    }
    pub(crate) fn street(&self)->bool{self.held[2]>0.}
    pub(crate) fn record_view(&self, stats: &mut crate::diagnostics::DrawStats) {
        stats.static_tram_held_factor = self.held[0];
        stats.static_tram_held_min_pixels = self.held[1];
    }
    pub(crate) fn view_ready(&self) -> bool {
        self.held[0] > 0.
    }
}
pub fn shader(pavement: bool) -> Result<String> {
    let mut s = if pavement {
        crate::native_pavement::shader()?
    } else {
        crate::native_asphalt::shader()?
    };
    // The tram's group 2 is its own and has no cue texture.
    s = s.replace(crate::ground_relief::CUES, crate::ground_relief::PLAIN_CUES);
    if !pavement {
        let start = s
            .find("struct Output")
            .context("tram actual World output")?;
        let end = start + s[start..].find("};").context("tram output end")?;
        s.insert_str(end, "@location(6) lay:f32,");
    }
    let fragment = include_str!("../../../shaders/static_tram.wgsl").replace("var lit=source_ground_lit(c,n,i.world,shine);","let geometry=tram_normal(i.world,front);var rough=surface_roughness(id,p,i.lay,geometry);if(id==20u){rough=mix(1.,mix(surface_kerb_rough(p,i.lay,tram_kerb_at(i.world)),.18,wet*.8),asphalt_frame.control.y*asphalt_frame.control.w);}let geometry_rough=surface_geometry_roughness(geometry);var lit:vec3<f32>;if(id==18u||id==20u){lit=surface_standard(c,n,geometry,i.world,rough,geometry_rough,shine);}else{lit=source_ground_lit(c,n,i.world,shine);}").replace("*asphalt_frame.control.y;","*(asphalt_frame.control.y*asphalt_frame.control.w);");
    s.push_str(if pavement {
        &fragment[..fragment
            .find("fn tram_profile")
            .context("tram mask/vertex prefix")?]
    } else {
        &fragment
    });
    if pavement {
        let start = s
            .find("fn pavement_layout")
            .context("tram actual mosaic layout")?;
        let end = start + s[start..].find("\n").context("tram mosaic layout end")?;
        s.replace_range(
            start..end,
            "fn pavement_layout(p:vec2<f32>,s:vec4<f32>)->f32{return s.r;}",
        );
        s.push_str("@fragment fn fs_tram_mosaic(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{let c=pavement_surface(i,tram_normal(i.world,front),i.source_ground!=0u);tram_keep(i.world);return c;}");
    }
    ground_flag(s)
}
fn ground_flag(mut source: String) -> Result<String> {
    let at = source.find("struct Output").context("tram actual World output")?;
    let end = at + source[at..].find("};").context("tram output end")?;
    source.insert_str(end, "@location(7) @interpolate(flat) source_ground:u32,");
    crate::source_mirror::with_highlights(&source)
}
pub fn charles_setts_shader()->Result<String>{let s=crate::native_setts::shader()?.replace(crate::ground_relief::CUES,crate::ground_relief::PLAIN_CUES);let body=include_str!("../../../shaders/static_tram.wgsl").replace("*asphalt_frame.control.y;","*(asphalt_frame.control.y*asphalt_frame.control.w);");let prefix=&body[..body.find("fn tram_profile").context("Charles existing deck vertex seam")?];ground_flag(format!("{s}\n{prefix}\n@fragment fn fs_charles_setts(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{{var o=i;o.color=tram_linear(vec3(128.,123.,112.)/255.);o.lay=atan2(.966,.259)+3.14159265;let c=setts_surface(o,tram_normal(i.world,front),false);tram_keep(i.world);return c;}}"))}
#[derive(Clone,Copy)]
pub(crate) struct View<'a>{pub main:crate::source_scene::MainView<'a>,pub street:bool,pub stone:Option<&'a crate::charles_stone::Ready>,pub atmosphere:&'a crate::shared_atmosphere::ReadyAtmosphere}
pub(crate) struct Ready {
    pub(crate) overlays: Vec<overlay::Overlay>,
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    pipeline: Vec<crate::antialiasing::Pipeline>,
    projection: projection::Ready,
    asphalt: wgpu::BindGroup,
    has_setts: bool,
    pavement: wgpu::BindGroup,
    pub(crate) layout: wgpu::BindGroupLayout,
    cut: crate::frame_uniform::FrameUniform<32>,
    ground: Mask,
}
pub(crate) struct Mask {
    pub level: i32,
    _texture: wgpu::Texture,
    _uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    bytes: u64,
}
pub(crate) struct GpuPart {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_format: wgpu::IndexFormat,
    // Nonzero only for continuations of a packed ground railway run.
    first_index: u32,
    hold: Option<wgpu::Buffer>,
    top_only: bool,
    count: u32,
    charles_setts:u32,
    bounds: [[f32; 3]; 2],
    kind: Kind,
    pub(crate) level: i32,
}
impl GpuPart {
    pub(crate) fn bytes(&self) -> u64 {
        // The entire run belongs to this page. Charge both buffers once,
        // including the original per-part index padding at the end.
        if self.first_index != 0 {
            return 0;
        }
        self.vertices.size() + self.indices.size() + self.hold.as_ref().map_or(0, |h| h.size())
    }
    fn shown(&self, view: View<'_>, stats: &mut crate::diagnostics::DrawStats) -> bool {
        if !bounds_visible(self.bounds, *view.main.matrix) {
            return false;
        }
        // Held paint grows with depth in vs_deck_paint, past the raw bounds.
        if self.kind != Kind::Paint && view.main.hidden(self.bounds) {
            stats.omitted_street_part(u64::from(self.count) / 3);
            return false;
        }
        true
    }
}
fn bounds_visible(bounds: [[f32;3];2], matrix: [[f32;4];4]) -> bool {
        sop_world::chunks::Chunk {
            vertices: Vec::new(),
            indices: Vec::new(),
            bounds,
            double_sided: false,
            visibility: Default::default(),
            material: Default::default(),
            role: Default::default(),
        }
        .visible(matrix)
}
impl Mask {
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }
}
const GPU_BYTES: u64 = 32 + 1 + 16;
impl Ready {
    pub(crate) fn publish_filtering(&mut self,asphalt:wgpu::BindGroup,pavement:wgpu::BindGroup){self.asphalt=asphalt;self.pavement=pavement;}
    pub(crate) fn check(&self, r: &crate::Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.shared_atmosphere
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&self.shared, &s.token)),
            "tram actual GPU/shared owner"
        );
        if let Some(s) = &r.source_scene {
            ensure!(s.sample_count() == self.samples, "tram actual sample owner");
        }
        r.device_loss.check_owner(&r.lighting_owner)?;
        Ok(())
    }
    pub(crate) fn upload(&self, q: &wgpu::Queue, input: Input, stats: &mut crate::diagnostics::DrawStats) {
        self.cut.upload(q, bytemuck::cast_slice(&[input.cut, input.held]), stats);
    }
    fn draw_part<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        parts: &mut &'a [GpuPart],
        mask: &'a Mask,
        bound: &mut Option<(usize, bool, &'a Mask)>,
        view:View<'a>,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        let Some((part, tail)) = parts.split_first() else { return };
        *parts = tail;
        if !part.shown(view, stats) {
            return;
        }
        // Each shared index buffer contains just one ordered ground material.
        // Test the original bounds individually. A hidden interval must split
        // the draw even when the next visible rail uses the same streams.
        let mut end = part.first_index + part.count;
        while let Some((next, tail)) = parts.split_first()
            && next.first_index != 0 && next.first_index == end
            && next.indices == part.indices
        {
            *parts = tail;
            if !next.shown(view, stats) {
                break;
            }
            end += next.count;
        }
        // Adjacent parts often use the same textures and ground mask. Projected
        // overlays invalidate this state. The stone pass restores it in place.
        let mosaic = part.kind == Kind::DeckMosaic;
        let pipeline = slot(part.kind, part.top_only);
        let shared = if mosaic {
            view.atmosphere.tram_bind.as_ref().unwrap_or(&view.atmosphere.bind)
        } else {
            &view.atmosphere.bind
        };
        if bound.is_none_or(|(previous, _, _)| previous != pipeline) {
            p.set_pipeline(&self.pipeline[pipeline]);
        }
        if bound.is_none_or(|(_, previous, _)| previous != mosaic) {
            if view.atmosphere.tram_bind.is_some() {
                p.set_bind_group(3, shared, &[]);
            }
            p.set_bind_group(1, if mosaic { &self.pavement } else { &self.asphalt }, &[]);
        }
        if bound.is_none_or(|(_, _, previous)| !std::ptr::eq(previous, mask)) {
            p.set_bind_group(2, &mask.bind, &[]);
        }
        *bound = Some((pipeline, mosaic, mask));
        p.set_vertex_buffer(0, part.vertices.slice(..));
        if let Some(hold) = &part.hold {
            p.set_vertex_buffer(1, hold.slice(..));
        }
        p.set_index_buffer(part.indices.slice(..), part.index_format);
        let first=instance(part.kind,part.level)+if part.kind==Kind::Paint && !self.has_setts {2}else{0};
        let selected=if view.street&&view.stone.is_some(){part.charles_setts}else{0};
        if selected>0{if view.atmosphere.tram_bind.is_some(){p.set_bind_group(3,&view.atmosphere.bind,&[]);}view.stone.unwrap().bind_setts(p,part.top_only);p.draw_indexed(0..selected,0,first..first+1);stats.charles_setts_draws+=1;stats.charles_setts_triangles+=u64::from(selected/3);p.set_pipeline(&self.pipeline[slot(part.kind,part.top_only)]);p.set_bind_group(1,if part.kind==Kind::DeckMosaic{&self.pavement}else{&self.asphalt},&[]);if view.atmosphere.tram_bind.is_some(){p.set_bind_group(3,shared,&[]);}}
        if selected<part.count{p.draw_indexed(part.first_index+selected..end, 0, first..first+1);}
        stats.static_tram_draws += 1+u64::from(selected>0&&selected<part.count);
        stats.static_tram_paint_draws += u64::from(part.kind == Kind::Paint);
        stats.static_tram_double_draws += u64::from(!part.top_only);
        stats.static_tram_top_only_draws += u64::from(part.top_only);
        stats.static_tram_rail_draws += u64::from(matches!(part.kind,Kind::Rail|Kind::SurveyRail));
        stats.surface_standard_draws += u64::from(matches!(part.kind, Kind::Rail | Kind::SurveyRail | Kind::DeckKerb));
        stats.static_tram_indices += u64::from(end - part.first_index);
        stats.static_tram_deck_draws += u64::from(part.level != 0);
        stats.triangles += u64::from(end - part.first_index) / 3;
    }

    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        pages: &'a std::collections::BTreeMap<Ticket, crate::pages::Page>,
        view:View<'a>,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        let mut bound = None;
        // Each tile owns its cold-sorted Source layers and actual tile masks.
        for (ticket, page) in pages.iter().filter(|(_, p)| p.renderable() && p.tram_source) {
            // Source trambed, street rails, then the actual declared deck layers.
            for kind in [Kind::Trambed, Kind::Rail] {
                for o in self.overlays.iter().filter(|o| {
                    o.ticket == *ticket && o.kind == kind && o.geometry.strong_count() > 0
                }) {
                    if let Some(projected)=&o.projection
                        && o.bounds.is_some_and(|bounds|bounds_visible(bounds,*view.main.matrix)) {
                        p.set_bind_group(1,&self.asphalt,&[]);
                        if view.atmosphere.tram_bind.is_some(){p.set_bind_group(3,&view.atmosphere.bind,&[]);}
                        projected.draw(&self.projection,p,kind,stats);
                        bound = None;
                    }
                    let mut parts = o.parts.as_slice();
                    while !parts.is_empty() {
                        self.draw_part(p, &mut parts, &self.ground, &mut bound, view, stats);
                    }
                }
            }
            let mut parts = page.trams.as_slice();
            while let Some(part) = parts.first() {
                let mask = if part.level==0{&self.ground}else{page
                    .tram_masks
                    .iter()
                    .find(|m| m.level == part.level)
                    .expect("sealed actual tram deck mask")};
                self.draw_part(p, &mut parts, mask, &mut bound, view, stats);
            }
        }
        // The next family expects the full ordinary G3; never leak this private
        // mosaic layout into the rest of the accepted scene pass.
        if view.atmosphere.tram_bind.is_some(){p.set_bind_group(3,&view.atmosphere.bind,&[]);}
    }
}
fn mask(
    r: &crate::Renderer,
    layout: &wgpu::BindGroupLayout,
    cut: &wgpu::Buffer,
    level: i32,
    source: Option<&sop_world::levels::Mask>,
) -> Result<Mask> {
    let (w, h, cells, bounds) = source.map_or((1, 1, &[255][..], [0.; 4]), |s| {
        (
            s.width,
            s.height,
            s.cells.as_slice(),
            s.bounds.map(|v| v as f32),
        )
    });
    ensure!(
        w > 0 && h > 0 && w <= 2048 && h <= 2048 && cells.len() == w * h,
        "tram complete source mask"
    );
    let texture = r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Source tram deck mask"),
        size: wgpu::Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    r.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        cells,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w as u32),
            rows_per_image: Some(h as u32),
        },
        wgpu::Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
    );
    let uniform = crate::buffer_upload::create(
        &r.device,
        "tram actual mask bounds",
        bytemuck::cast_slice(&bounds),
        wgpu::BufferUsages::UNIFORM,
    )?;
    let view = texture.create_view(&Default::default());
    let [ra, rb, rc] = r.ground_relief_atlas()?.entries();
    let bind = r.wet_receivers()?.bind(
        &r.device,
        layout,
        "Source tram mask/cut + ground relief/sky view",
        &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: cut.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: uniform.as_entire_binding(),
            },
            ra,
            rb,
            rc,
        ],
    );
    Ok(Mask {
        level,
        _texture: texture,
        _uniform: uniform,
        bind,
        bytes: (w * h + 16) as u64,
    })
}
impl crate::Renderer {
    pub fn static_tram_buffer_bytes(&self) -> u64 {
        self.static_tram.as_ref().map_or(0, |_| 48) + self.static_tram_overlay_bytes() as u64
    }
    pub fn static_tram_texture_bytes(&self) -> u64 {
        self.static_tram.as_ref().map_or(0, |_| 1)
            + self
                .pages
                .values()
                .flat_map(|p| &p.tram_masks)
                .map(|m| m.bytes() - 16)
                .sum::<u64>()
    }
    pub fn static_tram_ready(&self) -> bool {
        self.static_tram.is_some()
    }
    pub fn static_tram_bytes(&self) -> u64 {
        self.static_tram.as_ref().map_or(0, |_| GPU_BYTES)
    }
    pub fn static_tram_parts(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .map(|p| p.trams.len())
            .sum()
    }
    pub async fn prepare_static_tram(&mut self, samples: u32) -> Result<()> {
        crate::source_shaders::require_world_extension(&self.device)?;
        ensure!(self.device.limits().max_inter_stage_shader_variables>=11,"Source tram World/wear/lay, paint and projection");
        ensure!(self.static_tram.is_none(), "tram bank already prepared");
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("tram actual shared atmosphere")?;
        let asphalt = self
            .native_asphalt
            .as_ref()
            .context("tram actual asphalt/GRIT")?;
        asphalt.check(&self.lighting_owner, &shared.token, samples)?;
        let pavement = self
            .native_pavement
            .as_ref()
            .context("tram actual pavement stones")?;
        pavement.check(&self.lighting_owner, &shared.token, samples)?;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let a_code=shader(false)?;let b_code=shader(true)?;
        if crate::shadow_quality::portable::needed(&self.device){
            crate::shadow_quality::portable::layout_limits(&self.device.limits(),&[
                &crate::camera_layout_entries(),&crate::native_pavement::layout_entries(),
                &layout_entries(),&crate::shared_atmosphere::tram_layout_entries_portable(),
            ])?;
        }
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result=(||->Result<_>{
        let mut entries = layout_entries().to_vec();
        self.wet_receivers()?.extend_layout(&mut entries);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("tram actual mask/cut + ground relief/sky view"),
                entries: &entries,
            });
        let cut = crate::buffer_upload::create(
            &self.device,
            "tram actual Metro cut",
            bytemuck::cast_slice(&[0_f32; 8]),
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        )?;
        let mut pipelines = Vec::new();pipelines.try_reserve_exact(PIPELINE_COUNT)?;
        ensure!(pipelines.capacity()==PIPELINE_COUNT,"Source tram-surface pipeline capacity invoice");
        let a = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source tram rail/kerb/weather"),
                source: wgpu::ShaderSource::Wgsl(a_code.into()),
            },self.shadow_quality());
        let b = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source tram deck mosaic"),
                source: wgpu::ShaderSource::Wgsl(b_code.into()),
            },self.shadow_quality());
        use crate::antialiasing::street_variants;
        let surface = |slot: usize| {
            let (kind, entry) = FAMILIES[slot];
            let mosaic = kind == Kind::DeckMosaic;
            let module = if mosaic { &b } else { &a };
            let materials = if mosaic {
                &pavement.layout
            } else {
                &asphalt.layout
            };
            let pl = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("retained Source static tram layout"),
                    bind_group_layouts: &[
                        Some(&self.camera_layout),
                        Some(materials),
                        Some(&layout),
                        Some(if mosaic{shared.tram_layout.as_ref().unwrap_or(&shared.layout)}else{&shared.layout}),
                    ],
                    immediate_size: 0,
                });
            let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32];
            let held_attrs = wgpu::vertex_attr_array![2=>Float32x3];
            let layouts = [
                Some(wgpu::VertexBufferLayout {
                    array_stride: 16,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &held_attrs,
                }),
            ];
            SIDES.map(|top_only| {
                crate::antialiasing::create(&self.device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("Source static tram surface"),
                        layout: Some(&pl),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some(if kind==Kind::PathBorder {"vs_path_border"}else if kind == Kind::Paint {
                                "vs_deck_paint"
                            } else if kind == Kind::Tie {
                                "vs_tram_formed"
                            } else {
                                "vs_static_tram"
                            }),
                            compilation_options: Default::default(),
                            buffers: if matches!(kind,Kind::Paint|Kind::PathBorder) {
                                &layouts
                            } else {
                                &layouts[..1]
                            },
                        },
                        fragment: Some(wgpu::FragmentState {
                            module,
                            entry_point: Some(entry),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: crate::source_scene::SCENE_FORMAT,
                                blend: None,
                                write_mask: if kind==Kind::EndCurtain{wgpu::ColorWrites::empty()}else{wgpu::ColorWrites::ALL},
                            })],
                        }),
                        primitive: wgpu::PrimitiveState {
                            cull_mode: if top_only || kind==Kind::EndCurtain {
                                Some(wgpu::Face::Back)
                            } else {
                                None
                            },
                            ..Default::default()
                        },
                        depth_stencil: Some(wgpu::DepthStencilState {
                            format: wgpu::TextureFormat::Depth32Float,
                            depth_write_enabled: Some(matches!(kind, Kind::EndCurtain | Kind::Tie)),
                            depth_compare: Some(wgpu::CompareFunction::LessEqual),
                            stencil: Default::default(),
                            bias: if matches!(kind, Kind::EndCurtain | Kind::Tie){Default::default()}else{wgpu::DepthBiasState {
                                constant: -8,
                                slope_scale: -2.,
                                clamp: 0.,
                            }},
                        }),
                        multisample: wgpu::MultisampleState {
                            count: samples,
                            ..Default::default()
                        },
                        multiview_mask: None,
                        cache: None,
                    },
                )
            })
        };
        let (project_layout, project) = projection::variants(self, samples)?;
        // The clipped surfaces use the same immutable materials. Put both
        // jobs in the existing queue so an idle lane can start either one.
        #[cfg(not(target_arch = "wasm32"))]
        let (projected, worker) = {
            let ([rail, gravel, banks @ ..], worker) =
                street_variants::prepare_ordered(self, &COMPILE_ORDER, |slot| {
                    if slot < 2 {
                        project(slot)
                    } else {
                        let [pipeline] = surface(slot - 2);
                        pipeline
                    }
                }, street_variants::pop);
            pipelines.extend(banks);
            ([rail, gravel], worker)
        };
        #[cfg(target_arch = "wasm32")]
        let (projected, worker) = {
            let (banks, worker) = street_variants::prepare::<{ FAMILIES.len() }, _, _>(
                self, surface, street_variants::pop,
            );
            pipelines.extend(banks.into_iter().flatten());
            (std::array::from_fn(project), worker)
        };
        let ground = mask(self, &layout, &cut, 0, None)?;
        let projection = projection::Ready { layout: project_layout, pipeline: projected };
        Ok((pipelines,layout,cut,ground,projection,worker))
        })();
        let validation = validation.pop();
        let oom = oom.pop();
        self.device.poll(wgpu::PollType::Wait {
            timeout: Some(std::time::Duration::from_secs(2)),
            submission_index: None,
        })?;
        let validation = validation.await;
        let oom = oom.await;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "tram prepare {validation:?} {oom:?}"
        );
        let (pipelines,layout,cut,ground,projection,worker)=result?;
        for errors in worker { errors.await?; }
        self.static_tram = Some(Ready {
            overlays: Vec::new(),
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
            samples,
            pipeline: pipelines,
            projection,
            asphalt: asphalt.bind.clone(),
            has_setts: asphalt.paint_setts.is_some(),
            pavement: pavement.bind.clone(),
            layout,
            cut: cut.into(),
            ground,
        });
        Ok(())
    }
    pub fn expect_tile_static_tram(
        &mut self,
        ticket: Ticket,
        bank: Option<&Prepared>,
    ) -> Result<()> {
        if bank.is_some() {
            self.static_tram
                .as_ref()
                .context("tram requested picture kit absent")?
                .check(self)?;
        }
        let page = self.pages.entry(ticket).or_default();
        ensure!(!page.ready, "tram expectation on committed page");
        let n = bank.map_or(0, Prepared::upload_parts);
        let identity = bank.map(Prepared::identity);
        ensure!(
            page.tram_expected.is_none_or(|old| old == n)
                && page.tram_identity.is_none_or(|old| Some(old) == identity),
            "tram upload source changed"
        );
        page.tram_expected = Some(n);
        page.tram_source = bank.is_some();
        page.tram_identity = identity;
        if page.trams.capacity() < n {
            page.trams.try_reserve_exact(n - page.trams.len())?;
        }
        let masks = bank.map_or(0, |b| {
            b.parts
                .iter()
                .filter(|p| p.level != 0)
                .map(|p| p.level)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        });
        if page.tram_masks.capacity() < masks {
            page.tram_masks
                .try_reserve_exact(masks - page.tram_masks.len())?;
        }
        ensure!(
            page.trams.capacity() * std::mem::size_of::<GpuPart>()
                + page.tram_masks.capacity() * std::mem::size_of::<Mask>()
                <= n * sop_world::static_tram::PAGE_PART_ALLOWANCE,
            "tram actual Page allocation reservation"
        );
        Ok(())
    }
    fn check_tram_upload(
        &self,
        ticket: Ticket,
        bank: &Prepared,
        world: &Arc<sop_world::bounded::World>,
        at: usize,
    ) -> Result<&Ready> {
        let ready = self
            .static_tram
            .as_ref()
            .context("tram actual picture kit absent")?;
        ready.check(self)?;
        bank.check(world, bank.source_digest)?;
        let page = self
            .pages
            .get(&ticket)
            .context("tram page expectation absent")?;
        ensure!(
            !page.ready
                && page.tram_source
                && page.trams.len() == at
                && page.tram_expected == Some(bank.upload_parts())
                && page.tram_identity == Some(bank.identity())
                && bank.tile == ticket.tile,
            "tram upload order/source"
        );
        Ok(ready)
    }

    pub fn upload_static_tram_part(
        &mut self,
        ticket: Ticket,
        bank: &Prepared,
        world: &Arc<sop_world::bounded::World>,
        at: usize,
    ) -> Result<()> {
        let ready = self.check_tram_upload(ticket, bank, world, at)?;
        let page = &self.pages[&ticket];
        let part = bank.upload_part(at)?;
        ensure!(if part.kind.railway() {part.top_only && part.level!=0} else {SIDES.contains(&part.top_only)}, "invalid Source deck sidedness or level");
        ensure!(part.charles_setts<=part.indices.len()&&part.charles_setts.is_multiple_of(3)&&(part.charles_setts==0||part.kind==Kind::DeckAsphalt),"Charles genuine deck index prefix");
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let new_mask = if part.level != 0 && !page.tram_masks.iter().any(|m| m.level == part.level)
        {
            Some(mask(
                self,
                &ready.layout,
                &ready.cut,
                part.level,
                bank.mask(world, part)?,
            )?)
        } else {
            None
        };
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let vertices = crate::buffer_upload::create(
            &self.device,
            "Source tram compact positions/coordinate",
            bytemuck::cast_slice(&part.vertices),
            wgpu::BufferUsages::VERTEX,
        )?;
        let indices = crate::buffer_upload::create(
            &self.device,
            "Source tram indices",
            bytemuck::cast_slice(&part.indices),
            wgpu::BufferUsages::INDEX,
        )?;
        ensure!(
            part.hold
                .as_ref()
                .is_none_or(|h| h.len() == part.vertices.len()
                    && h.iter()
                        .all(|v| v.iter().all(|v| v.is_finite()) && match part.kind {
                            Kind::PathBorder => v[0].abs() <= 0.3 && v[1] == 0. && v[2] == 0.,
                            // ground.ts deckLayers uses wider solid bars at slip-road forks.
                            Kind::Paint => v[2] == 0.13 || v[2] == 0.38,
                            _ => false,
                        })),
            "surface auxiliary vertex input"
        );
        ensure!(
            matches!(part.kind,Kind::Paint|Kind::PathBorder) == part.hold.is_some(),
            "surface auxiliary attribute family"
        );
        let hold = part
            .hold
            .as_ref()
            .map(|h| {
                crate::buffer_upload::create(
                    &self.device,
                    "Source deck held offsets/width",
                    bytemuck::cast_slice(h),
                    wgpu::BufferUsages::VERTEX,
                )
            })
            .transpose()?;
        self.poll_device_loss()?;
        let page = self
            .pages
            .get_mut(&ticket)
            .context("tram upload page retired")?;
        if let Some(mask) = new_mask {
            page.tram_masks.push(mask);
        }
        page.trams.push(GpuPart {
            hold,
            top_only: part.top_only,
            vertices,
            indices,
            index_format: wgpu::IndexFormat::Uint16,
            first_index: 0,
            count: u32::try_from(part.indices.len())?,
            charles_setts:u32::try_from(part.charles_setts)?,
            bounds: part.bounds,
            kind: part.kind,
            level: part.level,
        });
        Ok(())
    }
}
const _: () = assert!(
    std::mem::size_of::<GpuPart>() + std::mem::size_of::<Mask>()
        <= sop_world::static_tram::PAGE_PART_ALLOWANCE
);
#[cfg(test)]
mod tests {
    use wgpu::naga;
    #[test]
    fn railway_layers_use_the_existing_gravel_slot_only_on_decks() {
        use super::{Kind,slot,instance};
        assert_eq!(instance(Kind::Trambed,0),1);
        assert_eq!(instance(Kind::Rail,2),0);
        for (i,k) in [Kind::DeckBallast,Kind::DeckSteel,Kind::StationBed,Kind::StationSleeper,Kind::StationSteel].into_iter().enumerate() {
            assert_eq!(instance(k,1),2+i as u32);
            assert!(k.railway());
            assert_eq!(slot(k,true),slot(Kind::Trambed,super::SIDES.len()==2));
        }
    }
    #[test]
    fn source_tram_material_entries_validate_without_device() {
        for (i,(kind,_)) in super::FAMILIES.iter().enumerate() {
            for (offset,side) in super::SIDES.iter().enumerate() {
                assert_eq!(super::slot(*kind,*side), i * super::SIDES.len() + offset);
            }
        }
        for mosaic in [false, true] {
            let s = super::shader(mosaic).unwrap();
            let module = naga::front::wgsl::parse_str(&s)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
            for (kind,entry) in super::FAMILIES {
                if (kind==super::Kind::DeckMosaic)==mosaic {
                    assert!(module.entry_points.iter().any(|ep| ep.stage==naga::ShaderStage::Fragment && ep.name==entry),"{entry}");
                }
            }
            assert_eq!(s.contains("fn tram_profile"), !mosaic);
        }
    }
}pub(crate) fn layout_entries()->[wgpu::BindGroupLayoutEntry;6]{
    let entries = [
            (
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(32),
                },
            ),
            (
                1,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            (
                2,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(16),
                },
            ),
        ]
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            ty,
            visibility: if binding == 0 {
                wgpu::ShaderStages::VERTEX_FRAGMENT
            } else {
                wgpu::ShaderStages::FRAGMENT
            },
            count: None,
        });
        // The shared ground's relief/sky view (bindings 20..22).
        let relief = crate::ground_relief::layout_entries();
    [entries[0], entries[1], entries[2], relief[0], relief[1], relief[2]]
}
