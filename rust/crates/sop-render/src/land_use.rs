//! Retained Source ordered land surfaces; immutable tile buffers live in Page.
crate::antialiasing::visit::fields!(Ready; base, street_depth, overhead_depth, walls, road, reveal_base, picture_base, pipeline, asphalt, open, court, wear, edge; owner,samples=>{owner.samples=samples;});
mod filtering;
mod walls;
#[cfg(not(target_arch = "wasm32"))]
mod packing;
pub(crate) use walls::sandstone;
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
#[derive(Clone, Copy, Debug)]
pub struct Input {
    values: [[f32; 4]; 9],
}
fn ramp(day: f64, from: f64, to: f64) -> f64 {
    let t = ((day - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn colour(c: [u8; 3]) -> [f64; 3] {
    sop_world::land_use::Spec {
        name: "palette",
        pattern: 0,
        rgb: c,
        alpha: 1.,
        season: 0,
    }
    .colour()
    .map(f64::from)
}
/// Source groundSeason.ts. Only the early summer contribution changes.
/// Keep the five material weights in uniform order, with park also driving
/// the individual street grass blades.
pub(crate) fn grass(season: sop_core::season::Season, straw: f64) -> [[f32; 4]; 5] {
    let day = season.day();
    let straw = if straw.is_finite() { straw.clamp(0., 1.) } else { 1. };
    let summer_dry = ramp(196., 182., 235.);
    let drying = ((season.dry - summer_dry) / (1. - summer_dry)).max(0.);
    let early = straw * ramp(day, 160., 196.) * (1. - ramp(day, 245., 275.));
    let total = early + (1. - early) * drying;
    // The map's greens are paint swatches. A mown lawn in the sun is about a quarter darker.
    const TURF: [f64; 3] = [0.76, 0.70, 0.74];
    let mut values = [[0.; 4]; 5];
    for (i, weight) in [0.5, 0.8, 1., 0.25, 0.].into_iter().enumerate() {
        let dry = total * weight;
        values[i] = [
            (TURF[0] * (1. + 0.15 * season.fresh) * (1. + 0.08 * dry) * (1. + 0.13 * season.cold)) as f32,
            (TURF[1] * (1. + 0.12 * season.fresh) * (1. - 0.04 * dry) * (1. - 0.12 * season.cold)) as f32,
            (TURF[2] * (1. - 0.1 * season.fresh) * (1. - 0.2 * dry) * (1. - 0.33 * season.cold)) as f32,
            (1. - 0.65 * season.fresh + 0.5 * dry - 0.2 * season.cold) as f32,
        ];
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_whole_ground_shader_fits_its_adapter() {
        let code = shader().unwrap();
        eprintln!("land shader: {} bytes", code.len());
        for soft in [false, true] {
            crate::shadow_quality::adapt(code.as_str().into(), soft).unwrap();
        }
    }
    #[test]
    fn july_override_only_scales_the_early_grass_contribution() {
        let at = |day, straw| Input::with_straw(day, None, straw).unwrap().values;
        let july = at(196., 1.);
        let green = at(196., 0.);
        assert_eq!(july, Input::from_source(196., None).unwrap().values);
        assert_eq!(july, at(196., f64::NAN));
        assert_eq!(july, at(196., 2.));
        assert_eq!(green, at(196., -1.));
        assert_eq!(&july[4..], &green[4..]);
        for (i, weight) in [0.5, 0.8, 1., 0.25].into_iter().enumerate() {
            assert!((july[i][3] - green[i][3] - 0.5 * weight).abs() < 1e-6);
        }
        for day in [130., 235., 288.] {
            assert_eq!(at(day, 1.), at(day, 0.));
        }
    }
}

impl Input {
    pub fn from_source(day: f64, cut: Option<[f32; 4]>) -> Result<Self> {
        Self::with_straw(day, cut, 1.)
    }
    pub fn with_straw(day: f64, cut: Option<[f32; 4]>, straw: f64) -> Result<Self> {
        let season = sop_core::season::Season::at(day).context("land actual season")?;
        ensure!(
            cut.is_none_or(|c| c.iter().all(|v| v.is_finite()) && c[3] > 0.),
            "land actual Metro cut"
        );
        let mut values = [[0.; 4]; 9];
        values[..5].copy_from_slice(&grass(season, straw));
        let base = colour([57, 74, 43]);
        let litter = colour([128, 99, 63]);
        let k = (1. - ramp(day, 90., 120.)).max(ramp(day, 285., 309.));
        for a in 0..3 {
            values[5][a] = ((base[a] + (litter[a] - base[a]) * k) / base[a]) as f32;
        }
        // weather.ts SEASON.y shares the unused woodland alpha channel.
        values[5][3] = season.blossom as f32;
        let base = colour([185, 178, 122]);
        let green = colour([121, 164, 82]);
        let earth = colour([148, 118, 88]);
        let g = ramp(day, 80., 110.) * (1. - ramp(day, 166., 196.));
        let e = (1. - ramp(day, 75., 105.)).max(ramp(day, 258., 285.));
        for a in 0..3 {
            values[6][a] = ((base[a] + (green[a] - base[a]) * g) * (1. - e) / base[a]
                + earth[a] * e / base[a]) as f32;
        }
        let planted = ramp(day, 95., 112.) * (1. - ramp(day, 290., 305.));
        let tulips = ramp(day, 100., 112.) * (1. - ramp(day, 135., 150.));
        let summer = ramp(day, 150., 170.) * (1. - ramp(day, 270., 292.));
        values[7] = [
            planted as f32,
            tulips.max(summer) as f32,
            if day < 145. { 0. } else { 1. },
            0.,
        ];
        values[8] = cut.unwrap_or([0.; 4]);
        ensure!(
            values.iter().flatten().all(|v| v.is_finite()),
            "land finite seasonal frame"
        );
        Ok(Self { values })
    }
}
pub fn shader() -> Result<String> {
    let all = crate::native_asphalt::shader()?;
    let at = all
        .find("@fragment fn fs_asphalt")
        .context("land shared ground shader seam")?;
    let mut s = all[..at].to_owned();
    let start = s.find("struct Output").context("land World output")?;
    let end = start + s[start..].find("};").context("land output end")?;
    // Shared World reserves4/5 for the genuine far-car wear attributes.
    // Land laying is its own scalar; keep all existing field meanings intact.
    s.insert_str(end, "@location(6) lay:f32,");
    // Surfaces and their depth sheets come from different pipelines and must round alike.
    let clip = "@builtin(position) clip";
    let at = start + s[start..end].find(clip).context("land clip position")?;
    if !s[start..at].trim_end().ends_with("@invariant") { s.insert_str(at, "@invariant "); }
    s.push_str(include_str!("../../../shaders/paving_finish.wgsl"));
    let setts = include_str!("../../../shaders/native_setts.wgsl");
    s.push_str(&setts[..setts.find("@fragment").context("land sett stones")?]);
    s.push_str(include_str!("../../../shaders/lawn_tone.wgsl"));
    s.push_str(include_str!("../../../shaders/native_land_use.wgsl"));
    s.push_str(include_str!("../../../shaders/open_ground.wgsl"));
    s.push_str(include_str!("../../../shaders/grass_edge.wgsl"));
    s.push_str(include_str!("../../../shaders/retaining_walls.wgsl"));
    // The adapter caps a shader's length, and all the ground materials come close to it. It also
    // compares the sun's shadow code with its own copy, so that part keeps its notes.
    let bare = |text: &str, code: &mut String| {
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
            code.push_str(line);
            code.push('\n');
        }
    };
    let mut code = String::with_capacity(s.len());
    match s.split_once(crate::sun_shadows::WGSL) {
        Some((before, after)) => {
            bare(before, &mut code);
            code.push_str(crate::sun_shadows::WGSL);
            code.push('\n');
            bare(after, &mut code);
        }
        None => bare(&s, &mut code),
    }
    ensure!(
        code.len() <= crate::shadow_quality::MAX_SOURCE_BYTES,
        "land shader of {} bytes is longer than the adapter takes",
        code.len()
    );
    Ok(code)
}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    base: [crate::antialiasing::Pipeline; 2],
    street_depth:[crate::antialiasing::Pipeline;2],
    overhead_depth:crate::antialiasing::Pipeline,
    road:crate::antialiasing::Pipeline,
    walls:[crate::antialiasing::Pipeline;4],
    reveal_base:crate::antialiasing::Pipeline,
    picture_base:crate::antialiasing::Pipeline,
    pipeline: crate::antialiasing::Pipeline,
    /// Pattern 1 laid over the base, such as courtyards.
    asphalt: crate::antialiasing::Pipeline,
    /// Patterns 8 and 26 to 28: sand, earth and grit, as land and as a road finish.
    open: [crate::antialiasing::Pipeline;2],
    /// Pattern 29: the rubber or acrylic of a sports court.
    court: crate::antialiasing::Pipeline,
    /// Pattern 255: soft shade, kerb rows and old paint, then mends and cellar lights.
    wear:[crate::antialiasing::Pipeline;2],
    /// Pattern 254: worn earth and overhanging turf where grass ends.
    edge: crate::antialiasing::Pipeline,
    binds: Vec<wgpu::BindGroup>,
    season: crate::frame_uniform::FrameUniform<144>,
    _layers: Vec<wgpu::Buffer>,
    maps:[wgpu::TextureView;2],
}
/// Additive typed handle/Vec backing for ten appended rows, including a
/// simultaneous current/candidate material owner. Vec headers are unchanged;
/// both tables reserve exact capacity before construction. Driver metadata is
/// opaque backend memory, not represented by these literal handle sizes.
pub const SPORTS_SHADER_CPU_BYTES:usize=3*include_str!("../../../shaders/court_paint.wgsl").len();
pub const DEPTH_COORDINATOR_CPU_BYTES:usize=28*std::mem::size_of::<crate::antialiasing::Pipeline>();
pub const SPORTS_COORDINATOR_CPU_BYTES:usize=SPORTS_SHADER_CPU_BYTES+2*(10*(std::mem::size_of::<wgpu::Buffer>()+std::mem::size_of::<wgpu::BindGroup>())+2*std::mem::size_of::<crate::antialiasing::Pipeline>());
pub const ROAD_PAINT_COORDINATOR_CPU_BYTES:usize=2*6*std::mem::size_of::<crate::antialiasing::Pipeline>();
pub const CROSSING_COORDINATOR_CPU_BYTES:usize=2*6*std::mem::size_of::<crate::antialiasing::Pipeline>();
pub(crate) fn road_slot(family:sop_world::MaterialFamily)->Option<usize>{
    use sop_world::MaterialFamily::*;
    match family {Dirt=>Some(0),PathMosaic=>Some(1),TramBallast=>Some(2),BedLawn=>Some(3),_=>None}
}
const BRIDGE_SHADOW:usize=sop_world::land_use::ROAD_FINISHES.len();
const ROAD_COUNT:usize=BRIDGE_SHADOW+1;
const LATE_COUNT:usize=ROAD_COUNT+sop_world::land_use::SPECS.len()-sop_world::land_use::EARLY_LAYERS+3+cfg!(not(target_arch="wasm32")) as usize;
pub const LATE_LAYERS_CPU_BYTES:usize=2*LATE_COUNT*(std::mem::size_of::<wgpu::Buffer>()+std::mem::size_of::<wgpu::BindGroup>());
pub const LATE_LAYERS_GPU_ALLOWANCE_BYTES:usize=3*32*LATE_COUNT;
pub const SPORTS_GPU_BYTES:u64=10*32;
/// Current plus full candidate plus all ten queued uniform uploads.
pub const SPORTS_GPU_ALLOWANCE_BYTES:u64=3*SPORTS_GPU_BYTES;
pub const WALL_CPU_BYTES:usize=20*1024*1024;
pub const WALL_GPU_BYTES:usize=2*walls::MIPS+7*1024*1024+64;
pub const GPU_BYTES: u64 = walls::MIPS as u64 + 144 + (sop_world::land_use::SPECS.len() as u64 + ROAD_COUNT as u64 + 1) * 32;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Wear,
    #[cfg(not(target_arch="wasm32"))]
    Station,
    #[cfg(not(target_arch="wasm32"))]
    Funicular,
    #[cfg(not(target_arch="wasm32"))]
    Finish,
}
#[derive(Clone,Copy)]
pub(crate) enum Stage<'a> {
    Early(&'a crate::native_asphalt::Ready),
    Late(&'a wgpu::BindGroup,bool,Phase),
}
#[derive(Clone,Copy)]
pub(crate) enum Wall { Behind, Back, Face, Panel }
impl Ready {
    pub(crate) fn check(&self, r: &crate::Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.shared_atmosphere
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&self.shared, &s.token)),
            "land actual Renderer/shared owner"
        );
        if let Some(s) = &r.source_scene {
            ensure!(s.sample_count() == self.samples, "land actual samples");
        }
        r.device_loss.check_owner(&r.lighting_owner)?;
        Ok(())
    }
    pub(crate) fn upload(&self, q: &wgpu::Queue, mut input: Input, exposure:f32, stats: &mut crate::diagnostics::DrawStats) {
        // Reserved component of the flower season vector. soft.ts uses
        // the current grade exposure before blending ground shade.
        input.values[7][3]=exposure;
        self.season.upload(q, bytemuck::cast_slice(&input.values), stats);
    }
    pub(crate) fn draw_step_walls<'a>(
        &'a self,
        pass:&mut wgpu::RenderPass<'a>,
        pages:&'a std::collections::BTreeMap<sop_world::streaming::Ticket,crate::pages::Page>,
        main:crate::source_scene::MainView<'_>,
        view:(bool,bool),
        stats:&mut crate::diagnostics::DrawStats,
        phase:Wall,
    ) {
        pass.set_pipeline(&self.walls[phase as usize]);
        pass.set_bind_group(1,&self.binds[0],&[]);
        let depth=matches!(phase,Wall::Behind);
        use sop_world::render_roles::Role;
        let role=if matches!(phase,Wall::Panel){Role::StonePanel}else{Role::StepWall};
        #[cfg(not(target_arch="wasm32"))]
        let mut batch = crate::pages::PrimaryBatch::default();
        for page in pages.values().filter(|p|p.renderable()&&p.land_source){
            for (_, c) in page.role_chunks(role) {
                if !c.visibility.visible(view.0,view.1){continue;}
                let mut bounds=c.bounds;
                let behind=u32::from(depth&&page.land.last().is_none_or(|p|p.layer!=sop_world::land_use::TUNNEL_DEPTH));
                if behind!=0 {
                    bounds[0][1]-=0.35;
                    for axis in [0,2]{bounds[0][axis]-=0.05;bounds[1][axis]+=0.05;}
                }
                if !c.visible_at(bounds,*main.matrix)||main.hidden(bounds){continue;}
                #[cfg(not(target_arch="wasm32"))]
                batch.draw(pass, c, behind, stats);
                #[cfg(target_arch="wasm32")]
                {
                    pass.set_vertex_buffer(0,c.vertices());
                    pass.set_index_buffer(c.indices(),wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..c.count,0,behind..behind+1);
                    stats.world_draws+=1;
                }
                stats.triangles+=u64::from(c.count)/3;
            }
        }
        #[cfg(not(target_arch="wasm32"))]
        batch.flush(pass);
    }
    pub(crate) fn bind_street_depth<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,page:&crate::pages::Page,from_stairs:bool){
        let tunnel=page.land.last().is_some_and(|part|part.layer==sop_world::land_use::TUNNEL_DEPTH);
        p.set_pipeline(&self.street_depth[usize::from(!tunnel&&!from_stairs)]);
        p.set_bind_group(1,&self.binds[0],&[]);
    }
    pub(crate) fn draw_overhead_depth<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,pages:&'a std::collections::BTreeMap<sop_world::streaming::Ticket,crate::pages::Page>,camera:[[f32;4];4],stats:&mut crate::diagnostics::DrawStats){
        p.set_pipeline(&self.overhead_depth);
        let mut bound = None;
        for page in pages.values().filter(|page|page.renderable()&&page.land_source) {
            // Tunnel depth has the opposite part order. Share bindings but
            // draw the original ranges individually, in reverse as before.
            for part in page.land.iter().rev().take_while(|part|part.layer==sop_world::land_use::TUNNEL_DEPTH) {
                if !part.visible(camera){continue;}
                part.bind(p, &self.binds[0], &mut bound);
                p.draw_indexed(part.first_index..part.end(),0,0..1);
                stats.world_draws+=1;
                stats.triangles+=u64::from(part.count)/3;
            }
        }
    }
    // Legacy bridges only. The shadow is the same finished geometry offset
    // in display space, including its original heights and tunnel visibility.
    pub(crate) fn draw_bridge_shadows<'a>(
        &'a self,p:&mut wgpu::RenderPass<'a>,
        pages:&'a std::collections::BTreeMap<sop_world::streaming::Ticket,crate::pages::Page>,
        main:crate::source_scene::MainView<'_>,view:(bool,bool),stats:&mut crate::diagnostics::DrawStats,
    ){
        self.bind_road(p,BRIDGE_SHADOW);
        #[cfg(not(target_arch="wasm32"))]
        let mut batch = crate::pages::PrimaryBatch::default();
        for c in pages.values().filter(|page|page.renderable()).flat_map(|page|page.primary_chunks(Some(2))) {
            if !c.visibility.visible(view.0,view.1){continue;}
            let mut bounds=c.bounds;
            for corner in &mut bounds {corner[0]+=3.;corner[2]+=3.5;}
            if !c.visible_at(bounds,*main.matrix)||main.hidden(bounds){continue;}
            #[cfg(not(target_arch="wasm32"))]
            batch.draw(p, c, 0, stats);
            #[cfg(target_arch="wasm32")]
            {
                p.set_vertex_buffer(0,c.vertices());
                p.set_index_buffer(c.indices(),wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..c.count,0,0..1);
                stats.world_draws+=1;
            }
            stats.triangles+=u64::from(c.count)/3;
        }
        #[cfg(not(target_arch="wasm32"))]
        batch.flush(p);
    }
    pub(crate) fn bind_road<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,slot:usize){
        p.set_pipeline(if sop_world::land_use::ROAD_FINISHES.get(slot).is_some_and(|s|open(s.pattern)) {&self.open[1]} else {&self.road});
        p.set_bind_group(1,&self.binds[1+sop_world::land_use::SPECS.len()+slot],&[]);
    }
    pub(crate) fn bind_base<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, double: bool) {
        p.set_pipeline(&self.base[usize::from(double)]);
        p.set_bind_group(1, &self.binds[0], &[]);
    }
    pub(crate) fn bind_reveal_base<'a>(&'a self,p:&mut wgpu::RenderPass<'a>){p.set_pipeline(&self.reveal_base);p.set_bind_group(1,&self.binds[0],&[]);}
    pub(crate) fn bind_picture_base<'a>(&'a self,p:&mut wgpu::RenderPass<'a>){p.set_pipeline(&self.picture_base);p.set_bind_group(1,&self.binds[0],&[]);}
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        pages: &'a std::collections::BTreeMap<sop_world::streaming::Ticket, crate::pages::Page>,
        main: crate::source_scene::MainView<'_>,
        view: (bool, bool),
        stats: &mut crate::diagnostics::DrawStats,
        stage: Stage<'a>,
    ) {
        use sop_world::land_use::{EARLY_LAYERS,SPECS,STATION};
        let layers = if let Stage::Late(ground,mirror,phase)=stage {
            let range = match phase {
                #[cfg(not(target_arch="wasm32"))]
                Phase::Station => STATION..SPECS.len(),
                #[cfg(not(target_arch="wasm32"))]
                Phase::Finish => sop_world::land_use::GRASS_EDGE..STATION,
                #[cfg(not(target_arch="wasm32"))]
                Phase::Funicular => EARLY_LAYERS..sop_world::land_use::STREET_WEAR,
                Phase::Wear => EARLY_LAYERS..STATION,
            };
            // The late layers form a contiguous tail of each sorted bank.
            if !pages.values().any(|page|page.renderable() && page.land.last().is_some_and(|p|usize::from(p.layer)>=range.start)){return;}
            p.set_bind_group(2,ground,&[]);
            stats.ground_mirror_binds+=u64::from(mirror);
            range
        }else{0..EARLY_LAYERS};
        p.set_pipeline(&self.pipeline);
        #[cfg(windows)]
        let present = pages.values().filter(|p| p.renderable()).fold(0u64, |mask, page| {
            mask | page.land_index.as_ref().map_or(u64::MAX, |index| index.present)
        });
        for layer in sop_world::land_use::source_layers().map(|(i,_)|i)
            .chain(EARLY_LAYERS..SPECS.len()).filter(|i|layers.contains(i)) {
            #[cfg(not(target_arch="wasm32"))]
            if let Stage::Late(_,_,phase)=stage && (layer==sop_world::land_use::STREET_WEAR)!=(phase==Phase::Wear){continue}
            // ground.ts places court lines above pitch and below the squares.
            if let Stage::Early(kit)=stage && SPECS[layer].name=="square" {
                for page in pages.values().filter(|page|page.renderable()&&page.land_source) {
                    for (_, c) in page.role_chunks(sop_world::render_roles::Role::GroundCourtPaint) {
                        if !c.visibility.visible(view.0,view.1) || !c.visible(*main.matrix) || main.hidden(c.bounds){continue;}
                        let first=kit.bind_for(p,c.double_sided,c.material);
                        p.set_vertex_buffer(0,c.vertices());
                        p.set_index_buffer(c.indices(),wgpu::IndexFormat::Uint32);
                        p.draw_indexed(0..c.count,0,first..first+1);
                        stats.world_draws+=1;
                        stats.world_chunks+=1;
                        stats.world_asphalt_draws+=1;
                        stats.court_paint_draws+=1;
                        stats.court_paint_triangles+=u64::from(c.count)/3;
                        stats.triangles+=u64::from(c.count)/3;
                    }
                }
                p.set_pipeline(&self.pipeline);
            }
            // The court-line draw above is independent of the square layer.
            #[cfg(windows)]
            if present & (1u64 << layer) == 0 { continue; }
            let worn=SPECS[layer].pattern==WORN;
            if !worn {p.set_pipeline(match SPECS[layer].pattern {
                ASPHALT => &self.asphalt,
                COURT => &self.court,
                EDGE => &self.edge,
                n if open(n) => &self.open[0],
                _ => &self.pipeline,
            });}
            let mut bound = None;
            for page in pages.values().filter(|p| p.renderable()) {
                let mut parts = page.land_layer(layer).iter().peekable();
                while let Some((first, last)) = visible_run(
                    &mut parts,
                    |c| c.shown(main, view, stats),
                    // Worn ground changes shader within a part, so its parts stay apart.
                    |a, b| !worn && a.end() == b.first_index && a.indices == b.indices,
                ) {
                    first.bind(p, &self.binds[layer + 1], &mut bound);
                    if worn {
                        // Marks blend in the order they were laid, so the two shaders take turns.
                        let mut from=0;
                        for (turn,&end) in first.turns.iter().enumerate() {
                            if end>from {
                                p.set_pipeline(&self.wear[turn%2]);
                                p.draw_indexed(first.first_index+from..first.first_index+end,0,0..1);
                            }
                            from=end;
                        }
                    } else {
                        p.draw_indexed(first.first_index..last.end(), 0, 0..1);
                    }
                    let triangles = u64::from(last.end() - first.first_index) / 3;
                    if SPECS[layer].name.starts_with("pitch"){stats.court_surface_draws+=1;stats.court_surface_triangles+=triangles;}
                    #[cfg(not(target_arch="wasm32"))]
                    if layer==sop_world::land_use::FUNICULAR{
                        stats.funicular_bed_draws+=1;
                        stats.funicular_bed_triangles+=triangles;
                    }else if layer==sop_world::land_use::STREET_WEAR{
                        stats.street_wear_draws+=1;
                        stats.street_wear_triangles+=triangles;
                    }else if layer==sop_world::land_use::WALL_SHADE{
                        stats.wall_shade_draws+=1;
                        stats.wall_shade_triangles+=triangles;
                    }
                    stats.land_use_draws += 1;
                    stats.triangles += triangles;
                }
            }
        }
    }
}
const ASPHALT:u32=1;
const COURT:u32=29;
const EDGE:u32=254;
/// Ground with no joints (open_ground.wgsl).
fn open(pattern:u32)->bool{matches!(pattern,8|26..=28)}
const WORN:u32=255;
/// Where the two wear shaders take turns: the index each run ends at, the first run
/// (possibly empty) being `fs_wear`'s, the next `fs_wear_mend`'s, and so on.
fn turns(vertices:&[sop_world::land_use::Vertex],indices:&[u32])->Box<[u32]>{
    let mut ends=Vec::new();
    let mut mend=false;
    for (k,triangle) in indices.chunks_exact(3).enumerate() {
        let lay=vertices[triangle[0] as usize].lay;
        if ((8. ..512.).contains(&lay) || lay>=2000.)!=mend {
            ends.push(3*k as u32);
            mend=!mend;
        }
    }
    ends.push(indices.len() as u32);
    ends.into()
}
fn part_turns(c:&sop_world::land_use::Part)->Box<[u32]>{
    if sop_world::land_use::SPECS.get(usize::from(c.layer)).is_some_and(|s|s.pattern==WORN) {turns(&c.vertices,&c.indices)} else {Default::default()}
}
// Land parts are immutable and sorted before publication. Keep the
// original court order and leave tunnel depth in its separate pass.
#[cfg(windows)]
pub(super) struct LayerIndex {
    starts: [u16; sop_world::land_use::SPECS.len() + 1],
    present: u64,
}

