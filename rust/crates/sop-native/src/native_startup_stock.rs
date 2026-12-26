//! Cold Source standAtStart street selection. No live actor movement, clock or RNG.
use crate::{native_player_vehicle::NativePlayerVehicle, navigation::Navigation};
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::Car,
    network::{DriveGraphIdentity, GraphMemory},
    play::{Game, Ground},
};
use sop_world::{
    MapIndex,
    streaming::{Coverage, NearbyTiles, TileId},
};
use std::sync::{Arc, Weak};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Owned,
    FreshFoot,
    SavedFoot,
}
const OWNER_BYTES: usize = 16 * 1024;
type Selection = sop_app::road_startup::Selection;
pub struct State {
    kind: Kind,
    // Source fromLink lands on foot after the normal starter vehicles are
    // selected. Resolve that arrival before publishing any physical owner.
    spot: Option<(Option<f64>,sop_world::placement::ArrivalSearch)>,
    foot: Option<[f64; 2]>,
    bike: Option<[f64; 3]>,
    bike_omitted: Option<&'static str>,
    needed: Option<[f64; 2]>,
    foot_queries: usize,
    starter_id: Option<sop_core::city_identity::CityActorId>,
    starter_paint: Option<[u8; 7]>,
    constructor_draws: Option<[u64; 2]>,
    hatch_draws:Option<[u64;2]>,
    hatch_paint:Option<[u8;7]>,
    index: Weak<MapIndex>,
    graph: DriveGraphIdentity,
    epoch: u64,
    target: [f64; 2],
    nearby: NearbyTiles,
    wanted: [TileId; 128],
    len: usize,
    search: Option<sop_app::road_startup::StreetSearch>,
    selected: Option<Selection>,
    hold: Option<&'static str>,
    omitted: Option<&'static str>,
    committed: bool,
    _memory: GraphMemory,
}
impl State {
    #[allow(
        dead_code,
        reason = "Actual-source carriers preserve the owned-context constructor"
    )]
    pub fn new(
        index: &Arc<MapIndex>,
        nav: &Navigation,
        coverage: &Coverage,
        epoch: u64,
        target: [f64; 2],
    ) -> Result<Self> {
        Self::with_kind(index, nav, coverage, epoch, target, Kind::Owned)
    }
    pub fn with_kind(
        index: &Arc<MapIndex>,
        nav: &Navigation,
        coverage: &Coverage,
        epoch: u64,
        target: [f64; 2],
        kind: Kind,
    ) -> Result<Self> {
        ensure!(
            epoch > 0 && target.into_iter().all(f64::is_finite),
            "invalid startup stock scope"
        );
        ensure!(coverage.at(target).is_some(), "startup stock outside map");
        let memory = nav.drive.budget().reserve_memory(OWNER_BYTES)?;
        let mut nearby = NearbyTiles::new(128)?;
        coverage.around(target, 380., &mut nearby)?;
        ensure!(
            size_of::<Self>() + nearby.retained_bytes() + 2*size_of::<Option<[u8;7]>>() + 4*size_of::<Option<[f32;3]>>() <= OWNER_BYTES,
            "startup stock owner bytes"
        );
        let mut wanted = [TileId(0, 0); 128];
        let len = nearby.entries().len();
        for (out, (_, tile)) in wanted.iter_mut().zip(nearby.entries()) {
            *out = *tile;
        }
        Ok(Self {
            kind,
            spot:None,
            foot: None,
            bike: None,
            bike_omitted: None,
            needed: None,
            foot_queries: 0,
            starter_id: None,
            starter_paint: None,
            constructor_draws: None,
            hatch_draws:None,hatch_paint:None,
            index: Arc::downgrade(index),
            graph: nav.drive.identity(),
            epoch,
            target,
            nearby,
            wanted,
            len,
            search: None,
            selected: None,
            hold: Some("metadata"),
            omitted: None,
            committed: false,
            _memory: memory,
        })
    }
    pub fn matches(
        &self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        epoch: u64,
        target: [f64; 2],
    ) -> bool {
        self.epoch == epoch
            && self.target == target
            && self.index.ptr_eq(&Arc::downgrade(index))
            && nav.drive.owns_identity(&self.graph)
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn foot(&self) -> Option<[f64; 2]> {
        self.foot
    }
    pub fn set_spot(&mut self,heading:Option<Option<f64>>){
        if self.spot.as_ref().map(|s|s.0)!=heading {
            self.spot=heading.map(|h|(h,sop_world::placement::ArrivalSearch::new(self.target)));
        }
    }
    pub fn heading(&self) -> Option<f64> {
        self.spot.as_ref().and_then(|s|s.0).or_else(||self.selected.as_ref().map(|s|s.pose[2]))
    }
    pub fn starter_pose(&self) -> Option<[f64; 3]> {
        self.bike
    }
    pub fn starter_kept(&self) -> bool {
        self.bike.is_some() && self.bike_omitted.is_none() && self.hold.is_none()
    }
    pub fn needed_position(&self) -> Option<[f64; 2]> {
        if self.committed { None } else { self.needed }
    }
    pub fn load_now_target(&self) -> Option<[f64;2]> {
        (!self.committed).then_some(self.target)
    }
    pub fn wanted(&self) -> &[TileId] {
        if self.committed {
            &[]
        } else {
            &self.wanted[..self.len]
        }
    }
    pub fn position(&self) -> Option<[f64; 2]> {
        if self.committed {
            None
        } else {
            self.selected.as_ref().map(|s| [s.pose[0], s.pose[1]])
        }
    }
    pub fn ready(
        &mut self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        epoch: u64,
        target: [f64; 2],
        world: &impl Ground,
    ) -> Result<bool> {
        ensure!(
            self.matches(index, nav, epoch, target),
            "foreign startup stock scope"
        );
        if !nav.startup_scope_ready(index, &self.wanted[..self.len])? {
            self.hold = Some("metadata");
            return Ok(false);
        }
        if self
            .selected
            .as_ref()
            .is_none_or(|s| s.revision != nav.revision())
        {
            self.selected = None;
            let revision = nav.revision();
            if self.search.as_ref().is_none_or(|s| s.revision() != revision) {
                self.search = None;
                self.needed = None;
                let near = nav.near(&self.nearby)
                    .map_err(|t| anyhow::anyhow!("startup metadata missing {t:?}"))?;
                self.search = Some(sop_app::road_startup::StreetSearch::new(
                    &nav.drive, near.drive_shared(), revision, target,
                )?);
                if let Some((_, search)) = &mut self.spot {
                    *search = sop_world::placement::ArrivalSearch::new(target);
                }
            }
            self.selected = self.search.as_mut().unwrap().advance(&nav.drive, revision)?;
            if self.selected.is_none() {
                self.hold = Some("street_search");
                return Ok(false);
            }
        }
        let selection = self.selected.as_ref().unwrap();
        let mut p = match self.kind {
            Kind::FreshFoot => sop_app::road_startup::resolve_fresh_foot(selection, world)?,
            Kind::SavedFoot => sop_app::road_startup::resolve(selection, world, None)?,
            Kind::Owned => sop_app::road_startup::resolve(selection, world, Some(target))?,
        };
        if p.ready && let Some(search) = self.search.take()
            && self.kind != Kind::Owned && (p.omitted.is_some() || p.bike_omitted.is_some())
            && let Some((alternate, placement)) = search.nearby_parking(world, self.kind == Kind::FreshFoot)?
        {
            self.selected = Some(alternate);
            p = placement;
        }
        self.foot=p.foot;self.bike=p.bike;self.bike_omitted=p.bike_omitted;self.needed=p.needed;
        self.foot_queries=p.foot_queries;self.hold=p.hold;self.omitted=p.omitted;
        if p.ready && let Some((_,search))=&mut self.spot {
            ensure!(self.kind==Kind::FreshFoot,"situation link cannot replace a save");
            let missing=std::cell::Cell::new(None);
            let mut queries=0;
            let arrival=search.advance_checked(|x,y|{
                queries+=1;
                let cell=sop_core::support::untracked_cell(world,x,y);
                if cell.is_none(){missing.set(Some([x,y]));}
                cell
            },|x,y|{
                for [dx,dy] in [[0.,0.],[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3]]{
                    if world.outside_coverage(x+dx,y+dy){return Some(false);}
                    if !world.ready(x+dx,y+dy){
                        missing.set(Some([x+dx,y+dy]));
                        return None;
                    }
                }
                let mut support=sop_core::support::Support::default();
                support.track(world,x,y);
                Some(support.height.is_some_and(f64::is_finite)
                    && !sop_core::play::foot_blocked(&support.view(world),x,y))
            })?;
            self.foot_queries+=queries;
            self.foot=arrival;
            let Some([x,y])=arrival else{
                self.needed=missing.get();
                self.hold=Some("spot_support");
                return Ok(false);
            };
            let mut support=sop_core::support::Support::default();
            support.track(world,x,y);
            ensure!(support.height.is_some_and(f64::is_finite)
                && !sop_core::play::foot_blocked(&support.view(world),x,y),
                "linked arrival has no clear walking surface");
        }
        Ok(p.ready)
    }
    #[cfg(test)]
    #[allow(dead_code,reason="Historical explicit-base startup integration carriers preserve their accepted constructor")]
    pub fn prepare(
        &mut self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        epoch: u64,
        target: [f64; 2],
        game: &mut Game,
        world: &impl Ground,
    ) -> Result<NativePlayerVehicle> {
        ensure!(
            self.ready(index, nav, epoch, target, world)?,
            "startup stock is not ready"
        );
        let s = self.selected.as_ref().unwrap();
        let player = NativePlayerVehicle::from_source_startup_with_owned_at(
            game,
            Car::new(s.pose[0], s.pose[1], s.pose[2]),
            (self.kind == Kind::Owned).then_some(target),
            world,
        )
        .map_err(|e| anyhow::anyhow!("startup stock owner: {e:?}"))?;
        ensure!(
            player.original_present() == self.omitted.is_none(),
            "startup stock omission differs"
        );
        Ok(player)
    }
    /// Actual Source Hatch constructor; the same private candidate stream must
    /// then construct Bike. Readiness is sealed before either draw.
    pub fn prepare_source(&mut self,index:&Arc<MapIndex>,nav:&Navigation,scope:(u64,[f64;2]),game:&mut Game,world:&impl Ground,random:&mut sop_core::random::SessionRandom)->Result<NativePlayerVehicle>{
        let (epoch,target)=scope;
        ensure!(self.ready(index,nav,epoch,target,world)?,"startup stock is not ready");
        let pose=self.selected.as_ref().context("Source startup street absent")?.pose;
        let before=random.draws();
        let (profile,paint)=sop_core::traffic::source_constructor_profile(sop_core::vehicle::FourWheelClass::Hatch,&mut||random.draw())?;
        let car=Car::from_profile(profile,pose[0],pose[1],pose[2]).context("Source startup Hatch profile")?;
        let mut player=NativePlayerVehicle::from_source_startup_with_owned_at(game,car,(self.kind==Kind::Owned).then_some(target),world).map_err(|e|anyhow::anyhow!("Source startup Hatch owner: {e:?}"))?;
        player.set_source_original_paint(paint).map_err(|e|anyhow::anyhow!("Source startup Hatch paint: {e:?}"))?;
        ensure!(player.original_present()==self.omitted.is_none(),"Source startup omission differs");
        self.hatch_draws=Some([before,random.draws()]);self.hatch_paint=Some(paint.as_bytes().try_into().context("Source startup paint bytes")?);
        Ok(player)
    }
    pub fn record_starter(
        &mut self,
        bike: Option<&sop_core::traffic::CityVehicle>,
        draws: [u64; 2],
    ) {
        self.starter_id = bike.map(|b| b.id());
        self.starter_paint = bike.map(|b| {
            b.paint()
                .as_bytes()
                .try_into()
                .expect("validated Source Bike paint")
        });
        self.constructor_draws = Some(draws);
    }
    pub fn commit(&mut self) {
        self.committed = true;
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_stand_at_start","context":self.kind,"hatch_constructor_draws":self.hatch_draws,"hatch_paint":self.hatch_paint.as_ref().map(|p|std::str::from_utf8(p).expect("Source Hatch paint")),"foot":self.foot,"foot_queries":self.foot_queries,"starter":{"pose":self.bike,"omitted":self.bike_omitted,"id":self.starter_id,"paint":self.starter_paint.as_ref().map(|p|std::str::from_utf8(p).expect("Source paint")),"constructor_draws":self.constructor_draws},"epoch":self.epoch,"target":self.target,"metadata_tiles":self.len,"hold":self.hold,"omitted":self.omitted,"committed":self.committed,"byte_reservation":OWNER_BYTES,"selected":self.selected.as_ref().map(|s|serde_json::json!({"edge":s.edge.raw().id,"station":s.station,"score":s.score,"pose":s.pose,"samples":s.samples,"revision":s.revision}))})
    }
}
