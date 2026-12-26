//! One-hop immutable render-floor dependencies. Receiver-only pages retain
//! complete real World/chunk/proof data, never a new GPU or recursive halo.
use crate::native_static_tram_jobs;
use anyhow::{Result, ensure};
use sop_world::{
    streaming::{Cache, Demand, Ticket, TileId},
    tile_job::PreparedTile,
};

#[derive(Debug)]
struct Capacity {
    limit: usize,
    tile: TileId,
}
impl std::fmt::Display for Capacity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "complete overlay ground dependency union exceeds {} funded owners at {}_{}",
            self.limit, self.tile.0, self.tile.1)
    }
}
impl std::error::Error for Capacity {}
pub(super) fn capacity_error(e: &anyhow::Error) -> bool {
    e.is::<Capacity>()
}
fn projected(p: &PreparedTile) -> bool {
    p.static_tram
        .as_ref()
        .ok()
        .and_then(|b| b.as_deref())
        .is_some_and(|b| {
            b.parts.iter().any(|p| {
                p.level == 0
                    && !p.indices.is_empty()
                    && matches!(
                        p.kind,
                        sop_world::static_tram::Kind::Rail | sop_world::static_tram::Kind::Trambed
                    )
            })
        })
}
// An optional image can spend a slot even on a tile with no rails:
// another tile may need its ground and promote that row to cpu_required.
// Keep that ground, defer the optional picture and recheck the union.
pub(super) fn defer_unallocated<T>(
    cache: &Cache<T>,
    demand: &mut [Demand],
    render: &[TileId],
    pinned: impl Fn(TileId) -> bool,
) -> usize {
    let mut count = 0;
    for d in demand {
        if d.gpu_requested
            && !d.required
            && !render.contains(&d.tile)
            && cache.resident(d.tile).is_none_or(|r| r.gpu_bytes == 0)
            && !pinned(d.tile)
        {
            d.gpu_requested = false;
            count += 1;
        }
    }
    count
}

#[derive(Clone, Copy)]
pub(crate) struct Tiles {
    rows: [TileId; super::CPU_WORLDS],
    limit: usize,
    len: usize,
}
impl Default for Tiles {
    fn default() -> Self {
        Self {
            rows: [TileId(0, 0); super::CPU_WORLDS],
            limit: 49,
            len: 0,
        }
    }
}
impl Tiles {
    // Before publishing a street cone or probe, use the same split as
    // the final receiver plan. A duplicate GPU request for a CPU support
    // tile spends an image slot, whichever row was seen first.
    pub(super) fn check_view(
        demand: &[Demand], images: impl Iterator<Item=(TileId,bool)>, limit:usize,
    ) -> Result<()> {
        let mut complete=Self::default();
        for (tile,required) in images {
            if required || demand.iter().any(|d| d.tile==tile && d.cpu_required) {
                complete.add(tile)?;
            }
        }
        complete.finish_support(demand, &[], limit)?;
        Ok(())
    }
    fn finish_support(mut self, demand: &[Demand], ground: &[TileId], support_limit: usize) -> Result<usize> {
        if support_limit > 49 {
            // Prove the 49-image limit first, including any receiver which
            // will gain cpu_required when this plan is applied.
            for d in demand {
                if d.required || d.gpu_requested && (d.cpu_required || ground.contains(&d.tile)
                    || demand.iter().any(|other| other.tile == d.tile && other.cpu_required))
                {
                    self.add(d.tile)?;
                }
            }
            self.limit = support_limit.min(super::CPU_WORLDS);
        }
        for &tile in ground {
            self.add(tile)?;
        }
        for d in demand.iter().filter(|d| d.cpu_required || d.required) {
            self.add(d.tile)?;
        }
        Ok(self.len)
    }

