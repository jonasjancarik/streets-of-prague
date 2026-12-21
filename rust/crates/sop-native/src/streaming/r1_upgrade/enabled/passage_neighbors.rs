use super::*;
use sop_world::streaming::Demand;
use sop_world::native_wires::Coverage as GroundPin;
// cpu_required is scheduling priority. An already paid Collision World can
// alternate between support and optional retention without changing owner.
// Losing the ticket, requesting an image or starting an upload invalidates
// the CPU-only role. gpu_requested() includes required images.
pub(super) fn unshown(row: &sop_world::streaming::Resident<PreparedTile>) -> bool {
    row.readiness == Readiness::Collision && !row.gpu_requested() && row.gpu_bytes == 0
}

fn usable(row: &sop_world::streaming::Resident<PreparedTile>, world_only: bool) -> bool {
    matches!(row.readiness, Readiness::Coarse | Readiness::Fine)
        || world_only && unshown(row)
}

#[derive(Clone)]
pub(super) struct GroundNeighbor{ticket:Ticket,world_only:bool,digest:[u8;32],world:Weak<World>,index:Weak<MapIndex>}
impl GroundNeighbor{
    pub(super) fn covers(&self,id:TileId)->bool{self.ticket.tile==id}
    pub(super) fn from_prepared(ticket:Ticket,p:&PreparedTile,world_only:bool)->Result<Self>{
        ensure!(p.world.source_ground&&p.world.tiles.len()==1&&[p.world.tiles[0].metadata.i,p.world.tiles[0].metadata.j]==[ticket.tile.0,ticket.tile.1],"actual Source ground donor ticket/profile");
        Ok(Self{ticket,world_only,digest:p.source_digest,world:Arc::downgrade(&p.world),index:Arc::downgrade(&p.world.index)})
    }
    pub(super) fn status(&self,cache:&Cache<PreparedTile>)->serde_json::Value{serde_json::json!({"ticket":self.ticket,"source_digest":self.digest,"current_ground_owner":self.current(cache)})}
    pub(super) fn current(&self,cache:&Cache<PreparedTile>)->bool{
        cache.resident(self.ticket.tile).filter(|r|r.ticket==self.ticket&&usable(r,self.world_only)).and_then(|r|r.payload.as_ref()).is_some_and(|p|
            p.world.source_ground&&p.source_digest==self.digest&&self.world.as_ptr()==Arc::as_ptr(&p.world)&&self.index.as_ptr()==Arc::as_ptr(&p.world.index))
    }
}
// Selection must inspect donor readiness without cloning its potentially large
// sampled ground. Only the single selected job constructs/charges those pins.
pub(super) fn uses_ground_neighbors(home:&PreparedTile,landmarks:bool)->Result<bool>{
    if !home.world.passages.required_ground_neighbors().is_empty(){return Ok(true);}
    if landmarks&&let Some(source)=home.source_context.as_ref(){
        let id=TileId(home.world.tiles[0].metadata.i,home.world.tiles[0].metadata.j);
        for entry in source.landmark_entries(id)?.filter(|e|sop_world::landmarks::coupled_neighbor(e).is_some()&&e.home==Some(id)){
            if entry.tiles.iter().any(|&tile|tile!=id){return Ok(true);}
        }
    }
    Ok(false)
}
pub(super) fn ground_neighbors_ready(cache:&Cache<PreparedTile>,home:&PreparedTile,landmarks:bool,world_only:bool)->Result<bool>{
    let current=|id|cache.resident(id).filter(|r|usable(r,world_only)).and_then(|r|r.payload.as_ref()).is_some_and(|p|p.world.source_ground&&Arc::ptr_eq(&home.world.index,&p.world.index));
    if !home.world.passages.required_ground_neighbors().iter().copied().all(current){return Ok(false);}
    if landmarks&&let Some(source)=home.source_context.as_ref(){
        let id=TileId(home.world.tiles[0].metadata.i,home.world.tiles[0].metadata.j);
        for entry in source.landmark_entries(id)?.filter(|e|sop_world::landmarks::coupled_neighbor(e).is_some()&&e.home==Some(id)){
            for &tile in entry.tiles.iter().filter(|&&tile| tile != id) {
                if !current(tile) { return Ok(false); }
                let donor = cache.resident(tile).and_then(|r| r.payload.as_ref())
                    .context("landmark passage ground owner retired")?;
                if donor.world.passages.required_ground_neighbors().contains(&id)
                    && (donor.world.passages.prepared.is_none() || !current(id)) {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}
pub(super) fn ground_neighbors(cache:&Cache<PreparedTile>,home:&PreparedTile,landmarks:bool,world_only:bool)->Result<Option<(Vec<GroundPin>,Vec<GroundNeighbor>)>>{
    let mut needed=home.world.passages.required_ground_neighbors().to_vec();
    if landmarks && let Some(source)=home.source_context.as_ref(){
        let id=TileId(home.world.tiles[0].metadata.i,home.world.tiles[0].metadata.j);
        for entry in source.landmark_entries(id)?.filter(|e|sop_world::landmarks::coupled_neighbor(e).is_some()&&e.home==Some(id)){
            for &neighbor in entry.tiles.iter().filter(|&&tile| tile != id) {
                if !needed.contains(&neighbor) { needed.push(neighbor); }
                // The alias is rebuilt on the neighboring tile. A passage there
                // can sample the current home in return. Pin the old ticket and
                // charge it like every other donor until replacement commits.
                let Some(donor) = cache.resident(neighbor).and_then(|r| r.payload.as_ref())
                    else { return Ok(None); };
                if donor.world.passages.required_ground_neighbors().contains(&id) {
                    if donor.world.passages.prepared.is_none() { return Ok(None); }
                    if !needed.contains(&id) { needed.push(id); }
                }
            }
        }
    }
    ensure!(needed.len()<=8,"actual Source neighbor bound");
    let mut pins=Vec::new();let mut stamps=Vec::new();pins.try_reserve_exact(needed.len())?;stamps.try_reserve_exact(needed.len())?;
    for id in needed{
        let Some(row)=cache.resident(id).filter(|r|r.payload.is_some()&&usable(r,world_only))else{return Ok(None);};let p=row.payload.as_ref().unwrap();
        if !p.world.source_ground{return Ok(None);}
        ensure!(Arc::ptr_eq(&home.world.index,&p.world.index),"actual passage neighbor map scope changed");
        pins.push(GroundPin::from_prepared_ground(row.ticket,p)?);
        stamps.push(GroundNeighbor::from_prepared(row.ticket,p,world_only)?);
    }
    Ok(Some((pins,stamps)))
}

mod demand;

impl Streaming {
    pub(super) fn passage_world_only(&self, id:TileId, physics:Option<&Physics>) -> bool {
        self.cache.resident(id).is_some_and(|row| unshown(row)
            && !self.required_gpu.protected(row.ticket) && !physics.is_some_and(|p|p.capture_required(id))
            && row.payload.as_ref().is_some_and(|p|p.world.source_ground && !p.world.landmarks.attempted
                && matches!(p.physics,Ok(None)) && !p.world.passages.required_ground_neighbors().is_empty()))
    }

    pub(crate) fn retain_openings(&self, demand: &mut Vec<Demand>) {
        // Only after the complete real view/support union. These optional
        // CPU tickets cannot start a fetch or displace another page.
        demand::keep_openings(demand, self.cache.tile_limit().min(49), self.cache.residents().filter_map(|r| {
            unfinished_opening(r.payload.as_ref()?).then_some(r.ticket.tile)
        }));
    }

    pub(crate) fn add_passage_ground_demands(&mut self,demand:&mut Vec<Demand>,physics:Option<&Physics>,renderer:&Renderer,cold:bool)->Result<()> {
        // Wire, overlay and render dependencies can enter after the base pass.
        // On the next frame their actual pending openings also need donors.
        let refused = demand::extend(demand, self.cache.tile_limit(), || self.cache.residents().filter_map(|row| {
            let world=&row.payload.as_ref()?.world;
            let passages = &world.passages;
            // A shadow/view owner may join after this base demand pass.
            // Rebuilding its prepared lining still consumes the original
            // ground neighbors, even when there are no unfinished openings.
            let quality = world.render_spacing != self.ground_spacing
                || !crate::streaming::ground_spacing::roof_matches(world.render_roof_clutter, self.roof_clutter);
            Some((row.ticket.tile, passages.required_ground_neighbors(),
                demand::needs_ground(!passages.pending_ground_neighbors().is_empty(),
                    self.required_gpu.protected(row.ticket),quality)))
        }), |id| self.landmark_ground_required(id), |id| {
            if self.upgrades.pending.as_ref().is_some_and(|job| job.key.replacement.old().tile == id) {
                return true;
            }
            let Some(p) = self.cache.resident(id).and_then(|r| r.payload.as_ref()) else { return true };
            p.world.passages.prepared.is_none()
                || !p.world.source_ground
                || p.world.render_spacing != self.ground_spacing
                || !crate::streaming::ground_spacing::roof_matches(p.world.render_roof_clutter, self.roof_clutter)
                || (physics.is_some_and(|s| s.capture_required(id)) && matches!(&p.physics, Ok(None)))
                || self.needs_landmark_upgrade(renderer, id, p)
        }, |id| cold && self.cache.resident(id).is_some_and(|r|
            !self.required_gpu.protected(r.ticket)
            && !renderer.source_view_page_drawn(self.upgrades.fallback_ticket(&self.cache,r.ticket).unwrap_or(r.ticket))
            && !physics.is_some_and(|p|p.capture_required(id))
            && !self.upgrades.pending.as_ref().is_some_and(|job|job.key.replacement.old()==r.ticket)),
            |id| self.passage_world_only(id, physics))?;
        if refused {
            self.upgrades.ground_demand_refusals=self.upgrades.ground_demand_refusals.saturating_add(1);
            self.upgrades.wait=Some("actual_passage_neighbor_cache_demand_limit");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::{Files,ready};
    use sop_world::{AssetSource,streaming::{Budget,TileId}};
    use std::path::PathBuf;
    #[test]
    fn actual_regular_ground_donor_rejects_reloaded_ticket_digest_and_world_scope() {
        let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
        let id=TileId(2,2);
        let mut cache=Cache::new(Budget{cpu_bytes:768*1024*1024,gpu_bytes:512*1024*1024,..Budget::default()}).unwrap();
        let mut old=None;
        let mut digest=None;
        for _ in 0..2 {
            cache.reconcile([Demand{cpu_required:true,gpu_requested:false,tile:id,priority:0,required:false}]).unwrap();
            let ticket=cache.requests()[0];
            let tile=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground()
                .build_with_sources(index.clone(),Some(sources.clone())).unwrap();
            assert!(tile.world.source_ground&&matches!(tile.physics,Ok(None)));
            let stamp=GroundNeighbor::from_prepared(ticket,&tile,false).unwrap();
            let cpu_stamp=GroundNeighbor::from_prepared(ticket,&tile,true).unwrap();
            if let Some(expected)=digest{assert_eq!(tile.source_digest,expected);}else{digest=Some(tile.source_digest);}
            let bytes=tile.cpu_budget_bytes;
            assert!(cache.finish(ticket,Ok((tile,bytes))));
            let replacement = cache.begin_replacement(ticket, 0).unwrap();
            let page = cache.resident(id).unwrap().payload.as_ref().unwrap();
            let job = Key {
                spacing: None, roof_clutter: true, physical: None, capture: false, scene: false,
                world_only: true, passage_admitted: true, neighbors: Vec::new(), epoch: 7,
                replacement, digest: page.source_digest, land_admitted: false, fences_admitted: false,
                tram_admitted: false, shell_admitted: false, world: Arc::downgrade(&page.world),
                chunks: Arc::downgrade(&page.chunks), index: Arc::downgrade(&page.world.index),
            };
            for cpu_required in [true, false, true, false] {
                cache.reconcile([Demand { tile: id, priority: u64::MAX, required: false,
                    cpu_required, gpu_requested: false }]).unwrap();
                assert!(job.current(7, &cache));
                assert!(cpu_stamp.current(&cache));
                assert!(!stamp.current(&cache), "no draw or Scene readiness inferred");
                assert_eq!(cache.counts().cpu_bytes, bytes);
            }
            cache.reconcile([Demand { tile: id, priority: 0, required: false,
                cpu_required: false, gpu_requested: true }]).unwrap();
            assert!(!job.current(7, &cache));
            assert!(!cpu_stamp.current(&cache));
            assert!(cache.cancel_replacement(&job.replacement));
            cache.reconcile([Demand{cpu_required:true,gpu_requested:true,tile:id,priority:0,required:true}]).unwrap();
            assert!(!cpu_stamp.current(&cache));
            // CPU cache-owner fixture only; no GPU or appearance qualification.
            assert!(cache.coarse_ready(ticket,0));
            assert!(stamp.current(&cache));
            if let Some(old)=old.as_ref(){assert!(!GroundNeighbor::current(old,&cache));}
            let mut bad=stamp.clone();bad.digest[0]^=1;assert!(!bad.current(&cache));
            let mut bad=stamp.clone();bad.world=Weak::new();assert!(!bad.current(&cache));
            let mut bad=stamp.clone();bad.index=Weak::new();assert!(!bad.current(&cache));
            cache.reconcile([]).unwrap();assert!(!stamp.current(&cache));
            old=Some(stamp);
        }
        assert_eq!(cache.counts().cpu_bytes,0);
    }
}
