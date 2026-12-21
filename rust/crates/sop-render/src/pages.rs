//! Retained indexed pages enter colour visibility only after complete installation.
use crate::Renderer;
use anyhow::Context;
use sop_world::{chunks::Chunk, streaming::Ticket};
#[cfg(not(target_arch="wasm32"))]
mod primary_bounds;
mod storage;
use storage::Storage;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use storage::PrimaryBatch;
mod replacement;
mod view_history;
pub use view_history::OverheadHistory;
pub mod prefix;
#[cfg(not(target_arch="wasm32"))]
pub(crate) mod fallback_retirement;
pub use replacement::PreparedTileReplacement;
#[cfg(not(target_arch="wasm32"))]
pub use replacement::{PreparedTileFallback,TILE_FALLBACK_CPU_BYTES};

/// Callback storage follows an independently replaceable overlay. The GPU
/// debit stays in the page until the last draw has been encoded. Whole-page
/// retirement already fences all its overlays together.
#[cfg(not(target_arch="wasm32"))]
pub struct PageRetirement(sop_world::streaming::TemporaryCpu);
#[cfg(not(target_arch="wasm32"))]
impl PageRetirement {
    pub const BYTES: usize = std::mem::size_of::<(sop_world::streaming::TemporaryGpu,Self)>()
        + 6 * std::mem::size_of::<Box<dyn FnOnce()+Send>>();

    pub fn reserve<T>(cache: &sop_world::streaming::Cache<T>) -> Option<Self> {
        cache.reserve_temporary_cpu(Self::BYTES).map(Self)
    }

    pub fn retire<T>(self, renderer:&Renderer, cache:&mut sop_world::streaming::Cache<T>, ticket:Ticket, bytes:usize) -> anyhow::Result<()> {
        if bytes != 0 {
            let gpu = cache.retire_fine_gpu_bytes(ticket, bytes)?;
            renderer.queue.submit([]);
            renderer.queue.on_submitted_work_done(move || drop((gpu, self.0)));
        }
        Ok(())
    }
}
#[derive(Default)]
pub(super) struct Page {
    pub chimney:Option<crate::chimney_smoke::Page>,
    pub landmarks:Vec<crate::native_landmarks::GpuModel>,
    pub landmark_expected:Option<usize>,
    pub landmark_world:Option<std::sync::Weak<sop_world::bounded::World>>,
    pub close:Option<crate::close_facades::Page>,
    pub trams:Vec<crate::static_tram::GpuPart>,
    pub tram_masks:Vec<crate::static_tram::Mask>,
    pub tram_expected:Option<usize>,pub tram_source:bool,
    pub tram_identity:Option<sop_world::static_tram::Identity>,
    // One-based links leave the physical upload order and every external
    // chunk ordinal intact. Zero terminates a phase (including empty pages).
    pub(super) primary_heads:[usize;4],
    #[cfg(not(target_arch="wasm32"))]
    pub(super) primary_bounds: Option<[[f32; 3]; 2]>,
    pub chunks: Vec<GpuChunk>,
    pub stone: Vec<crate::native_stone::GpuStoneChunk>,
    pub ready: bool,
    /// None preserves legacy/browser readiness semantics; Some is Native Source
    /// TileWorld drawn membership, independent of buffers/upload completion.
    pub(super) render_enabled:Option<bool>,
    pub water_chunks:Option<std::sync::Weak<Vec<Chunk>>>,
    pub land:Vec<crate::land_use::GpuPart>,
    pub land_expected:Option<usize>,
    pub land_source:bool,
    pub fences:Vec<crate::mapped_fences::GpuPart>,
    pub fence_expected:Option<usize>,
    pub fence_source:bool,
    pub fence_identity:Option<sop_world::mapped_fences::Identity>,
    // Drop image handles before scheduling the final owner/credit release.
    #[cfg(not(target_arch="wasm32"))]
    pub(super) fallback_owner:Option<replacement::FallbackOwner>,
}
/// Unpublished GPU handles only. The caller must keep both CPU ownership
/// and GPU submission credit until these handles are dropped.
#[cfg(not(target_arch = "wasm32"))]
pub struct RetiredTile {
    _page: Option<Page>,
}

pub(super) struct GpuChunk {
    primary_next:usize,
    storage: Storage,
    pub count: u32,
    pub double_sided: bool,
    pub visibility: sop_world::Visibility,
    pub material: sop_world::MaterialFamily,
    pub role:sop_world::render_roles::Role,
    written:usize,
    pub(super) bounds: [[f32; 3]; 2],
}
impl GpuChunk {
    pub fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        self.visible_at(self.bounds,matrix)
    }
    pub(super) fn visible_at(&self, bounds:[[f32;3];2], matrix:[[f32;4];4])->bool {
        Chunk {
            vertices: Vec::new(),
            indices: Vec::new(),
            bounds,
            double_sided: self.double_sided,
            visibility: self.visibility,
            material: self.material,
            role: Default::default(),
        }
        .visible(matrix)
    }
}
impl Page {
    /// Build stable Source draw chains once, after all prefixes have landed.
    /// No sorting, allocations or duplicated draw scans on the frame path.
    pub(super) fn publish(&mut self){
        use sop_world::{MaterialFamily as M,render_roles::Role as R};
        let mut heads=[0usize;10];
        let mut tails=[0usize;10];
        for (i,c) in self.chunks.iter_mut().enumerate().rev(){
            let slot=match (c.material,c.role){
                (M::TramBallast,_)=>1,
                (_,R::RoadParkingPaint)=>2,
                (M::LegacyBridge,_)=>3,
                (_,R::RoadLanePaint)=>4,
                (_,R::RoadArrowPaint)=>5,
                (_,R::GroundRoadPaint)=>6,
                (_,R::GroundUtility)=>7,
                (_,R::GroundTread)=>8,
                (_,R::GroundKerb)=>9,
                _=>0,
            };
            c.primary_next=heads[slot];
            if heads[slot]==0 {tails[slot]=i+1;}
            heads[slot]=i+1;
        }
        for (phase,slots) in [0..1,1..3,3..4,4..10].into_iter().enumerate(){
            let mut first=0;
            for slot in slots.rev(){
                if tails[slot]!=0{
                    self.chunks[tails[slot]-1].primary_next=first;
                    first=heads[slot];
                }
            }
            self.primary_heads[phase]=first;
        }
        #[cfg(not(target_arch="wasm32"))]
        {
            self.primary_bounds = primary_bounds::union(self.chunks.iter().map(|c| c.bounds));
        }
        self.ready=true;
    }
    pub(super) fn primary_chunks(&self,phase:Option<usize>)->impl Iterator<Item=&GpuChunk>{
        let mut next=phase.map_or(1,|i|self.primary_heads[i]);
        std::iter::from_fn(move||{
            let chunk=self.chunks.get(next.checked_sub(1)?)?;
            next=if phase.is_some(){chunk.primary_next}else{next+1};
            Some(chunk)
        })
    }