    pub fn add(&mut self, id: TileId) -> Result<()> {
        if !self.contains(id) {
            ensure!(self.len < self.limit, Capacity { limit: self.limit, tile: id });
            self.rows[self.len] = id;
            self.len += 1;
        }
        Ok(())
    }
    pub fn contains(&self, id: TileId) -> bool {
        self.slice().contains(&id)
    }
    pub fn slice(&self) -> &[TileId] {
        &self.rows[..self.len]
    }
}
#[derive(Default, Clone, Copy)]
pub(crate) struct Plan {
    pub sources: Tiles,
    pub cpu: Tiles,
    pub additions: Tiles,
    donor_only: Tiles,
    support_limit: usize,
}
impl Plan {
    pub fn prepare(
        cache: &Cache<PreparedTile>,
        rails: &native_static_tram_jobs::State,
        bed: &native_static_tram_jobs::State,
        demand: &[Demand],
        render: &[TileId],
    ) -> Result<Self> {
        // Keep the 49-image proof even when ground can use extra CPU slots.
        Self { support_limit: cache.tile_limit(), ..Self::default() }
            .project(cache, rails, bed, demand, render, None)
    }
    pub(super) fn protected_count(&self,demand:&[Demand],render:&[TileId])->Result<usize>{
        // Rail images and their ground receivers have different budgets.
        // A terrain-only donor cannot use up the last image slot.
        let mut complete = self.sources;
        for &id in render { complete.add(id)?; }
        complete.finish_support(demand, self.cpu.slice(), self.support_limit)
    }
    // A speculative retirement must prove the whole union before the first
    // mutation. In particular keep the exact CPU opening that led us to
    // request a new ground donor even if its old receiver role goes away.
    pub(super) fn after_retirement(
        cache: &Cache<PreparedTile>,
        rails: &native_static_tram_jobs::State,
        bed: &native_static_tram_jobs::State,
        demand: &[Demand],
        render: &[TileId],
        protected: impl Fn(Ticket) -> bool,
    ) -> Result<Option<(Ticket, Self)>> {
        for r in cache.residents() {
            if r.required() || r.gpu_bytes == 0 || render.contains(&r.ticket.tile)
                || protected(r.ticket) || !r.payload.as_ref().is_some_and(projected)
                || demand.iter().any(|d| d.tile == r.ticket.tile && d.required)
            {
                continue;
            }
            let candidate = Self { support_limit: cache.tile_limit(), ..Self::default() };
            let mut plan = match candidate.project(cache, rails, bed, demand, render, Some(r.ticket)) {
                Ok(plan) => plan,
                Err(e) if capacity_error(&e) => continue,
                Err(e) => return Err(e),
            };
            let fit = (|| -> Result<()> {
                for row in cache.residents() {
                    let Some(p) = row.payload.as_ref() else { continue };
                    if !p.world.passages.pending_ground_neighbors().is_empty() {
                        plan.cpu.add(row.ticket.tile)?;
                        plan.additions.add(row.ticket.tile)?;
                    }
                }
                plan.protected_count(demand, render)?;
                Ok(())
            })();
            if fit.is_ok() { return Ok(Some((r.ticket, plan))); }
        }
        Ok(None)
    }
    fn set_ground_limit(&mut self) {
        if self.support_limit > 49 {
            let limit = self.support_limit.min(super::CPU_WORLDS);
            self.cpu.limit = limit;
            self.additions.limit = limit;
            self.donor_only.limit = limit;
        }
    }
    fn project(
        mut self,
        cache: &Cache<PreparedTile>,
        rails: &native_static_tram_jobs::State,
        bed: &native_static_tram_jobs::State,
        demand: &[Demand],
        render: &[TileId],
        retire: Option<Ticket>,
    ) -> Result<Self> {
        self.set_ground_limit();
        let mut out=self;
        // Freeze actual draw consumers BEFORE adding any receivers. A World
        // queried by Crowd/physics is not itself a rail image: promoting a
        // ground-only donor for that query would recursively require floors
        // for its unused image. Keep every requested/retained image source.
        for r in cache.residents() {
            let Some(p) = r.payload.as_ref() else {
                continue;
            };
            let draw = retire != Some(r.ticket) && (
                demand.iter().any(|d| d.tile == r.ticket.tile && (d.required || d.gpu_requested))
                || render.contains(&r.ticket.tile) || r.gpu_bytes != 0
            );
            let source = projected(p);
            if source {
                if draw {
                    out.sources.add(r.ticket.tile)?;
                } else if demand.iter().any(|d|d.tile==r.ticket.tile) {
                    // The complete immutable World/IR remains Cache-owned.
                    // Only the optional projection coordinator stays dormant
                    // until an actual image demand promotes this same ticket.
                    out.donor_only.add(r.ticket.tile)?;
                }
            }
        }
        let mut plan = out.expand(demand, render, |id, cpu| {
            let ticket = cache.resident(id).expect("frozen current source").ticket;
            for state in [rails, bed] {
                for &receiver in state.receiver_tiles(cache, ticket)?.iter() {
                    cpu.add(receiver)?;
                }
            }
            Ok(())
        })?;
        // A rail receiver can itself own a completed passage. Keep its paid
        // ground donors while this receiver is in use, without turning them
        // into new rail images. Only walk the original one-hop receiver set.
        let receivers = plan.cpu;
        for &id in receivers.slice() {
            let Some(home) = cache.resident(id).and_then(|r| r.payload.as_ref()) else {
                continue;
            };
            if home.world.passages.prepared.is_none() {
                continue;
            }
            for &tile in home.world.passages.required_ground_neighbors() {
                if cache.resident(tile).and_then(|r| r.payload.as_ref())
                    .is_some_and(|p| p.world.source_ground)
                {
                    plan.cpu.add(tile)?;
                    plan.additions.add(tile)?;
                    if !render.contains(&tile) && !demand.iter().any(|d| d.tile == tile) {
                        plan.donor_only.add(tile)?;
                    }
                }
            }
        }
        if plan.cpu.len != receivers.len { plan.protected_count(demand,render)?; }
        Ok(plan)
    }
    fn expand(
        mut self,
        demand: &[Demand],
        render: &[TileId],
        mut receivers: impl FnMut(TileId, &mut Tiles) -> Result<()>,
    ) -> Result<Self> {
        let frozen = self.sources;
        for &id in frozen.slice() {
            self.cpu.add(id)?;
            receivers(id, &mut self.cpu)?;
        }
        // A complete protected union is proved before any caller/cache mutation.
        self.protected_count(demand,render)?;
        for &id in render {
            self.additions.add(id)?;
        }
        for &id in self.cpu.slice() {
            self.additions.add(id)?;
            if !frozen.contains(id) && !render.contains(&id) && !demand.iter().any(|d| d.tile == id)
            {
                self.donor_only.add(id)?;
            }
        }
        Ok(self)
    }
    pub fn apply_existing(&self, demand: &mut [Demand]) {
        for d in demand {
            if self.cpu.contains(d.tile) {
                d.cpu_required = true;
            }
        }
    }
}

