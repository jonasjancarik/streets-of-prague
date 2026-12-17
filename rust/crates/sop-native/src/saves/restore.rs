//! Restore admission is narrower than save decoding. Unsupported live systems
//! are reported explicitly and their original files are never rewritten.
use anyhow::{Context, Result, ensure};
use sop_app::{
    persistence::{self, FileStorage, SaveData, Storage, live::RestorePlan},
    progress::Progress,
};
use sop_core::{money::js_round, play::Game};
use sop_world::{
    MapIndex,
    bounded::World,
    streaming::{Coverage, TileId},
};
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub struct Resume {
    pub data: Arc<SaveData>,
    pub plan: RestorePlan,
    pub target: [f64; 2],
    pub placing: bool,
    police_admitted:bool,
    police_r2:bool,
    pub remembered_station: super::radio::Remembered,
    cycle: Option<Box<super::cycle::Staged>>,
    four_wheel: Option<Box<super::four_wheel::Restored>>,
    constructor_replayed: bool,
    constructor:Option<Box<super::constructor::Pending>>,
    constructor_choice:Option<super::constructor::Choice>,
    dents: Option<Box<sop_core::damage::DentState>>,
    season_day: Option<f64>,
    pub weather_kind:sop_core::weather::Kind,
    weather_fixed:bool,
    mission_seed: Result<super::mission::Seed, super::mission::Unavailable>,
}
impl Resume {
    /// Changing clear can become precipitation and needs the actual full kit.
    pub fn weather_requires_picture(&self)->bool{!self.weather_fixed||self.weather_kind!=sop_core::weather::Kind::Clear}
    /// Prepared on the worker. Failure leaves this source save restorable;
    /// this getter does no JSON work on the event thread.
    #[allow(dead_code, reason = "Live mission seed preparation is host wiring")]
    pub fn mission_seed(&self) -> Result<super::mission::Seed, super::mission::Unavailable> {
        self.mission_seed
    }
    pub fn read(root: &Path, slot: &str, index: &MapIndex) -> Result<Self> {
        Self::read_optional(root, slot, index)?.context("save slot is absent")
    }
    pub fn read_optional(root: &Path, slot: &str, index: &MapIndex) -> Result<Option<Self>> {
        Self::read_optional_for_paint(root,slot,index,None)
    }
    pub fn read_optional_for_paint(root:&Path,slot:&str,index:&MapIndex,paint:Option<&str>)->Result<Option<Self>> {
        Self::read_revision(root, slot, index, paint, None)
    }
    pub(super) fn read_revision(root: &Path, slot: &str, index: &MapIndex, paint: Option<&str>, revision: Option<[u8; 32]>) -> Result<Option<Self>> {
        let storage = FileStorage::open(root)?;
        let Some(raw) = storage.get_item(&persistence::key(slot))? else {
            return Ok(None);
        };
        if let Some(expected) = revision {
            super::catalog::verify(raw.as_bytes(), expected)?;
        }
        let data = match persistence::check(&raw, &index.area) {
            persistence::Check::Ok(data) => Arc::new(data),
            persistence::Check::OtherArea => {
                anyhow::bail!("save belongs to another map area; original retained")
            }
            persistence::Check::Unreadable => {
                anyhow::bail!("save is unreadable or unsupported; original retained")
            }
        };
        Self::from_data_for_paint(data, index, paint).map(Some)
    }
    /// Worker-only preparation of already decoded source data. Used by explicit
    /// file import without staging a canonical slot or touching auto/live state.
    #[cfg(test)]
    pub fn from_data(data: Arc<SaveData>, index: &MapIndex) -> Result<Self> {
        Self::from_data_for_paint(data,index,None)
    }
    pub fn with_original_paint(mut self,paint:&str)->Result<Self>{
        if self.four_wheel.is_none()&&self.constructor.is_none(){self.four_wheel=super::four_wheel::read_with_hatch_paint(&self.data,&self.plan,self.target,Some(paint))?.map(Box::new);if self.four_wheel.is_some(){self.dents=None;}}
        Ok(self)
    }
    pub fn from_data_for_paint(data:Arc<SaveData>,index:&MapIndex,paint:Option<&str>)->Result<Self> {
        ensure!(
            data.matches_area(&index.area),
            "save belongs to another map area; original retained"
        );
        let plan = persistence::live::prepare_resume(&data, index)?;
        let remembered_station = if plan.car.is_some() {
            super::radio::read(&data)?
        } else {
            super::radio::Remembered::Missing
        };
        let season_day = data
            .field_value(&["season"])?
            .and_then(|v| v.as_f64())
            .filter(|v| *v != 0.)
            .map(|v| js_round(v).clamp(1., 365.));
        let coverage = Coverage::new(index);
        // world.hasAt includes the host's configured countryside extent.
        // Temporary tile residency must not change the loaded location.
        let target = if coverage.at(plan.target).is_some() {
            plan.target
        } else {
            plan.unavailable_fallback
        };
        ensure!(
            coverage.at(target).is_some(),
            "resume fallback has no available map tile"
        );
        let cycle = super::cycle::Staged::read(&data, &plan, target)?.map(Box::new);
        let constructor=super::constructor::Pending::read(&data,&plan)?.map(Box::new);
        let four_wheel = if constructor.is_none(){super::four_wheel::read_with_hatch_paint(&data, &plan, target,paint)?.map(Box::new)}else{None};
        let dents = if cycle.is_none() && four_wheel.is_none()&&constructor.is_none() {
            plan.car
                .as_ref()
                .map(|_| super::damage::read(&data))
                .transpose()?
                .map(Box::new)
        } else {
            None
        };
        let weather_kind=data.field_value(&["weather","kind"])?.and_then(|v|v.as_str().and_then(sop_core::weather::Kind::parse)).context("saved weather kind")?;
        let weather_fixed=data.field_value(&["weather","fixed"])?.and_then(|v|v.as_bool()).context("saved weather fixed")?;
        let mission_seed = super::mission::Seed::read(&data);
        Ok(Self {
            data,
            plan,
            target,
            placing: false,
            police_admitted:false,
            police_r2:false,
            remembered_station,
            cycle,
            four_wheel,
            constructor_replayed: false,
            constructor,constructor_choice:None,
            dents,
            season_day,weather_kind,weather_fixed,
            mission_seed,
        })
    }
    #[allow(dead_code, reason = "Host selects opt-in owned-cycle load separately")]
    pub fn is_cycle(&self) -> bool {
        self.cycle.is_some()
    }
    #[allow(dead_code, reason = "Owned Sedan host integration lands separately")]
    pub fn is_owned_four_wheel(&self) -> bool {
        self.four_wheel.is_some()||self.constructor.is_some()
    }
    pub fn needs_constructor(&self)->bool{self.constructor.is_some() || self.cycle.as_ref().is_some_and(|c| c.needs_constructor())}
    pub fn resolve_constructor(&mut self,random:&mut sop_core::random::SessionRandom,budget:&sop_core::network::GraphBudget)->Result<()>{
        if self.constructor_replayed { return Ok(()); }
        if let Some(pending) = self.constructor.take() {
            let (car, choice) = pending.resolve(&self.data, self.target, self.plan.car_heading, random, budget)?;
            self.four_wheel = Some(Box::new(car));
            self.constructor_choice = Some(choice);
        } else if let Some(cycle) = self.cycle.as_mut() {
            self.constructor_choice = cycle.resolve(&self.data, random, budget)?;
        } else if let Some(car) = self.four_wheel.as_ref().map(|v| &v.car) {
            persistence::constructor::replay_resolved(car, random);
        }
        self.constructor_replayed = true;
        Ok(())
    }
    pub(super) fn take_constructor_choice(&mut self)->Option<super::constructor::Choice>{self.constructor_choice.take()}
    #[allow(
        dead_code,
        reason = "Host preflights actual class-specific body/cabin resources"
    )]
    pub fn owned_four_wheel_class(&self) -> Option<sop_core::vehicle::FourWheelClass> {
        if let Some(p)=&self.constructor{return Some(p.class);}
        self.four_wheel
            .as_ref()?
            .car
            .four_wheel()
            .map(|car| car.class)
    }
    pub fn with_police(mut self,enabled:bool)->Self{self.police_admitted=enabled;self}
    pub fn with_r2_police(mut self,enabled:bool)->Self{self.police_r2=cfg!(feature="rapier-physics")&&enabled;self}
    pub fn police_heat(&self)->f64{self.plan.vitals.heat}
    pub fn qualify(&self, paint: &str) -> Result<()> {
        let d = &self.data;
        ensure!(
            self.plan.vitals.heat == 0. || self.police_admitted&&if self.police_r2{(0. ..=40.).contains(&self.plan.vitals.heat)}else{(0. ..sop_core::police::TWO_STAR_HEAT_LIMIT).contains(&self.plan.vitals.heat)},
            "saved heat requires the actual supported police backend; original retained"
        );
        if self.cycle.is_none()
            && self.four_wheel.is_none()
            && self.constructor.is_none()
            && let Some(car) = &self.plan.car
        {
            let desc = car
                .descriptor
                .as_ref()
                .context("saved vehicle identity is not representable; original retained")?;
            ensure!(
                desc.type_key == "hatch" && desc.paint == paint && desc.model.is_none(),
                "saved vehicle model/paint is not prepared; original retained"
            );
            ensure!(
                d.field_raw(&["car", "box"])?.is_none(),
                "saved car box is not implemented; original retained"
            );
        }
        Ok(())
    }
    /// Apply after the actual collision snapshot and renderer are ready. Source
    /// on-foot resume retains the existing walker heading, ignoring saved h.
    pub fn apply(
        self,
        game: &mut Game,
        progress: &mut Progress,
        foot: [f64; 2],
        ground: &impl sop_core::play::Ground,
    ) -> Result<Arc<SaveData>> {
        ensure!(
            self.cycle.is_none() && self.four_wheel.is_none()&&self.constructor.is_none(),
            "owned vehicle restore requires actual city ownership adoption; original retained"
        );
        let heading = game.walker.h;
        game.walker.end_flight();
        game.walker_support = Default::default();
        [game.walker.x, game.walker.y] = foot;
        game.walker.h = heading;
        game.walker.vx = 0.;
        game.walker.vy = 0.;
        game.boarding = Default::default();
        game.driving = false;
        // Loading held the world paused. The admitted destination is now ready;
        // source cold resume calls enterOrExit() with quick=true.
        game.paused = false;
        progress.clock.t = self.plan.clock_t;
        progress.parking_night = progress.clock.night();
        // Source load begins/settles at the loaded weekly clock, then restores fixed.
        // Source resumes automatic mist as cloudy; only kind/fixed are persisted.
        let kind=if self.weather_fixed{self.weather_kind}else{self.weather_kind.automatic()};
        progress.weather.begin(kind,self.plan.clock_t,false,0.)?;
        progress.weather.fixed=self.weather_fixed;
        progress.wallet.balance = self.plan.vitals.money;
        progress.wallet.set_held(self.plan.held_ticket);
        progress.health.resume_value(self.plan.vitals.health);
        progress.ticket_capture = persistence::live::TicketCapture::Unchanged;
        if let Some(day) = self.season_day {
            progress.season_day = day;
        }
        if let Some(car) = self.plan.car {
            game.car =
                sop_core::driving::Car::new(self.target[0], self.target[1], self.plan.car_heading);
            game.car.damage = car.damage;
            game.car
                .restore_dents(*self.dents.context("prepared saved dents are absent")?)
                .map_err(|e| anyhow::anyhow!("restore dents: {e:?}"))?;
            game.car_support = Default::default();
            let side = game.car.dimensions().width / 2. + 0.6;
            game.walker.x = game.car.x - game.car.h.sin() * side;
            game.walker.y = game.car.y + game.car.h.cos() * side;
            game.walker.h = game.car.h;
            game.refresh_support(ground);
            ensure!(
                game.interact_quick(ground),
                "saved car quick seating is blocked; original retained"
            );
        }
        game.camera.fresh = true;
        Ok(self.data)
    }
    /// Opt-in candidate-only cycle path. The original hatch remains in Game;
    /// no fake hatch or city lease is installed. Caller must adopt the returned
    /// body through NativePlayerVehicle before committing the new scene.
    #[allow(
        dead_code,
        reason = "Opt-in mounted-cycle load awaits host ownership adoption"
    )]
    pub(super) fn apply_cycle(
        mut self,
        game: &mut Game,
        progress: &mut Progress,
        foot: [f64; 2],
        ground: &impl sop_core::play::Ground,
    ) -> Result<(Arc<SaveData>, super::cycle::Restored)> {
        let mut cycle = self
            .cycle
            .take()
            .context("saved vehicle is not a prepared cycle")?.finish()?;
        ensure!(
            sop_core::play::native_car::ready(&cycle.car, ground, 0.),
            "cycle destination is not ready"
        );
        cycle.support.track(ground, cycle.car.x, cycle.car.y);
        ensure!(
            cycle.support.height.is_some_and(f64::is_finite),
            "cycle destination support is not finite"
        );
        let side = cycle.car.dimensions().width / 2. + 0.6;
        let beside = [
            cycle.car.x - cycle.car.h.sin() * side,
            cycle.car.y + cycle.car.h.cos() * side,
        ];
        ensure!(
            ground.ready(beside[0], beside[1]) && !ground.solid(beside[0], beside[1]),
            "saved cycle entry is blocked; original retained"
        );
        self.plan.car = None;
        let data = self.apply(game, progress, foot, ground)?;
        [game.walker.x, game.walker.y] = beside;
        game.walker.h = cycle.car.h;
        game.walker_support = Default::default();
        game.walker_support
            .track(ground, game.walker.x, game.walker.y);
        ensure!(
            game.walker_support.height.is_some_and(f64::is_finite),
            "saved cycle walker support is not finite"
        );
        Ok((data, cycle))
    }
    #[allow(dead_code, reason = "Owned Sedan host integration lands separately")]
    pub(super) fn apply_owned_four_wheel(
        mut self,
        game: &mut Game,
        progress: &mut Progress,
        foot: [f64; 2],
        ground: &impl sop_core::play::Ground,
    ) -> Result<(Arc<SaveData>, super::four_wheel::Restored)> {
        let mut vehicle = *self
            .four_wheel
            .take()
            .context("saved vehicle is not a prepared owned four-wheel body")?;
        ensure!(
            sop_core::play::native_car::ready(&vehicle.car, ground, 0.),
            "owned four-wheel destination is not ready"
        );
        vehicle.support.track(ground, vehicle.car.x, vehicle.car.y);
        ensure!(
            vehicle.support.height.is_some_and(f64::is_finite),
            "owned four-wheel destination support is not finite"
        );
        // The player factory owns exact profile/body/fresh-state admission.
        // In particular unsupported Van deformation must fail before any
        // candidate is handed to auto-write or actor lease adoption.
        sop_core::traffic::CityVehicle::validate_restored_four_wheel(
            &vehicle.car,
            &vehicle.support,
            &vehicle.paint,
        )
        .map_err(|e| anyhow::anyhow!("owned four-wheel restore body: {e:?}"))?;
        let side = vehicle.car.dimensions().width / 2. + 0.6;
        let beside = [
            vehicle.car.x - vehicle.car.h.sin() * side,
            vehicle.car.y + vehicle.car.h.cos() * side,
        ];
        ensure!(
            ground.ready(beside[0], beside[1]) && !ground.solid(beside[0], beside[1]),
            "saved four-wheel entry is blocked; original retained"
        );
        self.plan.car = None;
        let data = self.apply(game, progress, foot, ground)?;
        [game.walker.x, game.walker.y] = beside;
        game.walker.h = vehicle.car.h;
        game.walker_support = Default::default();
        game.walker_support.track(ground, beside[0], beside[1]);
        ensure!(
            game.walker_support.height.is_some_and(f64::is_finite),
            "saved four-wheel walker support is not finite"
        );
        // Actual source resume invokes enterOrExit() with quick=true. The owner
        // must source-quick-seat this exact body after real resource preflight.
        Ok((data, vehicle))
    }
}