    pub(crate) fn renderable(&self)->bool{self.ready&&self.render_enabled.unwrap_or(true)}
    pub(crate) fn empty()->Self{Self::default()}
    pub(crate) fn draw_sun_shadow<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,kit:&'a crate::sun_shadows::Static,matrix:[[f32;4];4],view:(bool,bool),roof_clutter:bool,stats:&mut crate::diagnostics::DrawStats){
 // Secondary caster visibility is independent of the primary street cone.
 if !self.ready{return;}
 // Bindings are local to the uninterrupted world caster loop. The
 // close/stone and landmark draws below use their own vertex streams.
 #[cfg(not(target_arch="wasm32"))]
 let mut bound_geometry = None;
 for c in &self.chunks {
    if matches!(c.role,sop_world::render_roles::Role::Transmission|sop_world::render_roles::Role::StepWall|sop_world::render_roles::Role::StationGlass|sop_world::render_roles::Role::GroundBase|sop_world::render_roles::Role::GroundOverlay|sop_world::render_roles::Role::GroundUtility|sop_world::render_roles::Role::GroundCourtPaint|sop_world::render_roles::Role::GroundRoadPaint|sop_world::render_roles::Role::GroundTactile|sop_world::render_roles::Role::RoadLanePaint|sop_world::render_roles::Role::RoadParkingPaint|sop_world::render_roles::Role::RoadArrowPaint)||!c.visible(matrix){continue;}
    p.set_pipeline(kit.world(c.double_sided));
    stats.sun_shadow_world_draws+=1;
    stats.sun_shadow_triangles+=u64::from(c.count)/3;
    #[cfg(not(target_arch="wasm32"))]
    if kit.reuse_world_streams {
        stats.sun_shadow_stream_reuses += u64::from(c.draw_primary(p, &mut bound_geometry, 0));
        continue;
    }
    p.set_vertex_buffer(0,c.vertices());
    p.set_index_buffer(c.indices(),wgpu::IndexFormat::Uint32);
    p.draw_indexed(0..c.count,0,0..1);
 }
 for c in self.stone.iter().chain(self.close.iter().flat_map(|p|&p.parts)){if !show_roof_family(c.family,roof_clutter)||!c.visible(matrix){continue;}p.set_pipeline(kit.stone(false));p.set_vertex_buffer(0,c.vertices.slice(..));p.set_index_buffer(c.indices.slice(..),wgpu::IndexFormat::Uint32);p.draw_indexed(0..c.count,0,0..1);stats.sun_shadow_close_draws+=1;stats.sun_shadow_flat_equipment_draws+=u64::from(c.family==sop_world::facade_route::FacadeFamily::FlatEquipment);stats.sun_shadow_triangles+=u64::from(c.count)/3;}
 for model in &self.landmarks{model.draw_sun_shadow(p,kit,matrix,view,stats);}
 }
 pub fn bytes(&self) -> u64 {
        self.chunks
            .iter()
            .map(|c| c.sizes().into_iter().sum::<usize>() as u64)
            .sum::<u64>()
            + self.stone.iter().map(|c| c.bytes()).sum::<u64>()
            + self.close.as_ref().map_or(0,crate::close_facades::Page::bytes)
            + self.land.iter().map(crate::land_use::GpuPart::bytes).sum::<u64>()
            + self.fences.iter().map(crate::mapped_fences::GpuPart::bytes).sum::<u64>()
            + self.trams.iter().map(crate::static_tram::GpuPart::bytes).sum::<u64>()
            + self.tram_masks.iter().map(crate::static_tram::Mask::bytes).sum::<u64>()
            + self.landmarks.iter().map(crate::native_landmarks::GpuModel::bytes).sum::<u64>()
            + self.chimney.as_ref().map_or(0,crate::chimney_smoke::Page::bytes)
    }
    pub(crate) fn buffer_bytes(&self)->u64{
        let bytes=self.bytes()-self.tram_masks.iter().map(|m|m.bytes()-16).sum::<u64>()-self.landmarks.iter().map(crate::native_landmarks::GpuModel::texture_bytes).sum::<u64>();
        #[cfg(not(target_arch="wasm32"))]
        {bytes-self.landmarks.iter().map(crate::native_landmarks::GpuModel::shared_buffer_bytes).sum::<u64>()}
        #[cfg(target_arch="wasm32")]
        {bytes}
    }
    fn commit(&mut self, normal_chunks: usize, stone_chunks: usize) -> anyhow::Result<()> {
        self.check_commit(normal_chunks, stone_chunks)?;
        self.publish();
        Ok(())
    }
    fn check_commit(&self, normal_chunks: usize, stone_chunks: usize) -> anyhow::Result<()> {
        anyhow::ensure!(self.chunks.iter().all(|c|prefix::complete(&c.sizes(),c.written))&&self.stone.iter().all(|c|c.upload_complete()),"incomplete Source page stream prefixes");
        if let Some(chimney)=&self.chimney{chimney.check()?;}
        anyhow::ensure!(self.landmark_expected.is_none_or(|n|self.landmarks.len()==n),"incomplete authored landmark page");
        for model in &self.landmarks{model.check()?;}
        anyhow::ensure!(self.tram_expected.is_none_or(|n|self.trams.len()==n),"incomplete Source tram page");
        anyhow::ensure!(self.trams.iter().all(|p|p.level==0||self.tram_masks.iter().any(|m|m.level==p.level)),"incomplete tram deck masks");
        anyhow::ensure!(self.fence_expected.is_none_or(|n|self.fences.len()==n),"incomplete Source fence page");
        anyhow::ensure!(self.land_expected.is_none_or(|n|self.land.len()==n),"incomplete Source land page");
        anyhow::ensure!(
            !self.ready && self.chunks.len() == normal_chunks && self.stone.len() == stone_chunks,
            "incomplete/already-committed normal+stone tile"
        );
        Ok(())
    }
}
/// Field plus worst-case Page alignment for all49 possible retained owners.
pub const SOURCE_VIEW_PAGE_CPU_BYTES:usize=49*(std::mem::size_of::<Option<bool>>()+std::mem::align_of::<Page>()-1);
impl Renderer {
    /// A secondary page consumer keeps the conservative complete render union.
    /// Merely allocating the inactive atmosphere maps is not an active caster.
    /// The browser's facade-only packet currently supplies none of these inputs.
    pub fn source_secondary_page_interest(&self)->bool{
        let atmosphere=self.shared_atmosphere.as_ref().is_some_and(|s|s.sun_shadows.last.lock().unwrap().is_some()||s.lamps.close.active());
        #[cfg(not(target_arch="wasm32"))]
        let probe=self.car_probe.is_some();
        #[cfg(target_arch="wasm32")]
        let probe=false;
        atmosphere||probe||self.source_mirror.is_some()||self.source_river.is_some()
    }
    /// SAME page owners remain installed. World/source/support readiness is never
    /// changed by this camera-only draw policy, including all secondary consumers.
    pub fn source_page_view(&mut self, view: Option<sop_world::streaming::StreetView>) {
        self.source_page_view_with_overhead(view, None);
    }
    pub fn source_page_view_with_overhead(&mut self, view: Option<sop_world::streaming::StreetView>, overhead: Option<OverheadHistory>) {
        for (ticket, page) in &mut self.pages {
            if view.is_none() && overhead.is_some_and(|top| !top.keeps(ticket.tile, page.render_enabled)) {
                // Still renderable in overhead. A secondary-only upload does
                // not become a formerly shown tile on return to street view.
                page.render_enabled = None;
                continue;
            }
            page.render_enabled = view_history::membership(
                ticket.tile, page.ready, page.render_enabled, view,
            );
        }
    }
    /// Portable foreground's actual retained buffers/textures and CPU HUD/cache
    /// capacities, before construction. Includes the existing hidden HUD atlas;
    /// browser DOM input hints do not make that allocation disappear.
    pub fn portable_foreground_residency(avatar:&sop_world::models::Model,car:&sop_world::models::Model)->anyhow::Result<(usize,usize)>{
        let cpu=std::mem::size_of::<crate::Hud>()
            +(crate::hud::GPU_BYTES as usize/std::mem::size_of::<sop_world::Vertex>())*std::mem::size_of::<sop_world::Vertex>()
            +crate::hud::MAX_ROWS*crate::hud::MAX_COLUMNS*4
            +2*std::mem::size_of::<crate::actors::Actor>();
        let mut gpu=crate::hud::GPU_BYTES as usize + crate::hud::typeface::BYTES;
        for m in [avatar,car] {
            let bytes=m.vertices.len()*std::mem::size_of::<sop_world::models::ActorVertex>()+m.indices.len()*4+std::mem::size_of::<crate::actors::Pose>()
                +usize::try_from(m.baked_actions().map_or(32,|a|a.texture_bytes())).map_err(|_|anyhow::anyhow!("portable foreground atlas overflow"))?;
            gpu=gpu.checked_add(bytes).ok_or_else(||anyhow::anyhow!("portable foreground GPU overflow"))?;
        }
        Ok((cpu,gpu))
    }
    /// Host prepaid CPU owner for the two portable page streams. push growth is
    /// bounded by the next power of two; node allowance includes ticket/map
    /// bookkeeping. Geometry lives in the separately charged PreparedTile.
    pub fn streamed_page_cpu_bytes(tile:&sop_world::tile_job::PreparedTile)->anyhow::Result<usize>{
        fn capacity(n:usize)->anyhow::Result<usize>{if n==0{Ok(0)}else{n.checked_next_power_of_two().map(|n|n.max(4)).ok_or_else(||anyhow::anyhow!("streamed page capacity overflow"))}}
        let normal=capacity(tile.chunks.len())?.checked_mul(std::mem::size_of::<GpuChunk>());
        let facade=capacity(tile.facade_chunks.len())?.checked_mul(std::mem::size_of::<crate::native_stone::GpuStoneChunk>());
        normal.and_then(|n|facade.and_then(|f|n.checked_add(f))).and_then(|n|n.checked_add(std::mem::size_of::<Page>()+128)).ok_or_else(||anyhow::anyhow!("streamed page metadata overflow"))
    }
    /// Stamp the exact immutable input before its first normal GPU chunk.
    pub fn expect_water_ground_owner(&mut self,ticket:Ticket,chunks:&std::sync::Arc<Vec<Chunk>>)->anyhow::Result<()> {
        let page=self.pages.get_mut(&ticket).ok_or_else(||anyhow::anyhow!("water Page expectation order"))?;
        let weak=std::sync::Arc::downgrade(chunks);
        if let Some(old)=&page.water_chunks {anyhow::ensure!(old.ptr_eq(&weak),"water Page ChunkArc changed");}
        else {anyhow::ensure!(!page.ready&&page.chunks.is_empty(),"water owner must precede GPU chunks");page.water_chunks=Some(weak);}
        Ok(())
    }
    pub fn world_material_chunks(&self) -> [usize; 54] {
        let mut counts = [0; 54];
        for c in self
            .pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| &p.chunks)
        {
            counts[c.material.index()] += 1;
        }
        counts
    }
    pub fn world_view(&mut self, street: bool, underground: bool) {
        self.world_view = (street, underground);
        self.ground_picture_street = street;
        self.ground_depth_view = street;
    }
    /// Existing visibility detail and actual street picture are distinct in Photo.
    /// Callers without a separate photo camera use the street flag for both.
    pub fn world_view_with_ground_picture(&mut self, detail: bool, underground: bool, street: bool) {
        self.world_view(detail, underground);
        self.ground_picture_street = street;
        self.ground_depth_view = street;
    }
    pub fn ground_depth_view(&mut self,visible:bool) {
        self.ground_depth_view=visible;
    }
    pub fn world_stone_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .map(|p| {
                p.stone
                    .iter()
                    .chain(p.close.iter().flat_map(|c|&c.parts))
                    .filter(|c| c.family == sop_world::facade_route::FacadeFamily::Stone)
                    .count()
            })
            .sum()
    }
    pub fn world_display_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .map(|p| {
                p.stone
                    .iter()
                    .chain(p.close.iter().flat_map(|c|&c.parts))
                    .filter(|c| c.family == sop_world::facade_route::FacadeFamily::Display)
                    .count()
            })
            .sum()
    }
    pub fn world_shop_sign_chunks(&self) -> usize {
        self.frontage_board_part_count(sop_world::facade_route::FacadeFamily::ShopSign)+self.pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| p.stone.iter().chain(p.close.iter().flat_map(|c|&c.parts)))
            .filter(|c| c.family == sop_world::facade_route::FacadeFamily::ShopSign)
            .count()
    }
    pub fn world_paint_chunks(&self) -> usize {
        self.frontage_board_part_count(sop_world::facade_route::FacadeFamily::Paint)+self.pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| p.stone.iter().chain(p.close.iter().flat_map(|c|&c.parts)))
            .filter(|c| c.family == sop_world::facade_route::FacadeFamily::Paint)
            .count()
    }
    pub fn world_metal_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| p.stone.iter().chain(p.close.iter().flat_map(|c|&c.parts)))
            .filter(|c| c.family == sop_world::facade_route::FacadeFamily::Metal)
            .count()
    }
    pub fn world_finish_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| p.stone.iter().chain(p.close.iter().flat_map(|c|&c.parts)))
            .filter(|c| c.family == sop_world::facade_route::FacadeFamily::Finish)
            .count()
    }
    pub fn world_masonry_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| p.stone.iter().chain(p.close.iter().flat_map(|c|&c.parts)))
            .filter(|c| c.family == sop_world::facade_route::FacadeFamily::Masonry)
            .count()
    }
    pub fn world_atlas_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .map(|p| {
                p.stone
                    .iter()
                    .chain(p.close.iter().flat_map(|c|&c.parts))
                    .filter(|c| c.family == sop_world::facade_route::FacadeFamily::Atlas)
                    .count()
            })
            .sum()
    }
    pub fn world_shell_chunks(&self)->usize{self.pages.values().filter(|p|p.ready).flat_map(|p|&p.stone).filter(|c|matches!(c.family,sop_world::facade_route::FacadeFamily::Shell|sop_world::facade_route::FacadeFamily::OsmBuilding)).count()}
    pub fn world_triangles(&self) -> u64 {
        self.vertex_count as u64 / 3
            + self
                .pages
                .values()
                .filter(|p| p.ready)
                .flat_map(|p| &p.chunks)
                .map(|c| c.count as u64 / 3)
                .sum::<u64>()
            + self
                .pages
                .values()
                .filter(|p| p.ready)
                .flat_map(|p| &p.stone)
                .map(|c| u64::from(c.count) / 3)
                .sum::<u64>()
    }
    pub fn begin_streaming(&mut self) {
        assert!(
            self.double_sided_pipeline.is_some(),
            "prepare streamed pipelines before readiness"
        );
        self.vertices.clear();
        self.vertex_count = 0;
        self.pages.clear();
        self.clear_ground_relief();
        self.clear_frontage_boards();
        if let Some(kit)=&mut self.static_tram{kit.overlays.clear();}
        self.clear_formed_sedan_draws();
        self.clear_formed_coupe_draws();
        self.original_hatch_cockpit = false;
        if let Some(benches)=&mut self.furniture_benches{benches.clear();}
        if let Some(bins) = &mut self.furniture_bins {
            bins.clear();
        }
        if let Some(wires) = &mut self.native_wires {
            wires.clear();
        }
    }
    pub fn retire_tile(&mut self, ticket: Ticket) {
        drop(self.remove_tile(ticket));
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn detach_tile(&mut self, ticket: Ticket) -> RetiredTile {
        let page = self.remove_tile(ticket);
        // Fallback owners issue their own queue submissions on drop.
        // Leave that ordering on the renderer thread.
        RetiredTile { _page: page.filter(|p| p.fallback_owner.is_none()) }
    }
    fn remove_tile(&mut self, ticket: Ticket) -> Option<Page> {
        let page = self.pages.remove(&ticket);
        self.retire_ground_relief(ticket);
        if let Some(benches)=&mut self.furniture_benches{benches.retire(ticket);}
        if let Some(kit)=&mut self.static_tram{kit.overlays.retain(|p|p.ticket!=ticket);}
        if let Some(bins) = &mut self.furniture_bins {
            bins.retire(ticket);
        }
        if let Some(wires) = &mut self.native_wires {
            wires.retire(ticket);
        }
        page
    }
    /// Caller chooses chunks within a per-frame byte budget. Pipeline/bindings
    /// are shared with the resident baseline and never rebuilt for a tile.
    /// Dispatch GPU callbacks around a bounded run of uncommitted page
    /// writes. Check the sticky owner latch for each mapped allocation. The
    /// caller cannot publish or advance its cursor before the final poll.
    #[cfg(not(target_arch="wasm32"))]
    pub fn upload_primary_batch(
        &mut self,
        ticket: Ticket,
        normal: &[Chunk],
        typed: &[sop_world::facade_route::FacadeChunk],
        at: usize,
        budget: &mut usize,
    ) -> anyhow::Result<usize> {
        let start = at.min(normal.len());
        let stone = at - start;
        anyhow::ensure!(at < normal.len() + typed.len(), "primary batch cursor");
        anyhow::ensure!(self.pages.get(&ticket).map_or(at == 0, |p|
            !p.ready && p.chunks.len() == start && p.stone.len() == stone),
            "primary batch owner or ordinal");
        let mut left = *budget;
        let mut end = at;
        while end < normal.len() + typed.len() && end-at < 128 {
            let bytes = if end < normal.len() {
                normal[end].bytes()
            } else {
                typed[end-normal.len()].bytes()
            };
            anyhow::ensure!(bytes <= 4 * 1024 * 1024, "primary upload exceeds frame bound");
            if bytes > left { break; }
            left -= bytes;
            end += 1;
        }
        if end == at { return Ok(0); }
        self.poll_device_loss()?;
        let result = (|| {
            self.stage_run(ticket, &normal[start..end.min(normal.len())])?;
            for c in &typed[stone..end.saturating_sub(normal.len())] {
                self.stage_facade(ticket,&c.geometry,c.family,false)?;
            }
            self.poll_device_loss()
        })();
        if let Err(error) = result {
            if let Some(page) = self.pages.get_mut(&ticket) {
                page.chunks.truncate(start);
                page.stone.truncate(stone);
            }
            return Err(error);
        }
        *budget = left;
        Ok(end-at)
    }
    pub fn upload_chunk(&mut self, ticket: Ticket, chunk: &Chunk) -> anyhow::Result<()> {
        self.poll_device_loss()?;
        self.stage_chunk(ticket,chunk,true)
    }
    fn stage_chunk(&mut self, ticket: Ticket, chunk: &Chunk, poll: bool) -> anyhow::Result<()> {
        self.device_loss.check_owner(&self.lighting_owner)?;
        anyhow::ensure!(
            self.pages.get(&ticket).is_none_or(|p| !p.ready),
            "normal upload into committed tile"
        );
        self.check_chunk_material(chunk)?;
        let vertices = crate::buffer_upload::create(&self.device,"spatial world vertices",bytemuck::cast_slice(&chunk.vertices),wgpu::BufferUsages::VERTEX)?;
        let indices = crate::buffer_upload::create(&self.device,"spatial world indices",bytemuck::cast_slice(&chunk.indices),wgpu::BufferUsages::INDEX)?;
        if poll { self.poll_device_loss()?; } else { self.device_loss.check_owner(&self.lighting_owner)?; }
        let page = self.pages.entry(ticket).or_insert(Page {
            #[cfg(not(target_arch="wasm32"))] fallback_owner:None,
              #[cfg(not(target_arch="wasm32"))] primary_bounds:None,
              primary_heads: [0;4], chunks: Vec::new(),
            stone:Vec::new(), close:None,land:Vec::new(),land_expected:None,land_source:false,fences:Vec::new(),fence_expected:None,fence_source:false,fence_identity:None,trams:Vec::new(),tram_masks:Vec::new(),tram_expected:None,tram_source:false,tram_identity:None,
            ready: false,render_enabled:None,water_chunks:None,landmarks:Vec::new(),landmark_expected:None,landmark_world:None,chimney:None,
        });
        page.chunks.push(GpuChunk {primary_next:0,
            storage: Storage::Separate(vertices,indices),
            count: chunk.indices.len() as u32,
            bounds: chunk.bounds,
            double_sided: chunk.double_sided,
            visibility: chunk.visibility,
            written:chunk.bytes(),
            material: chunk.material,role:chunk.role,
        });
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += chunk.bytes() as u64;
            u.1 += 2;
        }
        Ok(())
    }
    fn check_chunk_material(&self,chunk:&Chunk)->anyhow::Result<()>{
        anyhow::ensure!(
            matches!(chunk.material,sop_world::MaterialFamily::KerbStone|sop_world::MaterialFamily::GraniteTread|sop_world::MaterialFamily::CharlesStone|sop_world::MaterialFamily::FlatLit|sop_world::MaterialFamily::Asphalt|sop_world::MaterialFamily::Pavement|sop_world::MaterialFamily::Setts|sop_world::MaterialFamily::AreaAsphalt|sop_world::MaterialFamily::AreaSetts|sop_world::MaterialFamily::ShelteredAsphalt|sop_world::MaterialFamily::CourtPaint|sop_world::MaterialFamily::ZebraPaint|sop_world::MaterialFamily::TactileStuds|sop_world::MaterialFamily::TactileRibs|sop_world::MaterialFamily::LanePaint|sop_world::MaterialFamily::ParkingPaint|sop_world::MaterialFamily::HatchPaint|sop_world::MaterialFamily::TaperPaint|sop_world::MaterialFamily::CyclePaint|sop_world::MaterialFamily::ArrowPaint|sop_world::MaterialFamily::Dirt|sop_world::MaterialFamily::PathMosaic|sop_world::MaterialFamily::BedLawn|sop_world::MaterialFamily::TramBallast|sop_world::MaterialFamily::LegacyBridge|sop_world::MaterialFamily::AreaFlatLit|sop_world::MaterialFamily::Passage(_)) || self.tunnel_materials.is_some(),
            "prepare tunnel texture bindings before accepting textured chunks"
        );
        if let sop_world::MaterialFamily::Passage(finish)=chunk.material{anyhow::ensure!(finish<26&&self.native_passages_ready(),"complete passage material kit must be ready before tile publication");}
        Ok(())
    }
    /// Source's page CPU quote already pays both final stream vectors. Allocate
    /// them once before prefixes, avoiding uncharged old/new Vec growth.
    pub fn reserve_page_streams(&mut self,ticket:Ticket,normal:usize,facades:usize)->anyhow::Result<()>{
        let normal_bound=normal.max(4).checked_next_power_of_two().context("Source normal prefix capacity overflow")?;let facade_bound=facades.max(4).checked_next_power_of_two().context("Source facade prefix capacity overflow")?;
        let page=self.pages.entry(ticket).or_default();anyhow::ensure!(!page.ready&&page.chunks.is_empty()&&page.stone.is_empty(),"Source prefix initial page phase");
        page.chunks.try_reserve_exact(normal)?;page.stone.try_reserve_exact(facades)?;
        anyhow::ensure!(page.chunks.capacity()<=normal_bound&&page.stone.capacity()<=facade_bound,"Source prefix prepaid CPU capacity");Ok(())
    }
    /// Original buffers/order, populated through the caller's prepaid Queue window.
    pub fn upload_chunk_prefix(&mut self,ticket:Ticket,ordinal:usize,chunk:&Chunk,offset:usize,limit:usize)->anyhow::Result<usize>{
        self.poll_device_loss()?;self.check_chunk_material(chunk)?;
        anyhow::ensure!(self.pages.get(&ticket).is_none_or(|p|!p.ready),"normal prefix into committed page");
        let streams:[&[u8];2]=[bytemuck::cast_slice(&chunk.vertices),bytemuck::cast_slice(&chunk.indices)];
        let sizes=streams.map(|s|s.len());let n=prefix::count(&sizes,offset,limit)?;
        if offset==0{
            let page=self.pages.entry(ticket).or_default();anyhow::ensure!(page.chunks.len()==ordinal,"normal prefix Source ordinal");
            page.chunks.push(GpuChunk {primary_next:0,storage:Storage::Separate(crate::buffer_upload::empty(&self.device,"spatial world vertices",sizes[0],wgpu::BufferUsages::VERTEX)?,crate::buffer_upload::empty(&self.device,"spatial world indices",sizes[1],wgpu::BufferUsages::INDEX)?),count:chunk.indices.len() as u32,bounds:chunk.bounds,double_sided:chunk.double_sided,visibility:chunk.visibility,material:chunk.material,role:chunk.role,written:0});
        }
        let c=self.pages.get_mut(&ticket).and_then(|p|p.chunks.get_mut(ordinal)).context("normal prefix exact page/chunk")?;
        anyhow::ensure!(c.written==offset&&c.sizes()==sizes&&c.material==chunk.material&&c.role==chunk.role&&c.count==chunk.indices.len() as u32&&c.bounds==chunk.bounds&&c.double_sided==chunk.double_sided&&c.visibility==chunk.visibility,"normal prefix immutable source mismatch");
        write_prefix(&self.queue,c.prefix_buffers()?,streams,offset,n)?;c.written+=n;
        if self.profiling{let mut u=self.uploads.lock().unwrap();u.0+=n as u64;u.1+=1;}Ok(n)
    }
    /// Exact current published geometry receipt; CPU-only support is not drawn.
    /// Actual camera-selected visibility, separate from uploaded page readiness.
    pub fn source_view_page_drawn(&self,ticket:Ticket)->bool{self.pages.get(&ticket).is_some_and(Page::renderable)}
    pub fn source_primary_history(&self, ticket: Ticket) -> bool {
        self.pages.get(&ticket).is_some_and(|p| p.ready && p.render_enabled == Some(true))
    }
    pub fn recover_source_primary_history(&mut self, ticket: Ticket) -> anyhow::Result<()> {
        let page = self.pages.get_mut(&ticket).filter(|p| p.ready)
            .context("recovered primary history requires the complete current page")?;
        page.render_enabled = Some(true);
        Ok(())
    }
    pub fn source_view_page_counts(&self)->[usize;2]{[self.pages.values().filter(|p|p.ready).count(),self.pages.values().filter(|p|p.renderable()).count()]}
    pub fn source_tile_drawn(&self,ticket:Ticket)->bool{self.pages.get(&ticket).is_some_and(|p|p.ready)}
    pub fn commit_tile(&mut self, ticket: Ticket) {
        if let Some(page) = self.pages.get_mut(&ticket) {
            assert!(
                page.stone.is_empty(),
                "stone pages require count-checked atomic commit"
            );
            assert!(self.ground_relief.as_ref().is_none_or(|a| a.ready_for(ticket).is_ok()), "requested ground relief requires its upload before commit");
            assert!(page.chunks.iter().all(|c|prefix::complete(&c.sizes(),c.written)),"incomplete Source page stream prefixes");
            page.publish();
            self.publish_ground_relief(ticket);
        }
    }
    /// Same ticket/page and visibility transaction as normal primary chunks.
    pub fn upload_stone_chunk(
        &mut self,
        ticket: Ticket,
        chunk: &sop_world::facade_route::StoneChunk,
    ) -> anyhow::Result<()> {
        self.upload_typed_facade(ticket, chunk, sop_world::facade_route::FacadeFamily::Stone)
    }
    pub fn upload_facade_chunk(
        &mut self,
        ticket: Ticket,
        chunk: &sop_world::facade_route::FacadeChunk,
    ) -> anyhow::Result<()> {
        self.upload_typed_facade(ticket, &chunk.geometry, chunk.family)
    }
    fn upload_typed_facade(
        &mut self,
        ticket: Ticket,
        chunk: &sop_world::facade_route::StoneChunk,
        family: sop_world::facade_route::FacadeFamily,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.pages.get(&ticket).is_none_or(|p| !p.ready),
            "stone upload into committed tile"
        );
        self.poll_device_loss()?;
        self.stage_facade(ticket,chunk,family,true)
    }
    fn stage_facade(&mut self, ticket: Ticket, chunk:&sop_world::facade_route::StoneChunk,
        family:sop_world::facade_route::FacadeFamily, poll:bool) -> anyhow::Result<()> {
        check_facade_style(chunk,family)?;
        self.device_loss.check_owner(&self.lighting_owner)?;
        let mut ready = crate::native_stone::GpuStoneChunk::upload(
            &self.device,
            &chunk.vertices,
            &chunk.attributes,
            &chunk.indices,
            chunk.bounds,
            chunk.visibility,
        )?;
        if poll { self.poll_device_loss()?; } else { self.device_loss.check_owner(&self.lighting_owner)?; }

        ready.family = family;
        let bytes = ready.bytes();
        self.pages
            .entry(ticket)
            .or_insert(Page {
                #[cfg(not(target_arch="wasm32"))] fallback_owner:None,
              #[cfg(not(target_arch="wasm32"))] primary_bounds:None,
              primary_heads: [0;4], chunks: Vec::new(),
                stone:Vec::new(), close:None,land:Vec::new(),land_expected:None,land_source:false,fences:Vec::new(),fence_expected:None,fence_source:false,fence_identity:None,trams:Vec::new(),tram_masks:Vec::new(),tram_expected:None,tram_source:false,tram_identity:None,
                ready: false,render_enabled:None,water_chunks:None,landmarks:Vec::new(),landmark_expected:None,landmark_world:None,chimney:None,
            })
            .stone
            .push(ready);
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += bytes;
            u.1 += 3;
        }
        Ok(())
    }
    /// Same three immutable streams and material guards as the whole upload.
    pub fn upload_facade_chunk_prefix(&mut self,ticket:Ticket,ordinal:usize,chunk:&sop_world::facade_route::FacadeChunk,offset:usize,limit:usize)->anyhow::Result<usize>{
        self.poll_device_loss()?;check_facade_style(&chunk.geometry,chunk.family)?;
        anyhow::ensure!(self.pages.get(&ticket).is_none_or(|p|!p.ready),"facade prefix into committed page");
        let geometry=&chunk.geometry;
        let streams:[&[u8];3]=[bytemuck::cast_slice(&geometry.vertices),bytemuck::cast_slice(&geometry.attributes),bytemuck::cast_slice(&geometry.indices)];
        let sizes=streams.map(|s|s.len());let n=prefix::count(&sizes,offset,limit)?;
        if offset==0{
            let page=self.pages.entry(ticket).or_default();anyhow::ensure!(page.stone.len()==ordinal,"facade prefix Source ordinal");
            let mut ready=crate::native_stone::GpuStoneChunk::upload_prefix_empty(&self.device,&geometry.vertices,&geometry.attributes,&geometry.indices,geometry.bounds,geometry.visibility)?;ready.family=chunk.family;page.stone.push(ready);
        }
        let c=self.pages.get_mut(&ticket).and_then(|p|p.stone.get_mut(ordinal)).context("facade prefix exact page/chunk")?;
        anyhow::ensure!(c.written==offset&&c.vertices.size()==sizes[0] as u64&&c.attributes.size()==sizes[1] as u64&&c.indices.size()==sizes[2] as u64&&c.family==chunk.family&&c.bounds==geometry.bounds&&c.visibility==geometry.visibility&&c.count==geometry.indices.len() as u32,"facade prefix immutable Source mismatch");
        write_prefix(&self.queue,[&c.vertices,&c.attributes,&c.indices],streams,offset,n)?;c.written+=n;
        if self.profiling{let mut u=self.uploads.lock().unwrap();u.0+=n as u64;u.1+=1;}Ok(n)
    }
    /// A complete CPU facade page names BOTH expected buffer streams. A missing
    /// stone upload must never expose above-only coarse replacements by itself.
    pub fn commit_tile_with_stone(
        &mut self,
        ticket: Ticket,
        normal_chunks: usize,
        stone_chunks: usize,
    ) -> anyhow::Result<()> {
        if normal_chunks == 0 && stone_chunks == 0 {
            self.pages.entry(ticket).or_insert(Page {
                #[cfg(not(target_arch="wasm32"))] fallback_owner:None,
              #[cfg(not(target_arch="wasm32"))] primary_bounds:None,
              primary_heads: [0;4], chunks: Vec::new(),
                stone:Vec::new(), close:None,land:Vec::new(),land_expected:None,land_source:false,fences:Vec::new(),fence_expected:None,fence_source:false,fence_identity:None,trams:Vec::new(),tram_masks:Vec::new(),tram_expected:None,tram_source:false,tram_identity:None,
                ready: false,render_enabled:None,water_chunks:None,landmarks:Vec::new(),landmark_expected:None,landmark_world:None,chimney:None,
            });
        }
        // A requested Source relief/sky view is part of the same page.
        self.ground_relief_commit_gate(ticket)?;
        let page = self
            .pages
            .get_mut(&ticket)
            .ok_or_else(|| anyhow::anyhow!("missing tile upload page"))?;
        page.commit(normal_chunks, stone_chunks)?;
        self.publish_ground_relief(ticket);
        Ok(())
    }
    pub fn commit_tile_with_facades(
        &mut self,
        ticket: Ticket,
        normal_chunks: usize,
        facade_chunks: usize,
    ) -> anyhow::Result<()> {
        self.commit_tile_with_stone(ticket, normal_chunks, facade_chunks)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_either_primary_stream_cannot_commit_page() {
        let mut p = Page {
            #[cfg(not(target_arch="wasm32"))] fallback_owner:None,
              #[cfg(not(target_arch="wasm32"))] primary_bounds:None,
              primary_heads: [0;4], chunks: Vec::new(),
            stone:Vec::new(), close:None,land:Vec::new(),land_expected:None,land_source:false,fences:Vec::new(),fence_expected:None,fence_source:false,fence_identity:None,trams:Vec::new(),tram_masks:Vec::new(),tram_expected:None,tram_source:false,tram_identity:None,
            ready: false,render_enabled:None,water_chunks:None,landmarks:Vec::new(),landmark_expected:None,landmark_world:None,chimney:None,
        };
        assert!(p.commit(1, 0).is_err());
        assert!(!p.ready);
        assert!(p.commit(0, 1).is_err());
        assert!(!p.ready);
        p.land_expected=Some(1);
        assert!(p.commit(0,0).is_err());
        assert!(!p.ready);
        p.land_expected=Some(0);
        p.commit(0, 0).unwrap();
        assert!(p.ready);
        assert!(p.renderable());p.render_enabled=Some(false);assert!(p.ready&&!p.renderable());p.render_enabled=Some(true);assert!(p.renderable());p.render_enabled=None;assert!(p.renderable());
        assert!(p.commit(0, 0).is_err());
        assert_eq!(p.bytes(), 0);
    }
}