pub(crate) struct State {
    tickets: [Ticket; super::CPU_WORLDS],
    len: usize,
}
impl Default for State {
    fn default() -> Self {
        Self {
            tickets: [Ticket {
                tile: TileId(0, 0),
                generation: 0,
            }; super::CPU_WORLDS],
            len: 0,
        }
    }
}
impl State {
    pub fn accept<T>(&mut self, cache: &Cache<T>, plan: &Plan) -> bool {
        let old_len = self.len;
        self.len = 0;
        let mut changed = false;
        // Reuse may keep an idle CPU world after the receiver plan. It
        // has no active ground claims, so starting a rail projection for
        // it would wait on neighbours that nobody is going to load.
        for r in cache.residents().filter(|r| {
            !r.gpu_requested() && r.gpu_bytes == 0
                && (!r.cpu_required() || plan.donor_only.contains(r.ticket.tile))
        }) {
            changed |= self.tickets[self.len] != r.ticket;
            self.tickets[self.len] = r.ticket;
            self.len += 1;
        }
        changed || old_len != self.len
    }
    pub fn tickets(&self) -> &[Ticket] {
        &self.tickets[..self.len]
    }
    /// A replacement/refused replan cannot temporarily turn an old donor into
    /// a source. No TileId-only role transfers across retired generations.
    pub fn current<T>(&self, cache: &Cache<T>) -> bool {
        self.tickets().iter().all(|&ticket| {
            cache.resident(ticket.tile).is_some_and(|r| {
                r.ticket == ticket && !r.gpu_requested() && r.gpu_bytes == 0
            })
        })
    }
    pub fn status<T>(&self, cache: &Cache<T>) -> Vec<serde_json::Value> {
        self.tickets().iter().filter_map(|&ticket|cache.resident(ticket.tile).filter(|r|r.ticket==ticket&&r.cpu_required()&&!r.gpu_requested()&&r.gpu_bytes==0).map(|r|serde_json::json!({"ticket":r.ticket,"cpu_required":true,"gpu_requested":false,"gpu_reserved_bytes":0}))).collect()
    }
}
pub(crate) const CPU_BYTES: usize = std::mem::size_of::<State>() + 2 * std::mem::size_of::<Plan>();

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;
    #[test]
    fn actual_crowd_query_keeps_rail_donor_ground_only_until_real_image_promotion() -> Result<()> {
        use sop_world::{AssetSource,MapIndex,tile_job::TileBytes,tile_sources::TileSources};
        use std::{future::Future,path::PathBuf,sync::Arc,task::{Context,Poll,Waker}};
        struct Files(PathBuf);
        impl AssetSource for Files {
            async fn read(&self,key:&str)->Result<Vec<u8>>{Ok(std::fs::read(self.0.join(key))?)}
            async fn read_optional(&self,key:&str)->Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(key)){Ok(b)=>Ok(Some(b)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
        }
        fn ready<F:Future>(f:F)->F::Output{match std::pin::pin!(f).as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("immediate real files")}}
        let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources=Arc::new(ready(TileSources::fetch(&files))?);
        let home=TileId(55,60);let chosen=TileId(55,61);
        let packet=ready(TileBytes::fetch(&files,&index,home))?.with_source_ground()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_static_tram_request(sop_world::static_tram::Request::Requested)
            .with_roof_clutter(false)
            .build_with_sources_and_coverage_and_bins(index,Some(sources),&[],None,||false)?;
        let source_digest=packet.source_digest;let world=Arc::downgrade(&packet.world);
        let ir=packet.static_tram.as_ref().unwrap().as_ref().unwrap().identity();
        let mut cache=Cache::new(Budget{tiles:49,jobs:2,cpu_bytes:2*1024*1024*1024,gpu_bytes:1280*1024*1024})?;
        cache.reconcile([demand(home)])?;let ticket=cache.requests()[0];let bytes=packet.cpu_budget_bytes;
        assert!(cache.finish(ticket,Ok((packet,bytes))));
        let mut rails=native_static_tram_jobs::State::new(sop_world::static_tram::Kind::Rail).unwrap();
        let bed=native_static_tram_jobs::State::new(sop_world::static_tram::Kind::Trambed).unwrap();
        let needed=rails.receiver_tiles(&cache,ticket).unwrap().into_owned();
        // Exact R281 retained independent render union and its nine floor donors.
        let mut render=Vec::new();for i in 50..=54{for j in 56..=63{if (i,j)!=(53,56){render.push(TileId(i,j));}}}
        assert_eq!(render.len(),39);
        let mut optional=[Demand{tile:home,gpu_requested:true,required:false,cpu_required:true,priority:99}];
        assert_eq!(defer_unallocated(&cache,&mut optional,&[home], |_| false),0);
        optional[0].required=true;
        assert_eq!(defer_unallocated(&cache,&mut optional,&[], |_| false),0);
        optional[0].required=false;
        assert_eq!(defer_unallocated(&cache,&mut optional,&[], |_| false),1);
        assert!(optional[0].cpu_required&&!optional[0].gpu_requested);
        let floors=[TileId(49,57),TileId(51,55),TileId(51,64),TileId(52,55),TileId(54,55),TileId(54,64),TileId(55,58),home,TileId(55,62)];
        let mut rows:Vec<_>=render.iter().map(|&tile|Demand{tile,gpu_requested:true,..demand(tile)}).collect();
        rows.extend(floors.map(demand));rows.push(demand(chosen));assert_eq!(rows.len(),49);
        let mut legacy=Plan::default();legacy.sources.add(home)?;
        assert!(legacy.expand(&rows,&render,|_,cpu|{for &id in &needed{cpu.add(id)?;}Ok(())}).is_err(),"actual query-only promotion exceeds unchanged49 slots");
        let plan=Plan::prepare(&cache,&rails,&bed,&rows,&render)?;
        assert!(!plan.sources.contains(home));assert!(plan.donor_only.contains(home));
        assert!(!plan.cpu.contains(chosen),"Crowd choice owns its query tile independently");
        let mut roles=State::default();assert!(roles.accept(&cache,&plan));
        rails.reconcile_receivers(&mut cache,None,roles.tickets()).unwrap();
        assert_eq!(rails.status()["source_tiles"],0);
        assert_eq!(cache.resident(home).unwrap().ticket,ticket);
        let p=cache.resident(home).unwrap().payload.as_ref().unwrap();
        assert!(world.ptr_eq(&Arc::downgrade(&p.world)));assert_eq!(p.source_digest,source_digest);
        assert_eq!(p.static_tram.as_ref().unwrap().as_ref().unwrap().identity(),ir);
        assert_eq!(cache.counts().cpu_bytes,bytes,"no World or IR refund");
        // An idle reuse row is added after planning. Its ticket still
        // owns the world, but no one requested it as a rail source.
        let idle = Demand { cpu_required: false, priority: u64::MAX - 1, ..demand(home) };
        cache.reconcile([idle])?;
        let mut reused = State::default();
        assert!(reused.accept(&cache, &Plan::default()));
        assert!(reused.current(&cache));
        assert!(reused.status(&cache).is_empty(), "idle spare is not a mandatory donor");
        rails.reconcile_receivers(&mut cache, None, reused.tickets()).unwrap();
        assert_eq!(rails.status()["source_tiles"], 0);
        assert!(world.ptr_eq(&Arc::downgrade(&cache.resident(home).unwrap().payload.as_ref().unwrap().world)));
        assert_eq!(cache.counts().cpu_bytes, bytes);
        // A genuine requested image restores ALL exact receiver dependencies.
        let mut image=demand(home);image.gpu_requested=true;
        let image_plan=Plan::prepare(&cache,&rails,&bed,&[image],&[])?;
        assert!(image_plan.sources.contains(home));assert!(!image_plan.donor_only.contains(home));
        assert!(needed.iter().all(|id|image_plan.cpu.contains(*id)));
        cache.reconcile([image])?;
        assert!(!reused.current(&cache));
        assert!(reused.accept(&cache, &image_plan));
        assert!(reused.tickets().is_empty());
        roles.accept(&cache,&image_plan);assert!(roles.tickets().is_empty());
        rails.reconcile_receivers(&mut cache,None,roles.tickets()).unwrap();
        assert_eq!(rails.status()["source_tiles"],1);
        // Even with no new image request, real retained GPU ownership prevents demotion.
        assert!(cache.coarse_ready(ticket,1));
        cache.reconcile([demand(home)])?;
        let retained=Plan::prepare(&cache,&rails,&bed,&[demand(home)],&[])?;
        assert!(retained.sources.contains(home));assert!(!retained.donor_only.contains(home));
        assert!(needed.iter().all(|id|retained.cpu.contains(*id)));
        // One off-camera allocated page can pin three additional floors.
        // Do not touch its ticket, image or quota during prospective planning.
        assert!(Plan::prepare(&cache,&rails,&bed,&rows,&render).is_err());
        let plan = |render: &[TileId], pinned| Plan::after_retirement(
            &cache,&rails,&bed,&rows,render,|_|pinned);
        assert!(plan(&render,true)?.is_none());
        assert!(plan(&[home],false)?.is_none());
        let (old, next) = plan(&render,false)?.unwrap();
        assert_eq!(old,ticket);
        assert!(next.donor_only.contains(home) && !next.sources.contains(home));
        assert_eq!(cache.resident(home).unwrap().gpu_bytes,1);
        assert!(cache.defer_optional_render(old));
        let loan = cache.retire_render(old)?;
        assert_eq!(cache.counts().external_gpu_bytes,1);
        assert_eq!(cache.resident(home).unwrap().ticket,ticket);
        assert!(Plan::prepare(&cache,&rails,&bed,&rows,&render)?.donor_only.contains(home));
        drop(loan);
        assert_eq!(cache.counts().external_gpu_bytes,0);
        eprintln!("ACTUAL_CROWD_RAIL_ROLE render=39 floors=9 chosen=1 legacy_refused=true exact_receivers={needed:?} World/IR_retained=true");
        Ok(())
    }
    #[test]
    fn prague_constructor_pending_edge_has_an_independent_cpu_union() -> Result<()> {
        // Cold Foot restore on 52_61. Source chose walk edge 340237508>340237548.
        // Include all 41 accepted tickets, all 29 render pages and 12 donors.
        let ids = |pairs: &[(i32,i32)]| pairs.iter().map(|&(i,j)| TileId(i,j)).collect::<Vec<_>>();
        let mut rows = ids(&[
            (51,60),(51,61),(52,61),(52,62),(51,62),(53,61),(52,60),(52,59),
            (55,59),(50,61),(50,60),(50,62),(54,61),(51,65),(51,64),(52,65),
            (49,62),(53,59),(51,63),(52,64),(55,60),(49,60),(54,60),(52,63),
            (54,63),(54,64),(49,61),(53,63),(55,63),(54,62),(54,65),(52,58),
            (53,58),(54,59),(55,58),(50,59),(56,60),(50,63),(55,61),(55,64),(51,59),
        ]).into_iter().map(demand).collect::<Vec<_>>();
        let mut pictures = (50..=54).flat_map(|x|(59..=63).map(move |y|TileId(x,y))).collect::<Vec<_>>();
        pictures.extend(ids(&[(51,64),(51,65),(52,64),(54,64)]));
        let mut plan = Plan::default();
        for tile in ids(&[(52,58),(52,65),(53,58),(54,65),(55,58),(55,59),
                         (55,60),(55,65),(56,60),(51,58),(54,58),(55,62)]) {
            plan.cpu.add(tile)?;
        }
        assert_eq!(plan.protected_count(&rows,&pictures)?,47);
        rows.extend(ids(&[(52,65),(52,66),(53,65),(53,66)]).into_iter().map(demand));
        assert!(plan.protected_count(&rows,&pictures).is_err());
        plan.support_limit=65;
        assert_eq!(plan.protected_count(&rows,&pictures)?,50);
        assert!(rows.iter().all(|r| r.cpu_required && !r.gpu_requested));
        rows.extend((0..15).map(|i| demand(TileId(i,0))));
        assert_eq!(plan.protected_count(&rows,&pictures)?,65);
        rows.push(demand(TileId(15,0)));
        assert!(plan.protected_count(&rows,&pictures).is_err());
        // Full-city arrivals retain the old region through the new choice.
        plan.support_limit=super::super::CPU_WORLDS;
        assert_eq!(plan.protected_count(&rows,&pictures)?,66);
        rows.extend((16..31).map(|i| demand(TileId(i,0))));
        assert_eq!(plan.protected_count(&rows,&pictures)?,81);
        rows.push(demand(TileId(31,0)));
        assert!(plan.protected_count(&rows,&pictures).is_err());
        // Charging these as pictures must still refuse even at 50.
        let pictures=(0..50).map(|x|TileId(x,0)).collect::<Vec<_>>();
        let error = Plan { support_limit: super::super::CPU_WORLDS, ..Plan::default() }
            .protected_count(&[], &pictures).unwrap_err();
        assert!(capacity_error(&error));
        assert!(error.to_string().contains("49 funded owners at 49_0"));
        Ok(())
    }

    #[test]
    fn full_view_keeps_cpu_only_rail_ground_and_car_sweep_without_a_fiftieth_image() -> Result<()> {
        // Looking up Újezd from Kinských, one estate car's swept bounds
        // crossed from 51_60 to 50_60 by 37 mm while the camera was still.
        let home = TileId(51, 60);
        let sweep = TileId(50, 60);
        let receiver = TileId(54, 65);
        let mut pictures = (0..48).map(|i| TileId(i, 0)).collect::<Vec<_>>();
        pictures.push(home);
        let mut plan = Plan::default();
        plan.sources.add(home)?;
        plan.cpu.add(home)?;
        plan.cpu.add(receiver)?;
        let mut actor = [demand(sweep)];
        assert!(capacity_error(&plan.protected_count(&actor, &pictures).unwrap_err()));
        plan.support_limit = super::super::CPU_WORLDS;
        plan.set_ground_limit();
        let full = plan.expand(&actor, &pictures, |id, ground| {
            assert_eq!(id, home);
            ground.add(receiver)
        })?;
        assert_eq!(full.additions.slice().len(), 50);
        assert!(full.donor_only.contains(receiver));
        assert_eq!(full.protected_count(&actor, &pictures)?, 51);
        actor[0].gpu_requested = true;
        assert!(capacity_error(&plan.protected_count(&actor, &pictures).unwrap_err()));
        let mut promoted = demand(receiver);
        promoted.cpu_required = false;
        promoted.gpu_requested = true;
        assert!(capacity_error(&plan.protected_count(&[promoted], &pictures).unwrap_err()));
        // The reused image no longer takes an extra slot.
        pictures.pop();
        pictures[0] = home;
        assert_eq!(plan.protected_count(&[promoted], &pictures)?, 49);
        Ok(())
    }

    #[test]
    fn turning_from_the_square_keeps_unseen_rail_receivers_off_the_image_budget() -> Result<()> {
        // Looking north from Kinských adds nine images to forty paid ones.
        // Ground for the rails extends outside that set. A prefetch in the
        // new circle also asks for a picture of that ground.
        let mut cache = Cache::<()>::new(Budget {
            tiles: super::super::CPU_WORLDS, jobs: 2, cpu_bytes: 2048, gpu_bytes: 1280,
        })?;
        let (home, ground, cold) = (TileId(51, 57), TileId(50, 57), TileId(51, 56));
        let image = |tile| Demand { gpu_requested: true, ..demand(tile) };
        cache.reconcile([image(home), demand(ground)])?;
        for t in cache.requests() {
            assert!(cache.finish(t, Ok(((), 1))));
            if t.tile == home { assert!(cache.coarse_ready(t, 12)); }
        }
        let mut plan = Plan { support_limit: cache.tile_limit(), ..Plan::default() };
        plan.sources.add(home)?;
        plan.cpu.add(ground)?;
        plan.cpu.add(cold)?;
        let pictures = (0..48).map(|i| TileId(i, 0)).collect::<Vec<_>>();
        let mut rows = [image(home), image(ground), Demand { cpu_required: false, ..image(cold) }];
        assert!(capacity_error(&plan.protected_count(&rows, &pictures).unwrap_err()));
        assert_eq!(defer_unallocated(&cache, &mut rows, &pictures, |id| id == ground), 1);
        assert!(rows[0].gpu_requested && rows[1].gpu_requested);
        assert!(plan.protected_count(&rows, &pictures).is_err());
        assert_eq!(defer_unallocated(&cache, &mut rows, &pictures, |_| false), 1);
        assert_eq!(plan.protected_count(&rows, &pictures)?, 51);
        plan.apply_existing(&mut rows);
        assert!(rows[1..].iter().all(|d| d.cpu_required && !d.gpu_requested));
        assert!(rows[0].gpu_requested);
        assert_eq!(cache.resident(home).unwrap().gpu_bytes, 12);
        Ok(())
    }

    fn demand(tile: TileId) -> Demand {
        Demand {
            tile,
            priority: 0,
            required: false,
            cpu_required: true,
            gpu_requested: false,
        }
    }
    fn plan(home: TileId, receiver: TileId, demand: &[Demand]) -> Result<Plan> {
        let mut p = Plan::default();
        p.sources.add(home)?;
        p.expand(demand, &[], |_, cpu| cpu.add(receiver))
    }
    fn apply(p: &Plan, base: &[Demand]) -> Vec<Demand> {
        let mut ds = base.to_vec();
        p.apply_existing(&mut ds);
        for &id in p.additions.slice() {
            if !ds.iter().any(|d| d.tile == id) {
                ds.push(demand(id));
            }
        }
        ds
    }
    #[test]
    fn frozen_one_hop_promotion_shrink_and_complete_refusal() -> Result<()> {
        let (a, b, c) = (TileId(1, 1), TileId(2, 1), TileId(3, 1));
        let base = [demand(a)];
        let p = plan(a, b, &base)?;
        assert_eq!(p.cpu.slice(), [a, b]);
        assert_eq!(p.donor_only.slice(), [b]);
        // A donor can contain tracks needing c; it is never visited here.
        let mut calls = Vec::new();
        let mut frozen = Plan::default();
        frozen.sources.add(a)?;
        let p2 = frozen.expand(&base, &[], |home, cpu| {
            calls.push(home);
            cpu.add(if home == a { b } else { c })
        })?;
        assert_eq!(calls, [a]);
        assert!(!p2.cpu.contains(c));
        // Independent CPU-only promotion is a genuine source, on the same IDs.
        let promoted = [demand(a), demand(b)];
        let mut both = Plan::default();
        both.sources.add(a)?;
        both.sources.add(b)?;
        let both = both.expand(&promoted, &[], |home, cpu| {
            cpu.add(if home == a { b } else { c })
        })?;
        assert!(both.cpu.contains(c));
        assert!(!both.donor_only.contains(b));
        let shrunk = Plan::default().expand(&[], &[], |_, _| panic!("no removed source work"))?;
        assert!(shrunk.cpu.slice().is_empty() && shrunk.donor_only.slice().is_empty());
        let mandatory: Vec<_> = (0..49).map(|x| demand(TileId(x, 0))).collect();
        let mut full = Plan::default();
        full.sources.add(TileId(0, 0))?;
        assert!(
            full.expand(&mandatory, &[], |_, cpu| cpu.add(TileId(50, 0)))
                .is_err()
        );
        assert!(mandatory.iter().all(|d| d.cpu_required && !d.gpu_requested));
        Ok(())
    }
    #[test]
    fn durable_ticket_role_requires_retired_gpu_and_does_not_alias_replacement() -> Result<()> {
        let (a, b) = (TileId(1, 1), TileId(2, 1));
        let base = [demand(a)];
        let p = plan(a, b, &base)?;
        let mut cache = Cache::<()>::new(Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 2048,
            gpu_bytes: 1280,
        })?;
        let mut ds = apply(&p, &base);
        ds.iter_mut().find(|d| d.tile == b).unwrap().gpu_requested = true;
        cache.reconcile(ds)?;
        for t in cache.requests() {
            assert!(cache.finish(t, Ok(((), 1))));
        }
        let old = cache.resident(b).unwrap().ticket;
        assert!(cache.coarse_ready(old, 10));
        cache.reconcile(apply(&p, &base))?;
        let mut roles = State::default();
        assert!(!roles.accept(&cache, &p));
        assert!(
            roles.tickets().is_empty(),
            "actual GPU retirement precedes donor role"
        );
        let retired = cache.retire_render(old)?;
        assert_eq!(cache.counts().external_gpu_bytes, 10);
        assert!(roles.accept(&cache, &p));
        assert_eq!(roles.tickets(), [old]);
        assert!(roles.current(&cache));
        assert_eq!(
            roles.status(&cache)[0]["ticket"]["generation"],
            old.generation
        );
        // Repeated settled admission does not depend on Collision/coarse_pending.
        assert!(!roles.accept(&cache, &p),"settled plans do not rescan coordinators");
        assert_eq!(roles.tickets(), [old]);
        drop(retired);
        assert_eq!(
            cache.counts().gpu_bytes + cache.counts().external_gpu_bytes,
            0
        );
        // Same-ticket CPU-only promotion removes only the explicit donor reason.
        let promoted = [demand(a), demand(b)];
        let promoted_plan = plan(a, b, &promoted)?;
        cache.reconcile(apply(&promoted_plan, &promoted))?;
        assert!(roles.accept(&cache, &promoted_plan));
        assert_eq!(cache.resident(b).unwrap().ticket, old);
        assert!(roles.tickets().is_empty());
        cache.reconcile(apply(&p, &base))?;
        assert!(roles.accept(&cache, &p));
        assert_eq!(roles.tickets(), [old]);
        cache.reconcile([])?;
        assert!(roles.status(&cache).is_empty());
        cache.reconcile(apply(&p, &base))?;
        let new = cache.resident(b).unwrap().ticket;
        assert_ne!(old, new);
        assert!(
            roles.status(&cache).is_empty(),
            "old TileId role cannot alias new generation"
        );
        assert!(
            !roles.current(&cache),
            "replacement before accepted replan holds reconciliation/start, including refusal"
        );
        roles.accept(&cache, &p);
        assert_eq!(roles.tickets(), [new]);
        assert!(roles.current(&cache));
        let empty = Plan::default();
        cache.reconcile([])?;
        roles.accept(&cache, &empty);
        assert!(roles.tickets().is_empty());
        assert_eq!(cache.counts().cpu_bytes, 0);
        Ok(())
    }
    #[test]
    #[ignore = "replays the existing R237 cold-failure status via SOP_TRAM_COLD_SNAPSHOT"]
    fn actual_r237_six_receiver_closure_is_bounded_and_nonrecursive() -> Result<()> {
        let path = std::env::var_os("SOP_TRAM_COLD_SNAPSHOT").expect("existing actual receipt");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
        fn id(v: &serde_json::Value) -> TileId {
            TileId(v[0].as_i64().unwrap() as i32, v[1].as_i64().unwrap() as i32)
        }
        let ds: Vec<_> = v["static_tram"]["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let mut d = demand(id(&r["ticket"]["tile"]));
                d.gpu_requested = true;
                d
            })
            .collect();
        assert_eq!(ds.len(), 25);
        assert_eq!(v["streaming"]["wanted"], 25);
        let rows = v["static_tram"]["projection"]["rails"]["tiles"]
            .as_array()
            .unwrap();
        assert_eq!(rows.len(), 12);
        let mut p = Plan::default();
        for row in rows {
            p.sources.add(id(&row["ticket"]["tile"]))?;
        }
        let mut calls = 0;
        let p = p.expand(&ds, &[], |home, cpu| {
            calls += 1;
            let row = rows
                .iter()
                .find(|r| id(&r["ticket"]["tile"]) == home)
                .unwrap();
            for needed in row["needed"].as_array().unwrap() {
                cpu.add(id(needed))?;
            }
            Ok(())
        })?;
        assert_eq!(calls, 12);
        assert_eq!(p.donor_only.slice().len(), 6);
        for needed in [
            TileId(51, 58),
            TileId(55, 62),
            TileId(51, 64),
            TileId(54, 64),
            TileId(55, 60),
            TileId(54, 58),
        ] {
            assert!(p.donor_only.contains(needed));
        }
        let merged = apply(&p, &ds);
        assert_eq!(merged.len(), 31);
        assert_eq!(merged.iter().filter(|d| d.gpu_requested).count(), 25);
        assert!(
            p.cpu
                .slice()
                .iter()
                .all(|id| merged.iter().any(|d| d.tile == *id && d.cpu_required))
        );
        eprintln!(
            "R237_CLOSURE sources={} baseline=25 receivers=6 wanted=31 GPU=25 visits={calls}",
            p.sources.slice().len()
        );
        Ok(())
    }
}