#[cfg(windows)]
impl LayerIndex {
    pub(super) fn new(layers: impl Iterator<Item = u16>) -> Option<Self> {
        const N: usize = sop_world::land_use::SPECS.len();
        const { assert!(N <= 64); }
        let mut starts = [0u16; N + 1];
        let mut present = 0u64;
        let mut next = 0usize;
        let mut count = 0u16;
        for layer in layers {
            if layer == sop_world::land_use::TUNNEL_DEPTH { break; }
            let i = usize::from(layer);
            if i >= N || next > i + 1 { return None; }
            present |= 1u64 << i;
            starts[next..i + 1].fill(count);
            next = i + 1;
            count = count.checked_add(1)?;
        }
        starts[next..].fill(count);
        Some(Self { starts, present })
    }
}

impl crate::pages::Page {
    fn land_layer(&self, layer: usize) -> &[GpuPart] {
        #[cfg(windows)]
        if let Some(index) = &self.land_index {
            return &self.land[index.starts[layer] as usize..index.starts[layer + 1] as usize];
        }
        let start = self.land.partition_point(|c| (c.layer as usize) < layer);
        let rest = &self.land[start..];
        &rest[..rest.partition_point(|c| (c.layer as usize) == layer)]
    }
}

#[cfg(all(test, windows))]
#[test]
fn land_layer_index_matches_sorted_runs_and_excludes_tunnel_depth() {
    use sop_world::land_use::{SPECS, TUNNEL_DEPTH};
    let last = (SPECS.len() - 1) as u16;
    for layers in [&[][..], &[TUNNEL_DEPTH], &[0, 0, 2, 4, 4, last, TUNNEL_DEPTH], &[last, last]] {
        let index = LayerIndex::new(layers.iter().copied()).unwrap();
        for i in 0..SPECS.len() {
            let from = layers.partition_point(|&v| usize::from(v) < i);
            let to = layers.partition_point(|&v| usize::from(v) <= i);
            assert_eq!(usize::from(index.starts[i])..usize::from(index.starts[i + 1]), from..to);
            assert_eq!(index.present & (1u64 << i) != 0, from < to);
        }
    }
}