fn write_prefix<const N:usize>(queue:&wgpu::Queue,buffers:[&wgpu::Buffer;N],streams:[&[u8];N],offset:usize,bytes:usize)->anyhow::Result<()>{
    let ranges=prefix::ranges(streams.map(|s|s.len()),offset,bytes)?;
    for ((buffer,stream),(from,len)) in buffers.into_iter().zip(streams).zip(ranges){if len>0{queue.write_buffer(buffer,from as u64,&stream[from..from+len]);}}
    Ok(())
}

fn check_facade_style(chunk:&sop_world::facade_route::StoneChunk,family:sop_world::facade_route::FacadeFamily)->anyhow::Result<()>{
        if family == sop_world::facade_route::FacadeFamily::Display {
            anyhow::ensure!(
                chunk.attributes.iter().all(|a| a.detail[2] == 9.),
                "display chunk contains non-display surfaces"
            );
        }
        if family == sop_world::facade_route::FacadeFamily::ShopSign {
            anyhow::ensure!(
                chunk.attributes.iter().all(|a| a.detail[2] == 13.),
                "shop sign chunk contains unsupported surfaces"
            );
        }
        if family == sop_world::facade_route::FacadeFamily::Paint {
            anyhow::ensure!(
                chunk
                    .attributes
                    .iter()
                    .all(|a| matches!(a.detail[2], 11. | 12.)),
                "paint chunk contains unsupported surfaces"
            );
        }
        if family == sop_world::facade_route::FacadeFamily::Metal {
            anyhow::ensure!(
                chunk
                    .attributes
                    .iter()
                    .all(|a| matches!(a.detail[2], 6. | 8. | 15.)),
                "metal chunk contains unsupported surfaces"
            );
        }
        if family == sop_world::facade_route::FacadeFamily::Finish {
            anyhow::ensure!(
                chunk
                    .attributes
                    .iter()
                    .all(|a| matches!(a.detail[2], 7. | 10. | 14. | 16.)),
                "finish chunk contains unsupported surfaces"
            );
        }
        if family == sop_world::facade_route::FacadeFamily::Masonry {
            anyhow::ensure!(
                chunk.attributes.iter().all(|a| a.detail[2] == 0.),
                "masonry chunk contains unsupported surfaces"
            );
        }
        if family == sop_world::facade_route::FacadeFamily::Atlas {
            anyhow::ensure!(
                chunk
                    .attributes
                    .iter()
                    .all(|a| a.detail[2] == 1. || a.detail[2] == 5.),
                "atlas chunk contains unsupported surfaces"
            );
        }
        if family==sop_world::facade_route::FacadeFamily::Shell {
            anyhow::ensure!(chunk.attributes.iter().all(|a|a.detail[0]==-1.&&a.detail[1]==1.&&a.detail[2]==1.&&matches!(a.detail[3],-1.|0.)&&a.facade[2]>0.&&(0.0..5.0).contains(&a.facade[3])&&a.sky.is_finite()),"shell Source attributes/exclusions");
        }
        if matches!(family,sop_world::facade_route::FacadeFamily::OsmBuilding|sop_world::facade_route::FacadeFamily::FlatEquipment){anyhow::ensure!(chunk.attributes.iter().all(|a|a.detail[0]==-1.&&a.detail[1]==1.&&a.detail[2]==1.&&matches!(a.detail[3],-1.|0.)&&a.facade[2]>=0.&&(0.0..14.0).contains(&a.facade[3])&&a.sky.is_finite()),"OSM actual Source wall/roof/equipment attributes");}
        if family==sop_world::facade_route::FacadeFamily::RoofSurface{anyhow::ensure!(chunk.vertices.iter().all(|v|v.normal[1]>0.15)&&chunk.attributes.iter().all(|a|a.detail==[-1.,1.,1.,0.]&&a.facade.iter().all(|v|v.is_finite())&&(0.0..11.0).contains(&a.facade[3])&&a.sky.is_finite()),"IPR exact-parent Source roof attributes");}
        if family==sop_world::facade_route::FacadeFamily::RoofClutter{anyhow::ensure!(chunk.attributes.iter().all(|a|a.detail==[-1.,1.,1.,0.]&&a.facade[2]==0.&&matches!(a.facade[3],0.|1.|2.|3.|4.|5.)&&a.sky.is_finite()),"roof clutter complete Source material attributes");}
        if family==sop_world::facade_route::FacadeFamily::Shelter {
            anyhow::ensure!(chunk.attributes.iter().all(|a|a.detail==[-1.,1.,1.,0.]&&a.facade[2]==0.&&(a.facade[3]==0.||(a.facade[3]==5.&&a.facade[0]==0.))&&a.sky.is_finite()),"shelter actual Source BLANK/roof attributes");
        }
    Ok(())
}

// A retained high-detail page must agree across the camera, mirrors and sun.
pub(crate) fn show_roof_family(family: sop_world::facade_route::FacadeFamily, clutter: bool) -> bool {
    clutter || family != sop_world::facade_route::FacadeFamily::RoofClutter
}

#[test]
fn disabling_roof_clutter_preserves_flat_equipment_and_roofs() {
    use sop_world::facade_route::FacadeFamily::*;
    assert!(!show_roof_family(RoofClutter, false));
    assert!(show_roof_family(RoofClutter, true));
    for family in [FlatEquipment, RoofSurface, OsmBuilding, Shell] {
        assert!(show_roof_family(family, false));
    }
}
