//! Narrow Source post adapters; no second physics/publisher loop.
use super::*;
use crate::native_lamp_post_source::Lamp;
use crate::native_physics::lamp_posts::LiveSource;
impl State {
    /// Source page/material preparation precedes a real cold Scene. Only the
    /// physical transaction waits; an existing foreign Scene still refuses.
    pub fn post_sources_initialized(&self,epoch:u64)->Result<bool>{
        ensure!(epoch>0,"post Source invalid epoch");
        if self.scene.is_none(){return Ok(false);}
        ensure!(epoch==self.epoch,"post Source foreign initialized Scene epoch");
        Ok(true)
    }
    /// Plan real terrain/deck support before trying to construct a descriptor.
    /// A lamp on the next tile must not disappear merely because its World is
    /// not resident yet. The2m rings are the unchanged Source deck search.
    pub fn plan_lamp_post_sources(&mut self, epoch: u64) -> Result<()> {
        ensure!(epoch == self.epoch, "lamp Source plan epoch");
        let mut needed = [None; POST_SOURCE_TILES];
        if let (Some(scene), Some(coverage)) = (&self.scene, &self.coverage) {
            let capacity=post_source_capacity(scene.memory_profile());
            post_source_plan(coverage,&mut needed[..capacity],|visit|scene.visit_post_bounds(visit))?;
        }
        let added=needed.iter().flatten().filter(|&&tile|!self.required.iter().any(|d|d.tile==tile)).count();
        ensure!(self.required.len()+added<=64,"complete post/actor Source demand union");
        self.lamp_required = needed;
        for tile in needed.into_iter().flatten() {
            self.add_demand(tile)?;
        }
        Ok(())
    }

    pub(crate) fn visit_lamp_post_bounds(&self, visit: &mut crate::native_physics::wire_poles::LampVisitor<'_>) {
        if let Some(s) = &self.scene {
            s.visit_lamp_post_bounds(visit);
        }
    }
    pub fn lamp_posts_requested(&self) -> bool {
        self.r2_requested
    }
    pub fn lamp_posts_waiting(&self) -> bool {
        self.lamp_wait
    }
    pub fn hold_lamp_posts(&mut self, wait: bool) {
        self.lamp_wait = wait;
    }
    pub fn lamp_post_capacity(&self) -> usize {
        self.scene.as_deref().map_or(0, Scene::lamp_post_capacity)
    }
    pub fn lamp_post_interested(&self, point: [f64; 3]) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|s| s.lamp_post_interested(point))
    }
    pub fn lamp_post_state(
        &self,
        epoch: u64,
        lamp: &Lamp,
    ) -> Result<Option<crate::native_physics::lamp_posts::PostState>> {
        self.scene.as_ref().map_or(Ok(None), |s| {
            s.lamp_post_state(epoch, lamp)
                .map_err(|e| anyhow::anyhow!("Source post current pose: {e:?}"))
        })
    }
    pub fn can_retire_lamp_post(
        &self,
        epoch: u64,
        lamp: &Lamp,
        walker: Option<[f64; 2]>,
    ) -> Result<bool> {
        self.scene.as_ref().map_or(Ok(true), |s| {
            s.can_retire_lamp_post(epoch, lamp, walker)
                .map_err(|e| anyhow::anyhow!("Source post support: {e:?}"))
        })
    }
    pub fn lamp_post_transaction_needed(&self, wanted: &[Arc<Lamp>]) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|s| !s.lamp_post_plan_current(wanted))
    }
    pub fn lamp_post_construction_bytes(&self) -> usize {
        Scene::lamp_post_construction_bytes()
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One atomic Source/Scene/draw publication with actual prepaid work"
    )]
    pub fn publish_lamp_posts(
        &mut self,
        epoch: u64,
        sources: &[LiveSource<'_>],
        wanted: &[Arc<Lamp>],
        walker: Option<[f64; 2]>,
        cache: &Cache<PreparedTile>,
        scratch: Option<&TemporaryCpu>,
        publish: impl FnOnce(),
    ) -> Result<bool> {
        let (Some(s), Some(scope)) = (&mut self.scene, &self._charge) else {
            return Ok(false);
        };
        if !s.lamp_post_plan_current(wanted) {
            if !s.actor_bank_ready() {
                return Ok(false);
            }
            let work = crate::native_physics::lamp_posts::Work::prepare(
                cache,
                scope,
                scratch.context("Source post prepaid construction credit absent")?,
            )
            .map_err(|e| anyhow::anyhow!("Source post work owner: {e:?}"))?;
            let p = match s.prepare_lamp_posts(epoch, sources, wanted, walker, work) {
                Ok(p) => p,
                Err(
                    crate::native_physics::Error::Funding
                    | crate::native_physics::Error::Support(_)
                    | crate::native_physics::Error::Pinned(_),
                ) => return Ok(false),
                Err(e) => anyhow::bail!("complete Source post admission: {e:?}"),
            };
            p.publish();
        }
        publish();
        Ok(true)
    }
    pub fn with_lamp_post_knocks(
        &mut self,
        epoch: u64,
        mut consume: impl FnMut(u64, &crate::native_physics::lamp_posts::Knock) -> Result<()>,
    ) -> Result<()> {
        if let Some(scene) = &mut self.scene {
            let batch = scene
                .take_lamp_post_knocks(epoch)
                .map_err(|e| anyhow::anyhow!("Source post event: {e:?}"))?;
            for hit in batch.records() {
                consume(batch.sequence().context("Source post event sequence")?, hit)?;
            }
        }
        Ok(())
    }
}