// A layer is already in draw order. A skipped part breaks a range and
// stays out of the index stream, including between two visible neighbours.
fn visible_run<'a, T: 'a>(
    parts: &mut std::iter::Peekable<impl Iterator<Item = &'a T>>,
    mut shown: impl FnMut(&T) -> bool,
    adjacent: impl Fn(&T, &T) -> bool,
) -> Option<(&'a T, &'a T)> {
    let first = parts.find(|part| shown(part))?;
    let mut last = first;
    while let Some(next) = parts.next_if(|next| adjacent(last, next)) {
        if !shown(next) {
            break;
        }
        last = next;
    }
    Some((first, last))
}

pub(crate) struct GpuPart {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    first_index: u32,
    pub count: u32,
    /// See `turns`, counted from `first_index`. Empty where one shader draws it all.
    turns: Box<[u32]>,
    pub layer: u16,
    pub bounds: [[f32; 3]; 2],
    pub visibility: sop_world::Visibility,
}
impl GpuPart {
    pub fn bytes(&self) -> u64 {
        // Runs never cross pages. Charge both buffers once at their first row.
        if self.first_index == 0 { self.vertices.size() + self.indices.size() } else { 0 }
    }
    fn end(&self) -> u32 {
        self.first_index + self.count
    }
    fn bind<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        layer: &'a wgpu::BindGroup,
        bound: &mut Option<&'a wgpu::Buffer>,
    ) {
        if bound.is_none() {
            pass.set_bind_group(1, layer, &[]);
        }
        if *bound != Some(&self.indices) {
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            *bound = Some(&self.indices);
        }
    }
    fn shown(
        &self,
        main: crate::source_scene::MainView<'_>,
        view: (bool, bool),
        stats: &mut crate::diagnostics::DrawStats,
    ) -> bool {
        if !self.visibility.visible(view.0, view.1) || !self.visible(*main.matrix) {
            return false;
        }
        if main.hidden(self.bounds) {
            stats.omitted_street_part(u64::from(self.count) / 3);
            return false;
        }
        true
    }
    fn visible(&self, m: [[f32; 4]; 4]) -> bool {
        sop_world::chunks::bounds_visible(self.bounds, glam::Mat4::from_cols_array_2d(&m))
    }
}
impl crate::Renderer {
    pub fn land_use_ready(&self) -> bool {
        self.land_use.is_some()
    }
    pub fn land_use_bytes(&self) -> u64 {
        self.land_use.as_ref().map_or(0, |_| GPU_BYTES)
    }
    pub fn land_use_parts(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .map(|p| p.land.len())
            .sum()
    }
    // Start the full land, wear and cut shaders first. Base, depth and
    // culling variants that share stages can reuse earlier compilation.
    pub(crate) const LAND_COMPILE_ORDER: [usize; 20] = [
        1, 0, 2, 3, 16, 17, 19, 7, 4, 6, 13, 14, 18, 11, 12, 8, 10, 5, 9, 15,
    ];

