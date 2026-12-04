//! Cold Source standAtStart street selection. No live actor movement, clock or RNG.
use crate::{native_player_vehicle::NativePlayerVehicle, navigation::Navigation};
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::Car,
    network::{DriveEdge, DriveGraphIdentity, GraphMemory},
    play::{Game, Ground, native_car},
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
const MAX_EDGES: usize = 65_536;
const MAX_SAMPLES: usize = 1_000_000;
struct Selection {
    edge: Arc<DriveEdge>,
    revision: u64,
    station: f64,
    score: f64,
    pose: [f64; 3],
    foot_target: [f64; 2],
    samples: usize,
}
pub struct State {
    kind: Kind,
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
    pub fn heading(&self) -> Option<f64> {
        self.selected.as_ref().map(|s| s.pose[2])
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
            let near = nav
                .near(&self.nearby)
                .map_err(|t| anyhow::anyhow!("startup metadata missing {t:?}"))?;
            let count = near.drive_shared().count();
            ensure!(count <= MAX_EDGES, "startup edge bound");
            // Scratch is borrowed edge references, not a second graph or source-map pin.
            let bytes = count
                .checked_mul(size_of::<&Arc<DriveEdge>>())
                .context("startup scratch overflow")?;
            let _scratch = nav.drive.budget().reserve_memory(bytes)?;
            let mut edges = Vec::new();
            edges.try_reserve_exact(count)?;
            edges.extend(near.drive_shared());
            ensure!(
                edges.capacity() * size_of::<&Arc<DriveEdge>>() <= bytes,
                "startup scratch allocation"
            );
            edges.sort_unstable_by_key(|e| e.serial().0);
            edges.dedup_by(|a, b| Arc::ptr_eq(a, b));
            let mut best: Option<Selection> = None;
            let mut samples = 0;
            for edge in edges {
                let mut d = 0.;
                while d <= edge.path().length() {
                    samples += 1;
                    ensure!(samples <= MAX_SAMPLES, "startup street sample bound");
                    let q = edge.path().at(d);
                    let raw = edge.raw();
                    let score = (q.x - target[0]).hypot(q.y - target[1])
                        + if raw.name.as_ref().is_some_and(|s| !s.is_empty()) {
                            0.
                        } else {
                            60.
                        };
                    ensure!(score.is_finite(), "invalid startup street score");
                    if best.as_ref().is_none_or(|b| score < b.score) {
                        let side = raw.kerb.and_then(|k| k[0]).unwrap_or(raw.width / 2.) + 1.2;
                        let pose = [
                            q.x + q.ang.sin() * (side - 2.3),
                            q.y - q.ang.cos() * (side - 2.3),
                            q.ang,
                        ];
                        ensure!(
                            pose.into_iter().all(f64::is_finite),
                            "invalid startup stock pose"
                        );
                        best = Some(Selection {
                            edge: edge.clone(),
                            revision: nav.revision(),
                            station: d,
                            score,
                            pose,
                            foot_target: [q.x + q.ang.sin() * side, q.y - q.ang.cos() * side],
                            samples: 0,
                        });
                    }
                    d += 3.;
                }
            }
            let mut best = best.context("startup has no genuine street")?;
            best.samples = samples;
            self.selected = Some(best);
        }
        let s = self.selected.as_ref().unwrap();
        let car = Car::new(s.pose[0], s.pose[1], s.pose[2]);
        self.needed = None;
        if !stock_ready(&car, world, &mut self.needed)? {
            self.hold = Some("support");
            return Ok(false);
        }
        let blocked = car
            .world_samples()
            .any(|p| world.base_cell(p[0], p[1]) != 0);
        self.omitted = if blocked {
            Some("source_world_samples_blocked")
        } else if self.kind == Kind::Owned && (car.x - target[0]).hypot(car.y - target[1]) < 5. {
            Some("source_owned_overlap")
        } else {
            None
        };
        let mut queries = 0usize;
        let mut needed = None;
        let foot = sop_world::placement::nearest_walkable(
            |x, y| {
                queries += 1;
                ensure!(queries <= 60_000, "startup foot query bound");
                if !world.ready(x, y) {
                    needed = Some([x, y]);
                    anyhow::bail!("startup foot support unavailable");
                }
                let cell = world.base_cell(x, y);
                if cell == 0 {
                    ensure!(
                        world.height(x, y).is_finite(),
                        "invalid startup foot height"
                    );
                }
                Ok(cell)
            },
            s.foot_target[0],
            s.foot_target[1],
            60.,
        );
        self.foot_queries = queries;
        let foot = match foot {
            Ok(p) => p,
            Err(_) if needed.is_some() => {
                self.needed = needed;
                self.hold = Some("foot_support");
                return Ok(false);
            }
            Err(e) => return Err(e),
        };
        ensure!(
            world.base_cell(foot[0], foot[1]) == 0,
            "Source startup foot search returned blocked fallback"
        );
        self.foot = Some(foot);
        let pose = [
            foot[0] + s.pose[2].cos() * 3.,
            foot[1] + s.pose[2].sin() * 3.,
            s.pose[2],
        ];
        let bike = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, pose[0], pose[1], pose[2])
            .context("invalid startup Bike pose")?;
        if !stock_ready(&bike, world, &mut self.needed)? {
            self.hold = Some("bike_support");
            return Ok(false);
        }
        let blocked = bike
            .world_samples()
            .any(|p| world.base_cell(p[0], p[1]) != 0);
        self.bike = Some(pose);
        self.bike_omitted = if blocked {
            Some("source_world_samples_blocked")
        } else if self.kind == Kind::Owned && (pose[0] - target[0]).hypot(pose[1] - target[1]) < 5.
        {
            Some("source_owned_overlap")
        } else {
            None
        };
        self.hold = None;
        Ok(true)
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

fn stock_ready(car: &Car, world: &impl Ground, needed: &mut Option<[f64; 2]>) -> Result<bool> {
    match native_car::readiness(car, world, 0.) {
        Err(native_car::Error::Unready) => {
            let d = car.dimensions();
            let r = (d.length / 2. + d.width / 2. + 2.5).max(8.);
            *needed = [-r, 0., r]
                .into_iter()
                .flat_map(|dx| {
                    [-r, 0., r]
                        .into_iter()
                        .map(move |dy| [car.x + dx, car.y + dy])
                })
                .find(|p| !world.ready(p[0], p[1]));
            return Ok(false);
        }
        Err(e) => anyhow::bail!("startup stock support: {e:?}"),
        Ok(()) => {}
    }
    for p in car.world_samples() {
        if !world.ready(p[0], p[1]) {
            *needed = Some(p);
            return Ok(false);
        }
        ensure!(
            world.height(p[0], p[1]).is_finite(),
            "invalid startup stock height"
        );
    }
    Ok(true)
}