// Same Source2m deck search and first-seen tile order. A whole-bank capacity
// refusal never publishes a partial plan or withdraws the accepted demands.
fn post_source_capacity(profile:crate::native_physics::SceneMemoryProfile)->usize{
    if profile==crate::native_physics::SceneMemoryProfile::NativeFullCityCache49{POST_SOURCE_TILES}else{9}
}
fn post_source_plan(coverage:&Coverage,needed:&mut [Option<TileId>],visit:impl FnOnce(&mut dyn FnMut([f64;4],f64)))->Result<()>{
    let mut failure=None;
    visit(&mut |b,_|{
        if failure.is_some(){return;}
        let result=(||->Result<()>{
            let lo=coverage.at([b[0]-2.,b[1]-2.]).context("lamp actual lower support outside map")?;
            let hi=coverage.at([b[2]+2.,b[3]+2.]).context("lamp actual upper support outside map")?;
            ensure!(lo.cells_through(hi).unwrap_or(u64::MAX)<=9,"lamp actual support envelope");
            for x in lo.0..=hi.0{for y in lo.1..=hi.1{
                let tile=TileId(x,y);
                if !needed.contains(&Some(tile)){
                    *needed.iter_mut().find(|t|t.is_none()).context("actual lamp Source tile plan capacity")?=Some(tile);
                }
            }}
            Ok(())
        })();
        if let Err(e)=result{failure=Some(e);}
    });
    if let Some(e)=failure{return Err(e);}
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_post_source_plan_keeps_full_native_union_and_historical_room(){
        use crate::native_physics::SceneMemoryProfile;
        assert_eq!(post_source_capacity(SceneMemoryProfile::Shared),9);
        assert_eq!(post_source_capacity(SceneMemoryProfile::NativeFullCity),9);
        assert_eq!(post_source_capacity(SceneMemoryProfile::NativeFullCityCache49),49);
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let map=MapIndex::decode(&std::fs::read(public.join("data/praha_now/index.json")).unwrap()).unwrap();
        let coverage=Coverage::new(&map);
        // These are the ten genuine installed R172 Source homes. Centres test
        // union bookkeeping, not a reconstruction of its live collider bounds.
        let actual=[TileId(52,61),TileId(52,60),TileId(51,61),TileId(52,62),TileId(51,60),TileId(51,62),TileId(52,59),TileId(51,59),TileId(53,61),TileId(50,60)];
        let at=|tile:TileId|[(f64::from(tile.0)+0.5)*map.tile-map.origin[0],(f64::from(tile.1)+0.5)*map.tile-map.origin[1]];
        let visit=|f:&mut dyn FnMut([f64;4],f64)|{for tile in actual.into_iter().chain(actual){let p=at(tile);f([p[0],p[1],p[0],p[1]],0.);}};
        let mut current=[None;49];
        post_source_plan(&coverage,&mut current,visit).unwrap();
        assert_eq!(current.iter().flatten().copied().collect::<Vec<_>>(),actual);
        let mut historical=[None;9];
        assert_eq!(post_source_plan(&coverage,&mut historical,visit).unwrap_err().to_string(),"actual lamp Source tile plan capacity");
        let before=current;
        let mut candidate=[None;49];
        assert!(post_source_plan(&coverage,&mut candidate,|f|{for x in 0..50{let p=at(TileId(x,30));f([p[0],p[1],p[0],p[1]],0.);}}).is_err());
        assert_eq!(current,before,"refused private candidate cannot alter the accepted plan");
        assert!(post_source_plan(&coverage,&mut candidate,|f|{let a=at(TileId(10,10));let b=at(TileId(13,13));f([a[0],a[1],b[0],b[1]],0.);}).is_err(),"per-body Source nine-cell safety stays exact");
        assert_eq!(post_source_record_delta(),2*40*std::mem::size_of::<Option<TileId>>());
        eprintln!("post Source persistent/candidate extra={}B, Option<TileId>={}B; wire-home extra={}B, prepaid by existing sizeof(State) invoices",post_source_record_delta(),std::mem::size_of::<Option<TileId>>(),40*std::mem::size_of::<Option<Ticket>>());
    }
}