    pub async fn prepare_land_use(&mut self, samples: u32) -> Result<()> {
        ensure!(self.land_use.is_none(), "land bank already prepared");
        ensure!(self.device.limits().max_inter_stage_shader_variables>=7,"land actual World/fog/wear/lay varying layout");
        self.ensure_ground_mirror().await?;
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("land actual atmosphere")?;
        let ground = self
            .native_asphalt
            .as_ref()
            .context("land actual GRIT/weather bank")?;
        ground.check(&self.lighting_owner, &shared.token, samples)?;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let pixels=walls::pixels()?;
        ensure!(self.device.limits().max_texture_dimension_2d>=1024,"wall source dimensions");
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder=self.device.create_command_encoder(&Default::default());
        let maps=walls::upload(self,&mut encoder,pixels);
        let stone_sampler=walls::sampler(&self.device,self.texture_filtering);
        let entries = [
            (
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(48),
                },
            ),
            (
                1,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            (
                2,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            (
                3,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            (
                4,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            (
                5,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(144),
                },
            ),
            (
                6,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(32),
                },
            ),
            (7,wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false}),
            (8,wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false}),
            (9,wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ]
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            ty,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            count: None,
        });
        ensure!(
            self.device.limits().max_bindings_per_bind_group >= 10,
            "land material bindings"
        );
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source ordered land"),
                entries: &entries,
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source land layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(self.ground_mirror_layout()?),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source land patterns/season/weather"),
                source: wgpu::ShaderSource::Wgsl(crate::source_mirror::ground_shader(&shader()?)?.into()),
            },self.shadow_quality());
        let season = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("land actual season/cut"),
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let scan = ground.scan_view();
        let grit = ground.grit_view();
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let noise = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let mut layers = Vec::new();
        let mut binds = Vec::new();
        binds.try_reserve_exact(sop_world::land_use::SPECS.len()+ROAD_COUNT+1)?;
        layers.try_reserve_exact(sop_world::land_use::SPECS.len()+ROAD_COUNT+1)?;
        for spec in std::iter::once(sop_world::land_use::BASE)
            .chain(sop_world::land_use::SPECS.iter().copied())
            .chain(sop_world::land_use::ROAD_FINISHES)
            .chain([sop_world::land_use::Spec{name:"bridge_shadow",pattern:0,rgb:[0;3],alpha:0.28,season:0}])
        {
            let c = spec.colour();
            let data = [
                c[0],
                c[1],
                c[2],
                spec.alpha,
                spec.pattern as f32,
                spec.season as f32,
                f32::from(spec.laid()),
                f32::from(spec.name=="bridge_shadow"),
            ];
            let b = crate::buffer_upload::create(
                &self.device,
                "Source land layer",
                bytemuck::cast_slice(&data),
                wgpu::BufferUsages::UNIFORM,
            )?;
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("retained Source land layer"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: ground.frame_buffer().as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&scan),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&grit),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&noise),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: season.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: b.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry{binding:7,resource:wgpu::BindingResource::TextureView(&maps[0])},
                    wgpu::BindGroupEntry{binding:8,resource:wgpu::BindingResource::TextureView(&maps[1])},
                    wgpu::BindGroupEntry{binding:9,resource:wgpu::BindingResource::Sampler(&stone_sampler)},
                ],
            });
            layers.push(b);
            binds.push(bind);
        }
        let compact = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32];
        let road_attrs=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        let general = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
        let build = |road:bool,base: bool, double: bool, picture: bool, depth:bool, wall:Option<Wall>,own:Option<&'static str>| {
            let vertex=if road{"vs_land_road"}else{match (wall,base,depth){
                (Some(Wall::Panel),_,_)=>"vs_wall_panel",
                (Some(_),_,_)=>"vs_step_wall",
                (_,true,true)=>"vs_street_depth",
                (_,true,false)=>"vs_land_base",
                _=>"vs_land",
            }};
            let fragment=match wall {
                // The sheet has the wall's colour, for the cracks between its faces.
                Some(Wall::Behind)=>"fs_wall_behind",
                Some(Wall::Back)=>"fs_wall_back",
                Some(Wall::Panel)=>"fs_wall_panel",
                Some(Wall::Face)=>"fs_step_wall",
                _ if depth=>"fs_ground_depth",
                _ if base && picture=>"fs_base_reveal",
                _ if base=>"fs_base_cut",
                _ if picture=>"fs_base",
                _ if road=>own.unwrap_or("fs_land_cut"),
                _=>own.unwrap_or("fs_land"),
            };
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source land base/ordered overlay"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(vertex),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: if base || road { 44 } else { 16 },
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: if road || wall.is_some() { &road_attrs } else if base { &general } else { &compact },
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(fragment),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            blend: if base || depth {
                                None
                            } else {
                                Some(wgpu::BlendState::ALPHA_BLENDING)
                            },
                            write_mask: if depth&&!matches!(wall,Some(Wall::Behind)) {wgpu::ColorWrites::empty()}else{wgpu::ColorWrites::ALL},
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: if double {None} else if matches!(wall,Some(Wall::Back)){Some(wgpu::Face::Front)}else{Some(wgpu::Face::Back)},
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        // Freestanding stone walls have no sheet: without their own
                        // depth whatever is drawn later behind them shows through.
                        depth_write_enabled: Some(depth||matches!(wall,Some(Wall::Panel))),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: if base || picture || depth {
                            Default::default()
                        } else {
                            wgpu::DepthBiasState {
                                constant: -8,
                                slope_scale: -2.,
                                clamp: 0.,
                            }
                        },
                    }),
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
        };
        use crate::antialiasing::street_variants;
        // Front, double, picture overlay, reveal and live overlay retain
        // their exact vertex layouts, depth bias and draw order.
        let ([pipeline, wear, mend, road, front, double, picture_base, reveal_base, street_front, street_double, overhead_depth, behind, back, face, panel, asphalt, earth, earth_road, edge, court], workers) =
            street_variants::prepare_ordered(self, &Self::LAND_COMPILE_ORDER, |slot| match slot {
                0 => build(false,false, true, false, false, None, None),
                1 => build(false,false, true, false, false, None, Some("fs_wear")),
                2 => build(false,false, true, false, false, None, Some("fs_wear_mend")),
                3 => build(true,false,true,false,false,None, None),
                4 => build(false,true, false, false, false, None, None),
                5 => build(false,true, true, false, false, None, None),
                6 => build(false,false, true, true, false, None, None),
                7 => build(false,true, true, true, false, None, None),
                8 => build(false,true, false, false, true, None, None),
                9 => build(false,true, true, false, true, None, None),
                10 => build(false,false, true, false, true, None, None),
                11 => build(false,true,true,false,true,Some(Wall::Behind), None),
                12 => build(false,true,false,false,true,Some(Wall::Back), None),
                13 => build(false,true,false,false,false,Some(Wall::Face), None),
                14 => build(false,true,true,false,false,Some(Wall::Panel), None),
                15 => build(false,false, true, false, false, None, Some("fs_base")),
                16 => build(false,false, true, false, false, None, Some("fs_open")),
                17 => build(true,false, true, false, false, None, Some("fs_open_cut")),
                18 => build(false,false, true, false, false, None, Some("fs_grass_edge")),
                _ => build(false,false, true, false, false, None, Some("fs_court_skin")),
            }, street_variants::pop);
        let base = [front, double];
        let submission = self.queue.submit([encoder.finish()]);
        let validation = validation.pop();
        let oom = oom.pop();
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        for errors in workers { errors.await?; }
        ensure!(
            validation.is_none() && oom.is_none(),
            "land GPU preparation: {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.land_use = Some(Ready {
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
            samples,
            base,street_depth:[street_front,street_double],overhead_depth,walls:[behind,back,face,panel],road,reveal_base,picture_base,
            pipeline,
            asphalt,
            open:[earth,earth_road],
            court,
            wear:[wear,mend],
            edge,
            binds,
            season: season.into(),
            _layers: layers,
            maps,
        });
        Ok(())
    }
}
impl crate::Renderer {
    pub fn expect_tile_land_use(
        &mut self,
        ticket: sop_world::streaming::Ticket,
        bank: Option<&sop_world::land_use::Prepared>,
    ) -> Result<()> {
        let page = self.pages.entry(ticket).or_default();
        ensure!(!page.ready, "land expectation on committed page");
        let n = bank.map_or(0, |p| p.parts.len());
        ensure!(
            page.land_expected.is_none_or(|old| old == n),
            "land page source changed"
        );
        if page.land.capacity() < n {
            page.land.try_reserve_exact(n - page.land.len())?;
        }
        page.land_expected = Some(n);
        page.land_source = bank.is_some();
        Ok(())
    }
    fn check_land_upload(
        &self,
        ticket: sop_world::streaming::Ticket,
        bank: &sop_world::land_use::Prepared,
        at: usize,
    ) -> Result<()> {
        let page = self
            .pages
            .get(&ticket)
            .context("land upload page expectation absent")?;
        ensure!(
            !page.ready
                && page.land_source
                && page.land.len() == at
                && page.land_expected == Some(bank.parts.len()),
            "land page ownership/order"
        );
        ensure!(
            bank.tile == ticket.tile && bank.world.upgrade().is_some(),
            "land actual World retired/foreign"
        );
        Ok(())
    }
    fn validate_land_part(c: &sop_world::land_use::Part) -> Result<()> {
        ensure!(
            ((c.layer as usize) < sop_world::land_use::SPECS.len() || c.layer==sop_world::land_use::TUNNEL_DEPTH && c.visibility.above_only)
                && c.vertices.iter().all(|v| v
                    .position
                    .into_iter()
                    .chain([v.lay])
                    .all(f32::is_finite))
                && c.indices.iter().all(|&i| (i as usize) < c.vertices.len()),
            "land immutable geometry"
        );
        Ok(())
    }
    pub fn upload_land_use_part(
        &mut self,
        ticket: sop_world::streaming::Ticket,
        bank: &sop_world::land_use::Prepared,
        at: usize,
    ) -> Result<()> {
        self.check_land_upload(ticket, bank, at)?;
        let c = bank.parts.get(at).context("land part")?;
        Self::validate_land_part(c)?;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let vertices = crate::buffer_upload::create(
            &self.device,
            "land vertices",
            bytemuck::cast_slice(&c.vertices),
            wgpu::BufferUsages::VERTEX,
        )?;
        let indices = crate::buffer_upload::create(
            &self.device,
            "land indices",
            bytemuck::cast_slice(&c.indices),
            wgpu::BufferUsages::INDEX,
        )?;
        self.poll_device_loss()?;
        self.pages.get_mut(&ticket).unwrap().land.push(GpuPart {
            vertices,
            indices,
            first_index: 0,
            count: c.indices.len() as u32,
            turns: part_turns(c),
            layer: c.layer,
            bounds: c.bounds,
            visibility: c.visibility,
        });
        Ok(())
    }
}
#[cfg(test)]
mod entry_tests {
    use sop_world::land_use::{BASE,ROAD_FINISHES,Vertex};
    #[test]
    fn wall_sheets_stay_behind_their_walls_far_from_the_origin() {
        use glam::{DMat4,DVec3,Mat4,Vec3};
        // The retaining wall at Cerny Most, where the sheet used to cut holes.
        let eye=DVec3::new(7759.059294555144,75.25784274050721,-5198.163684512346);
        let target=DVec3::new(7759.40069924688,75.19787873402777,-5199.101686193788);
        let view:Mat4=(DMat4::perspective_rh(55f64.to_radians(),1.6,0.2,6000.)*DMat4::look_at_rh(eye,target,DVec3::Y)).as_mat4();
        let normal=Vec3::new(-0.68,0.,0.7332);
        let depth=|c:glam::Vec4|f64::from(c.z/c.w);
        let (mut moved,mut sheet)=(f64::MAX,f64::MAX);
        for i in 0..400 {
            let along=f64::from(i)*0.05;
            let p=DVec3::new(7768.23+along*0.7345,73.5+f64::from(i%9)*0.4,-5221.06+along*0.6786).as_vec3();
            let offset=normal*-0.05;
            let surface=view*p.extend(1.);
            moved=moved.min(depth(view*(p+offset).extend(1.))-depth(surface));
            sheet=sheet.min(depth(surface+view*offset.extend(0.))-depth(surface));
        }
        assert!(moved<0.,"moving the sheet in world space is good enough now: {moved:e}");
        assert!(sheet>5e-6,"{sheet:e}");
        let shader=super::shader().unwrap();
        assert!(shader.contains("@invariant @builtin(position) clip"));
        assert_eq!(shader.matches("o.clip=sheet_clip(position,offset);").count(),2);
    }
    #[test]
    fn road_finishes_keep_to_the_patterns_their_entry_knows() {
        assert_eq!(BASE.pattern,super::ASPHALT);
        // Road finishes are drawn by `fs_land_cut`, which knows no poured ground, or by `fs_open_cut`.
        assert!(ROAD_FINISHES.iter().all(|s|!matches!(s.pattern,super::ASPHALT|4|9|super::COURT|super::WORN)));
        assert!(ROAD_FINISHES[..2].iter().all(|s|super::open(s.pattern)));
    }
    #[test]
    fn wear_shaders_take_turns_in_the_order_laid() {
        let triangles=|lays:&[f32]| {
            let vertices:Vec<_>=lays.iter().flat_map(|&lay|[Vertex{position:[0.;3],lay};3]).collect();
            super::turns(&vertices,&(0..vertices.len() as u32).collect::<Vec<_>>())
        };
        // Kerb row, shade, two mends, spray, cellar light.
        assert_eq!(*triangles(&[1100.5,0.4,8.,511.,512.12,2050.5]),[6,12,15,18]);
        assert_eq!(*triangles(&[16.1]),[0,3]);
        assert_eq!(*triangles(&[0.2]),[3]);
    }
}