/// Owned bounded collision references, held only while this restore is paused.
pub struct CollisionSnapshot {
    pub coverage: Arc<Coverage>,
    pub worlds: BTreeMap<TileId, Arc<World>>,
}
impl CollisionSnapshot {
    pub fn place(self, target: [f64; 2]) -> Result<[f64; 2]> {
        sop_world::placement::nearest_walkable(
            |x, y| {
                let Some(id) = self.coverage.at([x, y]) else {
                    return Ok(255);
                };
                let world = self
                    .worlds
                    .get(&id)
                    .context("restore collision tile not ready")?;
                // Source resume and hospital recovery both call teleportTo.
                // This search precedes selection of the walker's tracked level.
                sop_core::support::untracked_cell(world.as_ref(), x, y)
                    .context("restore bridge collision not ready")
            },
            target[0],
            target[1],
            150.,
        )
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires staged Praha data"]
fn restore_at_jiraskuv_most_keeps_the_quay_position() {
    use sop_world::AssetSource;
    struct Local(std::path::PathBuf);
    impl AssetSource for Local {
        async fn read(&self, path: &str) -> Result<Vec<u8>> {
            sop_world::validate_path(path)?;
            Ok(std::fs::read(self.0.join(path))?)
        }
        async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
            sop_world::validate_path(path)?;
            match std::fs::read(self.0.join(path)) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        }
    }

    let root = std::path::PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap());
    let index = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let coverage = Arc::new(Coverage::new(&index));
    let target = [-4012.8413680343806, 1742.1640426715821];
    let mut snapshot = CollisionSnapshot { coverage, worlds: BTreeMap::new() };
    assert!(CollisionSnapshot { coverage: snapshot.coverage.clone(), worlds: BTreeMap::new() }
        .place(target).is_err());
    let id = snapshot.coverage.at(target).unwrap();
    assert_eq!(id, TileId(53, 59));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let bytes = rt.block_on(sop_world::tile_job::TileBytes::fetch(&Local(root), &index, id)).unwrap();
    let world = bytes.build(index).unwrap().world;
    // The eastern probe is blocked at ground level but covered by the deck.
    // The centre stays on the quay. Raw base queries would move it 1 m west.
    assert!(world.blocked(target[0] + 1., target[1]));
    assert!(!world.blocked(target[0], target[1]));
    snapshot.worlds.insert(id, world);
    assert_eq!(snapshot.place(target).unwrap(), target);
}
